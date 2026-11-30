//! Shared Diary lifecycle, diagnostics and native helper setup.
use super::process::{Limits, Outcome, Spec, Supervisor};
use diary_application::{
    agent::*,
    diagnostics::{Diagnostics, ErrorTag, Record},
};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

/// Strict structured-output schema for schema-1 generation: closed objects, every property required.
pub const GENERATION_SCHEMA: &str = r#"{"type":"object","additionalProperties":false,"required":["draft_markdown","claim_support","warnings"],"properties":{"draft_markdown":{"type":"string"},"claim_support":{"type":"array","items":{"type":"object","additionalProperties":false,"required":["claim","snippet_ids"],"properties":{"claim":{"type":"string"},"snippet_ids":{"type":"array","items":{"type":"string"}}}}},"warnings":{"type":"array","items":{"type":"string"}}}}"#;

pub use agent_connectors::runtime::{RunDir, sweep_stale_runs};

pub struct StopFlag<'a>(&'a Host, Arc<AtomicBool>);
impl StopFlag<'_> {
    pub fn cancelled(&self) -> bool {
        self.0.is_shutdown() || self.1.load(Ordering::SeqCst)
    }
}
impl Drop for StopFlag<'_> {
    fn drop(&mut self) {
        self.0
            .flags
            .lock()
            .expect("flags poisoned")
            .retain(|f| !Arc::ptr_eq(f, &self.1));
    }
}
pub struct Active<'a>(&'a AtomicUsize);
impl Drop for Active<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn code_tag(c: AgentErrorCode) -> ErrorTag {
    match c {
        AgentErrorCode::Busy => ErrorTag::Busy,
        AgentErrorCode::Unavailable | AgentErrorCode::AssetsUnavailable => ErrorTag::Unavailable,
        AgentErrorCode::RateLimited | AgentErrorCode::Context | AgentErrorCode::Timeout => {
            ErrorTag::Limit
        }
        AgentErrorCode::InvalidOutput | AgentErrorCode::UnsupportedLanguage => ErrorTag::Invalid,
        _ => ErrorTag::Internal,
    }
}

pub struct Host {
    pub runtime_root: PathBuf,
    pub launch_path: OsString,
    pub home: Option<OsString>,
    lang: Option<OsString>,
    pub connector: agent_connectors::Connector,
    pub limits: Limits,
    pub probe_limits: Limits,
    diagnostics: Arc<dyn Diagnostics>,
    active: AtomicUsize,
    shutdown: Arc<AtomicBool>,
    /// One stop flag per in-flight probe or run, so a lease end can stop them without poisoning later ones.
    flags: Mutex<Vec<Arc<AtomicBool>>>,
}

impl Host {
    pub fn new(
        runtime_root: PathBuf,
        launch_path: OsString,
        launch_cwd: PathBuf,
        diagnostics: Arc<dyn Diagnostics>,
        limits: Limits,
        probe_limits: Limits,
    ) -> Self {
        let connector = agent_connectors::Connector::new(
            agent_connectors::Launch {
                runtime_root: runtime_root.clone(),
                path: launch_path.clone(),
                cwd: launch_cwd,
            },
            agent_connectors::Limits {
                run: limits,
                probe: probe_limits,
                result_bytes: MAX_RESULT_BYTES,
            },
        );
        Self {
            connector,
            runtime_root,
            launch_path,
            home: std::env::var_os("HOME"),
            lang: std::env::var_os("LANG"),
            limits,
            probe_limits,
            diagnostics,
            active: AtomicUsize::new(0),
            shutdown: Arc::new(AtomicBool::new(false)),
            flags: Mutex::new(Vec::new()),
        }
    }
    /// Server shutdown: in-flight runs and probes stop like a cancel (TERM, grace, KILL, reap) and
    /// new ones are refused. Lease expiry and close reach a run through its job's `Run` cancel.
    pub fn shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
        self.cancel_all();
    }
    pub fn is_shutdown(&self) -> bool {
        self.shutdown.load(Ordering::SeqCst)
    }
    /// The client lease ended (expiry or close): stop everything in flight; later runs are unaffected.
    pub fn cancel_all(&self) {
        for f in self.flags.lock().expect("flags poisoned").iter() {
            f.store(true, Ordering::SeqCst);
        }
    }
    pub fn stop_flag(&self) -> StopFlag<'_> {
        let mut flags = self.flags.lock().expect("flags poisoned");
        let f = Arc::new(AtomicBool::new(self.is_shutdown()));
        flags.push(f.clone());
        StopFlag(self, f)
    }
    pub fn is_busy(&self) -> bool {
        self.active.load(Ordering::SeqCst) > 0
    }
    pub fn enter(&self) -> Active<'_> {
        self.active.fetch_add(1, Ordering::SeqCst);
        Active(&self.active)
    }

    pub fn env(&self, exe: &Path, tmp: &Path) -> Vec<(OsString, OsString)> {
        agent_connectors::runtime::child_environment(
            exe,
            tmp,
            &self.launch_path,
            self.home.as_deref(),
            self.lang.as_deref(),
            Vec::new(),
        )
    }

    /// Runs a status probe and returns its outcome plus stdout text and stderr tail for matching.
    pub fn probe(
        &self,
        exe: &Path,
        env: Vec<(OsString, OsString)>,
        dir: &RunDir,
        args: &[&str],
        cancelled: &dyn Fn() -> bool,
    ) -> Option<(Outcome, String)> {
        let spec = Spec {
            executable: exe.to_path_buf(),
            argv: args.iter().map(OsString::from).collect(),
            env,
            stdin: Vec::new(),
            cwd: dir.path().to_path_buf(),
            limits: self.probe_limits,
        };
        let mut text = String::new();
        let o = Supervisor::run(spec, cancelled, &mut |r| {
            text.push_str(&String::from_utf8_lossy(r));
            text.push('\n');
        })
        .ok()?;
        text.push_str(&String::from_utf8_lossy(&o.stderr_tail));
        Some((o, text))
    }

    pub fn emit(&self, record: Record) {
        self.diagnostics.emit(record);
    }
}

pub const ILLUSTRATED_SCHEMA: &str = r#"{"type":"object","additionalProperties":false,"required":["themes","groups"],"properties":{"themes":{"type":"array","items":{"type":"string"}},"groups":{"type":"array","items":{"type":"object","additionalProperties":false,"required":["themes","text","alt","prompt"],"properties":{"themes":{"type":"array","items":{"type":"integer"}},"text":{"type":"string"},"alt":{"type":"string"},"prompt":{"type":"string"}}}}}}"#;
