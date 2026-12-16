//! Diary profile dispatch, prompt preparation, run events, validation and redacted diagnostics.
use super::{
    apple::Apple,
    bridge::{Finished, Step},
    cli::{self, Cli},
    host::{Host, RunDir},
    output::{validate_generation, validate_reply},
    process::{Exit, Outcome, Report, Spec, Stop, Supervisor},
    profiles::{Entry, ProfileTable},
    prompts::EmbeddedPromptCatalog,
};
use alt_ai as ai;
use diary_application::{
    agent::*,
    diagnostics::{
        ActionTag, AgentDetail, EventCode, ExitTag, Level, PhaseTag, Record, StatusTag, StopTag,
    },
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Instant,
};

/// The status a reason implies; the one table every adapter shares.
pub fn status_of(r: Reason) -> ProfileStatus {
    match r {
        Reason::ExecutableMissing => ProfileStatus::Missing,
        Reason::VersionUnsupported => ProfileStatus::UnsupportedVersion,
        Reason::HostBusy => ProfileStatus::Busy,
        Reason::ProbeFailed
        | Reason::ProbeTimedOut
        | Reason::SpawnFailed
        | Reason::VersionUnreadable
        | Reason::RunDirUnavailable
        | Reason::HelperFailed => ProfileStatus::Failed,
        _ => ProfileStatus::Unavailable,
    }
}
fn check_of(r: Reason) -> ProfileCheck {
    ProfileCheck {
        status: status_of(r),
        reason: Some(r),
    }
}
/// Why a status probe that did not finish cleanly failed.
pub fn probe_fault(o: &Outcome) -> Reason {
    match o.stop {
        Some(Stop::Inactivity | Stop::Wall) => Reason::ProbeTimedOut,
        _ => Reason::ProbeFailed,
    }
}

/// Result bytes handed to GU's validators.
pub struct Output {
    pub bytes: Vec<u8>,
    /// Whether the terminal reported structured output, when the backend supplies it.
    pub structured: Option<bool>,
}

/// Counts events and remembers the last phase for the run record.
struct Watch<'a> {
    inner: &'a mut dyn EventSink,
    events: u32,
    phase: Option<PhaseTag>,
}
impl EventSink for Watch<'_> {
    fn event(&mut self, e: AgentEvent) {
        self.events = self.events.saturating_add(1);
        if let AgentEvent::Phase(p) = &e {
            self.phase = Some((*p).into());
        }
        self.inner.event(e);
    }
}

/// What the run record needs besides the sink's counts.
#[derive(Default)]
struct Diag {
    validation: Option<diary_application::illustrated::ValidationFailure>,
    reason: Option<Reason>,
    stop: Option<StopTag>,
    exit: Option<(ExitTag, Option<i32>)>,
    /// Absent for CLI runs: `alt-ai` reports no escaped-descendant count.
    escaped: Option<u32>,
    input: u32,
    output: u32,
    spawned: bool,
}
impl Diag {
    fn fail(&mut self, reason: Reason, code: AgentErrorCode) -> AgentError {
        self.reason = Some(reason);
        code.into()
    }
}

enum Backend {
    Cli(Cli),
    Apple(Apple),
}

pub struct Adapter {
    table: Arc<ProfileTable>,
    catalog: EmbeddedPromptCatalog,
    host: Arc<Host>,
    backend: Backend,
    /// Last `(status, reason)` per alias, so a check record can say whether the reason changed.
    last: Mutex<HashMap<String, (ProfileStatus, Option<Reason>)>>,
}

impl Adapter {
    pub fn cli(table: Arc<ProfileTable>, host: Arc<Host>, provider: Cli) -> Self {
        Self::cli_with_catalog(table, host, provider, EmbeddedPromptCatalog::embedded())
    }

    pub fn cli_with_catalog(
        table: Arc<ProfileTable>,
        host: Arc<Host>,
        provider: Cli,
        catalog: EmbeddedPromptCatalog,
    ) -> Self {
        Self::from_backend(table, host, Backend::Cli(provider), catalog)
    }

    pub(super) fn apple(table: Arc<ProfileTable>, host: Arc<Host>, apple: Apple) -> Self {
        Self::from_backend(
            table,
            host,
            Backend::Apple(apple),
            EmbeddedPromptCatalog::embedded(),
        )
    }

    fn from_backend(
        table: Arc<ProfileTable>,
        host: Arc<Host>,
        backend: Backend,
        catalog: EmbeddedPromptCatalog,
    ) -> Self {
        Self {
            table,
            host,
            catalog,
            backend,
            last: Mutex::new(HashMap::new()),
        }
    }

    fn kind(&self) -> AgentKind {
        match self.backend {
            Backend::Cli(c) => c.kind(),
            Backend::Apple(_) => AgentKind::AppleFoundationModels,
        }
    }

    fn check_entry(&self, entry: &Entry, generation: u64) -> ProfileCheck {
        if self.host.is_busy() {
            return check_of(Reason::HostBusy);
        }
        let stop = self.host.stop_flag();
        let cancelled = || stop.cancelled();
        match &self.backend {
            Backend::Cli(c) => {
                // Readiness uses the Chat asset's model. Codex schema actions pin another model.
                let model = self
                    .catalog
                    .resolve(PromptSelection {
                        provider: self.kind(),
                        action: PromptAction::Chat,
                    })
                    .map(|p| p.settings().model.clone())
                    .unwrap_or_default();
                let profile = match cli::profile(&self.host, *c, entry, generation, &model) {
                    Ok(profile) => profile,
                    Err(reason) => return check_of(reason),
                };
                match self.host.bridge.check(&profile, &cancelled) {
                    None => check_of(Reason::ProbeFailed),
                    Some(report) => match cli::check_status(&report) {
                        Ok(true) => ProfileStatus::Ready.into(),
                        Ok(false) => ProfileStatus::Unauthenticated.into(),
                        Err(reason) => check_of(reason),
                    },
                }
            }
            Backend::Apple(apple) => {
                let result = (|| {
                    let exe = apple.executable(&self.host)?;
                    let dir = RunDir::create(&self.host.runtime_root)
                        .map_err(|_| Reason::RunDirUnavailable)?;
                    apple.availability(&self.host, &exe, &dir, &cancelled)
                })();
                match result {
                    Ok(()) => ProfileStatus::Ready.into(),
                    Err(reason) => check_of(reason),
                }
            }
        }
    }

    fn log_check(&self, profile: &ProfileHandle, c: ProfileCheck, started: Instant) {
        let changed = {
            let mut last = self.last.lock().expect("check log poisoned");
            let now = (c.status, c.reason);
            last.insert(profile.alias.clone(), now) != Some(now)
        };
        let mut d = AgentDetail::new(self.kind());
        d.action = Some(ActionTag::Check);
        d.status = Some(StatusTag::from(c.status));
        d.reason = c.reason;
        d.changed = Some(changed);
        let level = match c.status {
            ProfileStatus::Ready => Level::Info,
            ProfileStatus::Busy | ProfileStatus::Unauthenticated => Level::Info,
            _ => Level::Warn,
        };
        self.host.emit(
            Record::new(EventCode::AgentCheck, level)
                .count(elapsed_ms(started))
                .agent(d),
        );
    }

    fn execute(
        &self,
        prepared: &PreparedAgentRun,
        events: &mut dyn EventSink,
        run: &Run,
        diag: &mut Diag,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<AgentOutput, AgentError> {
        use AgentErrorCode as C;
        let request = prepared.request();
        if cancelled() {
            return Err(self.cancel_before_spawn(run, diag));
        }
        let handle = request.profile();
        if handle.kind != self.kind() {
            return Err(diag.fail(Reason::KindMismatch, C::Unavailable));
        }
        let (entry, generation) = match self.table.snapshot(&handle.alias) {
            None => return Err(diag.fail(Reason::ProfileUnknown, C::Unavailable)),
            Some((e, _)) if e.kind != self.kind() => {
                return Err(diag.fail(Reason::KindMismatch, C::Unavailable));
            }
            Some(snapshot) => snapshot,
        };

        let out = match &self.backend {
            Backend::Cli(c) => self.run_cli(
                *c, prepared, &entry, generation, events, run, diag, cancelled,
            )?,
            Backend::Apple(apple) => {
                let stdin = apple
                    .stdin(prepared)
                    .map_err(|r| diag.fail(r, C::AssetsUnavailable))?;
                diag.input = count(stdin.len());
                let exe = apple
                    .executable(&self.host)
                    .map_err(|r| diag.fail(r, C::Unavailable))?;
                let dir = RunDir::create(&self.host.runtime_root)
                    .map_err(|_| diag.fail(Reason::RunDirUnavailable, C::Failed))?;
                emit(run, events, AgentEvent::Phase(Phase::StartingAgent));
                let available = apple.availability(&self.host, &exe, &dir, cancelled);
                if cancelled() {
                    return Err(self.cancel_before_spawn(run, diag));
                }
                available.map_err(|r| diag.fail(r, C::Unavailable))?;
                let spec = Spec {
                    argv: vec!["run".into()],
                    env: self.host.env(&exe, dir.path()),
                    executable: exe,
                    stdin,
                    cwd: dir.path().to_path_buf(),
                    limits: self.host.limits,
                };
                let chat = matches!(request.mode(), Mode::Chat(_));
                let mut stream = super::apple::AppleStream::default();
                let outcome = Supervisor::run(spec, cancelled, &mut |rec| {
                    stream.record(rec, chat, run, events)
                })
                .map_err(|error| {
                    if error.kind() == std::io::ErrorKind::Interrupted && cancelled() {
                        self.cancel_before_spawn(run, diag)
                    } else {
                        diag.fail(Reason::SpawnFailed, C::Unavailable)
                    }
                })?;
                self.process_report(Report::from(&outcome), run, diag)?;
                stream.conclude(&outcome).map_err(|e| {
                    let reason = stream.hint().unwrap_or(if outcome.exit == Exit::Success {
                        Reason::ResultMissing
                    } else {
                        Reason::ExitNonzero
                    });
                    diag.fail(reason, e.0)
                })?;
                emit(run, events, AgentEvent::Phase(Phase::ValidatingOutput));
                stream.collect()
            }
        };
        match request.mode() {
            Mode::Illustrated(p) => {
                super::output::validate_illustrated_detailed(&out.bytes, p.max_photos)
                    .map(AgentOutput::Illustrated)
                    .map_err(|failure| {
                        diag.validation = Some(failure);
                        C::InvalidOutput.into()
                    })
            }
            Mode::Candidate { packet, .. } => {
                if out.structured == Some(false) {
                    return Err(C::InvalidOutput.into());
                }
                validate_generation(&out.bytes, packet.snippets().len()).map(AgentOutput::Candidate)
            }
            Mode::Chat(_) => {
                let text =
                    String::from_utf8(out.bytes).map_err(|_| AgentError::from(C::InvalidOutput))?;
                if text.trim().is_empty() {
                    return Err(C::InvalidOutput.into());
                }
                validate_reply(text)
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn run_cli(
        &self,
        c: Cli,
        prepared: &PreparedAgentRun,
        entry: &Entry,
        generation: u64,
        events: &mut dyn EventSink,
        run: &Run,
        diag: &mut Diag,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Output, AgentError> {
        use AgentErrorCode as C;
        let request = prepared.request();
        let options = cli::options(c, prepared.settings())
            .map_err(|reason| diag.fail(reason, C::AssetsUnavailable))?;
        let prompt = prepared.task();
        diag.input = count(prompt.len());
        let chat = matches!(request.mode(), Mode::Chat(_));
        let output = match request.mode() {
            Mode::Chat(_) => ai::OutputMode::Text,
            Mode::Candidate { .. } => schema(super::host::GENERATION_SCHEMA),
            Mode::Illustrated(_) => schema(super::host::ILLUSTRATED_SCHEMA),
        };
        let profile = cli::profile(&self.host, c, entry, generation, &prepared.settings().model)
            .map_err(|reason| {
                let code = if reason == Reason::RunDirUnavailable {
                    C::Failed
                } else {
                    C::Unavailable
                };
                diag.fail(reason, code)
            })?;
        emit(run, events, AgentEvent::Phase(Phase::StartingAgent));
        let mut receiving = false;
        let mut spawned = false;
        let finished = self.host.bridge.run(
            profile,
            cli::request(prompt, output, options),
            cancelled,
            &mut |step| {
                if cancelled() {
                    return;
                }
                let text = match step {
                    Step::Admitted => {
                        spawned = true;
                        return emit(run, events, AgentEvent::Phase(Phase::WaitingForOutput));
                    }
                    Step::Event(ai::Event::Text(text)) => Some(text),
                    Step::Event(ai::Event::Progress) => None,
                    // Tool activity isn't forwarded; tools-off profiles report none.
                    Step::Event(_) => return,
                };
                if !receiving {
                    receiving = true;
                    emit(run, events, AgentEvent::Phase(Phase::ReceivingOutput));
                }
                if let Some(text) = text.filter(|_| chat) {
                    emit(run, events, AgentEvent::Delta(text));
                }
            },
        );
        diag.spawned = spawned;
        let outcome = match finished {
            // The bridge closed: the host is shutting down.
            None => return Err(self.cancel_before_spawn(run, diag)),
            Some(_) if cancelled() && !spawned => return Err(self.cancel_before_spawn(run, diag)),
            Some(Finished::Refused(error)) => {
                let (code, reason) = cli::refused(error);
                return Err(diag.fail(reason, code));
            }
            Some(Finished::Outcome(outcome)) => outcome,
        };
        let structured = outcome
            .structured
            .as_ref()
            .map(|value| serde_json::to_vec(value).unwrap_or_default());
        diag.output = count(structured.as_ref().map_or(outcome.text.len(), Vec::len));
        // `alt-ai` also interrupts on its own deadlines; only GU's cancel keeps GU's reasons.
        if cancelled() {
            return Err(self.cancel_after_spawn(run, diag));
        }
        if let Some(f) = cli::failure(outcome.status, &outcome.diagnostics) {
            diag.stop = f.stop;
            diag.reason = f.reason;
            return Err(f.code.into());
        }
        emit(run, events, AgentEvent::Phase(Phase::ValidatingOutput));
        if chat {
            return Ok(Output {
                bytes: outcome.text.into_bytes(),
                structured: None,
            });
        }
        match structured {
            Some(bytes) => Ok(Output {
                bytes,
                structured: Some(true),
            }),
            None => Err(diag.fail(Reason::ResultMissing, C::InvalidOutput)),
        }
    }

    /// A cancel after the operation existed keeps GU's shutdown and lease-end reasons.
    fn cancel_after_spawn(&self, run: &Run, diag: &mut Diag) -> AgentError {
        diag.stop = Some(StopTag::Cancelled);
        diag.reason = if self.host.is_shutdown() {
            Some(Reason::HostShuttingDown)
        } else if !run.token().is_cancelled() {
            Some(Reason::LeaseEnded)
        } else {
            None
        };
        AgentErrorCode::Cancelled.into()
    }

    fn cancel_before_spawn(&self, run: &Run, diag: &mut Diag) -> AgentError {
        let reason = if self.host.is_shutdown() {
            Reason::HostShuttingDown
        } else if run.token().is_cancelled() {
            Reason::CancelledBeforeStart
        } else {
            Reason::LeaseEnded
        };
        diag.fail(reason, AgentErrorCode::Cancelled)
    }

    fn process_report(&self, report: Report, run: &Run, diag: &mut Diag) -> Result<(), AgentError> {
        use AgentErrorCode as C;
        diag.spawned = true;
        diag.escaped = Some(count(report.escaped));
        diag.output = count(report.output_bytes);
        diag.exit = Some(match report.exit {
            Exit::Success => (ExitTag::Success, None),
            Exit::Status(c) => (ExitTag::Code, Some(c)),
            Exit::Signal(s) => (ExitTag::Signal, Some(s)),
        });
        if let Some(stop) = report.stop {
            diag.stop = Some(match stop {
                Stop::Cancelled => StopTag::Cancelled,
                Stop::Inactivity => StopTag::Inactivity,
                Stop::Wall => StopTag::Wall,
                Stop::RecordTooLarge => StopTag::RecordTooLarge,
                Stop::OutputTooLarge => StopTag::OutputTooLarge,
            });
            diag.reason = match stop {
                Stop::Cancelled if self.host.is_shutdown() => Some(Reason::HostShuttingDown),
                Stop::Cancelled if !run.token().is_cancelled() => Some(Reason::LeaseEnded),
                Stop::RecordTooLarge => Some(Reason::RecordTooLarge),
                Stop::OutputTooLarge => Some(Reason::OutputTooLarge),
                _ => None,
            };
            return Err(match stop {
                Stop::Cancelled => C::Cancelled,
                Stop::Inactivity | Stop::Wall => C::Timeout,
                Stop::RecordTooLarge | Stop::OutputTooLarge => C::InvalidOutput,
            }
            .into());
        }
        if report.escaped > 0 {
            return Err(diag.fail(Reason::EscapedDescendants, C::Failed));
        }
        Ok(())
    }
}

fn emit(run: &Run, sink: &mut dyn EventSink, event: AgentEvent) {
    if let Some(event) = run.accept(event) {
        sink.event(event);
    }
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn elapsed_ms(started: Instant) -> u32 {
    u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX)
}

fn schema(text: &str) -> ai::OutputMode {
    ai::OutputMode::JsonSchema(serde_json::from_str(text).expect("schema constants are JSON"))
}

impl AgentRunner for Adapter {
    fn check(&self, profile: &ProfileHandle) -> ProfileCheck {
        let started = Instant::now();
        let c = match self.table.snapshot(&profile.alias) {
            Some((e, generation)) if e.kind == self.kind() => self.check_entry(&e, generation),
            Some(_) => check_of(Reason::KindMismatch),
            None => check_of(Reason::ProfileUnknown),
        };
        self.log_check(profile, c, started);
        c
    }
    fn run_prepared(
        &self,
        prepared: PreparedAgentRun,
        events: &mut dyn EventSink,
        cancel: &CancelToken,
    ) -> Result<AgentOutput, AgentError> {
        self.run_logged(
            prepared.request(),
            events,
            cancel,
            |events, run, diag, cancelled| self.execute(&prepared, events, run, diag, cancelled),
        )
    }
    fn run(
        &self,
        request: AgentRequest,
        events: &mut dyn EventSink,
        cancel: &CancelToken,
    ) -> Result<AgentOutput, AgentError> {
        self.run_logged(&request, events, cancel, |events, run, diag, cancelled| {
            if cancelled() {
                return Err(self.cancel_before_spawn(run, diag));
            }
            // Standalone clients resolve at invocation; admitted jobs pass their captured definition.
            let selection = PromptSelection::for_request(&request);
            let prompt = self.resolve(selection).map_err(|e| {
                let states = self.catalog.state(selection.provider, selection.action);
                diag.fail(
                    if states.contains(&AssetState::Invalid) {
                        Reason::AssetsInvalid
                    } else {
                        Reason::AssetsMissing
                    },
                    e.0,
                )
            })?;
            if let Backend::Cli(c) = self.backend {
                cli::options(c, prompt.settings())
                    .map_err(|r| diag.fail(r, AgentErrorCode::AssetsUnavailable))?;
            }
            let prepared = prompt.prepare(request.clone()).map_err(|e| {
                diag.fail(
                    if e.0 == AgentErrorCode::Context {
                        Reason::PacketTooLarge
                    } else {
                        Reason::AssetsInvalid
                    },
                    e.0,
                )
            })?;
            self.execute(&prepared, events, run, diag, cancelled)
        })
    }
}

impl PromptResolver for Adapter {
    fn resolve(&self, selection: PromptSelection) -> Result<ResolvedPrompt, AgentError> {
        self.catalog.resolve(selection)
    }
}

impl Adapter {
    fn run_logged(
        &self,
        request: &AgentRequest,
        events: &mut dyn EventSink,
        cancel: &CancelToken,
        work: impl FnOnce(
            &mut dyn EventSink,
            &Run,
            &mut Diag,
            &dyn Fn() -> bool,
        ) -> Result<AgentOutput, AgentError>,
    ) -> Result<AgentOutput, AgentError> {
        let stop = self.host.stop_flag();
        let cancelled = || stop.cancelled() || cancel.is_cancelled();
        let _active = self.host.enter();
        let started = Instant::now();
        let run = Run::from(cancel.clone());
        let mut diag = Diag::default();
        let mut watch = Watch {
            inner: events,
            events: 0,
            phase: None,
        };
        let result = work(&mut watch, &run, &mut diag, &cancelled);
        let result = if result.is_ok() && stop.cancelled() {
            let reason = if self.host.is_shutdown() {
                Reason::HostShuttingDown
            } else {
                Reason::LeaseEnded
            };
            Err(diag.fail(reason, AgentErrorCode::Cancelled))
        } else {
            run.finish(result)
        };
        let last_phase = watch.phase;
        if let Some(e) = run.accept(AgentEvent::Phase(Phase::Finished)) {
            watch.event(e);
        }
        let mut d = AgentDetail::new(self.kind());
        d.action = Some(match request.mode() {
            Mode::Illustrated(_) => ActionTag::Generate,
            Mode::Chat(_) => ActionTag::Chat,
            Mode::Candidate { .. } => ActionTag::Generate,
        });
        if let Mode::Candidate {
            index,
            count,
            packet,
        } = request.mode()
        {
            d.candidate_index = Some((*index).into());
            d.requested = Some((*count).into());
            d.style = Some(packet.style());
        }
        // The last phase before `Finished`, which every run reaches.
        d.phase = last_phase;
        d.code = result.as_ref().err().map(|e| e.0);
        d.stop = diag.stop;
        d.exit = diag.exit.map(|(t, _)| t);
        d.exit_number = diag.exit.and_then(|(_, n)| n);
        d.reason = diag.reason;
        d.validation = diag.validation.map(|v| v.rule);
        d.group_index = diag.validation.and_then(|v| v.group_index);
        d.escaped = match self.backend {
            Backend::Cli(_) => diag.escaped,
            Backend::Apple(_) => Some(diag.escaped.unwrap_or(0)),
        };
        d.events = Some(watch.events);
        d.input_bytes = Some(diag.input);
        d.output_bytes = Some(diag.output);
        let (code, level) = match &result {
            Ok(_) => (EventCode::AgentRun, Level::Info),
            Err(e) if e.0 == AgentErrorCode::Cancelled => (
                if diag.spawned {
                    EventCode::AgentRun
                } else {
                    EventCode::AgentBlocked
                },
                Level::Info,
            ),
            Err(_) if diag.reason == Some(Reason::EscapedDescendants) => {
                (EventCode::AgentRun, Level::Error)
            }
            Err(_) => (
                if diag.spawned {
                    EventCode::AgentRun
                } else {
                    EventCode::AgentBlocked
                },
                Level::Warn,
            ),
        };
        let mut rec = Record::new(code, level).count(elapsed_ms(started)).agent(d);
        if let Err(e) = &result {
            rec = rec.error(super::host::code_tag(e.0));
        }
        self.host.emit(request.diagnostics().attach(rec));
        result
    }
}
