use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const PROGRAM: &str = "open-page";
const PIPE: &str = "page";

const SCRIPT: &str = "#!/bin/sh\n\
[ \"$#\" = 1 ] && [ -n \"$1\" ] || exit 64\n\
case \"$1\" in *'\n'*) exit 65 ;; esac\n\
printf '%s\\n' \"$1\" > \"${0%/*}/page\"\n";

const PAGE_MAX: usize = 8192;

const HOSTS: [&str; 2] = ["claude.com", "platform.claude.com"];

pub(super) struct Opener {
    program: PathBuf,
    pipe: File,
}

impl Opener {
    pub(super) fn make(folder: &Path) -> io::Result<(Opener, File)> {
        let pipe = folder.join(PIPE);
        let named = std::ffi::CString::new(pipe.as_os_str().as_encoded_bytes())?;
        // SAFETY: a path the call reads and nothing else.
        if unsafe { libc::mkfifo(named.as_ptr(), 0o600) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let program = folder.join(PROGRAM);
        let mut script = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o700)
            .open(&program)?;
        script.write_all(SCRIPT.as_bytes())?;
        drop(script);
        let pipe = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&pipe)?;
        let read = pipe.try_clone()?;
        Ok((Opener { program, pipe }, read))
    }

    pub(super) fn program(&self) -> &Path {
        &self.program
    }

    pub(super) fn close(&self) {
        _ = (&self.pipe).write_all(b"\n");
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Waited {
    Page(String),
    Closed,
    Nothing,
}

pub(super) fn wait(mut pipe: File, wait: Duration) -> Waited {
    let deadline = Instant::now() + wait;
    let mut line = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let mut ready = libc::pollfd {
            fd: pipe.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let millis = left.as_millis().min(i32::MAX as u128) as i32;
        // SAFETY: one pollfd, which the call writes.
        let polled = unsafe { libc::poll(&mut ready, 1, millis) };
        if polled < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        }
        if polled <= 0 {
            return Waited::Nothing;
        }
        let mut read = [0u8; 1024];
        let got = match pipe.read(&mut read) {
            Ok(0) | Err(_) => return Waited::Nothing,
            Ok(got) => got,
        };
        line.extend_from_slice(&read[..got]);
        if let Some(end) = line.iter().position(|byte| *byte == b'\n') {
            line.truncate(end);
            return match String::from_utf8(line) {
                Ok(line) if line.is_empty() => Waited::Closed,
                Ok(line) => Waited::Page(line),
                Err(_) => Waited::Nothing,
            };
        }
        if line.len() > PAGE_MAX {
            return Waited::Nothing;
        }
    }
}

pub(super) fn page(line: &str) -> bool {
    let Ok(url) = url::Url::parse(line) else {
        return false;
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.host_str().is_some_and(|host| HOSTS.contains(&host))
}

#[cfg(test)]
mod tests;
