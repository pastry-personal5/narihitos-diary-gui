//! Test double for the CLIs `alt-ai` drives: Codex App Server, Claude Code print mode and the
//! Qwen Code literal-input headless build. The profile home names the provider (`CODEX_HOME`,
//! `CLAUDE_CONFIG_DIR` or `QWEN_HOME`) and holds `scenario` and, for Codex, an optional `version`. Each launch appends its PID to
//! `pids`, and each prompt is written to `prompt`. Never shipped.
use serde_json::{Value, json};
use std::{
    io::{BufRead, Read, Write},
    path::PathBuf,
    time::Duration,
};

const GENERATION: &str = r#"{"draft_markdown":"Tea was nice.","claim_support":[{"claim":"Had tea","snippet_ids":["snippet-1"]}],"warnings":[]}"#;
const ILLUSTRATED: &str = r#"{"themes":["Tea"],"groups":[{"themes":[0],"text":"Tea was nice.","alt":"A cup of tea","prompt":"a cup of tea"}]}"#;
const ILLUSTRATED_TWO: &str = r#"{"themes":["Tea"],"groups":[{"themes":[0],"text":"Tea.","alt":"Tea","prompt":"tea"},{"themes":[0],"text":"More tea.","alt":"Tea","prompt":"tea"}]}"#;
const REPLY: &str = "Hello from the fake.";

fn out(v: &Value) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{v}");
    let _ = o.flush();
}

fn home(var: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap())
}

fn scenario(home: &std::path::Path) -> String {
    std::fs::read_to_string(home.join("scenario"))
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn record_pid(home: &std::path::Path) {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(home.join("pids"))
        .unwrap();
    let _ = writeln!(f, "{}", std::process::id());
}

fn flood() {
    let record = json!({"type":"mystery","unused":"x".repeat(4096)});
    for _ in 0..4096 {
        out(&record);
    }
}

fn arg(args: &[String], prefix: &str) -> Option<String> {
    args.iter()
        .find_map(|a| a.strip_prefix(prefix).map(str::to_owned))
}

fn schema_value(schema: &str) -> &'static str {
    if schema.contains("\"themes\"") {
        ILLUSTRATED
    } else {
        GENERATION
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if std::env::var_os("CODEX_HOME").is_some() {
        if args.first().map(String::as_str) == Some("debug") {
            // `debug models --bundled`: the catalog `alt-ai` restricts before launching.
            return println!(
                "{}",
                json!({"models":[{"slug":"gpt-5.6-luna"},{"slug":"gpt-6.1-terra"}]})
            );
        }
        codex(home("CODEX_HOME"), &args);
    } else if std::env::var_os("CLAUDE_CONFIG_DIR").is_some() {
        claude(home("CLAUDE_CONFIG_DIR"), &args);
    } else if std::env::var_os("QWEN_HOME").is_some() {
        qwen(home("QWEN_HOME"), &args);
    } else {
        std::process::exit(2);
    }
}

/// Reads the prompt from stdin and saves it for assertions.
fn take_prompt(home: &std::path::Path) {
    let mut prompt = String::new();
    std::io::stdin().read_to_string(&mut prompt).unwrap();
    std::fs::write(home.join("prompt"), prompt).unwrap();
}

fn claude(home: PathBuf, args: &[String]) {
    let s = scenario(&home);
    match args.first().map(String::as_str) {
        Some("--version") => return println!("2.1.334 (Claude Code)"),
        Some("auth") => {
            let ok = s != "unauthorized";
            println!("{}", json!({"loggedIn": ok}));
            std::process::exit(if ok { 0 } else { 1 });
        }
        _ => {}
    }
    record_pid(&home);
    std::fs::write(home.join("arguments"), args.join("\n")).unwrap();
    take_prompt(&home);
    let schema = args
        .iter()
        .position(|a| a == "--json-schema")
        .map(|i| args[i + 1].clone());
    let model = arg(args, "--model=").unwrap_or_default();
    let tools: Vec<&str> = schema.iter().map(|_| "StructuredOutput").collect();
    out(
        &json!({"type":"system","subtype":"init","session_id":"s","model":model,
        "tools":tools,"mcp_servers":[]}),
    );
    let result = |extra: Value| {
        let mut r = json!({"type":"result","session_id":"s"});
        r.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        out(&r);
    };
    match s.as_str() {
        "silent" => std::thread::sleep(Duration::from_secs(60)),
        "flood" => flood(),
        "ratelimit" => result(json!({"terminal_reason":"api_error","is_error":true,
            "api_error_status":429})),
        "unauthorized" => result(json!({"terminal_reason":"api_error","is_error":true,
            "api_error_status":401})),
        "otherfail" => result(json!({"terminal_reason":"error_during_execution","is_error":true})),
        _ => match schema {
            Some(schema) => {
                out(
                    &json!({"type":"assistant","session_id":"s","message":{"content":[
                    {"type":"tool_use","id":"call","name":"StructuredOutput"}]}}),
                );
                out(
                    &json!({"type":"user","session_id":"s","message":{"content":[
                    {"type":"tool_result","tool_use_id":"call"}]}}),
                );
                let value: Value = if s == "malformed" {
                    json!({})
                } else {
                    serde_json::from_str(schema_value(&schema)).unwrap()
                };
                result(
                    json!({"terminal_reason":"completed","is_error":false,"result":"",
                    "structured_output":value}),
                );
            }
            None => {
                out(&json!({"type":"stream_event","session_id":"s","event":{
                    "type":"content_block_delta","delta":{"type":"text_delta","text":REPLY}}}));
                result(json!({"terminal_reason":"completed","is_error":false,"result":REPLY}));
            }
        },
    }
}

fn qwen(home: PathBuf, args: &[String]) {
    if std::env::var_os("QWEN_ALT_AI_LITERAL_INPUT").is_none() {
        std::process::exit(3);
    }
    let s = scenario(&home);
    if args.first().map(String::as_str) == Some("--version") {
        return println!(
            "{}",
            if s == "stock" {
                "0.28.4"
            } else {
                "0.28.4-alt-ai-literal.1"
            }
        );
    }
    record_pid(&home);
    take_prompt(&home);
    let schema = args
        .iter()
        .position(|a| a == "--json-schema")
        .map(|i| args[i + 1].clone());
    let model = arg(args, "--model=").unwrap_or_default();
    let reported = if s == "other-model" {
        "other".into()
    } else {
        model
    };
    out(
        &json!({"type":"system","subtype":"init","qwen_code_version":"0.28.4",
        "model":reported,"session_id":"s"}),
    );
    match s.as_str() {
        "silent" => std::thread::sleep(Duration::from_secs(60)),
        "flood" => flood(),
        "otherfail" => out(&json!({"type":"result","subtype":"error_during_execution",
            "is_error":true,"session_id":"s"})),
        _ => match schema {
            Some(schema) => {
                out(
                    &json!({"type":"assistant","session_id":"s","message":{"content":[
                    {"type":"tool_use","id":"call","name":"structured_output"}]}}),
                );
                out(
                    &json!({"type":"user","session_id":"s","message":{"content":[
                    {"type":"tool_result","tool_use_id":"call","is_error":false}]}}),
                );
                let value: Value = if s == "malformed" {
                    json!({})
                } else {
                    serde_json::from_str(schema_value(&schema)).unwrap()
                };
                out(
                    &json!({"type":"result","subtype":"success","is_error":false,
                    "session_id":"s","result":"","structured_result":value}),
                );
            }
            None => {
                out(&json!({"type":"stream_event","session_id":"s","event":{
                    "type":"content_block_delta","delta":{"type":"text_delta","text":REPLY}}}));
                out(
                    &json!({"type":"result","subtype":"success","is_error":false,
                    "session_id":"s","result":REPLY}),
                );
            }
        },
    }
}

/// The effective configuration Codex reports for its own launch flags.
fn launch_config(args: &[String]) -> Value {
    let mut features = serde_json::Map::new();
    let mut config = serde_json::Map::new();
    for pair in args.windows(2) {
        match pair[0].as_str() {
            "--disable" => {
                features.insert(pair[1].clone(), json!(false));
            }
            "-c" => {
                if let Some((key, value)) = pair[1].split_once('=') {
                    config.insert(key.to_owned(), json!(value.trim_matches('"')));
                }
            }
            _ => {}
        }
    }
    config.insert("features".into(), Value::Object(features));
    Value::Object(config)
}

fn codex(home: PathBuf, args: &[String]) {
    record_pid(&home);
    let config = launch_config(args);
    let reply = |id: &Value, result: Value| out(&json!({"id":id,"result":result}));
    let notify = |method: &str, params: Value| out(&json!({"method":method,"params":params}));
    let mut threads = 0;
    let mut active: Option<(String, String)> = None;
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let id = &msg["id"];
        let p = &msg["params"];
        let s = scenario(&home);
        match msg["method"].as_str().unwrap_or("") {
            "initialize" => {
                notify("remoteControl/status/changed", json!({"status":"disabled"}));
                let version = std::fs::read_to_string(home.join("version"))
                    .unwrap_or_else(|_| "0.172.0".into());
                reply(
                    id,
                    json!({"userAgent":format!("alt-ai/{} (fake)", version.trim())}),
                );
            }
            "initialized" => {}
            "account/read" if s == "unauthorized" => {
                reply(id, json!({"requiresOpenaiAuth":true,"account":null}))
            }
            "account/read" => reply(id, json!({"requiresOpenaiAuth":false})),
            "model/list" => reply(
                id,
                json!({"data":[{"model":"gpt-5.6-luna"},{"model":"gpt-6.1-terra"}]}),
            ),
            "hooks/list" => reply(
                id,
                json!({"data":[{"cwd":p["cwds"][0],"errors":[],"hooks":[]}]}),
            ),
            "config/read" => reply(id, json!({"config":config})),
            "thread/start" => {
                threads += 1;
                reply(
                    id,
                    json!({"cwd":p["cwd"],"model":p["model"],"sandbox":{"type":"readOnly"},
                    "approvalPolicy":"never","thread":{"ephemeral":p["ephemeral"],
                    "id":format!("thread-{threads}")}}),
                );
            }
            "mcpServerStatus/list" => reply(id, json!({"data":[]})),
            "turn/start" => {
                let thread = p["threadId"].as_str().unwrap_or("").to_owned();
                let text: String = p["input"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|i| i["text"].as_str())
                    .collect();
                std::fs::write(home.join("prompt"), text).unwrap();
                let turn = "turn".to_owned();
                reply(id, json!({"turn":{"id":turn,"status":"inProgress"}}));
                let scope = |mut v: Value| {
                    v["threadId"] = json!(thread);
                    v["turnId"] = json!(turn);
                    v
                };
                let complete = |turn_value: Value| {
                    notify(
                        "turn/completed",
                        json!({"threadId":thread,"turn":turn_value}),
                    )
                };
                let failed = |code: &str| {
                    complete(json!({"id":turn,"status":"failed",
                        "error":{"codexErrorInfo":code}}))
                };
                match s.as_str() {
                    "silent" => active = Some((thread.clone(), turn.clone())),
                    "flood" => flood(),
                    "ratelimit" => failed("usageLimitExceeded"),
                    "unauthorized" => failed("unauthorized"),
                    "otherfail" => failed("other"),
                    _ => {
                        let text = match p.get("outputSchema") {
                            _ if s == "malformed" => "not json".to_owned(),
                            // Valid for the schema, but more groups than one photo allows.
                            Some(_) if s == "illustrated" => ILLUSTRATED_TWO.to_owned(),
                            Some(schema) => schema_value(&schema.to_string()).to_owned(),
                            None => REPLY.to_owned(),
                        };
                        notify(
                            "item/agentMessage/delta",
                            scope(json!({"itemId":"answer","delta":text})),
                        );
                        notify(
                            "item/completed",
                            scope(json!({"item":{"type":"agentMessage","id":"answer",
                                "phase":"final_answer","text":text}})),
                        );
                        complete(json!({"id":turn,"status":"completed"}));
                    }
                }
            }
            "turn/interrupt" => {
                std::fs::write(home.join("interrupted"), "").unwrap();
                reply(id, json!({}));
                if let Some((thread, turn)) = active.take() {
                    notify(
                        "turn/completed",
                        json!({"threadId":thread,"turn":{"id":turn,"status":"interrupted"}}),
                    );
                }
            }
            "thread/unsubscribe" => reply(id, json!({"status":"unsubscribed"})),
            _ if !id.is_null() => reply(id, json!({})),
            _ => {}
        }
    }
}
