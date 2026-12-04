use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const FROM: &str = woven_core_ffi::CARRIED_FROM;

const LEFT_BEHIND: [&str; 4] = [
    "SingletonLock",
    "SingletonCookie",
    "SingletonSocket",
    "lockfile",
];

const KEPT: &str = "Crashpad";

const UNFINISHED: &str = ".carrying";

pub fn source() -> Option<PathBuf> {
    if let Some(from) = std::env::var_os("BROWSER_CARRY_FROM") {
        return Some(from.into());
    }
    let named = cfg!(feature = "prod") && !cfg!(feature = "rework") && env!("APP_NAME") != FROM;
    (named && std::env::var_os("BROWSER_PROFILE_DIR").is_none())
        .then(|| crate::profile_dir_named(FROM).into())
}

pub fn due(from: &Path, to: &Path) -> bool {
    from != to && unfinished(to) && from.is_dir()
}

fn unfinished(to: &Path) -> bool {
    match fs::read_dir(to) {
        Err(error) => error.kind() == io::ErrorKind::NotFound,
        Ok(mut entries) => {
            to.join(UNFINISHED).exists()
                || entries.all(|entry| entry.is_ok_and(|entry| entry.file_name() == KEPT))
        }
    }
}

#[cfg(unix)]
pub fn in_use(from: &Path) -> bool {
    let Ok(lock) = fs::read_link(from.join("SingletonLock")) else {
        return false;
    };
    let mut host = [0u8; 256];
    let named = unsafe { libc::gethostname(host.as_mut_ptr().cast(), host.len()) } == 0;
    let end = host
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(host.len());
    let host = String::from_utf8_lossy(&host[..end]);
    named
        && held(&lock.to_string_lossy(), &host, |pid| {
            let signalled = unsafe { libc::kill(pid, 0) };
            signalled == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
        })
}

#[cfg(windows)]
pub fn in_use(from: &Path) -> bool {
    crate::launch::exits_at_lock(from)
}

#[cfg(any(unix, test))]
fn held(lock: &str, host: &str, alive: impl Fn(i32) -> bool) -> bool {
    let Some((lock_host, pid)) = lock.rsplit_once('-') else {
        return false;
    };
    lock_host == host && pid.parse().is_ok_and(|pid: i32| pid > 0 && alive(pid))
}

pub fn carry(from: &Path, to: &Path) -> io::Result<()> {
    let landing = landing(to)?;
    if let Some(parent) = landing.parent() {
        fs::create_dir_all(parent)?;
    }
    remove(&landing)?;
    let carried = copy_folder(from, &landing)
        .and_then(|()| ask_agents_again(&landing))
        .and_then(|()| {
            fs::rename(&landing, to).or_else(|error| match to.is_dir() {
                true => move_into(&landing, to),
                false => Err(error),
            })
        });
    _ = remove(&landing);
    carried
}

fn landing(to: &Path) -> io::Result<PathBuf> {
    let name = to.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let mut landing = name.to_os_string();
    landing.push(UNFINISHED);
    Ok(to.with_file_name(landing))
}

fn move_into(landing: &Path, to: &Path) -> io::Result<()> {
    fs::write(to.join(UNFINISHED), "")?;
    for entry in fs::read_dir(to)? {
        let entry = entry?;
        if entry.file_name() != KEPT && entry.file_name() != UNFINISHED {
            remove(&entry.path())?;
        }
    }
    for entry in fs::read_dir(landing)? {
        let entry = entry?;
        if entry.file_name() != KEPT {
            fs::rename(entry.path(), to.join(entry.file_name()))?;
        }
    }
    fs::remove_file(to.join(UNFINISHED))
}

fn remove(path: &Path) -> io::Result<()> {
    let removed = match fs::symlink_metadata(path) {
        Ok(found) if found.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) => Err(error),
    };
    match removed {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (kind, name) = (entry.file_type()?, entry.file_name());
        let target = to.join(&name);
        if LEFT_BEHIND.iter().any(|left| name == *left) {
            continue;
        }
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
        } else if kind.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(fs::read_link(entry.path())?, &target)?;
        }
    }
    fs::set_permissions(to, fs::metadata(from)?.permissions())
}

fn ask_agents_again(profile: &Path) -> io::Result<()> {
    let file = profile.join(crate::agents::SAVED);
    let saved = match fs::read_to_string(&file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        saved => saved?,
    };
    match crate::agents::asked_again(&saved) {
        Some(asked) => crate::agents::clients::write_private(&file, asked.as_bytes()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Temp {
            let dir =
                std::env::temp_dir().join(format!("carry-over-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    fn ilo_profile(temp: &Temp) -> PathBuf {
        let ilo = temp.0.join("ilo");
        fs::create_dir_all(ilo.join("Default")).unwrap();
        fs::write(ilo.join("Default/Cookies"), "cookies").unwrap();
        fs::write(ilo.join("Spaces.json"), r#"{"spaces":[]}"#).unwrap();
        ilo
    }

    fn listed(folder: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
        let mut all = Vec::new();
        let mut left = vec![folder.to_path_buf()];
        while let Some(dir) = left.pop() {
            for entry in fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                let at = path.strip_prefix(folder).unwrap().to_path_buf();
                let kind = fs::symlink_metadata(&path).unwrap().file_type();
                if kind.is_dir() {
                    left.push(path);
                    all.push((at, None));
                } else {
                    all.push((at, fs::read(&path).ok()));
                }
            }
        }
        all.sort();
        all
    }

    #[test]
    fn a_profile_is_carried_over_only_when_the_new_one_has_none_and_the_old_one_exists() {
        let temp = Temp::new("due");
        let (ilo, woven) = (temp.0.join("ilo"), temp.0.join("new"));
        assert!(
            !due(&ilo, &woven),
            "carried over from a profile that isn't there"
        );
        fs::create_dir(&ilo).unwrap();
        assert!(due(&ilo, &woven));
        assert!(!due(&ilo, &ilo), "carried a profile over onto itself");
        fs::create_dir_all(woven.join(KEPT)).unwrap();
        assert!(
            due(&ilo, &woven),
            "Crashpad's folder alone kept it from carrying over"
        );
        fs::write(woven.join("Local State"), "{}").unwrap();
        assert!(
            !due(&ilo, &woven),
            "carried over onto a profile the app already has"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_profile_folder_it_cant_read_isnt_taken_for_none() {
        use std::os::unix::fs::PermissionsExt;
        let temp = Temp::new("unreadable");
        let (ilo, woven) = (ilo_profile(&temp), temp.0.join("new"));
        fs::create_dir(&woven).unwrap();
        fs::set_permissions(&woven, fs::Permissions::from_mode(0o000)).unwrap();
        let unreadable = fs::read_dir(&woven).is_err();
        let carries = due(&ilo, &woven);
        fs::set_permissions(&woven, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            !unreadable || !carries,
            "carried over onto a folder it can't read"
        );
    }

    #[test]
    fn a_profile_whose_folder_crashpad_made_first_is_carried_in_beside_it() {
        let temp = Temp::new("crashpad");
        let ilo = ilo_profile(&temp);
        fs::create_dir(ilo.join(KEPT)).unwrap();
        fs::write(ilo.join(KEPT).join("old.dmp"), "ilo's").unwrap();
        let woven = temp.0.join("new").join("User Data");
        fs::create_dir_all(woven.join(KEPT)).unwrap();
        fs::write(woven.join(KEPT).join("settings.dat"), "the app's").unwrap();

        carry(&ilo, &woven).unwrap();

        assert_eq!(fs::read(woven.join("Default/Cookies")).unwrap(), b"cookies");
        assert!(woven.join("Spaces.json").exists());
        assert_eq!(
            fs::read(woven.join(KEPT).join("settings.dat")).unwrap(),
            b"the app's"
        );
        assert!(
            !woven.join(KEPT).join("old.dmp").exists(),
            "ilo's crash reports took Crashpad's place"
        );
        assert!(
            !woven.join(UNFINISHED).exists(),
            "the carry-over left its mark"
        );
        assert!(!due(&ilo, &woven), "the carry-over would run again");
    }

    #[test]
    fn a_carry_over_cut_short_beside_crashpad_runs_again_from_the_start() {
        let temp = Temp::new("cut-short");
        let ilo = ilo_profile(&temp);
        let woven = temp.0.join("new");
        fs::create_dir_all(woven.join(KEPT)).unwrap();
        fs::create_dir_all(woven.join("Default")).unwrap();
        fs::write(woven.join("Default/half"), "").unwrap();
        fs::write(woven.join(UNFINISHED), "").unwrap();
        assert!(due(&ilo, &woven), "a carry-over cut short won't run again");

        carry(&ilo, &woven).unwrap();

        assert!(!woven.join("Default/half").exists(), "the half move stayed");
        assert!(woven.join("Default/Cookies").exists());
        assert!(!due(&ilo, &woven));
    }

    #[cfg(unix)]
    #[test]
    fn a_profile_locked_by_a_running_process_here_is_in_use() {
        let temp = Temp::new("in-use");
        let ilo = ilo_profile(&temp);
        assert!(!in_use(&ilo), "a profile with no lock is in use");
        let mut host = [0u8; 256];
        unsafe { libc::gethostname(host.as_mut_ptr().cast(), host.len()) };
        let end = host.iter().position(|&byte| byte == 0).unwrap();
        let host = String::from_utf8_lossy(&host[..end]).into_owned();
        let lock = format!("{host}-{}", std::process::id());
        std::os::unix::fs::symlink(&lock, ilo.join("SingletonLock")).unwrap();
        assert!(in_use(&ilo), "a profile this process holds isn't in use");
    }

    #[test]
    fn ilo_is_open_while_its_lock_names_this_computer_and_a_live_process() {
        let alive = |pid| pid == 42;
        assert!(held("mac-42", "mac", alive));
        assert!(held("my-mac-42", "my-mac", alive));
        assert!(
            !held("mac-43", "mac", alive),
            "a lock left by a process that ended"
        );
        assert!(
            !held("other-42", "mac", alive),
            "a lock from another computer"
        );
        assert!(!held("mac", "mac", alive));
        assert!(!held("mac--1", "mac", |_| true));
    }

    #[test]
    fn the_carried_profile_holds_what_ilos_did_and_ilos_is_left_as_it_was() {
        let temp = Temp::new("copies");
        let ilo = ilo_profile(&temp);
        let woven = temp.0.join("new");
        let before = listed(&ilo);

        carry(&ilo, &woven).unwrap();

        assert_eq!(listed(&woven), before);
        assert_eq!(listed(&ilo), before, "ilo's profile changed");
        assert!(!due(&ilo, &woven), "the carry-over would run again");
        assert!(
            !temp.0.join("new.carrying").exists(),
            "the landing folder was left"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_lock_and_sockets_of_ilos_profile_stay_behind_and_its_privacy_comes_along() {
        use std::os::unix::fs::PermissionsExt;
        let temp = Temp::new("lock");
        let ilo = ilo_profile(&temp);
        fs::set_permissions(&ilo, fs::Permissions::from_mode(0o700)).unwrap();
        std::os::unix::fs::symlink("host-123", ilo.join("SingletonLock")).unwrap();
        std::os::unix::fs::symlink("Default", ilo.join("Linked")).unwrap();
        let _socket = std::os::unix::net::UnixListener::bind(ilo.join("Agents.sock")).unwrap();
        let woven = temp.0.join("new");

        carry(&ilo, &woven).unwrap();

        assert!(fs::symlink_metadata(woven.join("SingletonLock")).is_err());
        assert!(fs::symlink_metadata(woven.join("Agents.sock")).is_err());
        assert_eq!(
            fs::read_link(woven.join("Linked")).unwrap(),
            Path::new("Default")
        );
        let mode = fs::metadata(&woven).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "the carried profile is open to others");
    }

    #[test]
    fn a_carry_over_that_fails_leaves_no_profile_and_can_run_again() {
        let temp = Temp::new("fails");
        let ilo = ilo_profile(&temp);
        let woven = temp.0.join("new");
        fs::create_dir(temp.0.join("new.carrying")).unwrap();
        fs::write(temp.0.join("new.carrying/half"), "").unwrap();
        fs::create_dir(ilo.join("Unreadable")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let blocked = fs::Permissions::from_mode(0o000);
            fs::set_permissions(ilo.join("Unreadable"), blocked).unwrap();
            if fs::read_dir(ilo.join("Unreadable")).is_err() {
                assert!(carry(&ilo, &woven).is_err());
                assert!(!woven.exists(), "a failed carry-over left a profile");
                assert!(
                    !temp.0.join("new.carrying").exists(),
                    "it left its half copy"
                );
                assert!(due(&ilo, &woven), "a failed carry-over won't run again");
            }
            let open = fs::Permissions::from_mode(0o700);
            fs::set_permissions(ilo.join("Unreadable"), open).unwrap();
        }
        carry(&ilo, &woven).unwrap();
        assert!(
            !woven.join("half").exists(),
            "an earlier half copy came along"
        );
        assert!(woven.join("Default/Cookies").exists());
    }

    #[test]
    fn the_new_profiles_parent_is_made_as_windows_profiles_sit_in_user_data() {
        let temp = Temp::new("parent");
        let ilo = ilo_profile(&temp);
        let woven = temp.0.join("new").join("User Data");
        carry(&ilo, &woven).unwrap();
        assert!(woven.join("Default/Cookies").exists());
    }

    #[test]
    fn agents_connected_in_ilo_are_asked_to_connect_again_to_woven() {
        let temp = Temp::new("agents");
        let ilo = ilo_profile(&temp);
        let saved = serde_json::json!({
            "agents": [{ "client": "codex", "token": "t", "name": crate::product::PRODUCT }],
            "grants": { "codex": { "example.com": "always" } },
        });
        fs::write(ilo.join(crate::agents::SAVED), saved.to_string()).unwrap();
        let woven = temp.0.join("new");

        carry(&ilo, &woven).unwrap();

        let carried = fs::read_to_string(woven.join(crate::agents::SAVED)).unwrap();
        let carried: serde_json::Value = serde_json::from_str(&carried).unwrap();
        assert_eq!(
            carried["agents"],
            serde_json::json!([{ "client": "codex", "token": "t" }])
        );
        assert_eq!(carried["grants"], saved["grants"]);
        let kept = fs::read_to_string(ilo.join(crate::agents::SAVED)).unwrap();
        assert_eq!(kept, saved.to_string(), "the old profile's agents changed");
    }

    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1024))]

        #[test]
        fn a_lock_is_held_only_by_this_computer_and_a_live_process(
            host in prop_oneof!["[a-zA-Z0-9.-]{0,20}", any::<String>()],
            other in prop_oneof!["[a-zA-Z0-9.-]{0,20}", any::<String>()],
            pid in 1i32..=i32::MAX,
            lock in any::<String>(),
        ) {
            let lock_of = format!("{host}-{pid}");
            prop_assert!(held(&lock_of, &host, |each| each == pid));
            prop_assert!(!held(&lock_of, &host, |_| false));
            prop_assert_eq!(held(&lock_of, &other, |_| true), other == host);
            if held(&lock, &host, |_| true) {
                let (named, number) = lock.rsplit_once('-').unwrap();
                prop_assert_eq!(named, host.as_str());
                prop_assert!(number.parse::<i32>().is_ok_and(|number| number > 0));
            }
            let (zero, negative) = (format!("{host}-0"), format!("{host}--{pid}"));
            prop_assert!(!held(&zero, &host, |_| true));
            prop_assert!(!held(&negative, &host, |_| true));
        }

        #[test]
        fn the_landing_is_beside_the_profile_and_never_it(
            parts in prop::collection::vec("[A-Za-z0-9 ._-]{1,12}", 1..5),
        ) {
            prop_assume!(parts.iter().all(|part| {
                let trimmed = part.trim();
                !trimmed.is_empty() && trimmed != "." && trimmed != ".."
            }));
            let mut to = std::env::temp_dir();
            for part in parts {
                to.push(part);
            }
            let landing = landing(&to).unwrap();
            prop_assert_eq!(landing.parent(), to.parent());
            prop_assert_ne!(&landing, &to);
            let mut name = to.file_name().unwrap().to_os_string();
            name.push(UNFINISHED);
            prop_assert_eq!(landing.file_name(), Some(name.as_os_str()));
        }
    }
}
