//! Codex adapter for stable `codex-cli >= 0.167.0`: status check, fixed-argv one-shot run, NDJSON event
//! parsing and error mapping. Every flag lives in `argv`; no diary or chat text ever reaches argv,
//! logs or `FailureCode`. Output is accepted only through the shared output validators and `Run`.
use crate::{
    Check, Event, FailureCode, Model, Output, Reason,
    output::{classify, read_bounded},
    process::{Exit, Outcome},
    protocol::{Context, Invocation, Protocol, Stream, auth_failed, probe_fault},
    runtime::RunDir,
};
use serde_json::Value;
use std::{ffi::OsString, os::unix::fs::OpenOptionsExt, path::Path};

/// Oldest supported stable CLI; newer releases use the same validated protocol.
pub const MINIMUM_VERSION: (u64, u64, u64) = (0, 167, 0);

fn stable_version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.strip_prefix("codex-cli ")?.split('.');
    let mut component = || {
        let part = parts.next()?;
        if part.is_empty()
            || !part.bytes().all(|b| b.is_ascii_digit())
            || (part.len() > 1 && part.starts_with('0'))
        {
            return None;
        }
        part.parse::<u64>().ok()
    };
    let version = (component()?, component()?, component()?);
    parts.next().is_none().then_some(version)
}

#[derive(Default)]
struct CodexStream {
    turn_completed: bool,
    failed: Option<String>,
    last_error: Option<String>,
    bad: bool,
    unknown: u32,
}
impl CodexStream {
    fn record(&mut self, rec: &[u8], chat: bool, emit: &mut dyn FnMut(Event)) {
        if rec.iter().all(u8::is_ascii_whitespace) {
            return;
        }
        let Ok(v) = serde_json::from_slice::<Value>(rec) else {
            self.bad = true;
            return;
        };
        match v["type"].as_str() {
            Some("thread.started") => {}
            Some("turn.started") => emit(Event::WaitingForOutput),
            Some("item.completed") => match v["item"]["type"].as_str() {
                Some("agent_message") => {
                    emit(Event::ReceivingOutput);
                    if chat && let Some(t) = v["item"]["text"].as_str() {
                        emit(Event::Delta(t.to_owned()));
                    }
                }
                Some("error") => {} // non-fatal notices (model metadata, transport fallback)
                _ => self.unknown += 1,
            },
            Some("turn.completed") => self.turn_completed = true,
            Some("turn.failed") => {
                self.failed = Some(
                    v["error"]["message"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                );
            }
            Some("error") => {
                self.last_error = v["message"].as_str().map(str::to_owned);
            }
            _ => self.unknown += 1,
        }
    }
}

#[cfg(test)]
/// What a recorded stream says, for fixture replay: the same parser the adapter uses.
#[derive(Debug, PartialEq, Eq)]
pub struct Summary {
    pub turn_completed: bool,
    /// Classified `turn.failed`; `None` when the turn did not fail.
    pub failure: Option<FailureCode>,
    pub malformed: bool,
    pub unknown_events: u32,
}
#[cfg(test)]
fn summarize(ndjson: &[u8]) -> Summary {
    let mut stream = CodexStream::default();
    for rec in ndjson.split(|&b| b == b'\n') {
        stream.record(rec, true, &mut |_| {});
    }
    Summary {
        turn_completed: stream.turn_completed,
        failure: stream.failed.as_deref().map(classify),
        malformed: stream.bad,
        unknown_events: stream.unknown,
    }
}

impl Stream for CodexStream {
    fn record(&mut self, rec: &[u8], chat: bool, emit: &mut dyn FnMut(Event)) {
        CodexStream::record(self, rec, chat, emit)
    }
    fn conclude(
        &mut self,
        o: &Outcome,
        _: &Invocation,
        _: &Model<'_>,
        _: usize,
    ) -> Result<(), FailureCode> {
        if o.exit != Exit::Success || self.failed.is_some() {
            let msg = self
                .failed
                .clone()
                .or(self.last_error.clone())
                .unwrap_or_else(|| String::from_utf8_lossy(&o.stderr_tail).into_owned());
            return Err(classify(&msg));
        }
        if self.bad || !self.turn_completed {
            return Err(FailureCode::InvalidOutput);
        }
        Ok(())
    }
    fn collect(&mut self, inv: &Invocation, limit: usize) -> Result<Output, FailureCode> {
        let last = inv
            .result_file
            .as_deref()
            .expect("codex sets a result file");
        Ok(Output {
            bytes: read_bounded(last, limit)?,
            structured: None,
        })
    }
}

pub(crate) struct Codex;
impl Codex {
    /// Stable exec protocol argv, available since the minimum supported version. Values come from assets and private paths only.
    fn argv(
        model: &str,
        effort: &str,
        dir: &Path,
        schema: Option<&Path>,
        last: &Path,
    ) -> Vec<OsString> {
        let s = |v: &str| OsString::from(v);
        let mut a: Vec<OsString> = [
            "exec",
            "--json",
            "--ephemeral",
            "--ignore-user-config",
            "--ignore-rules",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "--color",
            "never",
            "-C",
        ]
        .into_iter()
        .map(s)
        .collect();
        a.push(dir.into());
        if let Some(schema) = schema {
            a.push(s("--output-schema"));
            a.push(schema.into());
        }
        a.push(s("--output-last-message"));
        a.push(last.into());
        a.push(s("-m"));
        a.push(s(model));
        a.push(s("-c"));
        a.push(s(&format!("model_reasoning_effort=\"{effort}\"")));
        a.push(s("-"));
        a
    }
}

impl Protocol for Codex {
    fn env(&self, ctx: &Context<'_>) -> Vec<(OsString, OsString)> {
        let home = &ctx.home;
        ctx.env(vec![("CODEX_HOME".into(), home.as_os_str().to_owned())])
    }
    /// Attempt newer stable releases without an upper bound; runs still validate the protocol.
    fn version(&self, ctx: &Context) -> Result<(), Reason> {
        let (o, text) = ctx.probe(&["--version"]).ok_or(Reason::SpawnFailed)?;
        if o.exit != Exit::Success || o.stop.is_some() || o.escaped > 0 {
            return Err(probe_fault(&o));
        }
        let first = text.lines().next().unwrap_or_default().trim();
        if stable_version(first).is_some_and(|v| v >= MINIMUM_VERSION) {
            Ok(())
        } else if first.starts_with("codex-cli ") {
            Err(Reason::VersionUnsupported)
        } else {
            Err(Reason::VersionUnreadable)
        }
    }
    fn auth(&self, ctx: &Context) -> Result<Check, Reason> {
        match ctx.probe(&["login", "status"]) {
            Some((o, _)) if o.stop.is_none() && o.escaped == 0 && o.exit == Exit::Success => {
                Ok(Check::Ready)
            }
            Some((o, text))
                if o.stop.is_none()
                    && o.escaped == 0
                    && o.exit == Exit::Status(1)
                    && text.contains("Not logged in") =>
            {
                Ok(Check::Unauthenticated)
            }
            other => auth_failed(other.as_ref().map(|(o, _)| o)),
        }
    }
    fn validate_model(&self, prompt: &Model<'_>) -> Result<(), Reason> {
        // The effort is spliced into a `-c key="value"` argument, so quoting characters are refused.
        if prompt.name.contains(['"', '\\']) || prompt.reasoning_effort.contains(['"', '\\']) {
            return Err(Reason::InvalidModel);
        }
        Ok(())
    }
    fn invocation(
        &self,
        dir: &RunDir,
        prompt: &Model<'_>,
        schema: Option<&str>,
    ) -> Result<Invocation, FailureCode> {
        let last = dir.path().join("last-message.txt");
        let schema = if let Some(schema) = schema {
            let p = dir.path().join("schema.json");
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&p)
                .map_err(|_| FailureCode::Failed)?;
            std::io::Write::write_all(&mut f, schema.as_bytes())
                .map_err(|_| FailureCode::Failed)?;
            Some(p)
        } else {
            None
        };
        Ok(Invocation {
            argv: Self::argv(
                prompt.name,
                prompt.reasoning_effort,
                dir.path(),
                schema.as_deref(),
                &last,
            ),
            result_file: Some(last),
        })
    }
    fn stream(&self) -> Box<dyn Stream> {
        Box::new(CodexStream::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/agent/codex-0.167.0/"
            )
            .to_owned()
                + name,
        )
        .unwrap()
    }

    #[test]
    fn recorded_0_167_0_stream_parses() {
        let ok = summarize(&fixture("success-generation.ndjson"));
        assert!(ok.turn_completed && ok.failure.is_none() && !ok.malformed);
        assert_eq!(
            ok.unknown_events, 0,
            "an unknown event kind means the CLI drifted"
        );
        let auth = summarize(&fixture("error-unauthorized.ndjson"));
        assert_eq!(
            (auth.turn_completed, auth.failure),
            (false, Some(FailureCode::Unavailable))
        );
        let model = summarize(&fixture("error-model-rejected.ndjson"));
        assert_eq!(model.failure, Some(FailureCode::Failed));
        assert!(!model.malformed);
    }

    #[test]
    fn future_event_kinds_and_fields_do_not_hide_protocol_errors() {
        let future = br#"{"type":"thread.started","new_field":true}
    {"type":"future.event","payload":{}}
    {"type":"item.completed","item":{"type":"future_item"}}
    {"type":"turn.completed","new_usage_field":1}
    "#;
        let ok = summarize(future);
        assert!(ok.turn_completed && !ok.malformed && ok.failure.is_none());
        assert_eq!(ok.unknown_events, 2);
        let mut failed = future.to_vec();
        failed
            .extend_from_slice(b"{\"type\":\"turn.failed\",\"error\":{\"message\":\"failed\"}}\n");
        assert_eq!(summarize(&failed).failure, Some(FailureCode::Failed));
        failed.extend_from_slice(b"invalid json\n");
        assert!(summarize(&failed).malformed);
        assert!(!summarize(b"{\"type\":\"future.event\"}\n").turn_completed);
    }
}
