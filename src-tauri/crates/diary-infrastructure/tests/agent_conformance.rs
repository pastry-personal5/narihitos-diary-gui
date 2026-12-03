//! One lifecycle matrix over every CLI kind against the `fake_agent` example, run through the
//! registry and the real `alt-ai` client. A new agent needs a fake scenario set and one registry
//! entry, nothing here.
mod support;
use diary_application::agent::*;
use diary_application::diagnostics::{Diagnostics, Record};
use diary_domain::authentic::DiaryDate;
use diary_infrastructure::agent::{
    apple::AppleAdapter,
    host::Host,
    process::Limits,
    profiles::{Entry, ProfileTable},
    registry::Agents,
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

const SECRET: &str = "SECRET-DIARY-TEXT";
/// Kinds the fake CLI can stand in for. Apple joins in stage C with its own fake helper.
const KINDS: [AgentKind; 3] = [AgentKind::Codex, AgentKind::Claude, AgentKind::Qwen];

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
        inactivity: Duration::from_millis(1500),
        wall: Duration::from_secs(20),
        record: 1024 * 1024,
        total: 1024 * 1024,
        grace: Duration::from_millis(300),
        drain: Duration::from_millis(300),
    }
}

#[derive(Default)]
struct MatrixLogs(Mutex<Vec<Record>>);
impl Diagnostics for MatrixLogs {
    fn emit(&self, r: Record) {
        self.0.lock().unwrap().push(r)
    }
}
struct Rig {
    kind: AgentKind,
    root: tempfile::TempDir,
    host: Arc<Host>,
    agents: Agents,
    logs: Arc<MatrixLogs>,
}
impl Rig {
    fn new(kind: AgentKind) -> Self {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        std::fs::create_dir(&home).unwrap();
        std::fs::create_dir(root.path().join("runtime")).unwrap();
        let table = Arc::new(ProfileTable::from_entries(vec![Entry {
            alias: "main".into(),
            kind,
            home: (kind != AgentKind::AppleFoundationModels).then_some(home),
            executable: (kind != AgentKind::AppleFoundationModels).then(fake),
        }]));
        let logs = Arc::new(MatrixLogs::default());
        let host = support::host(root.path(), logs.clone(), limits());
        let agents = if kind == AgentKind::AppleFoundationModels {
            let helper = apple_helper(&root.path().canonicalize().unwrap());
            Agents::new(
                host.clone(),
                vec![(
                    kind,
                    Arc::new(AppleAdapter::with_helper(table, host.clone(), helper, 26)),
                )],
            )
        } else {
            Agents::standard(table, host.clone())
        };
        Self {
            kind,
            root,
            host,
            agents,
            logs,
        }
    }
    fn set(&self, scenario: &str) {
        std::fs::write(self.root.path().join("home/scenario"), scenario).unwrap();
    }
    fn handle(&self, kind: AgentKind) -> ProfileHandle {
        ProfileHandle {
            alias: "main".into(),
            kind,
        }
    }
    fn chat(&self) -> AgentRequest {
        AgentRequest::new(
            self.handle(self.kind),
            Locale::parse("en").unwrap(),
            Mode::Chat(ChatPacket::new(None, vec![], SECRET.into()).unwrap()),
        )
    }
    fn generate(&self) -> AgentRequest {
        let snip = SnippetItem {
            id: "snippet-1".into(),
            instant_utc: "2026-11-06T01:00:00Z".into(),
            civil_date: "2026-11-06".into(),
            offset: "+09:00".into(),
            body: SECRET.into(),
        };
        let packet = GenerationPacket::new(
            Style::Standard,
            DiaryDate::from_ymd(2026, 11, 6).unwrap(),
            vec![snip],
        )
        .unwrap();
        AgentRequest::new(
            self.handle(self.kind),
            Locale::parse("en").unwrap(),
            Mode::Candidate {
                index: 1,
                count: 1,
                packet,
            },
        )
    }
    fn run(&self, req: AgentRequest) -> (Result<AgentOutput, AgentError>, Vec<AgentEvent>) {
        let mut sink = Sink::default();
        let r = self.agents.run(req, &mut sink, &CancelToken::default());
        (r, sink.0)
    }
    fn code(&self, req: AgentRequest) -> AgentErrorCode {
        self.run(req).0.expect_err("expected an error").0
    }
    fn leftover_run_dirs(&self) -> usize {
        std::fs::read_dir(self.root.path().join("runtime/agent-runs"))
            .map(|d| d.count())
            .unwrap_or(0)
    }
}
#[derive(Default)]
struct Sink(Vec<AgentEvent>);
impl EventSink for Sink {
    fn event(&mut self, e: AgentEvent) {
        self.0.push(e);
    }
}

fn each(f: impl Fn(&Rig)) {
    for k in KINDS {
        f(&Rig::new(k));
    }
}

#[test]
fn registry_dispatches_every_kind() {
    each(|r| {
        assert!(r.agents.registered(r.kind));
        assert_eq!(
            r.agents.check(&r.handle(r.kind)).status,
            ProfileStatus::Ready
        );
        assert!(r.run(r.chat()).0.is_ok(), "{:?}", r.kind);
    });
}

#[test]
fn phases_arrive_in_order() {
    let rank = |p: Phase| match p {
        Phase::PreparingContext => 0,
        Phase::StartingAgent => 1,
        Phase::WaitingForOutput => 2,
        Phase::ReceivingOutput => 3,
        Phase::ValidatingOutput => 4,
        Phase::BetweenCandidates | Phase::Stopping => 5,
        Phase::Finished => 6,
    };
    each(|r| {
        for req in [r.chat(), r.generate()] {
            let (out, events) = r.run(req);
            assert!(out.is_ok(), "{:?}", r.kind);
            let phases: Vec<u8> = events
                .iter()
                .filter_map(|e| match e {
                    AgentEvent::Phase(p) => Some(rank(*p)),
                    _ => None,
                })
                .collect();
            assert_eq!(phases.first(), Some(&1), "{:?}", r.kind);
            assert_eq!(phases.last(), Some(&6), "{:?}", r.kind);
            assert!(
                phases.windows(2).all(|w| w[0] <= w[1]),
                "{:?} {phases:?}",
                r.kind
            );
            assert!(phases.contains(&4), "{:?}", r.kind);
        }
    });
}

#[test]
fn unknown_alias_and_wrong_kind_are_unavailable() {
    each(|r| {
        let mut req = r.chat();
        req = AgentRequest::new(
            ProfileHandle {
                alias: "nope".into(),
                kind: r.kind,
            },
            Locale::parse("en").unwrap(),
            req.mode().clone(),
        );
        assert_eq!(r.code(req), AgentErrorCode::Unavailable, "{:?}", r.kind);
        let other = KINDS.into_iter().find(|k| *k != r.kind).unwrap();
        let req = AgentRequest::new(
            r.handle(other),
            Locale::parse("en").unwrap(),
            r.chat().mode().clone(),
        );
        assert_eq!(r.code(req), AgentErrorCode::Unavailable, "{:?}", r.kind);
        assert_eq!(
            r.agents
                .check(&ProfileHandle {
                    alias: "nope".into(),
                    kind: r.kind
                })
                .status,
            ProfileStatus::Unavailable
        );
    });
}

#[test]
fn failure_scenarios_map_to_the_allowlist() {
    each(|r| {
        for (scenario, want) in [
            ("unauthorized", AgentErrorCode::Unavailable),
            ("ratelimit", AgentErrorCode::RateLimited),
            ("otherfail", AgentErrorCode::Failed),
            ("silent", AgentErrorCode::Timeout),
        ] {
            // Headless Qwen reports no auth or rate-limit terminal; both fail generically.
            let want = match (r.kind, scenario) {
                (AgentKind::Qwen, "unauthorized" | "ratelimit") => continue,
                _ => want,
            };
            r.set(scenario);
            assert_eq!(r.code(r.chat()), want, "{:?} {scenario}", r.kind);
        }
        for scenario in ["malformed", "flood"] {
            r.set(scenario);
            assert_eq!(
                r.code(r.generate()),
                AgentErrorCode::InvalidOutput,
                "{:?} {scenario}",
                r.kind
            );
        }
        assert_eq!(r.leftover_run_dirs(), 0, "{:?}", r.kind);
    });
}

#[test]
fn errors_carry_no_content() {
    each(|r| {
        for scenario in ["unauthorized", "otherfail", "malformed"] {
            // Headless Qwen has no login failure, so this scenario would succeed.
            if r.kind == AgentKind::Qwen && scenario == "unauthorized" {
                continue;
            }
            r.set(scenario);
            let dump = format!("{:?}", r.run(r.generate()).0);
            for needle in [SECRET, "Tea was nice", "401"] {
                assert!(!dump.contains(needle), "{:?} {needle}", r.kind);
            }
        }
    });
}

#[test]
fn cancel_token_stops_a_running_agent() {
    each(|r| {
        r.set("silent");
        let cancel = CancelToken::default();
        let run = Run::from(cancel.clone());
        let result = std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(500));
                run.request_cancel();
            });
            r.agents.run(r.chat(), &mut Sink::default(), &cancel)
        });
        assert_eq!(
            result.unwrap_err().0,
            AgentErrorCode::Cancelled,
            "{:?}",
            r.kind
        );
        assert_eq!(r.leftover_run_dirs(), 0);
    });
}

#[test]
fn shutdown_and_lease_end_behave_alike() {
    each(|r| {
        r.set("silent");
        let result = std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(500));
                r.host.cancel_all();
            });
            r.run(r.chat()).0
        });
        assert_eq!(
            result.unwrap_err().0,
            AgentErrorCode::Cancelled,
            "{:?}",
            r.kind
        );
        r.set("");
        assert!(
            r.run(r.chat()).0.is_ok(),
            "lease end must not poison later runs"
        );
        r.host.shutdown();
        assert_eq!(r.code(r.chat()), AgentErrorCode::Cancelled, "{:?}", r.kind);
        assert_eq!(r.leftover_run_dirs(), 0);
    });
}

#[test]
fn missing_home_or_executable_is_unavailable() {
    each(|r| {
        std::fs::remove_dir_all(r.root.path().join("home")).unwrap();
        assert_eq!(
            r.agents.check(&r.handle(r.kind)).status,
            ProfileStatus::Unavailable,
            "{:?}",
            r.kind
        );
        assert_eq!(r.code(r.chat()), AgentErrorCode::Unavailable);
    });
}

#[test]
fn every_agent_kind_has_a_protocol() {
    let r = Rig::new(AgentKind::Codex);
    for k in AgentKind::ALL {
        assert!(r.agents.registered(k), "{k:?}");
    }
}

#[test]
fn registry_rejects_unregistered_kind() {
    let r = Rig::new(AgentKind::Codex);
    let empty = Agents::new(r.host.clone(), Vec::new());
    let h = r.handle(AgentKind::Codex);
    assert!(!empty.registered(AgentKind::Codex));
    assert_eq!(empty.check(&h).status, ProfileStatus::Unavailable);
    let mut sink = Sink::default();
    let res = empty.run(r.chat(), &mut sink, &CancelToken::default());
    assert_eq!(res.unwrap_err().0, AgentErrorCode::Unavailable);
}

// Synthetic native helper: actual Apple inference remains env-gated and recorded separately.
fn apple_helper(root: &std::path::Path) -> Vec<u8> {
    let path = root.display();
    format!(r#"#!/bin/sh
case "$1" in
availability) echo '{{"state":"available","os":"Version 26.0","context":4096,"languages":["en","ko"]}}';;
run)
cat > "{path}/home/input"
case "$(cat "{path}/home/scenario" 2>/dev/null)" in
context) echo '{{"type":"error","code":"context"}}';;
ratelimit) echo '{{"type":"error","code":"rate_limited"}}';;
unauthorized) echo '{{"type":"error","code":"unavailable"}}';;
otherfail) echo '{{"type":"error","code":"unrecognized"}}';;
malformed|fenced) echo '{{"type":"result","text":"{{}}"}}';;
flood) while :; do printf '%04096d\n' 1; done;;
silent-exec) sleep 30 & wait;;
late) trap 'echo "{{\"type\":\"result\",\"text\":\"late\"}}"; exit 0' TERM; sleep 30 & wait;;
*) echo '{{"type":"result","text":"{{\"draft_markdown\":\"Tea was nice.\",\"claim_support\":[{{\"claim\":\"Had tea\",\"snippet_ids\":[\"snippet-1\"]}}],\"warnings\":[]}}"}}';;
esac;;
esac
"#).into_bytes()
}
#[test]
fn generation_mode_lifecycle_matrix_all_four_kinds() {
    for kind in AgentKind::ALL {
        let r = Rig::new(kind);
        r.set("");
        assert!(
            matches!(r.run(r.generate()).0, Ok(AgentOutput::Candidate(_))),
            "{kind:?}"
        );
        let apple = kind == AgentKind::AppleFoundationModels;
        for (scenario, want) in [
            ("context", AgentErrorCode::Context),
            ("ratelimit", AgentErrorCode::RateLimited),
            ("unauthorized", AgentErrorCode::Unavailable),
            ("otherfail", AgentErrorCode::Failed),
            ("malformed", AgentErrorCode::InvalidOutput),
            ("flood", AgentErrorCode::InvalidOutput),
            ("silent", AgentErrorCode::Timeout),
        ] {
            // `alt-ai` has no context-window outcome, and headless Qwen has no auth or rate-limit one.
            if (!apple && scenario == "context")
                || (kind == AgentKind::Qwen && matches!(scenario, "ratelimit" | "unauthorized"))
            {
                continue;
            }
            r.set(if apple && scenario == "silent" {
                "silent-exec"
            } else {
                scenario
            });
            let (result, _) = r.run(r.generate());
            assert_eq!(result.unwrap_err().0, want, "{kind:?} {scenario}");
        }
        r.set(if apple { "late" } else { "silent" });
        let owner = Run::new();
        let token = owner.token();
        let result = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(300));
                owner.request_cancel();
            });
            r.agents.run(r.generate(), &mut Sink::default(), &token)
        });
        assert_eq!(result.unwrap_err().0, AgentErrorCode::Cancelled, "{kind:?}");
        assert_eq!(r.leftover_run_dirs(), 0, "{kind:?}");
        let logs = r.logs.0.lock().unwrap();
        let dump = format!("{logs:?}");
        assert!(
            !dump.contains(SECRET)
                && !dump.contains("Tea was nice")
                && !dump.contains(&r.root.path().display().to_string())
        );
        assert!(
            logs.iter()
                .filter_map(|r| r.agent.as_ref())
                .any(|a| a.candidate_index == Some(1) && a.style == Some(Style::Standard)),
            "{kind:?}"
        );
    }
}
