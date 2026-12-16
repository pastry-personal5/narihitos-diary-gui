//! Codex, Claude Code and Qwen Code through `alt-ai`: profiles, requests and the one table that
//! maps `alt-ai` results to GU codes, reasons and stop causes.
use super::{host::Host, process::Limits, profiles::Entry};
use alt_ai as ai;
use diary_application::{
    agent::{AgentErrorCode as C, AgentExecutionSettings, AgentKind, MAX_RESULT_BYTES, Reason},
    diagnostics::StopTag,
};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cli {
    Codex,
    Claude,
    Qwen,
}

impl Cli {
    pub const fn kind(self) -> AgentKind {
        match self {
            Self::Codex => AgentKind::Codex,
            Self::Claude => AgentKind::Claude,
            Self::Qwen => AgentKind::Qwen,
        }
    }
    pub const fn executable_name(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Qwen => "qwen",
        }
    }
}

/// Turns an asset's model and effort pins into request options, before any process starts.
pub fn options(cli: Cli, settings: &AgentExecutionSettings) -> Result<ai::ProviderOptions, Reason> {
    use ai::{ClaudeReasoningEffort as E, ReasoningEffort as R};
    let model = settings.model.as_str();
    // `alt-ai` needs an explicit model; GU's `default` pin has no mapping.
    if model.trim().is_empty() || model == "default" {
        return Err(Reason::PromptPinRejected);
    }
    let effort = settings.reasoning_effort.as_str();
    Ok(match cli {
        Cli::Codex => {
            let mut options = ai::CodexOptions::default();
            options.reasoning_effort = Some(match effort {
                "low" => R::Low,
                "medium" => R::Medium,
                "high" => R::High,
                "xhigh" => R::ExtraHigh,
                _ => return Err(Reason::PromptPinRejected),
            });
            ai::ProviderOptions::Codex(options)
        }
        Cli::Claude => {
            let mut options = ai::ClaudeOptions::default();
            options.reasoning_effort = Some(match effort {
                "low" => E::Low,
                "medium" => E::Medium,
                "high" => E::High,
                "xhigh" => E::ExtraHigh,
                "max" => E::Max,
                _ => return Err(Reason::PromptPinRejected),
            });
            ai::ProviderOptions::Claude(options)
        }
        Cli::Qwen if effort == "not-applicable" => ai::ProviderOptions::Default,
        Cli::Qwen => return Err(Reason::PromptPinRejected),
    })
}

/// The `alt-ai` profile for one table snapshot. Checks the home and executable first so their
/// failures keep GU's own reasons.
pub fn profile(
    host: &Host,
    cli: Cli,
    entry: &Entry,
    generation: u64,
    model: &str,
) -> Result<ai::Profile, Reason> {
    let home = entry.home.as_deref().ok_or(Reason::ProfileHomeMissing)?;
    match std::fs::metadata(home) {
        Err(_) => return Err(Reason::ProfileHomeMissing),
        Ok(m) if !m.is_dir() => return Err(Reason::ProfileHomeNotDirectory),
        Ok(_) => {}
    }
    let executable = crate::config::select_executable(
        entry.executable.as_deref(),
        cli.executable_name(),
        &host.launch_path,
        &host.launch_cwd,
    )
    .ok_or(Reason::ExecutableMissing)?;
    let login_home = host
        .home
        .as_ref()
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or(Reason::ProfileHomeMissing)?;
    // The executable's own directory first, for `#!/usr/bin/env node` shims.
    let mut search_path: Vec<PathBuf> = executable
        .parent()
        .map(Path::to_path_buf)
        .into_iter()
        .collect();
    search_path.extend(std::env::split_paths(&host.launch_path).filter(|d| d.is_absolute()));
    search_path.extend(["/usr/bin", "/bin", "/usr/sbin", "/sbin"].map(PathBuf::from));
    let key = format!(
        "{cli:?}\0{}\0{}\0{}",
        entry.alias,
        home.display(),
        executable.display()
    );
    let workspace = host
        .workspace(key.as_bytes())
        .map_err(|_| Reason::RunDirUnavailable)?;
    let mut environment: BTreeMap<OsString, OsString> = BTreeMap::new();
    if let Some(lang) = &host.lang {
        environment.insert("LANG".into(), lang.clone());
    }
    let mut common = ai::CliConfig {
        executable,
        search_path,
        workspace,
        login_home,
        environment,
        credential: None,
        policy: ai::CliPolicy::default(),
    };
    let config = match cli {
        Cli::Codex => ai::ConnectorConfig::Codex(ai::CodexConfig {
            cli: common,
            home: Some(home.to_path_buf()),
            filesystem: None,
        }),
        Cli::Claude => {
            if let Some(user) = &host.user {
                common.environment.insert("USER".into(), user.clone());
            }
            common
                .environment
                .insert("CLAUDE_CONFIG_DIR".into(), home.into());
            ai::ConnectorConfig::Claude(common.into())
        }
        Cli::Qwen => {
            common.environment.insert("QWEN_HOME".into(), home.into());
            ai::ConnectorConfig::QwenHeadless(common)
        }
    };
    Ok(ai::Profile {
        id: entry.alias.clone(),
        revision: generation,
        model: model.to_owned(),
        config,
        limits: limits(&host.limits),
    })
}

/// GU's run budgets in `alt-ai` terms. Stop and cleanup keep the `alt-ai` defaults.
pub fn limits(l: &Limits) -> ai::Limits {
    let d = ai::Limits::default();
    ai::Limits {
        record_bytes: l.record,
        wire_bytes: l.total,
        result_bytes: MAX_RESULT_BYTES,
        no_progress: l.inactivity,
        wall_time: ai::TimeBudget {
            default: l.wall,
            ceiling: l.wall.max(d.wall_time.ceiling),
        },
        ..d
    }
}

/// One user message holding the rendered prompt; GU sends no system messages.
pub fn request(prompt: &str, output: ai::OutputMode, options: ai::ProviderOptions) -> ai::Request {
    let mut request = ai::Request::text(prompt);
    request.output = output;
    request.options = options;
    request
}

/// Readiness from a check report. Auth unknown stays ready, as Qwen only proves its build.
pub fn check_status(report: &ai::CheckReport) -> Result<bool, Reason> {
    use ai::StageStatus as S;
    // Codex reports a model missing from its catalog without starting the transport.
    if report.configuration == S::Failed || report.model == S::Failed {
        return Err(Reason::ProbeFailed);
    }
    if report.transport == S::Failed {
        // Only an observed version proves the version, not the transport, was rejected.
        return Err(if report.provider_version.is_some() {
            Reason::VersionUnsupported
        } else {
            Reason::ProbeFailed
        });
    }
    Ok(report.authentication != S::Failed)
}

/// Why the client refused a request before creating an operation.
pub fn refused(error: ai::Error) -> (C, Reason) {
    use ai::Error as E;
    match error {
        E::QueueFull => (C::Busy, Reason::HostBusy),
        // A schema route whose evidence doesn't cover this CLI version or model.
        E::CapabilityUnavailable(_) => (C::Unavailable, Reason::VersionUnsupported),
        E::InvalidRequest => (C::AssetsUnavailable, Reason::AssetsInvalid),
        _ => (C::Unavailable, Reason::SpawnFailed),
    }
}

/// A failed run's code, reason and stop cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failure {
    pub code: C,
    pub reason: Option<Reason>,
    pub stop: Option<StopTag>,
}

/// Maps the first diagnostic in priority order, then the final status. `None` means the
/// outcome completed without a disqualifying diagnostic.
pub fn failure(status: ai::FinalStatus, diagnostics: &[ai::Diagnostic]) -> Option<Failure> {
    use ai::{Diagnostic as D, FinalStatus as F};
    let f = |code, reason, stop| Some(Failure { code, reason, stop });
    // Processes that may have outlived cleanup fail the run even after a valid result.
    if diagnostics.contains(&D::CleanupFailed) {
        return f(C::Failed, Some(Reason::EscapedDescendants), None);
    }
    if status == F::Completed {
        return None;
    }
    const ORDER: [ai::Diagnostic; 15] = [
        D::WallDeadline,
        D::NoProgressDeadline,
        D::StartupDeadline,
        D::QueueDeadline,
        D::RecordLimit,
        D::WireLimit,
        D::ResultLimit,
        D::RateLimited,
        D::AuthenticationFailed,
        D::CredentialUnavailable,
        D::ModelUnavailable,
        D::SchemaInvalid,
        D::CapabilityUnverified,
        D::ToolUnavailable,
        D::ToolViolation,
    ];
    let first = ORDER
        .into_iter()
        .find(|d| diagnostics.contains(d))
        .or_else(|| {
            diagnostics
                .iter()
                .copied()
                .find(|d| *d == D::InvalidTerminal)
        })
        .or_else(|| {
            diagnostics
                .iter()
                .copied()
                .find(|d| *d == D::TransportFailed)
        });
    match first {
        Some(D::WallDeadline) => f(C::Timeout, None, Some(StopTag::Wall)),
        Some(D::NoProgressDeadline) => f(C::Timeout, None, Some(StopTag::Inactivity)),
        Some(D::StartupDeadline) => f(C::Timeout, Some(Reason::ProbeTimedOut), None),
        Some(D::QueueDeadline) => f(C::Busy, Some(Reason::HostBusy), None),
        Some(D::RecordLimit) => f(
            C::InvalidOutput,
            Some(Reason::RecordTooLarge),
            Some(StopTag::RecordTooLarge),
        ),
        Some(D::WireLimit | D::ResultLimit) => f(
            C::InvalidOutput,
            Some(Reason::OutputTooLarge),
            Some(StopTag::OutputTooLarge),
        ),
        Some(D::RateLimited) => f(C::RateLimited, None, None),
        Some(D::AuthenticationFailed | D::CredentialUnavailable) => f(C::Unavailable, None, None),
        // Qwen reports another model in its init record.
        Some(D::ModelUnavailable) => f(C::Unavailable, Some(Reason::InitMismatch), None),
        Some(D::SchemaInvalid) => f(C::InvalidOutput, None, None),
        Some(D::CapabilityUnverified | D::ToolUnavailable) => {
            f(C::Unavailable, Some(Reason::VersionUnsupported), None)
        }
        Some(D::ToolViolation) => f(C::Failed, None, None),
        Some(D::InvalidTerminal) => f(C::InvalidOutput, Some(Reason::ResultMissing), None),
        Some(D::TransportFailed) => f(C::Failed, Some(Reason::ExitNonzero), None),
        _ => match status {
            F::Refused => f(C::Refusal, None, None),
            F::Rejected => f(C::Unavailable, None, None),
            F::Incomplete => f(C::InvalidOutput, Some(Reason::ResultMissing), None),
            F::Uncertain => f(C::Failed, Some(Reason::ResultMissing), None),
            _ => f(C::Failed, Some(Reason::ExitNonzero), None),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai::{Diagnostic as D, FinalStatus as F};

    fn failed(diagnostics: &[D]) -> Failure {
        failure(F::Failed, diagnostics).unwrap()
    }

    #[test]
    fn every_diagnostic_and_status_has_one_row() {
        type Row<'a> = (&'a [D], C, Option<Reason>, Option<StopTag>);
        let rows: [Row; 16] = [
            (&[D::WallDeadline], C::Timeout, None, Some(StopTag::Wall)),
            (
                &[D::NoProgressDeadline],
                C::Timeout,
                None,
                Some(StopTag::Inactivity),
            ),
            (
                &[D::StartupDeadline],
                C::Timeout,
                Some(Reason::ProbeTimedOut),
                None,
            ),
            (&[D::QueueDeadline], C::Busy, Some(Reason::HostBusy), None),
            (
                &[D::RecordLimit],
                C::InvalidOutput,
                Some(Reason::RecordTooLarge),
                Some(StopTag::RecordTooLarge),
            ),
            (
                &[D::WireLimit],
                C::InvalidOutput,
                Some(Reason::OutputTooLarge),
                Some(StopTag::OutputTooLarge),
            ),
            (
                &[D::ResultLimit],
                C::InvalidOutput,
                Some(Reason::OutputTooLarge),
                Some(StopTag::OutputTooLarge),
            ),
            (&[D::RateLimited], C::RateLimited, None, None),
            (&[D::AuthenticationFailed], C::Unavailable, None, None),
            (&[D::CredentialUnavailable], C::Unavailable, None, None),
            (
                &[D::ModelUnavailable],
                C::Unavailable,
                Some(Reason::InitMismatch),
                None,
            ),
            (&[D::SchemaInvalid], C::InvalidOutput, None, None),
            (
                &[D::CapabilityUnverified],
                C::Unavailable,
                Some(Reason::VersionUnsupported),
                None,
            ),
            (
                &[D::ToolViolation, D::TransportFailed],
                C::Failed,
                None,
                None,
            ),
            (
                &[D::TransportFailed, D::InvalidTerminal],
                C::InvalidOutput,
                Some(Reason::ResultMissing),
                None,
            ),
            (
                &[D::EventOverflow, D::TransportFailed],
                C::Failed,
                Some(Reason::ExitNonzero),
                None,
            ),
        ];
        for (diagnostics, code, reason, stop) in rows {
            assert_eq!(
                failed(diagnostics),
                Failure { code, reason, stop },
                "{diagnostics:?}"
            );
        }
        assert_eq!(failure(F::Refused, &[]).unwrap().code, C::Refusal);
        assert_eq!(failure(F::Rejected, &[]).unwrap().code, C::Unavailable);
        assert_eq!(
            failure(F::Uncertain, &[]).unwrap().reason,
            Some(Reason::ResultMissing)
        );
        assert_eq!(failure(F::Incomplete, &[]).unwrap().code, C::InvalidOutput);
        assert_eq!(failure(F::Completed, &[D::EventOverflow]), None);
        // A deadline interrupt that `alt-ai` initiated reports `Cancelled` with its cause.
        assert_eq!(
            failure(F::Cancelled, &[D::NoProgressDeadline])
                .unwrap()
                .stop,
            Some(StopTag::Inactivity)
        );
        assert_eq!(
            failure(F::Completed, &[D::CleanupFailed]).unwrap().reason,
            Some(Reason::EscapedDescendants)
        );
    }

    #[test]
    fn refusals_and_checks_keep_gu_reasons() {
        assert_eq!(refused(ai::Error::QueueFull), (C::Busy, Reason::HostBusy));
        assert_eq!(
            refused(ai::Error::CapabilityUnavailable(
                ai::Capability::StructuredOutput
            )),
            (C::Unavailable, Reason::VersionUnsupported)
        );
        assert_eq!(refused(ai::Error::InvalidRequest).1, Reason::AssetsInvalid);
        assert_eq!(refused(ai::Error::InvalidProfile).1, Reason::SpawnFailed);
        use ai::StageStatus as S;
        let report = |transport, version: Option<&str>, auth| ai::CheckReport {
            configuration: S::Passed,
            transport,
            authentication: auth,
            provider_version: version.map(str::to_owned),
            ..Default::default()
        };
        assert_eq!(
            check_status(&report(S::Passed, Some("1"), S::Passed)),
            Ok(true)
        );
        assert_eq!(
            check_status(&report(S::Passed, Some("1"), S::Unknown)),
            Ok(true)
        );
        assert_eq!(
            check_status(&report(S::Passed, Some("1"), S::Failed)),
            Ok(false)
        );
        assert_eq!(
            check_status(&report(S::Failed, Some("0.28.4"), S::Unknown)),
            Err(Reason::VersionUnsupported)
        );
        assert_eq!(
            check_status(&report(S::Failed, None, S::Unknown)),
            Err(Reason::ProbeFailed)
        );
        assert_eq!(
            check_status(&ai::CheckReport {
                model: S::Failed,
                ..report(S::Unknown, None, S::Unknown)
            }),
            Err(Reason::ProbeFailed)
        );
    }

    #[test]
    fn asset_pins_map_to_typed_options() {
        let s = |model: &str, effort: &str| AgentExecutionSettings {
            model: model.into(),
            reasoning_effort: effort.into(),
        };
        assert!(matches!(
            options(Cli::Codex, &s("gpt-5.6-luna", "medium")),
            Ok(ai::ProviderOptions::Codex(ai::CodexOptions {
                reasoning_effort: Some(ai::ReasoningEffort::Medium),
                ..
            }))
        ));
        assert!(matches!(
            options(Cli::Claude, &s("claude-sonnet-4-6", "low")),
            Ok(ai::ProviderOptions::Claude(ai::ClaudeOptions {
                reasoning_effort: Some(ai::ClaudeReasoningEffort::Low),
                ..
            }))
        ));
        assert!(matches!(
            options(Cli::Qwen, &s("qwen3.6:35b-a3b", "not-applicable")),
            Ok(ai::ProviderOptions::Default)
        ));
        for (cli, settings) in [
            (Cli::Codex, s("default", "default")),
            (Cli::Codex, s("m", "medium\"")),
            (Cli::Claude, s("m", "none")),
            (Cli::Qwen, s("m", "low")),
        ] {
            assert_eq!(
                options(cli, &settings).unwrap_err(),
                Reason::PromptPinRejected
            );
        }
    }
}
