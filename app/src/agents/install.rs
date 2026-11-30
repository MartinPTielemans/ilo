use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use futures::channel::mpsc::UnboundedSender;

use super::runner::Cli;
use super::sign_in::{Ended, Session};
use crate::child::command;

pub const CLAUDE_SH: &str = "https://claude.ai/install.sh";
pub const CLAUDE_PS1: &str = "https://claude.ai/install.ps1";

pub const OFFLINE: &str = "You're offline.";

const CURL_OFFLINE: &[i32] = &[6, 7];

impl Cli {
    pub fn installs(self) -> bool {
        matches!(self, Cli::Claude)
    }

    pub fn uninstall_page(self) -> Option<&'static str> {
        match self {
            Cli::Claude => Some("https://code.claude.com/docs/en/setup#uninstall-claude-code"),
            Cli::Codex => None,
        }
    }
}

pub(super) struct Step {
    pub command: Command,
    pub offline: &'static [i32],
}

pub(super) fn steps(cli: Cli, folder: &Path) -> Option<Vec<Step>> {
    if !cli.installs() {
        return None;
    }
    let (url, file) = match cfg!(windows) {
        true => (CLAUDE_PS1, folder.join("install.ps1")),
        false => (CLAUDE_SH, folder.join("install.sh")),
    };
    let mut fetch = command("curl");
    fetch
        .args(["-fsSL", "--proto", "=https", "-o"])
        .arg(&file)
        .arg(url);
    let run = match cfg!(windows) {
        true => {
            let mut run = command("powershell");
            run.args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ]);
            run.arg(&file);
            run
        }
        false => {
            let mut run = command("bash");
            run.arg(&file);
            run
        }
    };
    Some(vec![
        Step {
            command: fetch,
            offline: CURL_OFFLINE,
        },
        Step {
            command: run,
            offline: &[],
        },
    ])
}

pub fn start(cli: Cli, ended: UnboundedSender<Ended>) -> std::io::Result<Box<dyn Session>> {
    let folder = folder_in(&std::env::temp_dir(), cli)?;
    let Some(steps) = steps(cli, &folder) else {
        _ = std::fs::remove_dir_all(&folder);
        return Err(std::io::ErrorKind::Unsupported.into());
    };
    Ok(Box::new(Install::run(steps, Some(folder), ended)))
}

fn folder_in(parent: &Path, cli: Cli) -> std::io::Result<PathBuf> {
    let mut made = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut made, 0o700);
    let name = |number: usize| format!("ilo-install-{}-{}-{number}", cli.id(), std::process::id());
    for number in 0..1000 {
        let folder = parent.join(name(number));
        match made.create(&folder) {
            Ok(()) => return Ok(folder),
            Err(taken) if taken.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

pub(super) struct Install {
    running: Arc<Mutex<Option<u32>>>,
    cancelled: Arc<AtomicBool>,
}

impl Install {
    pub(super) fn run(
        steps: Vec<Step>,
        folder: Option<PathBuf>,
        ended: UnboundedSender<Ended>,
    ) -> Install {
        let running = Arc::new(Mutex::new(None));
        let cancelled = Arc::new(AtomicBool::new(false));
        std::thread::spawn({
            let (running, cancelled) = (running.clone(), cancelled.clone());
            move || {
                let end = run_steps(steps, &running, &cancelled);
                if let Some(folder) = folder {
                    _ = std::fs::remove_dir_all(folder);
                }
                _ = ended.unbounded_send(end);
            }
        });
        Install { running, cancelled }
    }

    fn end(&self) {
        let running = self.running.lock().unwrap();
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(pid) = *running {
            end_group(pid);
        }
    }
}

fn run_steps(steps: Vec<Step>, running: &Mutex<Option<u32>>, cancelled: &AtomicBool) -> Ended {
    for Step {
        mut command,
        offline,
    } in steps
    {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = {
            let mut running = running.lock().unwrap();
            if cancelled.load(Ordering::SeqCst) {
                return Ended::Cancelled;
            }
            match super::sign_in::spawn(&mut command) {
                Ok(child) => {
                    *running = Some(child.id());
                    child
                }
                Err(_) => return Ended::Failed(None),
            }
        };
        let status = child.wait();
        *running.lock().unwrap() = None;
        match status {
            _ if cancelled.load(Ordering::SeqCst) => return Ended::Cancelled,
            Ok(status) if status.success() => {}
            Ok(status) if status.code().is_some_and(|code| offline.contains(&code)) => {
                return Ended::Failed(Some(OFFLINE.into()));
            }
            _ => return Ended::Failed(None),
        }
    }
    Ended::Done
}

impl Session for Install {
    fn cancel(&mut self) {
        self.end();
    }
}

impl Drop for Install {
    fn drop(&mut self) {
        self.end();
    }
}

fn end_group(pid: u32) {
    #[cfg(unix)]
    unsafe {
        libc::kill(-(pid as libc::pid_t), libc::SIGTERM);
    }
    #[cfg(windows)]
    super::sign_in::end_process(pid);
}

#[cfg(test)]
mod tests;
