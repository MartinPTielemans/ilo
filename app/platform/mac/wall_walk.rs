use std::ffi::{CStr, c_char, c_int, c_void};
use std::io;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

type Ask = unsafe extern "C" fn(libc::pid_t, *const c_char, c_int, ...) -> c_int;

const ALLOWED: c_int = 0;
const REFUSED: c_int = 1;
const GLOBAL_NAME: c_int = 2;

struct Check {
    ask: Ask,
    no_report: c_int,
}

fn find(call: &CStr, flag: &CStr) -> Option<Check> {
    // SAFETY: dlsym reads the two names, each ending in a zero byte, and answers null for a name
    // that isn't there.
    let (call, flag) = unsafe {
        (
            libc::dlsym(libc::RTLD_DEFAULT, call.as_ptr()),
            libc::dlsym(libc::RTLD_DEFAULT, flag.as_ptr()),
        )
    };
    if call.is_null() || flag.is_null() {
        return None;
    }
    // SAFETY: the names found are only ever the system's two: a C function of `Ask`'s shape, and
    // an int that is never written.
    unsafe {
        Some(Check {
            ask: std::mem::transmute::<*mut c_void, Ask>(call),
            no_report: *flag.cast::<c_int>(),
        })
    }
}

fn system() -> Option<&'static Check> {
    static FOUND: OnceLock<Option<Check>> = OnceLock::new();
    FOUND
        .get_or_init(|| find(c"sandbox_check", c"SANDBOX_CHECK_NO_REPORT"))
        .as_ref()
}

impl Check {
    fn walled(&self, pid: libc::pid_t) -> bool {
        // SAFETY: with no operation the call reads nothing past these three. It answers 1 for a
        // process that has rules.
        unsafe { (self.ask)(pid, null(), 0) == 1 }
    }

    fn lookup(&self, pid: libc::pid_t, name: &CStr) -> c_int {
        let filter = GLOBAL_NAME | self.no_report;
        // SAFETY: the operation and the name end in a zero byte, and the name is the one value
        // this filter reads.
        unsafe { (self.ask)(pid, c"mach-lookup".as_ptr(), filter, name.as_ptr()) }
    }
}

pub fn holds(pid: u32, mark: &CStr, control: &CStr) -> Option<bool> {
    holds_by(system(), pid, mark, control)
}

fn holds_by(check: Option<&Check>, pid: u32, mark: &CStr, control: &CStr) -> Option<bool> {
    let check = check?;
    let Ok(pid @ 1..) = libc::pid_t::try_from(pid) else {
        return Some(false);
    };
    Some(
        check.walled(pid)
            && check.lookup(pid, mark) == ALLOWED
            && check.lookup(pid, control) == REFUSED,
    )
}

pub fn pids() -> io::Result<Vec<u32>> {
    let mut list: Vec<libc::pid_t> = Vec::new();
    loop {
        // SAFETY: with no buffer nothing is written: the answer is how many ids a list needs
        // room for, which is some more than there are processes.
        let room = unsafe { libc::proc_listallpids(null_mut(), 0) };
        if room <= 0 {
            return Err(io::Error::last_os_error());
        }
        list.resize(room as usize, 0);
        let bytes = c_int::try_from(size_of_val(list.as_slice())).unwrap_or(c_int::MAX);
        // SAFETY: at most `bytes` are written, which is no more than `list` holds.
        let listed = unsafe { libc::proc_listallpids(list.as_mut_ptr().cast(), bytes) };
        if listed <= 0 {
            return Err(io::Error::last_os_error());
        }
        if (listed as usize) < list.len() {
            list.truncate(listed as usize);
            break;
        }
    }
    let pids = list.into_iter().filter(|pid| *pid > 0);
    Ok(pids.map(|pid| pid as u32).collect())
}

#[cfg(test)]
mod tests {
    use std::ffi::CString;
    use std::io::{BufRead, BufReader};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Stdio};

    use super::*;
    use crate::agents::wall::Wall;
    use crate::agents::wall::launch::Rules;

    const OPEN: &str = "(version 1)(allow default)";

    fn marked() -> String {
        format!(
            "{OPEN}(deny mach-lookup (global-name-prefix \"ilo.test.walk.\"))\
             (allow mach-lookup (global-name (param \"MARK\")))"
        )
    }

    fn name(of: &str) -> CString {
        CString::new(format!("ilo.test.walk.{}.{of}", std::process::id())).unwrap()
    }

    struct StandIn(Child);

    impl StandIn {
        fn inside(rules: &str, mark: &CStr) -> StandIn {
            let rules = Rules {
                text: rules.into(),
                params: vec![("MARK", PathBuf::from(mark.to_str().unwrap()))],
            };
            let wall = Wall::inside(&rules, &[]).unwrap();
            let mut command = wall.command(Path::new("/bin/sh"));
            command
                .args(["-c", "echo up; read line"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            let (mut child, rising) = wall.start(&mut command).unwrap();
            assert_eq!(rising.expect("a walled start").risen(), Ok(()));
            let mut said = String::new();
            let mut out = BufReader::new(child.stdout.take().unwrap());
            out.read_line(&mut said).unwrap();
            assert_eq!(said, "up\n");
            StandIn(child)
        }

        fn pid(&self) -> u32 {
            self.0.id()
        }
    }

    impl Drop for StandIn {
        fn drop(&mut self) {
            _ = self.0.kill();
            _ = self.0.wait();
        }
    }

    #[test]
    fn a_process_inside_the_marked_wall_holds_its_mark() {
        let (mark, control) = (name("held"), name("held-control"));
        let stand_in = StandIn::inside(&marked(), &mark);
        assert_eq!(holds(stand_in.pid(), &mark, &control), Some(true));
    }

    #[test]
    fn a_process_inside_another_wall_holds_its_own_mark_alone() {
        let (mark, other, control) = (name("one"), name("other"), name("one-control"));
        let stand_in = StandIn::inside(&marked(), &other);
        assert_eq!(holds(stand_in.pid(), &mark, &control), Some(false));
        assert_eq!(holds(stand_in.pid(), &other, &control), Some(true));
    }

    #[test]
    fn rules_that_allow_every_name_hold_no_mark() {
        let (mark, control) = (name("any"), name("any-control"));
        let stand_in = StandIn::inside(OPEN, &mark);
        let (check, pid) = (system().unwrap(), stand_in.pid() as libc::pid_t);
        assert!(check.walled(pid));
        assert_eq!(check.lookup(pid, &mark), ALLOWED);
        assert_eq!(holds(stand_in.pid(), &mark, &control), Some(false));
    }

    #[test]
    fn a_process_in_no_wall_and_one_that_is_gone_hold_no_mark() {
        let (mark, control) = (name("none"), name("none-control"));
        assert_eq!(holds(std::process::id(), &mark, &control), Some(false));
        let mut gone = crate::child::command("/usr/bin/true").spawn().unwrap();
        gone.wait().unwrap();
        assert!(system().unwrap().walled(gone.id() as libc::pid_t));
        assert_eq!(holds(gone.id(), &mark, &control), Some(false));
        for no_process in [0, u32::MAX] {
            assert_eq!(holds(no_process, &mark, &control), Some(false));
        }
    }

    #[test]
    fn a_system_without_the_call_or_its_flag_gives_no_answer() {
        let (call, flag) = (c"sandbox_check", c"SANDBOX_CHECK_NO_REPORT");
        let (mark, control) = (name("unasked"), name("unasked-control"));
        for (call, flag) in [(c"ilo_no_such_call", flag), (call, c"ILO_NO_SUCH_FLAG")] {
            let found = find(call, flag);
            assert!(found.is_none());
            let asked = holds_by(found.as_ref(), std::process::id(), &mark, &control);
            assert_eq!(asked, None);
        }
        assert!(find(call, flag).is_some());
    }

    #[test]
    fn the_list_has_this_process_and_one_it_started_and_no_zero() {
        let mark = name("listed");
        let stand_in = StandIn::inside(OPEN, &mark);
        let listed = pids().unwrap();
        assert!(listed.contains(&std::process::id()) && listed.contains(&stand_in.pid()));
        assert!(!listed.contains(&0));
    }
}
