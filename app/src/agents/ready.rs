use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::child::command;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use std::time::Instant;

use serde_json::Value;

use super::runner::Cli;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Ready {
    #[default]
    Unknown,
    NotFound,
    NeedsUpdate,
    SignedOut,
    SignedIn,
}

impl Ready {
    fn id(self) -> &'static str {
        match self {
            Ready::Unknown => "unknown",
            Ready::NotFound => "not-found",
            Ready::NeedsUpdate => "needs-update",
            Ready::SignedOut => "signed-out",
            Ready::SignedIn => "signed-in",
        }
    }

    fn from_id(id: &str) -> Ready {
        match id {
            "not-found" => Ready::NotFound,
            "needs-update" => Ready::NeedsUpdate,
            "signed-out" => Ready::SignedOut,
            "signed-in" => Ready::SignedIn,
            _ => Ready::Unknown,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub ready: Ready,
    pub program: Option<PathBuf>,
    pub path: Option<String>,
    pub models: Option<Models>,
    pub plan: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Models {
    pub listed: Vec<(String, String)>,
    pub default: Option<String>,
    pub default_id: Option<String>,
    pub more: Vec<(String, String)>,
}

impl Found {
    pub fn saved(&self) -> Value {
        serde_json::json!({
            "ready": self.ready.id(),
            "program": self.program.as_ref().map(|program| program.to_string_lossy()),
            "path": self.path,
            "listed": self.models.as_ref().map(|models| serde_json::json!({
                "models": models.listed.iter().map(|(id, name)| [id, name]).collect::<Vec<_>>(),
                "default": models.default,
                "default_id": models.default_id,
                "more": models.more.iter().map(|(id, name)| [id, name]).collect::<Vec<_>>(),
            })),
        })
    }

    pub fn from_saved(saved: &Value) -> Found {
        Found {
            ready: Ready::from_id(
                saved
                    .get("ready")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ),
            program: saved
                .get("program")
                .and_then(Value::as_str)
                .map(PathBuf::from),
            path: saved.get("path").and_then(Value::as_str).map(String::from),
            models: Models::from_saved(saved),
            plan: None,
        }
    }
}

impl Models {
    fn from_saved(saved: &Value) -> Option<Models> {
        let pairs = |list: &Value| -> Vec<(String, String)> {
            (list.as_array().into_iter().flatten())
                .filter_map(|model| {
                    let id = model.get(0)?.as_str()?;
                    let name = model.get(1)?.as_str()?;
                    Some((id.to_string(), name.to_string()))
                })
                .collect()
        };
        if let Some(listed) = saved.get("listed").filter(|listed| listed.is_object()) {
            return Some(Models {
                listed: pairs(listed.get("models").unwrap_or(&Value::Null)),
                default: (listed.get("default").and_then(Value::as_str)).map(String::from),
                default_id: (listed.get("default_id").and_then(Value::as_str)).map(String::from),
                more: pairs(listed.get("more").unwrap_or(&Value::Null)),
            });
        }
        let listed = pairs(saved.get("models")?);
        (!listed.is_empty()).then_some(Models {
            listed,
            ..Models::default()
        })
    }
}

pub fn look(cli: Cli) -> Found {
    let (found, path) = locate(cli);
    let Some(program) = found else {
        log!("browser: task agent {} is NotFound", cli.id());
        return Found {
            ready: Ready::NotFound,
            program: None,
            path,
            ..Default::default()
        };
    };
    let (ready, plan, models) = match cli {
        Cli::Claude => {
            let mut command = command(&program);
            command.args(["auth", "status", "--json"]);
            if let Some(path) = &path {
                command.env("PATH", path);
            }
            if Cli::Claude.signs_in_boxed() {
                command.envs(super::wall::claude_sets());
            }
            match command.stdin(Stdio::null()).stderr(Stdio::null()).output() {
                Err(error) => {
                    log!("browser: {} couldn't run: {error}", cli.id());
                    (Ready::NotFound, None, None)
                }
                Ok(output) if claude_signed_in(&String::from_utf8_lossy(&output.stdout)) => {
                    let kept = super::sign_in::box_file(Cli::Claude);
                    (claude_signed_in_here(kept.as_deref()), None, None)
                }
                Ok(_) => (Ready::SignedOut, None, None),
            }
        }
        Cli::Codex => codex_look(&program, path.as_deref()),
    };
    log!(
        "browser: task agent {} is {ready:?} at {}",
        cli.id(),
        program.display()
    );
    let models = match (cli, ready) {
        (Cli::Claude, Ready::SignedIn) => match boxed_models(&program, path.as_deref()) {
            Ok(models) => Some(models),
            Err(why) => {
                log!("browser: task agent {} lists no models: {why}", cli.id());
                None
            }
        },
        (Cli::Codex, _) => models,
        _ => None,
    };
    if let Some(models) = &models {
        log!(
            "browser: task agent {} lists {} models",
            cli.id(),
            models.listed.len()
        );
    }
    Found {
        ready,
        program: Some(program),
        path,
        models,
        plan,
    }
}

#[cfg(not(windows))]
fn locate(cli: Cli) -> (Option<PathBuf>, Option<String>) {
    let path = login_path().clone();
    let search = path
        .clone()
        .or_else(|| std::env::var("PATH").ok())
        .unwrap_or_default();
    let installed = || installed_at(cli, &super::clients::home());
    (find(cli.program(), &search).or_else(installed), path)
}

#[cfg(not(windows))]
fn installed_at(cli: Cli, home: &Path) -> Option<PathBuf> {
    let program = (cli.installs()).then(|| home.join(".local/bin").join(cli.program()))?;
    is_executable(&program).then_some(program)
}

#[cfg(windows)]
fn locate(cli: Cli) -> (Option<PathBuf>, Option<String>) {
    match super::clients::windows_find(cli.program()) {
        Some((program, path)) => (Some(program), Some(path)),
        None => (None, None),
    }
}

const LIST_WAIT: Duration = Duration::from_secs(10);

const CLAUDE_ASK: [&str; 13] = [
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--tools",
    "",
    "--strict-mcp-config",
    "--setting-sources",
    "",
    "--disable-slash-commands",
    "--no-session-persistence",
];

fn boxed_models(program: &Path, path: Option<&str>) -> Result<Models, &'static str> {
    use super::wall::{self, Runs};
    match wall::runs(Cli::Claude, wall::available()) {
        Runs::Unboxed => claude_models(program, path, None),
        Runs::Not => Err("it doesn't run here"),
        Runs::Boxed => {
            static ASKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let at = ASKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let name = format!("ilo-models-{}-{at}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            builder
                .create(&folder)
                .map_err(|_| "its folder wasn't made")?;
            let models = (wall::without_tools(Cli::Claude, program, &folder))
                .map_err(|_| "its box was refused")
                .and_then(|wall| claude_models(program, path, Some((&wall, &folder))));
            _ = std::fs::remove_dir_all(&folder);
            models
        }
    }
}

fn claude_models(
    program: &Path,
    path: Option<&str>,
    boxed: Option<(&super::wall::Wall, &Path)>,
) -> Result<Models, &'static str> {
    let wall = boxed.map(|(wall, _)| wall);
    let mut command = match boxed {
        Some((wall, folder)) => {
            let mut command = wall.command(program);
            command.current_dir(folder);
            command
        }
        None => command(program),
    };
    if let Some(wall) = wall {
        if let Some(tmp) = wall.tmp() {
            command.env(super::runner::CLAUDE_TMP, tmp);
        }
        if let Some(port) = wall.port() {
            let proxy = format!("http://127.0.0.1:{port}");
            command.envs(super::runner::PROXY.map(|name| (name, proxy.as_str())));
        }
        command.envs(super::runner::CLAUDE_WALLED.map(|name| (name, "1")));
        command.envs(super::wall::claude_sets());
    }
    command
        .args(CLAUDE_ASK)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let (mut child, rising) = match wall {
        Some(wall) => wall
            .start(&mut command)
            .map_err(|_| "it didn't start in its box")?,
        None => (command.spawn().map_err(|_| "it didn't start")?, None),
    };
    if let Some(rising) = rising {
        let id = child.id();
        let inside = |()| wall.map_or(Ok(()), |wall| wall.control(id));
        if rising.risen().and_then(inside).is_err() {
            _ = child.kill();
            _ = child.wait();
            return Err("it ended before its box held it");
        }
    }
    let mut stdin = child.stdin.take().expect("piped");
    let lines = lines_of(child.stdout.take().expect("piped"));
    let ask = serde_json::json!({
        "type": "control_request",
        "request_id": "models",
        "request": { "subtype": "initialize" },
    });
    let asked = writeln!(stdin, "{ask}").is_ok();
    drop(stdin);
    let deadline = Instant::now() + LIST_WAIT;
    let models = match asked {
        false => Err("it ended before it was asked"),
        true => loop {
            let line = match lines.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            {
                Ok(line) => line,
                Err(RecvTimeoutError::Timeout) => break Err("it didn't answer in time"),
                Err(RecvTimeoutError::Disconnected) => break Err("it ended without answering"),
            };
            let Ok(message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if message
                .pointer("/response/request_id")
                .and_then(Value::as_str)
                == Some("models")
            {
                break claude_listed(&message).ok_or("its answer has no models");
            }
        },
    };
    _ = child.kill();
    _ = child.wait();
    models
}

pub fn claude_listed(answer: &Value) -> Option<Models> {
    fn id(model: &Value) -> Option<&str> {
        model.get("value").and_then(Value::as_str)
    }
    fn resolved(model: &Value) -> Option<&str> {
        model.get("resolvedModel").and_then(Value::as_str)
    }
    fn name(model: &Value) -> Option<String> {
        (resolved(model).and_then(claude_version_name))
            .or_else(|| model.get("displayName")?.as_str().map(String::from))
            .or_else(|| id(model).map(String::from))
    }
    let models = answer.pointer("/response/response/models")?.as_array()?;
    let (defaults, listed): (Vec<&Value>, Vec<&Value>) = models
        .iter()
        .partition(|model| id(model) == Some("default"));
    let default = (defaults.first().and_then(|model| resolved(model)))
        .and_then(|model| listed.iter().find(|each| resolved(each) == Some(model)));
    let default_id = default.and_then(|model| id(model)).map(String::from);
    let default = default.and_then(|model| name(model));
    let listed = (listed.into_iter())
        .filter_map(|model| Some((id(model)?.to_string(), name(model)?)))
        .collect();
    Some(Models {
        listed,
        default,
        default_id,
        more: Vec::new(),
    })
}

pub fn claude_version_name(resolved: &str) -> Option<String> {
    let mut parts = resolved.strip_prefix("claude-")?.split('-');
    let family = parts
        .next()
        .filter(|family| !family.is_empty() && family.chars().all(|c| c.is_ascii_lowercase()))?;
    let mut version: Vec<&str> = parts.collect();
    if version.last().is_some_and(|last| last.len() == 8) {
        version.pop();
    }
    let numbers =
        |part: &&str| (1..=2).contains(&part.len()) && part.chars().all(|c| c.is_ascii_digit());
    if version.is_empty() || !version.iter().all(numbers) {
        return None;
    }
    let mut name = family.to_string();
    name[..1].make_ascii_uppercase();
    Some(format!("{name} {}", version.join(".")))
}

fn lines_of(output: impl std::io::Read + Send + 'static) -> mpsc::Receiver<String> {
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    lines
}

fn codex_look(program: &Path, path: Option<&str>) -> (Ready, Option<String>, Option<Models>) {
    let mut version = command(program);
    version.arg("--version");
    if let Some(path) = path {
        version.env("PATH", path);
    }
    match version.stdin(Stdio::null()).stderr(Stdio::null()).output() {
        Err(error) => {
            log!("browser: codex couldn't run: {error}");
            return (Ready::NotFound, None, None);
        }
        Ok(output) if !super::codex::fits_version(&String::from_utf8_lossy(&output.stdout)) => {
            return (Ready::NeedsUpdate, None, None);
        }
        Ok(_) => {}
    }
    let Ok(home) = super::codex::made_home() else {
        log!("browser: codex's home couldn't be made");
        return (Ready::SignedOut, None, None);
    };
    let mut command = command(program);
    command
        .arg("app-server")
        .env(super::codex::HOME_VAR, home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            log!("browser: codex couldn't run: {error}");
            return (Ready::NotFound, None, None);
        }
    };
    let mut stdin = child.stdin.take().expect("piped");
    let lines = lines_of(child.stdout.take().expect("piped"));
    let mut say = |message: Value| writeln!(stdin, "{message}").ok();
    let deadline = Instant::now() + LIST_WAIT;
    let (mut ready, mut plan) = (Ready::SignedOut, None);
    let models = (|| {
        say(serde_json::json!({
            "id": 1,
            "method": "initialize",
            "params": {
                "clientInfo": { "name": env!("APP_NAME").to_lowercase(), "title": env!("APP_NAME"), "version": env!("CARGO_PKG_VERSION") },
                "capabilities": { "experimentalApi": true },
            },
        }))?;
        loop {
            let line = lines
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .ok()?;
            let Ok(message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            match message.get("id").and_then(Value::as_u64) {
                Some(1) => {
                    say(serde_json::json!({ "method": "initialized" }))?;
                    say(serde_json::json!({ "id": 2, "method": "account/read", "params": {} }))?;
                }
                Some(2) => {
                    (ready, plan) = codex_account(&message);
                    if ready != Ready::SignedIn {
                        return None;
                    }
                    say(
                        serde_json::json!({ "id": 3, "method": "model/list", "params": { "limit": 100 } }),
                    )?;
                }
                Some(3) => return Some(codex_listed(&message)),
                _ => {}
            }
        }
    })();
    drop(stdin);
    _ = child.kill();
    _ = child.wait();
    (ready, plan, models)
}

pub fn codex_account(answer: &Value) -> (Ready, Option<String>) {
    let Some(result) = answer.get("result") else {
        return (Ready::SignedOut, None);
    };
    let account = result.get("account").filter(|account| account.is_object());
    let needs = (result.get("requiresOpenaiAuth").and_then(Value::as_bool)).unwrap_or(true);
    let ready = match account.is_some() || !needs {
        true => Ready::SignedIn,
        false => Ready::SignedOut,
    };
    let plan = (account.and_then(|account| account.get("planType")))
        .and_then(Value::as_str)
        .and_then(plan_name);
    (ready, plan)
}

pub fn plan_name(plan: &str) -> Option<String> {
    let name = match plan.to_ascii_lowercase().as_str() {
        "free" => "Free",
        "go" => "Go",
        "plus" => "Plus",
        "pro" => "Pro",
        "max" => "Max",
        "team" => "Team",
        "business" => "Business",
        "enterprise" => "Enterprise",
        "edu" => "Edu",
        _ => return None,
    };
    Some(name.to_string())
}

pub fn codex_listed(answer: &Value) -> Models {
    let listed = answer.pointer("/result/data").and_then(Value::as_array);
    let named = |model: &Value| {
        let id = model.get("id").or_else(|| model.get("model"))?.as_str()?;
        let name = model
            .get("displayName")
            .and_then(Value::as_str)
            .unwrap_or(id);
        Some((id.to_string(), name.to_string()))
    };
    let default = (listed.into_iter().flatten())
        .find(|model| model.get("isDefault").and_then(Value::as_bool) == Some(true))
        .and_then(named);
    let hidden = |model: &&Value| model.get("hidden").and_then(Value::as_bool) == Some(true);
    let (more, shown): (Vec<&Value>, Vec<&Value>) =
        (listed.into_iter().flatten()).partition(hidden);
    Models {
        listed: shown.into_iter().filter_map(named).collect(),
        default_id: default.as_ref().map(|(id, _)| id.clone()),
        default: default.map(|(_, name)| name),
        more: more.into_iter().filter_map(named).collect(),
    }
}

pub fn claude_signed_in_here(kept: Option<&Path>) -> Ready {
    let there = |file: &Path| std::fs::symlink_metadata(file).is_ok_and(|meta| meta.is_file());
    match kept {
        Some(file) if !there(file) => Ready::SignedOut,
        _ => Ready::SignedIn,
    }
}

pub fn claude_signed_in(said: &str) -> bool {
    let status: Value = serde_json::from_str(said.trim()).unwrap_or_default();
    status
        .get("loggedIn")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

pub fn find(program: &str, path: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .map(|dir| dir.join(program))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    metadata.is_file()
}

#[cfg(not(windows))]
fn login_path() -> &'static Option<String> {
    static PATH: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        let output = command(shell)
            .args(["-l", "-c", r#"printf "%s" "$PATH""#])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        (!path.is_empty()).then_some(path)
    })
}
