use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::SystemTime;

use super::{Wall, WallRefused};

#[cfg(target_os = "macos")]
#[path = "../../../../platform/mac/wall_watch.rs"]
mod watch;

#[cfg(test)]
mod tests;

pub const VERSION: u32 = 1;
pub const HANDOFF_MAX: usize = 16384;
pub const PARAMETERS_MAX: usize = 32;
pub const KEPT_MAX: usize = 64;

const NOT_THERE: &str = "the launcher isn't there";
const TOO_LONG: &str = "the rules don't fit what the launcher reads";
#[cfg(target_os = "macos")]
const NOT_GIVEN: &str = "the launcher couldn't be given its rules";
#[cfg(target_os = "macos")]
const NOT_WATCHED: &str = "the launcher couldn't be watched";
#[cfg(target_os = "macos")]
const CODES: [(i32, &str); 4] = [
    (112, "the launcher couldn't read its rules"),
    (
        113,
        "the launcher couldn't close the handles it was started with",
    ),
    (114, "the system refused the launcher's rules"),
    (115, "the launcher couldn't start the program"),
];
#[cfg(target_os = "macos")]
const ENDED: &str = "the launcher ended before the program started";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub text: String,
    pub params: Vec<(&'static str, PathBuf)>,
}

pub struct Launcher {
    program: PathBuf,
    handoff: Vec<u8>,
}

#[cfg(all(any(test, feature = "test-support"), unix, not(target_os = "macos")))]
impl Launcher {
    pub fn for_test(program: PathBuf) -> Launcher {
        Launcher {
            program,
            handoff: Vec::new(),
        }
    }
}

fn failed(sentence: &str) -> WallRefused {
    WallRefused::Failed(sentence.into())
}

#[cfg(all(any(test, feature = "test-support"), target_os = "macos"))]
pub(super) fn launcher() -> Option<PathBuf> {
    Some(PathBuf::from(env!("WALL_LAUNCHER")))
}

#[cfg(all(not(any(test, feature = "test-support")), target_os = "macos"))]
pub(super) fn launcher() -> Option<PathBuf> {
    Some(
        std::env::current_exe()
            .ok()?
            .parent()?
            .join("wall-launcher"),
    )
}

#[cfg(not(target_os = "macos"))]
pub(super) fn launcher() -> Option<PathBuf> {
    None
}

fn put_text(to: &mut Vec<u8>, text: &[u8]) -> Option<()> {
    if text.contains(&0) {
        return None;
    }
    to.extend((text.len() as u32).to_le_bytes());
    to.extend(text);
    to.push(0);
    Some(())
}

fn handoff(rules: &Rules, kept: &[&str]) -> Option<Vec<u8>> {
    if rules.params.len() > PARAMETERS_MAX || kept.len() > KEPT_MAX {
        return None;
    }
    let mut body = Vec::new();
    put_text(&mut body, rules.text.as_bytes())?;
    body.extend((rules.params.len() as u32).to_le_bytes());
    for (key, value) in &rules.params {
        put_text(&mut body, key.as_bytes())?;
        put_text(&mut body, value.as_os_str().as_encoded_bytes())?;
    }
    body.extend((kept.len() as u32).to_le_bytes());
    for (at, name) in kept.iter().enumerate() {
        if name.is_empty() || name.contains('=') || kept[..at].contains(name) {
            return None;
        }
        put_text(&mut body, name.as_bytes())?;
    }
    let mut whole = Vec::with_capacity(12 + body.len());
    whole.extend(b"ILOW");
    whole.extend(VERSION.to_le_bytes());
    whole.extend((body.len() as u32).to_le_bytes());
    whole.extend(body);
    (whole.len() <= HANDOFF_MAX).then_some(whole)
}

impl Wall {
    pub fn inside(rules: &Rules, kept: &[&str]) -> Result<Wall, WallRefused> {
        let handoff = handoff(rules, kept).ok_or_else(|| failed(TOO_LONG))?;
        let program = launcher()
            .filter(|launcher| launcher.is_file())
            .ok_or_else(|| failed(NOT_THERE))?;
        Ok(Wall {
            started: SystemTime::now(),
            launcher: Some(Launcher { program, handoff }),
            program: None,
            tmp: None,
            place: None,
            listener: None,
            project: None,
        })
    }

    pub fn starting(mut self, program: PathBuf) -> Wall {
        self.program = Some(program);
        self
    }

    pub fn command(&self, program: &Path) -> Command {
        match &self.launcher {
            None => crate::child::command(program),
            Some(launcher) => {
                let mut command = crate::child::command(&launcher.program);
                command.arg(self.program.as_deref().unwrap_or(program));
                #[cfg(unix)]
                std::os::unix::process::CommandExt::process_group(&mut command, 0);
                command
            }
        }
    }

    pub fn start(&self, command: &mut Command) -> io::Result<(Child, Option<Rising>)> {
        let mut child = command.spawn()?;
        let rising = (self.launcher.as_ref()).map(|launcher| give(&mut child, &launcher.handoff));
        Ok((child, rising))
    }
}

fn end(child: &mut Child, sentence: &str) -> Rising {
    _ = child.kill();
    _ = child.wait();
    Rising(State::Known(Err(failed(sentence))))
}

#[cfg(target_os = "macos")]
fn give(child: &mut Child, handoff: &[u8]) -> Rising {
    let watch = match watch::watch(child.id()) {
        Ok(Some(watch)) => watch,
        Ok(None) => {
            let code = child.wait().ok().and_then(|status| status.code());
            return Rising(State::Known(Err(ended(code))));
        }
        Err(_) => return end(child, NOT_WATCHED),
    };
    if !child
        .stdin
        .as_ref()
        .is_some_and(|input| hand(input, handoff))
    {
        return end(child, NOT_GIVEN);
    }
    Rising(State::Watched(watch))
}

#[cfg(not(target_os = "macos"))]
fn give(child: &mut Child, _handoff: &[u8]) -> Rising {
    end(child, NOT_THERE)
}

#[cfg(target_os = "macos")]
fn hand(input: &std::process::ChildStdin, handoff: &[u8]) -> bool {
    use std::os::fd::AsRawFd;
    let input = input.as_raw_fd();
    // SAFETY: calls on a descriptor the caller holds open, the write reading `handoff` alone.
    unsafe {
        let mode = libc::fcntl(input, libc::F_GETFL);
        if mode < 0 || libc::fcntl(input, libc::F_SETFL, mode | libc::O_NONBLOCK) < 0 {
            return false;
        }
        let wrote = libc::write(input, handoff.as_ptr().cast(), handoff.len());
        let restored = libc::fcntl(input, libc::F_SETFL, mode) == 0;
        restored && wrote == handoff.len() as isize
    }
}

#[cfg(target_os = "macos")]
fn ended(code: Option<i32>) -> WallRefused {
    let said = CODES.iter().find(|(each, _)| Some(*each) == code);
    failed(said.map_or(ENDED, |(_, sentence)| sentence))
}

pub struct Rising(State);

enum State {
    #[cfg(target_os = "macos")]
    Watched(watch::Watch),
    Known(Result<(), WallRefused>),
}

impl Rising {
    pub fn reaped(&self) -> bool {
        matches!(self.0, State::Known(Err(_)))
    }

    pub fn risen(self) -> Result<(), WallRefused> {
        match self.0 {
            State::Known(known) => known,
            #[cfg(target_os = "macos")]
            State::Watched(watch) => match watch.end() {
                Ok(watch::End::Exec) => Ok(()),
                Ok(watch::End::Exit(code)) => Err(ended(code)),
                Err(_) => Err(failed(NOT_WATCHED)),
            },
        }
    }
}
