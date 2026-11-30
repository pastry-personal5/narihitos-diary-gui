//! Claude Code adapter for the `2.1.x` family: status check (`--version`, `auth status`; no model
//! turn), fixed-argv one-shot run on stdin, stream-json parsing and error mapping. No diary or chat
//! text reaches argv, logs or `FailureCode`. Output is accepted only through the shared output validators.
use crate::{
    Check, Event, FailureCode, Model, Output, Reason,
    output::classify,
    process::{Exit, Outcome},
    protocol::{Context, Invocation, Protocol, Stream, auth_failed, probe_fault},
    runtime::RunDir,
};
use serde_json::Value;
use std::{ffi::OsString, path::Path};

/// Whether `--version` output is `2.1.<n> (Claude Code)`.
pub fn supported_version(first_line: &str) -> bool {
    let Some(v) = first_line.trim().strip_suffix(" (Claude Code)") else {
        return false;
    };
    let p: Vec<&str> = v.split('.').collect();
    p.len() == 3
        && p[0] == "2"
        && p[1] == "1"
        && !p[2].is_empty()
        && p[2].bytes().all(|b| b.is_ascii_digit())
}

#[derive(Default)]
struct ClaudeStream {
    /// `(is_error, text, structured output present, api status, completed)` of the terminal event.
    result: Option<Final>,
    delta_started: bool,
    started: bool,
    bad: bool,
    unknown: u32,
}
struct Final {
    is_error: bool,
    text: String,
    structured: bool,
    status: Option<i64>,
    completed: bool,
}
impl ClaudeStream {
    fn record(&mut self, rec: &[u8], chat: bool, emit: &mut dyn FnMut(Event)) {
        if rec.iter().all(u8::is_ascii_whitespace) {
            return;
        }
        let Ok(v) = serde_json::from_slice::<Value>(rec) else {
            self.bad = true;
            return;
        };
        match v["type"].as_str() {
            Some("system") => {
                if !self.started {
                    self.started = true;
                    emit(Event::WaitingForOutput);
                }
            }
            Some("stream_event") => {
                // Text deltas exist only when partial messages are requested (chat).
                if chat
                    && v["event"]["type"] == "content_block_delta"
                    && v["event"]["delta"]["type"] == "text_delta"
                    && let Some(t) = v["event"]["delta"]["text"].as_str()
                {
                    if !self.delta_started {
                        self.delta_started = true;
                        emit(Event::ReceivingOutput);
                    }
                    emit(Event::Delta(t.to_owned()));
                }
            }
            Some("assistant") => {
                if !self.delta_started {
                    self.delta_started = true;
                    emit(Event::ReceivingOutput);
                }
            }
            Some("user" | "rate_limit_event") => {}
            Some("result") => {
                self.result = Some(Final {
                    is_error: v["is_error"].as_bool() != Some(false),
                    text: v["result"].as_str().unwrap_or_default().to_owned(),
                    structured: v["structured_output"].is_object(),
                    status: v["api_error_status"].as_i64(),
                    completed: v["subtype"] == "success" && v["terminal_reason"] == "completed",
                });
            }
            _ => self.unknown += 1,
        }
    }
    /// Class of a failed terminal event; the status code joins the message so `classify` sees it.
    fn failure(&self) -> Option<FailureCode> {
        let r = self.result.as_ref().filter(|r| r.is_error)?;
        let status = r.status.map(|s| format!(" {s}")).unwrap_or_default();
        Some(classify(&format!("{}{status}", r.text)))
    }
}

#[cfg(test)]
/// What a recorded stream says, for fixture replay: the same parser the adapter uses.
#[derive(Debug, PartialEq, Eq)]
pub struct Summary {
    pub result_seen: bool,
    pub completed: bool,
    pub structured_output: bool,
    /// Classified error result; `None` when the result is not an error.
    pub failure: Option<FailureCode>,
    pub malformed: bool,
    pub unknown_events: u32,
}
#[cfg(test)]
fn summarize(ndjson: &[u8]) -> Summary {
    let mut stream = ClaudeStream::default();
    for rec in ndjson.split(|&b| b == b'\n') {
        stream.record(rec, true, &mut |_| {});
    }
    Summary {
        result_seen: stream.result.is_some(),
        completed: stream.result.as_ref().is_some_and(|r| r.completed),
        structured_output: stream.result.as_ref().is_some_and(|r| r.structured),
        failure: stream.failure(),
        malformed: stream.bad,
        unknown_events: stream.unknown,
    }
}

impl Stream for ClaudeStream {
    fn record(&mut self, rec: &[u8], chat: bool, emit: &mut dyn FnMut(Event)) {
        ClaudeStream::record(self, rec, chat, emit)
    }
    fn conclude(
        &mut self,
        o: &Outcome,
        _: &Invocation,
        _: &Model<'_>,
        limit: usize,
    ) -> Result<(), FailureCode> {
        if let Some(code) = self.failure() {
            return Err(code);
        }
        if o.exit != Exit::Success {
            let msg = String::from_utf8_lossy(&o.stderr_tail).into_owned();
            return Err(classify(&msg));
        }
        let ok = self.result.as_ref().is_some_and(|r| r.completed);
        if !ok || self.bad || self.result.as_ref().is_some_and(|r| r.text.len() > limit) {
            return Err(FailureCode::InvalidOutput);
        }
        Ok(())
    }
    fn collect(&mut self, _: &Invocation, _: usize) -> Result<Output, FailureCode> {
        let fin = self.result.take().expect("concluded with a result");
        Ok(Output {
            bytes: fin.text.into_bytes(),
            structured: Some(fin.structured),
        })
    }
}

pub(crate) struct Claude;
impl Claude {
    /// Fixed argv. Values come from assets and the schema constant only. Chat streams text deltas.
    fn argv(model: &str, effort: &str, schema: Option<&str>) -> Vec<OsString> {
        let s = OsString::from;
        let mut a: Vec<OsString> = [
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--no-session-persistence",
            "--setting-sources",
            "",
            "--strict-mcp-config",
            "--disable-slash-commands",
            "--tools",
            "",
            "--permission-mode",
            "dontAsk",
        ]
        .into_iter()
        .map(s)
        .collect();
        if let Some(schema) = schema {
            a.extend([s("--json-schema"), s(schema)]);
        } else {
            a.push(s("--include-partial-messages"));
        }
        a.extend([s("--model"), s(model), s("--effort"), s(effort)]);
        a
    }
}

impl Protocol for Claude {
    /// The owner's default login is keyed to an unset `CLAUDE_CONFIG_DIR`, so the variable is
    /// omitted when `profile_home` is `$HOME/.claude` and set for any other directory.
    fn env(&self, ctx: &Context<'_>) -> Vec<(OsString, OsString)> {
        let home = &ctx.home;
        let default = ctx.host.home.as_ref().is_some_and(|h| {
            Path::new(h)
                .join(".claude")
                .canonicalize()
                .is_ok_and(|d| home.canonicalize().is_ok_and(|p| p == d))
        });
        let mut extra: Vec<(OsString, OsString)> = vec![("DISABLE_AUTOUPDATER".into(), "1".into())];
        if !default {
            extra.push(("CLAUDE_CONFIG_DIR".into(), home.as_os_str().to_owned()));
        }
        extra.extend(ctx.host.user.clone().map(|u| ("USER".into(), u)));
        ctx.env(extra)
    }
    fn version(&self, ctx: &Context) -> Result<(), Reason> {
        let (o, text) = ctx.probe(&["--version"]).ok_or(Reason::SpawnFailed)?;
        if o.exit != Exit::Success || o.stop.is_some() || o.escaped > 0 {
            return Err(probe_fault(&o));
        }
        let first = text.lines().next().unwrap_or_default();
        if supported_version(first) {
            Ok(())
        } else if first.trim().ends_with("(Claude Code)") {
            Err(Reason::VersionUnsupported)
        } else {
            Err(Reason::VersionUnreadable)
        }
    }
    fn auth(&self, ctx: &Context) -> Result<Check, Reason> {
        let Some((o, text)) = ctx.probe(&["auth", "status"]) else {
            return auth_failed(None);
        };
        if o.stop.is_some() || o.escaped > 0 {
            return auth_failed(Some(&o));
        }
        // shortcut: first `{` to last `}` of stdout plus stderr tail; upgrade if stderr gains braces.
        let json = text
            .find('{')
            .zip(text.rfind('}'))
            .and_then(|(a, b)| serde_json::from_str::<Value>(text.get(a..=b)?).ok());
        match (json.as_ref().and_then(|v| v["loggedIn"].as_bool()), o.exit) {
            (Some(true), Exit::Success) => Ok(Check::Ready),
            (Some(false), Exit::Status(1)) => Ok(Check::Unauthenticated),
            _ => auth_failed(Some(&o)),
        }
    }
    fn invocation(
        &self,
        _: &RunDir,
        prompt: &Model<'_>,
        schema: Option<&str>,
    ) -> Result<Invocation, FailureCode> {
        let argv = Self::argv(prompt.name, prompt.reasoning_effort, schema);
        Ok(Invocation {
            argv,
            result_file: None,
        })
    }
    fn stream(&self) -> Box<dyn Stream> {
        Box::new(ClaudeStream::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_family_is_2_1_x() {
        for ok in ["2.1.319 (Claude Code)", "2.1.0 (Claude Code)"] {
            assert!(supported_version(ok), "{ok}");
        }
        for bad in [
            "2.2.0 (Claude Code)",
            "3.1.1 (Claude Code)",
            "2.1. (Claude Code)",
            "2.1.x (Claude Code)",
            "2.1.1.1 (Claude Code)",
            "2.1.319",
            "codex-cli 0.167.0",
            "",
        ] {
            assert!(!supported_version(bad), "{bad}");
        }
    }

    #[test]
    fn argv_has_no_user_text_and_disables_tools() {
        for chat in [false, true] {
            let a: Vec<String> =
                Claude::argv("m", "low", (!chat).then_some(r#"{"type":"object"}"#))
                    .iter()
                    .map(|s| s.to_string_lossy().into_owned())
                    .collect();
            let pos = |f: &str| a.iter().position(|x| x == f).unwrap();
            assert_eq!(a[pos("--tools") + 1], "");
            assert_eq!(a[pos("--setting-sources") + 1], "");
            assert_eq!(a[pos("--model") + 1], "m");
            for f in [
                "--no-session-persistence",
                "--strict-mcp-config",
                "--disable-slash-commands",
            ] {
                assert!(a.iter().any(|x| x == f), "{f}");
            }
            assert!(!a.iter().any(|x| x == "--bare" || x == "--max-budget-usd"));
            assert_eq!(a.iter().any(|x| x == "--json-schema"), !chat);
            assert_eq!(a.iter().any(|x| x == "--include-partial-messages"), chat);
        }
    }
    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/agent/claude-2.1.319/"
            )
            .to_owned()
                + name,
        )
        .unwrap()
    }

    #[test]
    fn recorded_claude_stream_parses() {
        let ok = summarize(&fixture("success-generation.ndjson"));
        assert!(ok.completed && ok.structured_output && ok.failure.is_none() && !ok.malformed);
        assert_eq!(
            ok.unknown_events, 0,
            "an unknown event kind means the CLI drifted"
        );
        let chat = summarize(&fixture("success-chat-partial.ndjson"));
        assert!(chat.completed && !chat.structured_output && chat.failure.is_none());
        assert_eq!(chat.unknown_events, 0);
        let auth = summarize(&fixture("error-unauthorized.ndjson"));
        assert_eq!(
            (auth.completed, auth.failure),
            (false, Some(FailureCode::Unavailable))
        );
        let model = summarize(&fixture("error-model-rejected.ndjson"));
        assert_eq!(model.failure, Some(FailureCode::Failed));
        assert!(!model.malformed);
    }
}
