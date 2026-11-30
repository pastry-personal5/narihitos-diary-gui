//! Exercises the public API only. Also runnable in a separate Cargo consumer.
use agent_connectors::{
    Check, Connector, Event, FailureCode, Launch, Limits, Model, Profile, Provider, Reason,
    Request, Response, process,
};
use std::{
    cell::Cell,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    time::Duration,
};

const PROMPT: &str = "Consumer-owned prompt via stdin.";
const SCHEMA: &str = r#"{"type":"object","required":["draft_markdown"],"properties":{"draft_markdown":{"type":"string"}}}"#;

struct Fixture {
    root: tempfile::TempDir,
    connector: Connector,
}

impl Fixture {
    fn new(result_bytes: usize) -> Self {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().canonicalize().unwrap();
        let fake = std::env::var_os("CONNECTOR_FAKE_CLI")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::current_exe()
                    .unwrap()
                    .parent()
                    .unwrap()
                    .parent()
                    .unwrap()
                    .join("examples/connector_fake_cli")
            });
        assert!(fake.is_file(), "run cargo test or set CONNECTOR_FAKE_CLI");
        for provider in [Provider::Codex, Provider::Claude, Provider::Qwen] {
            symlink(&fake, base.join(provider.executable_name())).unwrap();
            fs::create_dir(base.join(format!("{}-home", provider.executable_name()))).unwrap();
        }
        let process = process::Limits {
            wall: Duration::from_secs(5),
            inactivity: Duration::from_secs(3),
            record: 4096,
            total: 16 * 1024,
            grace: Duration::from_millis(300),
            drain: Duration::from_millis(300),
        };
        let connector = Connector::new(
            Launch {
                path: ".".into(),
                cwd: base.clone(),
                runtime_root: base.join("runtime"),
            },
            Limits {
                probe: process,
                run: process,
                result_bytes,
            },
        );
        Self { root, connector }
    }

    fn home(&self, provider: Provider) -> PathBuf {
        self.root
            .path()
            .join(format!("{}-home", provider.executable_name()))
    }

    fn verify_cleanup(&self) {
        assert_eq!(
            fs::read_dir(self.root.path().join("runtime/agent-runs"))
                .unwrap()
                .count(),
            0
        );
    }
}

fn request<'a>(profile: Profile<'a>, response: Response<'a>) -> Request<'a> {
    Request {
        profile,
        model: Model {
            name: if profile.provider == Provider::Qwen {
                "qwen3.6:35b-a3b"
            } else {
                "consumer-model"
            },
            reasoning_effort: "low",
        },
        prompt: PROMPT,
        response,
    }
}

#[test]
fn public_check_and_run_with_consumer_prompt_and_schema() {
    let fixture = Fixture::new(4096);
    for provider in [Provider::Codex, Provider::Claude, Provider::Qwen] {
        let home = fixture.home(provider);
        // Both discovery and profile homes resolve against the supplied launch directory.
        let profile = Profile {
            provider,
            executable: None,
            home: Some(Path::new(home.file_name().unwrap())),
        };
        assert_eq!(
            fixture.connector.check(profile, &|| false),
            Ok(Check::Ready)
        );
        assert!(!home.join("argv").exists());

        fs::write(home.join("login"), "none").unwrap();
        let status = if provider == Provider::Qwen {
            Check::Ready
        } else {
            Check::Unauthenticated
        };
        assert_eq!(fixture.connector.check(profile, &|| false), Ok(status));

        for response in [Response::Text, Response::JsonSchema(SCHEMA)] {
            let mut events = Vec::new();
            let completed = fixture
                .connector
                .run(request(profile, response), &|| false, &mut |event| {
                    events.push(event)
                })
                .unwrap();
            assert_eq!(completed.process.exit, process::Exit::Success);
            assert!(completed.process.output_bytes > 0);
            assert_eq!(fs::read_to_string(home.join("stdin")).unwrap(), PROMPT);
            assert_eq!(events.first(), Some(&Event::Starting));
            assert_eq!(events.last(), Some(&Event::Collecting));
            let argv = fs::read_to_string(home.join("argv")).unwrap();
            assert!(!argv.contains(PROMPT));
            match response {
                Response::Text => {
                    assert!(events.iter().any(|event| matches!(event, Event::Delta(_))));
                    assert_eq!(completed.output.bytes, b"A reply.");
                }
                Response::JsonSchema(_) => {
                    assert!(!events.iter().any(|event| matches!(event, Event::Delta(_))));
                    assert_eq!(
                        fs::read_to_string(home.join("received-schema")).unwrap(),
                        SCHEMA
                    );
                    let output: serde_json::Value =
                        serde_json::from_slice(&completed.output.bytes).unwrap();
                    assert!(output["draft_markdown"].is_string());
                    assert_eq!(
                        completed.output.structured,
                        (provider != Provider::Codex).then_some(true)
                    );
                }
            }
            fixture.verify_cleanup();
        }
    }
}

#[test]
fn override_precedes_home_and_a_stop_between_steps_prevents_launch() {
    let fixture = Fixture::new(4096);
    let home = fixture.home(Provider::Codex);
    let profile = Profile {
        provider: Provider::Codex,
        executable: Some(Path::new("missing")),
        home: None,
    };
    assert_eq!(
        fixture.connector.check(profile, &|| false),
        Err(Reason::ExecutableMissing)
    );

    let profile = Profile {
        executable: Some(Path::new("codex")),
        home: Some(&home),
        ..profile
    };
    let stop = Cell::new(false);
    let result = fixture.connector.run(
        request(profile, Response::Text),
        &|| stop.get(),
        &mut |event| {
            assert_eq!(event, Event::Starting);
            stop.set(true);
        },
    );
    assert!(
        matches!(result, Err(error) if error.code == FailureCode::Cancelled && error.process.is_none())
    );
    assert!(!home.join("argv").exists());
    fixture.verify_cleanup();
}

#[test]
fn final_bytes_have_a_separate_limit_from_the_protocol_stream() {
    let fixture = Fixture::new(1);
    for provider in [Provider::Codex, Provider::Claude, Provider::Qwen] {
        let home = fixture.home(provider);
        let profile = Profile {
            provider,
            executable: None,
            home: Some(&home),
        };
        let result =
            fixture
                .connector
                .run(request(profile, Response::Text), &|| false, &mut |_| {});
        assert!(matches!(
            result,
            Err(error) if error.code == FailureCode::InvalidOutput
                && error.process.is_some_and(|report| report.exit == process::Exit::Success
                    && report.stop.is_none())
        ));
        fixture.verify_cleanup();
    }
}

#[test]
fn codex_rejects_a_fifo_result_after_the_child_exits() {
    let fixture = Fixture::new(4096);
    let home = fixture.home(Provider::Codex);
    fs::write(home.join("scenario"), "result-fifo").unwrap();
    let profile = Profile {
        provider: Provider::Codex,
        executable: None,
        home: Some(&home),
    };
    let result = fixture
        .connector
        .run(request(profile, Response::Text), &|| false, &mut |_| {});
    assert!(matches!(
        result,
        Err(error) if error.code == FailureCode::InvalidOutput
            && error.process.is_some_and(|report| report.exit == process::Exit::Success)
    ));
    fixture.verify_cleanup();
}

#[test]
fn codex_rejects_login_status_from_a_probe_with_escaped_descendants() {
    let fixture = Fixture::new(4096);
    let home = fixture.home(Provider::Codex);
    fs::write(home.join("login"), "escape-then-none").unwrap();
    let profile = Profile {
        provider: Provider::Codex,
        executable: None,
        home: Some(&home),
    };
    assert_eq!(
        fixture.connector.check(profile, &|| false),
        Err(Reason::ProbeFailed)
    );
    fixture.verify_cleanup();
}
