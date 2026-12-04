use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::ChildStdin;
use std::sync::Mutex;
use std::time::Instant;

use serde_json::{Map, Value, json};

use super::picture::{Picture, codex_input};
use super::runner::{Failure, Launch, Out, SERVER, write_line};

const INITIALIZE: u64 = 1;
const THREAD: u64 = 2;
const LIST: u64 = 3;

pub const HOME_VAR: &str = "CODEX_HOME";

pub fn home() -> PathBuf {
    #[cfg(any(test, feature = "test-support"))]
    return std::env::temp_dir().join(format!("ilo-codex-home-{}", std::process::id()));
    #[cfg(not(any(test, feature = "test-support")))]
    home_in(std::path::Path::new(&crate::profile_dir()))
}

fn home_in(profile: &std::path::Path) -> PathBuf {
    profile.join("Assistants").join("Codex")
}

pub fn made_home() -> std::io::Result<PathBuf> {
    let home = home();
    let mut folder = std::fs::DirBuilder::new();
    folder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
    folder.create(&home)?;
    Ok(home)
}
const TURNS: u64 = 100;
const STEER: u64 = TURNS - 2;

pub const PROFILE: &str = "ilo-thread-";
pub const OLDEST: [u32; 3] = [0, 172, 0];

#[derive(Default)]
pub struct State {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    thread: Option<String>,
    turn: Option<String>,
    starting: bool,
    waiting: VecDeque<Said>,
    next: u64,
    resets: Option<u64>,
    failure: Option<Failure>,
    thinking: Option<Instant>,
    model: Option<String>,
    turn_model: Option<String>,
    profile: Option<String>,
    steering: Option<Said>,
    held: Option<(String, String)>,
    retried: bool,
    kept: bool,
    resuming: bool,
}

impl State {
    pub fn kept(keep: &super::kept::Keep) -> State {
        use super::kept::Keep;
        let inner = Inner {
            kept: !matches!(keep, Keep::Nothing),
            resuming: matches!(keep, Keep::Resume(_)),
            ..Inner::default()
        };
        State {
            inner: Mutex::new(inner),
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn profile(&self) -> Option<String> {
        self.inner.lock().unwrap().profile.clone()
    }
}

pub fn profile_name() -> String {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the system has no random numbers");
    let random: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{PROFILE}{random}")
}

type Said = (String, Vec<Picture>);

pub fn begin(
    stdin: &Mutex<Option<ChildStdin>>,
    state: &State,
    first: &str,
    pictures: &[Picture],
) -> std::io::Result<()> {
    state
        .inner
        .lock()
        .unwrap()
        .waiting
        .push_back((first.to_string(), pictures.to_vec()));
    write_line(
        stdin,
        &json!({
            "id": INITIALIZE,
            "method": "initialize",
            "params": {
                "clientInfo": { "name": env!("APP_NAME").to_lowercase(), "title": env!("APP_NAME"), "version": env!("CARGO_PKG_VERSION") },
                "capabilities": { "experimentalApi": true },
            },
        }),
    )
}

pub fn set_model(state: &State, model: &str) {
    state.inner.lock().unwrap().model = Some(model.to_string());
}

pub fn say(
    stdin: &Mutex<Option<ChildStdin>>,
    state: &State,
    text: &str,
    pictures: &[Picture],
) -> std::io::Result<()> {
    let mut inner = state.inner.lock().unwrap();
    inner
        .waiting
        .push_back((text.to_string(), pictures.to_vec()));
    next_turn(stdin, &mut inner)
}

pub fn interrupt(stdin: &Mutex<Option<ChildStdin>>, state: &State) -> std::io::Result<()> {
    interrupt_turn(stdin, &state.inner.lock().unwrap())
}

fn interrupt_turn(stdin: &Mutex<Option<ChildStdin>>, inner: &Inner) -> std::io::Result<()> {
    let (Some(thread), Some(turn)) = (&inner.thread, &inner.turn) else {
        return Ok(());
    };
    write_line(
        stdin,
        &json!({
            "id": TURNS - 1,
            "method": "turn/interrupt",
            "params": { "threadId": thread, "turnId": turn },
        }),
    )
}

pub fn steer(
    stdin: &Mutex<Option<ChildStdin>>,
    state: &State,
    text: &str,
    pictures: &[Picture],
) -> std::io::Result<bool> {
    let mut inner = state.inner.lock().unwrap();
    let said = (text.to_string(), pictures.to_vec());
    let (Some(thread), Some(turn)) = (inner.thread.clone(), inner.turn.clone()) else {
        inner.waiting.push_front(said);
        return next_turn(stdin, &mut inner).map(|_| false);
    };
    if inner.model != inner.turn_model {
        inner.waiting.push_front(said);
        return interrupt_turn(stdin, &inner).map(|_| true);
    }
    inner.steering = Some(said);
    let input = codex_input(text, pictures);
    write_line(
        stdin,
        &json!({
            "id": STEER,
            "method": "turn/steer",
            "params": { "threadId": thread, "input": input, "expectedTurnId": turn },
        }),
    )
    .map(|_| false)
}

fn next_turn(stdin: &Mutex<Option<ChildStdin>>, inner: &mut Inner) -> std::io::Result<()> {
    if inner.turn.is_some() || inner.starting {
        return Ok(());
    }
    let Some(thread) = inner.thread.clone() else {
        return Ok(());
    };
    let Some((text, pictures)) = inner.waiting.pop_front() else {
        return Ok(());
    };
    inner.starting = true;
    inner.next += 1;
    inner.turn_model = inner.model.clone();
    let params = turn_params(&thread, &text, &pictures, inner.model.as_deref());
    write_line(
        stdin,
        &json!({ "id": TURNS + inner.next, "method": "turn/start", "params": params }),
    )
}

fn turn_params(thread: &str, text: &str, pictures: &[Picture], model: Option<&str>) -> Value {
    let mut params = json!({ "threadId": thread, "input": codex_input(text, pictures) });
    if let Some(model) = model {
        params["model"] = json!(model);
    }
    params
}

pub fn read(
    message: &Value,
    state: &State,
    stdin: &Mutex<Option<ChildStdin>>,
    launch: &Launch,
) -> Vec<Out> {
    let mut inner = state.inner.lock().unwrap();
    let method = message.get("method").and_then(Value::as_str);
    let id = message.get("id");
    if let (Some(method), Some(id)) = (method, id) {
        _ = write_line(stdin, &json!({ "id": id, "result": decline(method) }));
        return Vec::new();
    }
    if let Some(id) = id.and_then(Value::as_u64) {
        if id == STEER {
            let refused = message.get("error").is_some();
            if let Some(text) = inner.steering.take().filter(|_| refused) {
                inner.waiting.push_front(text);
                _ = next_turn(stdin, &mut inner);
            }
            return Vec::new();
        }
        if let Some(error) = message.get("error") {
            let text = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_default();
            inner.starting = false;
            return vec![match id {
                INITIALIZE | THREAD | LIST => Out::Gone(text.to_string()),
                _ => Out::Ended(Some(Failure::Other(super::runner::plain_failure(
                    "Codex", text,
                )))),
            }];
        }
        match id {
            INITIALIZE if !fits(message.pointer("/result/userAgent").and_then(Value::as_str)) => {
                log!("browser: codex is older than its floor");
                inner.starting = false;
                return vec![Out::Ended(Some(Failure::NeedsUpdate))];
            }
            THREAD if !holds(message, inner.profile.as_deref()) => {
                inner.starting = false;
                return vec![Out::Gone("Codex didn't take the thread's profile".into())];
            }
            INITIALIZE => {
                _ = write_line(stdin, &json!({ "method": "initialized" }));
                if inner.resuming {
                    let cwd = launch.dir.to_string_lossy();
                    let params = json!({ "cwd": cwd, "limit": 1 });
                    _ = write_line(
                        stdin,
                        &json!({ "id": LIST, "method": "thread/list", "params": params }),
                    );
                    return Vec::new();
                }
                let profile = profile_name();
                let mut params = thread_params(launch, &profile);
                params["ephemeral"] = json!(!inner.kept);
                inner.profile = Some(profile);
                _ = write_line(
                    stdin,
                    &json!({ "id": THREAD, "method": "thread/start", "params": params }),
                );
            }
            LIST => {
                let thread = message.pointer("/result/data/0/id").and_then(Value::as_str);
                let Some(thread) = thread else {
                    inner.starting = false;
                    return vec![Out::Gone(super::kept::NO_CONVERSATION.into())];
                };
                let profile = profile_name();
                let mut params = thread_params(launch, &profile);
                params["threadId"] = json!(thread);
                params["excludeTurns"] = json!(true);
                inner.profile = Some(profile);
                _ = write_line(
                    stdin,
                    &json!({ "id": THREAD, "method": "thread/resume", "params": params }),
                );
            }
            THREAD => {
                inner.thread = message
                    .pointer("/result/thread/id")
                    .and_then(Value::as_str)
                    .map(String::from);
                _ = next_turn(stdin, &mut inner);
            }
            id if id > TURNS => {
                inner.starting = false;
                if let Some(turn) = message.pointer("/result/turn/id").and_then(Value::as_str) {
                    inner.turn = Some(turn.to_string());
                }
            }
            _ => {}
        }
        return Vec::new();
    }
    let params = message.get("params").unwrap_or(&Value::Null);
    match method.unwrap_or_default() {
        "turn/started" => {
            inner.starting = false;
            inner.turn = params
                .pointer("/turn/id")
                .and_then(Value::as_str)
                .map(String::from);
            Vec::new()
        }
        "item/started" => match params.pointer("/item/type").and_then(Value::as_str) {
            Some("reasoning") => {
                inner.thinking = Some(Instant::now());
                Vec::new()
            }
            Some("agentMessage" | "userMessage") => Vec::new(),
            _ => said(&mut inner),
        },
        "item/completed" => {
            let item = params.get("item").unwrap_or(&Value::Null);
            let text = item.get("text").and_then(Value::as_str).map(str::trim);
            match (item.get("type").and_then(Value::as_str), text) {
                (Some("agentMessage"), Some(text)) if !text.is_empty() => {
                    let id = item.get("id").and_then(Value::as_str).unwrap_or_default();
                    let replaces = std::mem::take(&mut inner.retried)
                        || (inner.held.as_ref())
                            .is_some_and(|(held, _)| !id.is_empty() && held == id);
                    let before = match replaces {
                        true => Vec::new(),
                        false => said(&mut inner),
                    };
                    inner.held = Some((id.to_string(), text.to_string()));
                    before
                }
                (Some("reasoning"), _) => {
                    let took = inner
                        .thinking
                        .take()
                        .map(|started| started.elapsed())
                        .unwrap_or_default();
                    let parts = |name: &str| -> String {
                        let parts = item
                            .get(name)
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten();
                        let parts: Vec<&str> =
                            parts.filter_map(Value::as_str).map(str::trim).collect();
                        parts.join("\n\n").trim().to_string()
                    };
                    let text = Some(parts("summary"))
                        .filter(|text| !text.is_empty())
                        .unwrap_or_else(|| parts("content"));
                    match text.is_empty() {
                        true => Vec::new(),
                        false => vec![Out::Thought { text, took }],
                    }
                }
                _ => Vec::new(),
            }
        }
        "account/rateLimits/updated" => {
            let limits = params.get("rateLimits").unwrap_or(&Value::Null);
            let full = ["primary", "secondary"].into_iter().filter_map(|window| {
                let window = limits.get(window)?;
                let used = window.get("usedPercent").and_then(Value::as_f64)?;
                (used >= 100.)
                    .then(|| window.get("resetsAt").and_then(Value::as_u64))
                    .flatten()
            });
            inner.resets = full.max();
            Vec::new()
        }
        "error" => {
            if params.get("willRetry").and_then(Value::as_bool) == Some(true) {
                inner.retried = inner.held.is_some();
                return Vec::new();
            }
            let error = params.get("error").unwrap_or(&Value::Null);
            inner.failure = Some(codex_failure(error, inner.resets));
            Vec::new()
        }
        "turn/completed" => {
            let mut outs = said(&mut inner);
            inner.turn = None;
            inner.starting = false;
            let failed = params.pointer("/turn/status").and_then(Value::as_str) == Some("failed");
            let mut failure = inner.failure.take();
            if failure.is_none() && failed {
                let error = params.pointer("/turn/error").unwrap_or(&Value::Null);
                failure = Some(codex_failure(error, inner.resets));
            }
            let interrupted =
                params.pointer("/turn/status").and_then(Value::as_str) == Some("interrupted");
            _ = next_turn(stdin, &mut inner);
            outs.push(match interrupted {
                true => Out::Ended(None),
                false => Out::Ended(failure),
            });
            outs
        }
        _ => Vec::new(),
    }
}

fn said(inner: &mut Inner) -> Vec<Out> {
    inner.retried = false;
    (inner.held.take().into_iter())
        .map(|(_, text)| Out::Said(text))
        .collect()
}

fn codex_failure(error: &Value, resets: Option<u64>) -> Failure {
    let info = error.get("codexErrorInfo");
    let kind = info
        .and_then(|info| {
            info.as_str()
                .map(String::from)
                .or_else(|| info.as_object()?.keys().next().cloned())
        })
        .unwrap_or_default();
    match kind.as_str() {
        "usageLimitExceeded" | "rateLimitExceeded" => Failure::Limit(resets),
        "unauthorized" => Failure::SignedOut,
        _ => Failure::Other(super::runner::plain_failure(
            "Codex",
            error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        )),
    }
}

fn decline(method: &str) -> Value {
    match method {
        "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => {
            json!({ "decision": "decline" })
        }
        "applyPatchApproval" | "execCommandApproval" => json!({ "decision": "abort" }),
        "mcpServer/elicitation/request" => json!({ "action": "decline" }),
        "item/permissions/requestApproval" => json!({ "permissions": {} }),
        "item/tool/requestUserInput" => json!({ "answers": {} }),
        _ => json!({}),
    }
}

pub fn thread_params(launch: &Launch, profile_name: &str) -> Value {
    let mut config = Map::new();
    for feature in FEATURES_OFF {
        config.insert(format!("features.{feature}"), json!(false));
    }
    config.insert("web_search".into(), json!("disabled"));
    config.insert("notify".into(), json!([]));
    config.insert("project_doc_max_bytes".into(), json!(0));
    config.insert("tools.update_plan.enabled".into(), json!(false));
    config.insert("agents.max_depth".into(), json!(0));
    config.insert("skills.include_instructions".into(), json!(false));
    config.insert(
        format!("permissions.{profile_name}"),
        profile(&launch.reads),
    );
    let mut env = Map::new();
    env.insert(super::bridge::TOKEN.into(), json!(launch.server.token));
    let tools: Map<String, Value> = launch
        .tools
        .iter()
        .map(|tool| (tool.clone(), json!({ "approval_mode": "approve" })))
        .collect();
    config.insert(
        format!("mcp_servers.{SERVER}"),
        json!({
            "command": launch.server.command,
            "args": launch.server.args,
            "env": env,
            "enabled_tools": launch.tools,
            "tools": tools,
            "omit_tools_from": ["code_mode"],
            "required": true,
            "tool_timeout_sec": 86_400,
            "supports_parallel_tool_calls": true,
        }),
    );
    let mut params = json!({
        "config": config,
        "cwd": launch.dir.to_string_lossy(),
        "approvalPolicy": "never",
        "approvalsReviewer": "user",
        "permissions": profile_name,
        "developerInstructions": launch.instructions,
    });
    if let Some(model) = launch.model.as_ref().filter(|model| !model.is_empty()) {
        params["model"] = json!(model);
    }
    params
}

fn profile(reads: &[PathBuf]) -> Value {
    let mut filesystem = Map::new();
    filesystem.insert(":root".into(), json!("deny"));
    for read in reads {
        filesystem.insert(read.to_string_lossy().into_owned(), json!("read"));
    }
    json!({ "filesystem": filesystem, "network": { "enabled": false } })
}

pub fn fits(agent: Option<&str>) -> bool {
    let version = (agent.and_then(|agent| agent.split_whitespace().next()))
        .and_then(|first| first.rsplit_once('/'))
        .map(|(_, version)| version);
    version.is_some_and(at_least_oldest)
}

pub fn fits_version(printed: &str) -> bool {
    let first = printed.lines().next().unwrap_or_default();
    first.split_whitespace().last().is_some_and(at_least_oldest)
}

fn at_least_oldest(version: &str) -> bool {
    let parts: Option<Vec<u32>> = (version.split(['.', '-', '+']).take(3))
        .map(|part| part.parse().ok())
        .collect();
    parts.is_some_and(|parts| parts.len() == 3 && parts[..] >= OLDEST[..])
}

pub fn holds(answer: &Value, asked: Option<&str>) -> bool {
    let active = answer.pointer("/result/activePermissionProfile/id");
    asked.is_some() && active.and_then(Value::as_str) == asked
}

const FEATURES_OFF: [&str; 19] = [
    "shell_tool",
    "unified_exec",
    "apps",
    "plugins",
    "hooks",
    "computer_use",
    "browser_use",
    "browser_use_external",
    "in_app_browser",
    "view_image",
    "memories",
    "multi_agent",
    "image_generation",
    "chronicle",
    "goals",
    "tool_suggest",
    "skill_search",
    "shell_snapshot",
    "sleep_tool",
];

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::{Value, json};

    fn sent(send: impl FnOnce(&Mutex<Option<std::process::ChildStdin>>)) -> Vec<Value> {
        let mut child = crate::child::command(std::path::Path::new("cat"))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = Mutex::new(child.stdin.take());
        send(&stdin);
        stdin.lock().unwrap().take();
        let out = child.wait_with_output().unwrap();
        (String::from_utf8(out.stdout).unwrap().lines())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn a_steer_goes_into_the_turn_under_way() {
        let state = super::State::default();
        {
            let mut inner = state.inner.lock().unwrap();
            inner.thread = Some("t1".into());
            inner.turn = Some("turn-7".into());
        }
        let lines = sent(|stdin| assert!(!super::steer(stdin, &state, "Also Porto", &[]).unwrap()));
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["method"], "turn/steer");
        assert_eq!(lines[0]["params"]["expectedTurnId"], "turn-7");
        assert_eq!(lines[0]["params"]["input"][0]["text"], "Also Porto");

        state.inner.lock().unwrap().turn = None;
        let lines = sent(|stdin| assert!(!super::steer(stdin, &state, "And Faro", &[]).unwrap()));
        assert_eq!(lines[0]["method"], "turn/start");
        assert_eq!(lines[0]["params"]["input"][0]["text"], "And Faro");
    }

    #[test]
    fn a_steer_after_another_model_is_the_next_turn_on_it() {
        let state = super::State::default();
        {
            let mut inner = state.inner.lock().unwrap();
            inner.thread = Some("t1".into());
            inner.turn = Some("turn-7".into());
        }
        super::set_model(&state, "gpt-b");
        let lines = sent(|stdin| assert!(super::steer(stdin, &state, "Also Porto", &[]).unwrap()));
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["method"], "turn/interrupt");
        let lines = sent(|stdin| {
            let mut inner = state.inner.lock().unwrap();
            inner.turn = None;
            super::next_turn(stdin, &mut inner).unwrap();
        });
        assert_eq!(lines[0]["method"], "turn/start");
        assert_eq!(lines[0]["params"]["model"], "gpt-b");
        assert_eq!(lines[0]["params"]["input"][0]["text"], "Also Porto");
    }

    #[test]
    fn a_tab_picked_for_a_reply_goes_in_its_input() {
        let parks = ["https://www.atlas.example/parks".to_string()];
        let given = crate::task::with_added("Also these parks".into(), &parks);
        assert!(
            given.ends_with("\nhttps://www.atlas.example/parks"),
            "{given}"
        );
        let state = super::State::default();
        {
            let mut inner = state.inner.lock().unwrap();
            inner.thread = Some("t1".into());
            inner.turn = Some("turn-7".into());
        }
        let lines = sent(|stdin| assert!(!super::steer(stdin, &state, &given, &[]).unwrap()));
        assert_eq!(lines[0]["method"], "turn/steer");
        assert_eq!(lines[0]["params"]["input"][0]["text"], json!(given));

        state.inner.lock().unwrap().turn = None;
        let lines = sent(|stdin| super::say(stdin, &state, &given, &[]).unwrap());
        assert_eq!(lines[0]["method"], "turn/start");
        assert_eq!(lines[0]["params"]["input"][0]["text"], json!(given));
    }

    #[test]
    fn a_turn_names_the_model_the_user_picked() {
        let plain = super::turn_params("t1", "Go on", &[], None);
        assert_eq!(plain.get("model"), None);
        let picked = super::turn_params("t1", "Go on", &[], Some("gpt-b"));
        assert_eq!(picked["model"], "gpt-b");
        assert_eq!(picked["input"][0]["text"], "Go on");
    }

    fn pasted() -> crate::picture::Picture {
        crate::picture::Picture {
            kind: crate::picture::Kind::Png,
            bytes: std::sync::Arc::from(&b"png"[..]),
            name: None,
        }
    }

    #[test]
    fn a_pasted_image_goes_in_the_input_after_the_words() {
        let url = "data:image/png;base64,cG5n";
        let params = super::turn_params("t1", "What is this", &[pasted()], None);
        assert_eq!(params["input"][0]["text"], "What is this");
        assert_eq!(params["input"][1], json!({ "type": "image", "url": url }));
        let alone = super::turn_params("t1", "", &[pasted()], None);
        assert_eq!(alone["input"], json!([{ "type": "image", "url": url }]));

        let state = super::State::default();
        {
            let mut inner = state.inner.lock().unwrap();
            inner.thread = Some("t1".into());
            inner.turn = Some("turn-7".into());
        }
        let lines =
            sent(|stdin| assert!(!super::steer(stdin, &state, "And this", &[pasted()]).unwrap()));
        assert_eq!(lines[0]["params"]["input"][1]["url"], url);
        let lines = sent(|stdin| {
            let refused = json!({ "id": super::STEER, "error": { "message": "no turn" } });
            let launch = crate::runner::tests::launch(crate::runner::Cli::Codex);
            state.inner.lock().unwrap().turn = None;
            super::read(&refused, &state, stdin, &launch);
        });
        assert_eq!(lines[0]["method"], "turn/start");
        assert_eq!(lines[0]["params"]["input"][1]["url"], url);
    }

    fn launch() -> super::Launch {
        super::Launch {
            cli: super::super::runner::Cli::Codex,
            program: "/usr/local/bin/codex".into(),
            path: None,
            dir: "/tmp/Kept tasks/made-up".into(),
            config: "/tmp/Tasks/task-1.json".into(),
            server: super::super::runner::Server {
                command: "/app/mcp-bridge".into(),
                args: vec!["/profile/agents.sock".into()],
                token: "secret".into(),
            },
            model: None,
            effort: None,
            instructions: "Work in the browser.".into(),
            tools: vec!["open_tab".into()],
            wall: None,
            reads: Vec::new(),
            pictures: Vec::new(),
        }
    }

    fn methods(lines: &[Value]) -> Vec<&str> {
        (lines.iter())
            .map(|line| line["method"].as_str().unwrap_or_default())
            .collect()
    }

    #[test]
    fn a_reply_goes_on_with_the_kept_thread_and_starts_none() {
        use super::super::kept::{self, Id, Keep};
        use super::super::runner::Out;
        let (launch, id) = (launch(), Id::new());
        let initialized =
            json!({ "id": 1, "result": { "userAgent": "ilo/0.172.0 (Mac OS 26.1.0; arm64)" } });

        let new = super::State::kept(&Keep::New(id.clone()));
        let lines = sent(|stdin| {
            super::begin(stdin, &new, "Find flights to Porto", &[]).unwrap();
            super::read(&initialized, &new, stdin, &launch);
        });
        assert_eq!(
            methods(&lines),
            ["initialize", "initialized", "thread/start"]
        );
        assert_eq!(lines[2]["params"]["ephemeral"], false, "Codex keeps it");
        assert_eq!(lines[2]["params"]["cwd"], "/tmp/Kept tasks/made-up");

        let unkept = super::State::kept(&Keep::Nothing);
        let lines = sent(|stdin| {
            super::begin(stdin, &unkept, "Find flights to Porto", &[]).unwrap();
            super::read(&initialized, &unkept, stdin, &launch);
        });
        assert_eq!(lines[2]["method"], "thread/start");
        assert_eq!(
            lines[2]["params"]["ephemeral"], true,
            "Codex keeps none of it"
        );

        let reply = super::State::kept(&Keep::Resume(id));
        let mut outs = Vec::new();
        let lines = sent(|stdin| {
            super::begin(stdin, &reply, "And back on Sunday?", &[]).unwrap();
            outs.extend(super::read(&initialized, &reply, stdin, &launch));
            let listed = json!({ "id": super::LIST, "result": { "data": [{ "id": "thread-1" }] } });
            outs.extend(super::read(&listed, &reply, stdin, &launch));
            let resumed = json!({ "id": super::THREAD, "result": {
                "thread": { "id": "thread-1" },
                "activePermissionProfile": { "id": reply.profile() },
            } });
            outs.extend(super::read(&resumed, &reply, stdin, &launch));
        });
        assert_eq!(outs, vec![]);
        assert_eq!(
            methods(&lines),
            [
                "initialize",
                "initialized",
                "thread/list",
                "thread/resume",
                "turn/start"
            ],
            "the reply goes on with the thread and starts none"
        );
        assert_eq!(lines[2]["params"]["cwd"], "/tmp/Kept tasks/made-up");
        let resume = &lines[3]["params"];
        assert_eq!(resume["threadId"], "thread-1");
        assert_eq!(resume["cwd"], "/tmp/Kept tasks/made-up");
        assert_eq!(resume["permissions"], json!(reply.profile()));
        assert_eq!(resume["developerInstructions"], "Work in the browser.");
        assert_eq!(resume["approvalPolicy"], "never");
        assert_eq!(lines[4]["params"]["threadId"], "thread-1");
        assert_eq!(
            lines[4]["params"]["input"][0]["text"],
            "And back on Sunday?"
        );

        let gone = super::State::kept(&Keep::Resume(Id::new()));
        let mut outs = Vec::new();
        let lines = sent(|stdin| {
            super::begin(stdin, &gone, "Still there?", &[]).unwrap();
            outs.extend(super::read(&initialized, &gone, stdin, &launch));
            let listed = json!({ "id": super::LIST, "result": { "data": [] } });
            outs.extend(super::read(&listed, &gone, stdin, &launch));
        });
        assert!(
            matches!(&outs[..], [Out::Gone(said)] if kept::gone(said)),
            "{outs:?}"
        );
        assert_eq!(
            methods(&lines),
            ["initialize", "initialized", "thread/list"]
        );
    }
}

#[cfg(test)]
mod home_tests {
    #[test]
    fn codex_has_a_home_beside_the_agents_settings_file() {
        let profile =
            std::env::temp_dir().join(format!("ilo-codex-home-in-{}", std::process::id()));
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(profile.join("Agents"), "the Agents' settings").unwrap();
        let home = super::home_in(&profile);
        let made = std::fs::create_dir_all(&home);
        _ = std::fs::remove_dir_all(&profile);
        made.unwrap();
        assert!(home.starts_with(&profile));
        assert!(!home.starts_with(profile.join("Agents")));
    }
}
