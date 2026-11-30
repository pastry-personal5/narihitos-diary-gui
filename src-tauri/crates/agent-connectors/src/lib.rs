//! Synchronous, one-shot connectors for trusted installed CLIs on macOS.
mod claude;
mod codex;
mod launch;
mod output;
pub mod process;
mod protocol;
mod qwen;
pub mod runtime;

pub use launch::select_executable;

use process::{Exit, Report, Spec, Stop, Supervisor};
use protocol::{Context, Protocol};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Codex,
    Claude,
    Qwen,
}

impl Provider {
    pub const fn executable_name(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Qwen => "qwen",
        }
    }

    fn protocol(self) -> &'static dyn Protocol {
        match self {
            Self::Codex => &codex::Codex,
            Self::Claude => &claude::Claude,
            Self::Qwen => &qwen::Qwen,
        }
    }

    /// Validates settings that affect argv construction without probing or launching the CLI.
    pub fn validate_model(self, model: &Model<'_>) -> Result<(), Reason> {
        self.protocol().validate_model(model)
    }
}

pub struct Launch {
    /// The caller's captured launch directory. Use an absolute path.
    pub cwd: PathBuf,
    pub path: OsString,
    /// An absolute, private directory owned by the caller for the duration of every call.
    pub runtime_root: PathBuf,
}

#[derive(Clone, Copy)]
pub struct Limits {
    pub run: process::Limits,
    pub probe: process::Limits,
    pub result_bytes: usize,
}

#[derive(Clone, Copy)]
pub struct Profile<'a> {
    pub provider: Provider,
    /// An override never falls back to PATH. Relative paths resolve against the launch directory.
    pub executable: Option<&'a Path>,
    pub home: Option<&'a Path>,
}

pub struct Model<'a> {
    pub name: &'a str,
    /// Used by Codex and Claude. Qwen does not accept an effort argument.
    pub reasoning_effort: &'a str,
}

#[derive(Clone, Copy)]
pub enum Response<'a> {
    Text,
    /// The caller owns the schema and validates the returned bytes against its domain contract.
    JsonSchema(&'a str),
}

pub struct Request<'a> {
    pub profile: Profile<'a>,
    pub model: Model<'a>,
    pub prompt: &'a str,
    pub response: Response<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Ready,
    Unauthenticated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    ExecutableMissing,
    ProfileHomeMissing,
    ProfileHomeNotDirectory,
    RunDirUnavailable,
    VersionUnsupported,
    VersionUnreadable,
    ProbeFailed,
    ProbeTimedOut,
    SpawnFailed,
    InvalidModel,
    EscapedDescendants,
    ExitNonzero,
    ResultMissing,
    InitMismatch,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureCode {
    Cancelled,
    Timeout,
    Context,
    InvalidOutput,
    Unavailable,
    InvalidSettings,
    RateLimited,
    Failed,
}

pub struct Output {
    pub bytes: Vec<u8>,
    /// Whether the terminal event reported structured output, when the protocol supplies it.
    pub structured: Option<bool>,
}

pub struct Completed {
    pub output: Output,
    pub process: Report,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failure {
    pub code: FailureCode,
    pub reason: Reason,
    /// Available for the inference process only. Probe output stays internal.
    pub process: Option<Report>,
}

impl Failure {
    fn before_spawn(code: FailureCode, reason: Reason) -> Self {
        Self {
            code,
            reason,
            process: None,
        }
    }

    fn stopped(process: Option<Report>) -> Self {
        Self {
            code: FailureCode::Cancelled,
            reason: Reason::Stopped,
            process,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Starting,
    WaitingForOutput,
    ReceivingOutput,
    Delta(String),
    Collecting,
}

pub struct Connector {
    launch: Launch,
    limits: Limits,
    home: Option<OsString>,
    lang: Option<OsString>,
    user: Option<OsString>,
}

impl Connector {
    /// Captures the allowlisted base environment once. Profile-specific values are set per call.
    pub fn new(launch: Launch, limits: Limits) -> Self {
        Self {
            launch,
            limits,
            home: std::env::var_os("HOME"),
            lang: std::env::var_os("LANG"),
            user: std::env::var_os("USER"),
        }
    }

    /// Runs version and applicable login probes, without inference. Qwen readiness only
    /// attests to local preflight. The call returns after process and scratch cleanup.
    /// The stop signal should stay set once cancellation is requested.
    pub fn check(
        &self,
        profile: Profile<'_>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Check, Reason> {
        let run = || {
            let ctx = Context::prepare(self, profile, cancelled)?;
            let protocol = profile.provider.protocol();
            protocol.version(&ctx)?;
            if cancelled() {
                return Err(Reason::Stopped);
            }
            protocol.auth(&ctx)
        };
        if cancelled() {
            return Err(Reason::Stopped);
        }
        let result = run();
        if cancelled() {
            Err(Reason::Stopped)
        } else {
            result
        }
    }

    /// Runs a version probe, then one inference. Events are synchronous and ordered. Deltas
    /// are provisional text, emitted for text requests only. After a stop is observed, no
    /// further callbacks are issued. The call returns after process and scratch cleanup.
    /// The stop signal should stay set once cancellation is requested.
    pub fn run(
        &self,
        request: Request<'_>,
        cancelled: &dyn Fn() -> bool,
        events: &mut dyn FnMut(Event),
    ) -> Result<Completed, Failure> {
        let protocol = request.profile.provider.protocol();
        let mut emit = |event| {
            if !cancelled() {
                events(event);
            }
        };
        if cancelled() {
            return Err(Failure::stopped(None));
        }
        protocol
            .validate_model(&request.model)
            .map_err(|reason| Failure::before_spawn(FailureCode::InvalidSettings, reason))?;
        let ctx = Context::prepare(self, request.profile, cancelled).map_err(|reason| {
            let code = if reason == Reason::RunDirUnavailable {
                FailureCode::Failed
            } else {
                FailureCode::Unavailable
            };
            Failure::before_spawn(code, reason)
        })?;
        emit(Event::Starting);
        let version = protocol.version(&ctx);
        if cancelled() {
            return Err(Failure::stopped(None));
        }
        version.map_err(|reason| Failure::before_spawn(FailureCode::Unavailable, reason))?;
        let schema = match request.response {
            Response::Text => None,
            Response::JsonSchema(schema) => Some(schema),
        };
        let inv = protocol
            .invocation(&ctx.dir, &request.model, schema)
            .map_err(|code| Failure::before_spawn(code, Reason::RunDirUnavailable))?;
        let spec = Spec {
            executable: ctx.exe.clone(),
            argv: inv.argv.clone(),
            env: ctx.environment,
            stdin: request.prompt.as_bytes().to_vec(),
            cwd: ctx.dir.path().to_path_buf(),
            limits: self.limits.run,
        };
        let mut stream = protocol.stream();
        let outcome = Supervisor::run(spec, cancelled, &mut |rec| {
            stream.record(rec, schema.is_none(), &mut emit);
        })
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::Interrupted && cancelled() {
                Failure::stopped(None)
            } else {
                Failure::before_spawn(FailureCode::Unavailable, Reason::SpawnFailed)
            }
        })?;
        let process = Report::from(&outcome);
        let fail = |code, reason| Failure {
            code,
            reason,
            process: Some(process),
        };
        if let Some(stop) = process.stop {
            let code = match stop {
                Stop::Cancelled => FailureCode::Cancelled,
                Stop::Inactivity | Stop::Wall => FailureCode::Timeout,
                Stop::RecordTooLarge | Stop::OutputTooLarge => FailureCode::InvalidOutput,
            };
            return Err(fail(code, Reason::Stopped));
        }
        if cancelled() {
            return Err(Failure::stopped(Some(process)));
        }
        if process.escaped > 0 {
            return Err(fail(FailureCode::Failed, Reason::EscapedDescendants));
        }
        stream
            .conclude(&outcome, &inv, &request.model, self.limits.result_bytes)
            .map_err(|code| {
                fail(
                    code,
                    stream.hint().unwrap_or(if outcome.exit == Exit::Success {
                        Reason::ResultMissing
                    } else {
                        Reason::ExitNonzero
                    }),
                )
            })?;
        emit(Event::Collecting);
        let output = stream.collect(&inv, self.limits.result_bytes);
        if cancelled() {
            return Err(Failure::stopped(Some(process)));
        }
        Ok(Completed {
            output: output.map_err(|code| fail(code, Reason::ResultMissing))?,
            process,
        })
    }
}
