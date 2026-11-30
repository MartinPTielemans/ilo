use std::path::PathBuf;
use std::time::Duration;

use super::*;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let folder = std::env::temp_dir().join(format!("ilo-opener-{}-{name}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open(opener: &Opener, args: &[&str]) -> Option<i32> {
    let status = crate::child::command("/bin/sh")
        .arg(opener.program())
        .args(args)
        .status()
        .unwrap();
    status.code()
}

const SHORT: Duration = Duration::from_millis(300);

const PAGE: &str = "https://claude.com/cai/oauth/authorize?code=true&client_id=made-up\
&redirect_uri=http%3A%2F%2Flocalhost%3A49999%2Fcallback&code_challenge=made-up-challenge\
&state=made-up-state";

#[test]
fn the_page_the_program_opens_comes_to_ilo_once_and_whole() {
    let folder = Folder::new("page");
    let (opener, pipe) = Opener::make(&folder.0).unwrap();
    assert_eq!(open(&opener, &[PAGE]), Some(0));
    assert_eq!(wait(pipe, SHORT), Waited::Page(PAGE.into()));
}

#[test]
fn the_opener_takes_one_address_on_one_line_and_nothing_else() {
    let folder = Folder::new("refused");
    let (opener, pipe) = Opener::make(&folder.0).unwrap();
    assert_eq!(open(&opener, &[]), Some(64));
    assert_eq!(open(&opener, &[""]), Some(64));
    assert_eq!(open(&opener, &[PAGE, PAGE]), Some(64));
    let two = "https://claude.com/a\nhttps://claude.com/b";
    assert_eq!(open(&opener, &[two]), Some(65));
    assert_eq!(wait(pipe, SHORT), Waited::Nothing);
}

#[test]
fn a_sign_in_that_ends_first_ends_the_wait() {
    let folder = Folder::new("closed");
    let (opener, pipe) = Opener::make(&folder.0).unwrap();
    let waiting = std::thread::spawn(move || wait(pipe, Duration::from_secs(30)));
    opener.close();
    assert_eq!(waiting.join().unwrap(), Waited::Closed);
}

#[test]
fn only_its_own_files_are_made_and_only_its_user_reads_them() {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    let folder = Folder::new("files");
    let (opener, _pipe) = Opener::make(&folder.0).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(&folder.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["open-page", "page"]);
    let pipe = std::fs::metadata(folder.0.join("page")).unwrap();
    assert!(pipe.file_type().is_fifo());
    assert_eq!(pipe.permissions().mode() & 0o777, 0o600);
    let program = std::fs::metadata(opener.program()).unwrap();
    assert_eq!(program.permissions().mode() & 0o777, 0o700);
    assert!(Opener::make(&folder.0).is_err());
}

#[test]
fn only_claudes_own_sign_in_pages_are_opened() {
    for page in [
        PAGE,
        "https://platform.claude.com/oauth/authorize?state=made-up",
    ] {
        assert!(super::page(page), "{page}");
    }
    for other in [
        "http://localhost:49999/callback?code=made-up-code&state=made-up",
        "http://claude.com/cai/oauth/authorize",
        "https://claude.com:8443/cai/oauth/authorize",
        "https://someone@claude.com/cai/oauth/authorize",
        "https://claude.com.example.test/cai/oauth/authorize",
        "https://example.test/?next=https://claude.com/",
        "file:///etc/passwd",
        "not an address",
        "",
    ] {
        assert!(!super::page(other), "{other}");
    }
}
