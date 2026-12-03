//! Shared Diary lifecycle, diagnostics and native helper setup.
use super::{
    bridge::Bridge,
    process::{Limits, Outcome, Spec, Supervisor},
};
use diary_application::{
    agent::*,
    diagnostics::{Diagnostics, ErrorTag, Record},
};
use std::{
    ffi::OsString,
    os::unix::fs::DirBuilderExt,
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
    pub launch_cwd: PathBuf,
    pub home: Option<OsString>,
    pub lang: Option<OsString>,
    pub user: Option<OsString>,
    /// The `alt-ai` client and the runtime thread it runs on.
    pub bridge: Bridge,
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
        Self {
            bridge: Bridge::start().expect("agent runtime thread"),
            runtime_root,
            launch_path,
            launch_cwd,
            home: std::env::var_os("HOME"),
            lang: std::env::var_os("LANG"),
            user: std::env::var_os("USER"),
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
    /// Shuts down, waits for in-flight runs to return, then drops the client and its runtime so
    /// no connector process outlives the host. Call from a blocking context.
    pub fn close(&self) {
        self.shutdown();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while self.is_busy() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        self.bridge.close();
    }
    /// A stable private working directory for one profile entry, outside `agent-runs`.
    ///
    /// `key` identifies the entry's settings, so a changed entry gets a fresh directory and
    /// workers launched for the old one keep theirs. Retired directories stay until restart.
    pub fn workspace(&self, key: &[u8]) -> std::io::Result<PathBuf> {
        use sha2::Digest;
        let digest = sha2::Sha256::digest(key);
        let name: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
        let path = self.runtime_root.join("agent-workspaces").join(name);
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&path)?;
        Ok(path)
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
