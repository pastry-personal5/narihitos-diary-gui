//! The `alt-ai` bridge under GU's threading: calls from plain and `spawn_blocking` threads,
//! cancellation reaching the operation, Codex worker reuse, workspaces across a profile reload,
//! and no connector process outliving host shutdown.
mod support;
use alt_ai as ai;
use diary_application::{agent::*, diagnostics::NullDiagnostics};
use diary_infrastructure::agent::{
    cli::{self, Cli},
    host::Host,
    process::Limits,
    profiles::{Entry, ProfileTable},
    registry::Agents,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

fn fake() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("examples/fake_agent")
}
fn limits() -> Limits {
    Limits {
        inactivity: Duration::from_secs(5),
        wall: Duration::from_secs(20),
        record: 1024 * 1024,
        total: 1024 * 1024,
        grace: Duration::from_millis(300),
        drain: Duration::from_millis(300),
    }
}
fn entry(alias: &str, kind: AgentKind, home: &Path) -> Entry {
    std::fs::create_dir_all(home).unwrap();
    Entry {
        alias: alias.into(),
        kind,
        home: Some(home.to_path_buf()),
        executable: Some(fake()),
    }
}
struct Rig {
    root: tempfile::TempDir,
    table: Arc<ProfileTable>,
    host: Arc<Host>,
    agents: Arc<Agents>,
}
fn rig(kind: AgentKind) -> Rig {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("runtime")).unwrap();
    let table = Arc::new(ProfileTable::from_entries(vec![entry(
        "main",
        kind,
        &root.path().join("home"),
    )]));
    let host = support::host(root.path(), Arc::new(NullDiagnostics), limits());
    let agents = Arc::new(Agents::standard(table.clone(), host.clone()));
    Rig {
        root,
        table,
        host,
        agents,
    }
}
fn chat(kind: AgentKind) -> AgentRequest {
    AgentRequest::new(
        ProfileHandle {
            alias: "main".into(),
            kind,
        },
        Locale::parse("en").unwrap(),
        Mode::Chat(ChatPacket::new(None, vec![], "synthetic".into()).unwrap()),
    )
}
struct Sink;
impl EventSink for Sink {
    fn event(&mut self, _: AgentEvent) {}
}
fn pids(home: &Path) -> Vec<i32> {
    std::fs::read_to_string(home.join("pids"))
        .unwrap_or_default()
        .lines()
        .map(|l| l.parse().unwrap())
        .collect()
}
/// Gone, or a zombie awaiting its reaper: either way no longer running.
fn running(pid: i32) -> bool {
    let out = std::process::Command::new("/bin/ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&out.stdout);
    !stat.trim().is_empty() && !stat.trim().starts_with('Z')
}

#[test]
fn runs_from_plain_and_spawn_blocking_threads() {
    let r = rig(AgentKind::Claude);
    let agents = r.agents.clone();
    let plain = std::thread::spawn(move || {
        agents.run(chat(AgentKind::Claude), &mut Sink, &CancelToken::default())
    })
    .join()
    .unwrap();
    assert!(matches!(plain, Ok(AgentOutput::Reply(_))), "{plain:?}");

    // GU's API runs agent work on `spawn_blocking` threads of its own Tokio runtime.
    let gu = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let agents = r.agents.clone();
    let blocking = gu
        .block_on(async move {
            tokio::task::spawn_blocking(move || {
                agents.run(chat(AgentKind::Claude), &mut Sink, &CancelToken::default())
            })
            .await
        })
        .unwrap();
    assert!(
        matches!(blocking, Ok(AgentOutput::Reply(_))),
        "{blocking:?}"
    );
}

#[test]
fn a_set_cancel_token_reaches_the_operation() {
    let r = rig(AgentKind::Codex);
    std::fs::write(r.root.path().join("home/scenario"), "silent").unwrap();
    let owner = Run::new();
    let token = owner.token();
    let started = Instant::now();
    let result = std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(500));
            owner.request_cancel();
        });
        r.agents.run(chat(AgentKind::Codex), &mut Sink, &token)
    });
    assert_eq!(result.unwrap_err().0, AgentErrorCode::Cancelled);
    // Codex only receives `turn/interrupt` through `Operation::cancel`.
    assert!(r.root.path().join("home/interrupted").exists());
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "cancel was prompt"
    );
}

#[test]
fn consecutive_codex_runs_reuse_one_worker() {
    let r = rig(AgentKind::Codex);
    for _ in 0..3 {
        r.agents
            .run(chat(AgentKind::Codex), &mut Sink, &CancelToken::default())
            .unwrap();
    }
    assert_eq!(pids(&r.root.path().join("home")).len(), 1, "one App Server");
}

#[test]
fn a_reload_selects_the_new_entry_and_workspace() {
    let r = rig(AgentKind::Codex);
    let profile = |alias: &str, c: Cli| {
        let (e, generation) = r.table.snapshot(alias).unwrap();
        cli::profile(&r.host, c, &e, generation, "gpt-5.6-luna").unwrap()
    };
    let codex = |p: &ai::Profile| match &p.config {
        ai::ConnectorConfig::Codex(c) => (c.home.clone().unwrap(), c.cli.workspace.clone()),
        _ => unreachable!(),
    };
    let before = profile("main", Cli::Codex);
    let (home, workspace) = codex(&before);
    assert_eq!(home, r.root.path().join("home"));
    assert!(workspace.starts_with(r.root.path().join("runtime/agent-workspaces")));
    assert_eq!(codex(&profile("main", Cli::Codex)).1, workspace, "stable");

    // Change the alias's home and add a Claude alias.
    let moved = r.root.path().join("home-2");
    let claude_home = r.root.path().join("claude");
    r.table.replace_entries(vec![
        entry("main", AgentKind::Codex, &moved),
        entry("other", AgentKind::Claude, &claude_home),
    ]);
    let after = profile("main", Cli::Codex);
    assert!(after.revision > before.revision);
    let (home, new_workspace) = codex(&after);
    assert_eq!(home, moved);
    assert_ne!(
        new_workspace, workspace,
        "a changed entry gets a fresh workspace"
    );
    assert!(
        workspace.is_dir(),
        "the retired workspace stays for its worker"
    );
    let other = profile("other", Cli::Claude);
    let ai::ConnectorConfig::Claude(c) = &other.config else {
        unreachable!()
    };
    assert_eq!(
        c.cli
            .environment
            .get(std::ffi::OsStr::new("CLAUDE_CONFIG_DIR")),
        Some(&claude_home.clone().into_os_string())
    );
    assert_eq!(c.cli.executable, fake().canonicalize().unwrap());
    assert_ne!(c.cli.workspace, new_workspace);

    // A run after the reload reaches the new home.
    r.agents
        .run(chat(AgentKind::Codex), &mut Sink, &CancelToken::default())
        .unwrap();
    assert!(moved.join("prompt").exists());
    assert!(!r.root.path().join("home/prompt").exists());
}

#[test]
fn closing_the_host_leaves_no_connector_process() {
    let r = rig(AgentKind::Codex);
    r.agents
        .run(chat(AgentKind::Codex), &mut Sink, &CancelToken::default())
        .unwrap();
    let pid = pids(&r.root.path().join("home"))[0];
    assert!(running(pid), "the idle worker is parked for reuse");
    r.agents.close();
    let deadline = Instant::now() + Duration::from_secs(5);
    while running(pid) {
        assert!(Instant::now() < deadline, "worker {pid} outlived the host");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        r.agents
            .run(chat(AgentKind::Codex), &mut Sink, &CancelToken::default())
            .unwrap_err()
            .0,
        AgentErrorCode::Cancelled,
        "a closed host refuses new work"
    );
}
