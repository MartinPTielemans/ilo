use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc;

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use serde_json::{Value, json};

use super::*;

type Asked = mpsc::Receiver<(String, Value)>;

fn stand_in(
    version: &str,
    start: impl Fn(&Value) -> Value + Send + 'static,
    after: Vec<Value>,
) -> (Codex, Asked, UnboundedReceiver<Heard>) {
    let (to_codex_read, to_codex) = std::io::pipe().unwrap();
    let (from_codex, from_codex_write) = std::io::pipe().unwrap();
    let (asked_send, asked) = mpsc::channel();
    let agent = format!("codex_cli_rs/{version} (Made Up OS; x86_64) made-up-terminal");
    std::thread::spawn(move || {
        let mut out = from_codex_write;
        let mut answer = |message: Value| {
            _ = writeln!(out, "{message}");
        };
        for line in BufReader::new(to_codex_read).lines().map_while(Result::ok) {
            let message: Value = serde_json::from_str(&line).unwrap();
            let method = message["method"].as_str().unwrap_or_default().to_string();
            _ = asked_send.send((method.clone(), message["params"].clone()));
            match method.as_str() {
                "initialize" => {
                    answer(json!({ "id": message["id"], "result": { "userAgent": agent } }))
                }
                "account/login/start" => {
                    answer(json!({ "id": message["id"], "result": start(&message["params"]) }));
                    after.iter().cloned().for_each(&mut answer);
                }
                "account/login/cancel" => {
                    answer(json!({ "id": message["id"], "result": { "status": "canceled" } }))
                }
                _ => {}
            }
        }
    });
    let (heard_send, heard) = unbounded();
    let codex = Codex::over(from_codex, Box::new(to_codex), None, heard_send);
    (codex, asked, heard)
}

const PAGE: &str = "https://auth.example.test/oauth/authorize?state=made-up-state-0001";

fn started(_: &Value) -> Value {
    json!({ "type": "chatgpt", "loginId": "login-1", "authUrl": PAGE })
}

fn completed(login: &str, success: bool, error: Option<&str>) -> Value {
    json!({
        "method": "account/login/completed",
        "params": { "loginId": login, "success": success, "error": error },
    })
}

fn next(heard: &mut UnboundedReceiver<Heard>) -> Option<Heard> {
    futures::executor::block_on(heard.next())
}

fn asked_for(asked: &Asked, method: &str) -> Value {
    loop {
        let (each, params) = asked.recv().expect("the stand-in was asked for it");
        if each == method {
            return params;
        }
    }
}

#[test]
fn codex_signs_in_on_its_page_asked_to_end_on_openais() {
    let done = completed("login-1", true, None);
    let (_codex, asked, mut heard) = stand_in("0.150.1", started, vec![done]);
    let params = asked_for(&asked, "account/login/start");
    assert_eq!(params["type"], "chatgpt");
    assert_eq!(params["useHostedLoginSuccessPage"], true);
    assert_eq!(params["appBrand"], "codex");
    assert_eq!(next(&mut heard), Some(Heard::Page(PAGE.into())));
    assert_eq!(next(&mut heard), Some(Heard::Ended(Ended::Done)));
}

#[test]
fn an_older_codex_signs_in_the_same_way() {
    let done = completed("login-1", true, None);
    let (_codex, _, mut heard) = stand_in("0.143.9", started, vec![done]);
    assert_eq!(next(&mut heard), Some(Heard::Page(PAGE.into())));
    assert_eq!(next(&mut heard), Some(Heard::Ended(Ended::Done)));
}

#[test]
fn another_sign_ins_end_is_not_this_ones() {
    let other = completed(
        "login-0",
        false,
        Some("Sign-in was replaced by a newer one"),
    );
    let done = completed("login-1", true, None);
    let (_codex, _, mut heard) = stand_in("0.150.1", started, vec![other, done]);
    assert!(matches!(next(&mut heard), Some(Heard::Page(_))));
    assert_eq!(next(&mut heard), Some(Heard::Ended(Ended::Done)));
}

#[test]
fn a_failed_sign_in_says_codexs_words_unless_they_might_hold_what_it_carries() {
    let failed = completed("login-1", false, Some("Your workspace doesn't allow Codex"));
    let (_codex, _, mut heard) = stand_in("0.150.1", started, vec![failed]);
    assert!(matches!(next(&mut heard), Some(Heard::Page(_))));
    let said = Some("Your workspace doesn't allow Codex".to_string());
    assert_eq!(next(&mut heard), Some(Heard::Ended(Ended::Failed(said))));

    let carrying = "Token exchange failed for code made-up-0f3c9a2b7d1e4f60a8b5c3d2e1f0a9b8";
    let failed = completed("login-1", false, Some(carrying));
    let (_codex, _, mut heard) = stand_in("0.150.1", started, vec![failed]);
    assert!(matches!(next(&mut heard), Some(Heard::Page(_))));
    assert_eq!(next(&mut heard), Some(Heard::Ended(Ended::Failed(None))));
}

#[test]
fn a_sign_in_page_that_isnt_https_ends_it() {
    for page in [
        "http://auth.example.test/oauth/authorize?state=made-up",
        "javascript:alert(1)",
        "file:///etc/hosts",
        "chrome://settings/",
        "not a page",
    ] {
        let start =
            move |_: &Value| json!({ "type": "chatgpt", "loginId": "login-1", "authUrl": page });
        let (_codex, _, mut heard) = stand_in("0.150.1", start, vec![]);
        assert_eq!(
            next(&mut heard),
            Some(Heard::Ended(Ended::Failed(None))),
            "{page}"
        );
    }
}

#[test]
fn a_refused_start_ends_the_sign_in() {
    let refuse = |_: &Value| Value::Null;
    let (_codex, _, mut heard) = stand_in("0.150.1", refuse, vec![]);
    assert_eq!(next(&mut heard), Some(Heard::Ended(Ended::Failed(None))));
}

#[test]
fn cancel_asks_codex_to_cancel_then_closes_it() {
    let (mut codex, asked, mut heard) = stand_in("0.150.1", started, vec![]);
    assert!(matches!(next(&mut heard), Some(Heard::Page(_))));
    codex.cancel();
    let params = asked_for(&asked, "account/login/cancel");
    assert_eq!(params, json!({ "loginId": "login-1" }));
    assert_eq!(next(&mut heard), Some(Heard::Ended(Ended::Cancelled)));
}

#[test]
fn a_sign_in_ends_with_its_session() {
    let (codex, asked, mut heard) = stand_in("0.150.1", started, vec![]);
    assert!(matches!(next(&mut heard), Some(Heard::Page(_))));
    drop(codex);
    asked_for(&asked, "account/login/cancel");
    assert_eq!(next(&mut heard), Some(Heard::Ended(Ended::Cancelled)));
}

#[test]
fn sign_out_asks_codex_to_log_out() {
    let answers = |error: Option<&str>| {
        let (to_codex_read, to_codex) = std::io::pipe().unwrap();
        let (from_codex, mut from_codex_write) = std::io::pipe().unwrap();
        let error = error.map(String::from);
        let server = std::thread::spawn(move || {
            let mut methods = Vec::new();
            for line in BufReader::new(to_codex_read).lines().map_while(Result::ok) {
                let message: Value = serde_json::from_str(&line).unwrap();
                let method = message["method"].as_str().unwrap_or_default().to_string();
                let answer = match (method.as_str(), &error) {
                    ("initialize", _) => json!({ "id": message["id"], "result": {} }),
                    ("account/logout", None) => json!({ "id": message["id"], "result": {} }),
                    ("account/logout", Some(error)) => {
                        json!({ "id": message["id"], "error": { "code": -32603, "message": error } })
                    }
                    _ => Value::Null,
                };
                methods.push(method);
                if !answer.is_null() {
                    _ = writeln!(from_codex_write, "{answer}");
                }
            }
            methods
        });
        let answer = log_out_over(from_codex, Box::new(to_codex));
        (answer, server.join().unwrap())
    };
    let (answer, methods) = answers(None);
    assert_eq!(answer, Ok(()));
    assert_eq!(methods, ["initialize", "initialized", "account/logout"]);
    let (answer, _) = answers(Some("Couldn't remove the saved sign-in"));
    assert_eq!(
        answer,
        Err(Some("Couldn't remove the saved sign-in".into()))
    );
}

#[test]
fn said_keeps_plain_words_and_drops_what_a_sign_in_carries() {
    assert_eq!(
        said("  Error: couldn't reach the sign-in service\r"),
        Some("Error: couldn't reach the sign-in service".into())
    );
    assert_eq!(
        said("Open https://auth.example.test/cb?code=made-up to finish"),
        None
    );
    assert_eq!(said("Go to www.example.test/device"), None);
    assert_eq!(
        said("Saved eyJhbGciOiJub25lIn0.eyJzdWIiOiJtYWRlLXVwIn0.c2ln"),
        None
    );
    assert_eq!(said("Paste this code where asked: K7Q2-9XZ4"), None);
    assert_eq!(said("Enter ABC123 to continue"), None);
    assert_eq!(
        said("Exited with status 1"),
        Some("Exited with status 1".into())
    );
    assert_eq!(said("   "), None);
    assert_eq!(
        said(&format!(
            "Couldn't log in: Couldn't save your login. Claude Code can't write to \
             /Users/someone/Library/Application Support/{}/Assistants/Claude (EPERM). Make \
             sure it's a folder you own and can write to, then log in again.",
            crate::product::PRODUCT
        )),
        Some("Couldn't log in: Couldn't save your login.".into())
    );
    assert_eq!(
        said("Signed in. Enter ABC123 to continue. Then come back."),
        Some("Signed in.".into())
    );
    let long = "the sign-in didn't finish ".repeat(10);
    let kept = said(&long).unwrap();
    assert!(kept.ends_with('…') && kept.chars().count() <= 161);
}

#[test]
fn the_look_reads_codexs_plan_but_never_its_email() {
    use crate::agents::ready::{Ready, codex_account};
    let answer = json!({ "id": 2, "result": {
        "account": { "type": "chatgpt", "email": "someone@example.test", "planType": "plus", "workspaceName": null },
        "requiresOpenaiAuth": true,
    }});
    let read = codex_account(&answer);
    assert_eq!(read, (Ready::SignedIn, Some("Plus".into())));
    assert!(!format!("{read:?}").contains("example.test"));
    let out = json!({ "id": 2, "result": { "account": null, "requiresOpenaiAuth": true } });
    assert_eq!(codex_account(&out), (Ready::SignedOut, None));
    let other = json!({ "id": 2, "result": { "account": null, "requiresOpenaiAuth": false } });
    assert_eq!(codex_account(&other), (Ready::SignedIn, None));
    let key = json!({ "id": 2, "result": { "account": { "type": "apiKey" }, "requiresOpenaiAuth": true } });
    assert_eq!(codex_account(&key), (Ready::SignedIn, None));
    let refused = json!({ "id": 2, "error": { "code": -32601, "message": "unknown method" } });
    assert_eq!(codex_account(&refused), (Ready::SignedOut, None));
}

#[test]
#[should_panic(expected = "a test may start only a stand-in")]
fn a_test_cant_start_a_program_outside_its_folder() {
    let (heard, _) = unbounded();
    let program = std::env::current_dir().unwrap().join("claude");
    _ = start(Cli::Claude, &program, None, Runs::Unboxed, heard);
}

#[test]
fn a_tab_is_quiet_while_it_shows_a_sign_in() {
    set_quiet(77_001, Some(sign_in_title(Cli::Claude)));
    assert!(quiet(77_001) && !quiet(77_002));
    assert_eq!(quiet_title(77_001).as_deref(), Some("Sign in to Claude"));
    assert_eq!(quiet_title(77_002), None);
    set_quiet(77_001, None);
    assert!(!quiet(77_001));
    assert_eq!(quiet_title(77_001), None);
}

#[cfg(unix)]
mod claude {
    use std::path::PathBuf;
    use std::process::Stdio;

    use super::*;

    fn stand_in(name: &str, script: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("ilo-sign-in-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("claude");
        let mut writer = crate::child::command("/bin/sh")
            .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
            .arg(&program)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = writer.stdin.take().unwrap();
        write!(input, "#!/bin/sh\n{script}\n").unwrap();
        drop(input);
        assert!(
            writer.wait().unwrap().success(),
            "the stand-in wasn't written"
        );
        program
    }

    fn ended(program: &std::path::Path) -> (Box<dyn Session>, Option<Heard>) {
        let (send, mut heard) = unbounded();
        let session = start(Cli::Claude, program, None, Runs::Unboxed, send).unwrap();
        let end = next(&mut heard);
        (session, end)
    }

    #[test]
    fn a_boxed_claudes_sign_in_lands_in_wovens_home_and_never_the_users() {
        use crate::agents::wall;
        let ours = wall::claude_home();
        assert_eq!(
            wall::cli_home(Cli::Claude),
            (ours.clone(), Some(ours.join(".claude.json")))
        );
        let user = std::env::temp_dir().join(format!("ilo-user-home-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&user);
        std::fs::create_dir_all(&user).unwrap();
        let program = stand_in(
            "home",
            r#"home="${CLAUDE_CONFIG_DIR:-$HOME/.claude}"
               mkdir -p "$home" && : > "$home/.credentials.json""#,
        );
        let ran = crate::child::command(&program)
            .env_remove("CLAUDE_CONFIG_DIR")
            .env("HOME", &user)
            .envs(wall::claude_sets())
            .status()
            .unwrap();
        assert!(ran.success());
        assert!(
            !user.join(".claude").exists(),
            "the user's ~/.claude gained its sign-in"
        );
        assert!(
            ours.join(".credentials.json").exists(),
            "the box's home has no sign-in"
        );
        _ = std::fs::remove_dir_all(&user);
        _ = std::fs::remove_dir_all(&ours);
    }

    #[test]
    fn a_boxed_claude_is_signed_in_only_while_its_boxs_file_is_there() {
        use crate::agents::ready::{Ready, claude_signed_in_here};
        let folder = std::env::temp_dir().join(format!("ilo-kept-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let kept = folder.join(".credentials.json");
        _ = std::fs::remove_file(&kept);
        assert_eq!(claude_signed_in_here(Some(&kept)), Ready::SignedOut);
        std::fs::write(&kept, "").unwrap();
        assert_eq!(claude_signed_in_here(Some(&kept)), Ready::SignedIn);
        assert_eq!(claude_signed_in_here(None), Ready::SignedIn);
        _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_boxed_sign_out_removes_its_file_and_runs_nothing() {
        let program = stand_in("logout", r#"touch "$0.ran""#);
        let ran = program.with_extension("ran");
        let kept = program.with_file_name(".credentials.json");
        std::fs::write(&kept, "").unwrap();
        assert_eq!(
            super::sign_out(Cli::Claude, &program, None, Some(&kept)),
            Ok(())
        );
        assert!(!kept.exists(), "the box's file is still there");
        assert!(!ran.exists(), "Sign Out ran the program");
        assert_eq!(
            super::sign_out(Cli::Claude, &program, None, Some(&kept)),
            Ok(())
        );
        assert_eq!(super::sign_out(Cli::Claude, &program, None, None), Ok(()));
        assert!(ran.exists(), "unboxed, Sign Out didn't run claude's own");
    }

    #[test]
    fn claude_signs_in_with_its_own_command_and_no_input() {
        let program = stand_in(
            "done",
            r#"[ "$1 $2" = "auth login" ] || exit 9
               read code && exit 8
               exit 0"#,
        );
        assert_eq!(ended(&program).1, Some(Heard::Ended(Ended::Done)));
    }

    #[test]
    fn claude_failing_says_its_last_line_unless_it_might_hold_a_code() {
        let program = stand_in(
            "words",
            "echo 'Opening the sign-in page' >&2; echo 'Login failed: the request timed out' >&2; exit 1",
        );
        let said = Some("Login failed: the request timed out".to_string());
        assert_eq!(ended(&program).1, Some(Heard::Ended(Ended::Failed(said))));
        let program = stand_in(
            "code",
            "echo 'Paste code here if prompted > made-up-code-7Q2X9' >&2; exit 1",
        );
        assert_eq!(ended(&program).1, Some(Heard::Ended(Ended::Failed(None))));
    }

    #[test]
    fn cancel_ends_claudes_sign_in() {
        let program = stand_in("wait", "exec tail -f /dev/null");
        let (send, mut heard) = unbounded();
        let mut session = start(Cli::Claude, &program, None, Runs::Unboxed, send).unwrap();
        session.cancel();
        assert_eq!(next(&mut heard), Some(Heard::Ended(Ended::Cancelled)));
    }

    #[test]
    fn a_codex_that_never_answers_its_sign_out_is_ended() {
        let program = stand_in("silent-codex", "exec sleep 60");
        let (done, ended) = mpsc::channel();
        std::thread::spawn(move || _ = done.send(sign_out(Cli::Codex, &program, None, None)));
        let answer = ended.recv_timeout(SIGN_OUT_MOST + std::time::Duration::from_secs(10));
        assert_eq!(answer, Ok(Err(None)), "the sign-out never ended");
    }

    #[test]
    fn sign_out_runs_claudes_own_command() {
        let program = stand_in("out", r#"[ "$1 $2" = "auth logout" ] || exit 9"#);
        assert_eq!(sign_out(Cli::Claude, &program, None, None), Ok(()));
        let program = stand_in("out-failed", "echo 'Not signed in' >&2; exit 1");
        let failed = Err(Some("Not signed in".to_string()));
        assert_eq!(sign_out(Cli::Claude, &program, None, None), failed);
    }
}

#[test]
fn a_row_says_its_state_and_offers_what_comes_next() {
    use crate::agents::ready::Ready;
    let row = |cli, ready, plan, row: Row| shown(cli, ready, plan, &row);
    let says = |line: &str, offer| Shown {
        line: line.into(),
        offer,
    };
    let codex = Cli::Codex;
    assert_eq!(
        row(codex, Ready::Unknown, None, Row::Idle),
        says("Checking…", Offer::Nothing)
    );
    assert_eq!(
        row(codex, Ready::NotFound, None, Row::Idle),
        says("Not installed", Offer::Get)
    );
    assert_eq!(
        row(codex, Ready::NeedsUpdate, None, Row::Idle),
        says("Needs an update", Offer::Update)
    );
    assert_eq!(Offer::Update.label(codex).as_deref(), Some("How to Update"));
    let out = row(codex, Ready::SignedOut, Some("Plus"), Row::Idle);
    assert_eq!(out, says("Not signed in", Offer::SignIn));
    let signing = row(codex, Ready::SignedOut, None, Row::SigningIn);
    assert_eq!(signing, says(super::CHATGPT_WAITING, Offer::Cancel));
    let signed = row(codex, Ready::SignedIn, Some("Plus"), Row::Idle);
    assert_eq!(signed, says("Signed in · Plus plan", Offer::SignedIn));
    let claude = row(Cli::Claude, Ready::SignedIn, None, Row::Idle);
    assert_eq!(claude, says("Signed in", Offer::SignedIn));
    let said = Row::Failed(Some("Your workspace doesn't allow Codex".into()));
    let failed = row(codex, Ready::SignedOut, None, said.clone());
    assert_eq!(
        failed,
        says("Your workspace doesn't allow Codex", Offer::TryAgain)
    );
    let failed = row(codex, Ready::SignedOut, None, Row::Failed(None));
    assert_eq!(failed, says("The sign-in didn't finish", Offer::TryAgain));
    let code = row(Cli::Claude, Ready::SignedOut, None, Row::Failed(None));
    assert_eq!(code.line, "Run claude auth login in a terminal");
    assert_eq!(&code.line[code.command().unwrap()], CLAUDE_SIGN_IN);
    assert_eq!(code.offer, Offer::TryAgain);
    let not_out = row(codex, Ready::SignedIn, None, Row::Failed(None));
    assert_eq!(not_out, says("Couldn't sign out", Offer::SignedIn));
    let out = row(codex, Ready::SignedIn, None, Row::SigningOut);
    assert_eq!(out, says("Signing out…", Offer::Nothing));
    let claude = Cli::Claude;
    let missing = row(claude, Ready::NotFound, None, Row::Idle);
    assert_eq!(
        missing,
        says("Installs Anthropic's Claude Code", Offer::Install)
    );
    assert_eq!(
        Offer::Install.label(claude).as_deref(),
        Some("Install and Sign In")
    );
    let installing = row(claude, Ready::NotFound, None, Row::Installing);
    assert_eq!(installing, says("Installing Claude Code", Offer::Cancel));
    let offline = Row::InstallFailed(Some(crate::agents::install::OFFLINE.into()));
    assert_eq!(
        row(claude, Ready::NotFound, None, offline),
        says("You're offline.", Offer::TryInstall)
    );
    let said = Row::InstallFailed(Some("a made-up reason".into()));
    assert_eq!(
        row(claude, Ready::NotFound, None, said),
        says(
            "Couldn't install Claude Code: a made-up reason.",
            Offer::TryInstall
        )
    );
    let failed = row(claude, Ready::NotFound, None, Row::InstallFailed(None));
    assert_eq!(
        failed,
        says("Couldn't install Claude Code.", Offer::TryInstall)
    );
    assert_eq!(
        Offer::TryInstall.label(claude).as_deref(),
        Some("Try Again")
    );
}
