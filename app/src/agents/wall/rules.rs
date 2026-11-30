use std::io;
use std::path::{Path, PathBuf};

use super::launch::{PARAMETERS_MAX, Rules};
use super::leftovers::{Mark, PREFIX};
use crate::agents::runner::Cli;

pub mod developer;
pub mod system;

pub const CLI_HOME: &str = "CLI_HOME";
pub const CLAUDE_CONFIG: &str = "CLAUDE_CONFIG";
pub const MARK: &str = "MARK";
pub const PROJECTS: &str = "PROJECTS";
pub const PROJECT: &str = "PROJECT";
pub(crate) const PROJECTS_NAME: &str = "projects";
pub(super) const SESSIONS_NAME: &str = "sessions";
pub const TASK_DIR: &str = "TASK_DIR";
pub const CONFIG: &str = "CONFIG";
pub const CONFIG_MD: &str = "CONFIG_MD";
pub const TMP: &str = "TMP";
pub const SOCKET: &str = "SOCKET";
pub const PROGRAM_DIR: &str = "PROGRAM_DIR";
pub const PROGRAM: &str = "PROGRAM";
pub const BRIDGE: &str = "BRIDGE";
pub const DEVELOPER: &str = "DEVELOPER";

pub const ABOVE: &str = "ABOVE";
pub const ABOVE_MAX: usize = 32 * 80;

const BASE: &str = include_str!("base.sb");

pub(crate) fn sign_in(cli: Cli) -> &'static [&'static str] {
    match cli {
        Cli::Codex => &["auth.json", "auth.lock", "auth.json.lock"],
        Cli::Claude => &[".credentials.json"],
    }
}

fn sign_in_temp(cli: Cli) -> Option<&'static str> {
    match cli {
        Cli::Codex => Some(".auth-"),
        Cli::Claude => Some(".credentials.json.tmp."),
    }
}

fn sign_in_lock(cli: Cli) -> Option<String> {
    let name = match cli {
        Cli::Codex => return None,
        Cli::Claude => ".storage-write.lock",
    };
    Some(format!("(literal {})", under_home(name)))
}

pub fn kept_out(cli: Cli) -> &'static [&'static str] {
    match cli {
        Cli::Codex => &[
            "config.toml",
            "managed_config.toml",
            "work.config.toml",
            ".env",
            "AGENTS.md",
            "rules/",
            "skills/",
            "prompts/",
            "plugins/",
            "hooks/",
            "hook_outputs/",
            "bin/",
            "codex-path/",
            "codex-resources/",
            "memories/",
            "shell_snapshots/",
            "tmp/",
            ".tmp/",
            "sessions/",
            "archived_sessions/",
            "state_5.sqlite*",
            "secrets/",
            "editor/",
            "worktrees/",
        ],
        Cli::Claude => &[
            "CLAUDE.md",
            "settings.json",
            "settings.local.json",
            "keybindings.json",
            "themes/",
            "rules/",
            "skills/",
            "commands/",
            "output-styles/",
            "agents/",
            "workflows/",
            "agent-memory/",
            "plugins/",
            "projects/",
            "remote-settings.json",
            "policy-limits.json",
            "jobs/",
            "daemon/",
            "shell-snapshots/",
            "backups/",
        ],
    }
}

fn under_home(name: &str) -> String {
    format!("(string-append (param \"{CLI_HOME}\") \"/{name}\")")
}

fn home_regex(tail: &str) -> String {
    format!("(regex (string-append \"^\" (regex-quote (param \"{CLI_HOME}\")) \"{tail}\"))")
}

fn regex_escaped(name: &str) -> String {
    let mut escaped = String::new();
    for c in name.chars() {
        if !c.is_ascii_alphanumeric() && !matches!(c, '_' | '-' | '/') {
            escaped.push_str("\\\\");
        }
        escaped.push(c);
    }
    escaped
}

fn sign_in_filters(cli: Cli) -> Vec<String> {
    let temp =
        sign_in_temp(cli).map(|start| home_regex(&format!("/{}[^/]+$", regex_escaped(start))));
    let names = sign_in(cli)
        .iter()
        .map(|name| format!("(literal {})", under_home(name)));
    temp.into_iter().chain(names).collect()
}

fn kept_out_filter(name: &str) -> String {
    if let Some(folder) = name.strip_suffix('/') {
        format!("(subpath {})", under_home(folder))
    } else if let Some(start) = name.strip_suffix('*') {
        home_regex(&format!("/{}", regex_escaped(start)))
    } else {
        format!("(literal {})", under_home(name))
    }
}

pub fn home(cli: Cli) -> String {
    let allows = sign_in_filters(cli);
    let lock = sign_in_lock(cli);
    let mut text = String::new();
    for filter in allows.iter().chain(&lock) {
        text.push_str(&format!("(allow file-write* {filter})\n"));
    }
    let denied: Vec<String> = kept_out(cli)
        .iter()
        .map(|name| kept_out_filter(name))
        .collect();
    text.push_str(&format!("(deny file-write* {})\n", denied.join(" ")));
    if cli == Cli::Claude {
        text.push_str(&format!(
            "(deny file-write* (literal (param \"{CLAUDE_CONFIG}\")))\n"
        ));
    }
    if let Some(lock) = &lock {
        text.push_str(&format!(
            "(deny file-write-create (require-all {lock} (require-not (vnode-type DIRECTORY))))\n"
        ));
    }
    text.push_str(&format!(
        "(deny file-write-create (require-all (require-any {}) (require-not (vnode-type REGULAR-FILE))))\n",
        allows.join(" ")
    ));
    text
}

pub fn mark() -> String {
    format!(
        "(deny mach-lookup (global-name-prefix \"{PREFIX}\"))\n\
         (allow mach-lookup (global-name (param \"{MARK}\")))\n"
    )
}

pub fn params(
    paths: Vec<(&'static str, PathBuf)>,
    mark: &Mark,
) -> io::Result<Vec<(&'static str, PathBuf)>> {
    let mut params = Vec::with_capacity(paths.len() + 1);
    for (key, path) in paths {
        params.push((key, resolved(&path)?));
    }
    let name = mark.as_cstr().to_str().expect("a mark is hex");
    params.push((MARK, PathBuf::from(name)));
    Ok(params)
}

pub(super) fn resolved(path: &std::path::Path) -> io::Result<PathBuf> {
    match std::fs::canonicalize(path) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => {
            let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
                return Err(why);
            };
            Ok(std::fs::canonicalize(folder)?.join(name))
        }
        answer => answer,
    }
}

const TRUST: &str = "\
(allow system-socket (require-all (socket-domain AF_SYSTEM) (socket-protocol 2)))
(allow mach-lookup (global-name \"com.apple.bsd.dirhelper\") \
(global-name \"com.apple.system.opendirectoryd.membership\") \
(global-name \"com.apple.SecurityServer\") (global-name \"com.apple.networkd\") \
(global-name \"com.apple.ocspd\") (global-name \"com.apple.trustd.agent\") \
(global-name \"com.apple.SystemConfiguration.configd\"))
";

const SIGN_IN_SERVER: &str = "\
(allow network-bind (local ip \"localhost:*\"))
(allow network-inbound (local ip \"localhost:*\"))
";

const TIOCSTI: u64 = 0x8001_7472;

fn hardening() -> String {
    format!(
        "(deny mach-lookup (xpc-service-name-prefix \"\"))\n\
         (deny system-fcntl (fcntl-command 80 110))\n\
         (deny file-ioctl (ioctl-command {TIOCSTI}))\n"
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub cli: Cli,
    pub project: bool,
    pub program_folder: bool,
    pub port: u16,
    pub above: bool,
    pub developer: bool,
    pub sign_in: bool,
}

pub fn text(shape: &Shape) -> String {
    let mut text = String::from(BASE);
    text.push_str(&system::text());
    if shape.developer {
        text.push_str(&format!(
            "(allow file-read* file-test-existence file-map-executable \
             (subpath (param \"{DEVELOPER}\")))\n"
        ));
    }
    text.push_str(&format!(
        "(allow file-read* file-test-existence (subpath (param \"{TASK_DIR}\")))\n\
         (allow file-read* file-test-existence (literal (param \"{CONFIG}\")) \
         (literal (param \"{CONFIG_MD}\")))\n\
         (allow file-read* file-test-existence file-write* (subpath (param \"{TMP}\")))\n\
         {}\
         (allow file-read-data file-read-metadata file-test-existence \
         (literal (param \"{BRIDGE}\")))\n\
         (allow file-read* file-test-existence {})\n",
        program(shape.program_folder),
        (sign_in_filters(shape.cli).into_iter())
            .chain(sign_in_lock(shape.cli))
            .collect::<Vec<_>>()
            .join(" ")
    ));
    if shape.cli == Cli::Claude {
        text.push_str(&format!(
            "(allow file-read* file-test-existence (literal (param \"{CLAUDE_CONFIG}\")))\n"
        ));
    }
    if shape.above {
        text.push_str(&format!(
            "(allow file-read-metadata file-test-existence (regex (param \"{ABOVE}\")))\n"
        ));
    }
    text.push_str(&home(shape.cli));
    if shape.project {
        text.push_str(&project());
    }
    text.push_str(&format!(
        "(deny network*)\n\
         (allow network-outbound (remote ip \"localhost:{}\"))\n\
         (allow system-socket (socket-domain AF_UNIX))\n\
         (allow network-outbound (remote unix-socket (path-literal (param \"{SOCKET}\"))))\n\
         (allow network-bind (local unix-socket (subpath (param \"{TMP}\"))))\n\
         (allow network-outbound (remote unix-socket (subpath (param \"{TMP}\"))))\n",
        shape.port
    ));
    if shape.sign_in {
        text.push_str(SIGN_IN_SERVER);
    }
    text.push_str(TRUST);
    text.push_str(&hardening());
    text.push_str(PROCESSES);
    text.push_str(&mark());
    text
}

fn project() -> String {
    format!(
        "(allow file-read* file-test-existence file-write* (subpath (param \"{PROJECT}\")))\n\
         (deny file-write-create (require-all (subpath (param \"{PROJECT}\")) \
         (require-not (vnode-type REGULAR-FILE)) (require-not (vnode-type DIRECTORY))))\n\
         (allow file-write-create (require-all (literal (param \"{PROJECTS}\")) \
         (vnode-type DIRECTORY)))\n"
    )
}

const PROCESSES: &str = "\
(deny process-info* (target others))
(allow process-info* (target same-sandbox))
";

fn program(folder: bool) -> String {
    match folder {
        true => format!(
            "(allow file-read* file-test-existence file-map-executable \
             (subpath (param \"{PROGRAM_DIR}\")))\n"
        ),
        false => format!(
            "(allow file-read-data file-read-metadata file-test-existence file-map-executable \
             (literal (param \"{PROGRAM}\")))\n"
        ),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program<'a> {
    Folder(&'a Path),
    File(&'a Path),
}

pub struct Paths<'a> {
    pub task_dir: &'a Path,
    pub config: &'a Path,
    pub tmp: &'a Path,
    pub socket: &'a Path,
    pub program: Program<'a>,
    pub bridge: &'a Path,
    pub cli_home: &'a Path,
    pub claude_config: Option<&'a Path>,
    pub project: Option<&'a Path>,
    pub developer: Option<&'a Path>,
}

pub const NOT_UTF8: &str = "a folder above the task's isn't named in UTF-8";

pub const TOO_DEEP: &str = "the task's folders are too deep for the launcher's parameters";

pub const ABOVE_TOO_LONG: &str =
    "the folders above the task's take more bytes than the launcher has";

pub fn says_why(why: &str) -> bool {
    why == TOO_DEEP || why == NOT_UTF8 || why.starts_with(ABOVE_TOO_LONG)
}

pub fn rules(cli: Cli, port: u16, paths: &Paths, mark: &Mark, sign_in: bool) -> io::Result<Rules> {
    let mut named = Vec::new();
    named.extend([
        (TASK_DIR, paths.task_dir.to_path_buf()),
        (CONFIG, paths.config.to_path_buf()),
        (CONFIG_MD, paths.config.with_extension("md")),
        (TMP, paths.tmp.to_path_buf()),
        (SOCKET, paths.socket.to_path_buf()),
        match paths.program {
            Program::Folder(folder) => (PROGRAM_DIR, folder.to_path_buf()),
            Program::File(file) => (PROGRAM, file.to_path_buf()),
        },
        (BRIDGE, paths.bridge.to_path_buf()),
        (CLI_HOME, paths.cli_home.to_path_buf()),
    ]);
    if let Some(config) = paths.claude_config {
        named.push((CLAUDE_CONFIG, config.to_path_buf()));
    }
    let mut params = params(named, mark)?;
    if let Some(project) = paths.project {
        let (Some(projects), Some(name)) = (project.parent(), project.file_name()) else {
            return Err(io::Error::other("a kept run's folder has no name"));
        };
        let projects = resolved(projects)?;
        let project = resolved(project).unwrap_or_else(|_| projects.join(name));
        params.extend([(PROJECTS, projects), (PROJECT, project)]);
    }
    if let Some(folder) = (paths.developer).and_then(|folder| resolved(folder).ok())
        && params.len() + 2 <= PARAMETERS_MAX
    {
        params.push((DEVELOPER, folder));
    }
    let ups = ancestors(
        (params.iter())
            .filter(|(key, _)| *key != MARK)
            .map(|(_, path)| path.as_path()),
    );
    let above = !ups.is_empty();
    if params.len() + usize::from(above) > PARAMETERS_MAX {
        return Err(io::Error::other(TOO_DEEP));
    }
    let shape = Shape {
        cli,
        project: paths.project.is_some(),
        program_folder: matches!(paths.program, Program::Folder(_)),
        port,
        above,
        developer: params.iter().any(|(key, _)| *key == DEVELOPER),
        sign_in,
    };
    if above {
        params.push((ABOVE, PathBuf::from(above_of(&ups)?)));
    }
    Ok(Rules {
        text: text(&shape),
        params,
    })
}

pub fn above_of(folders: &[PathBuf]) -> io::Result<String> {
    let matching = matching(folders).ok_or_else(|| io::Error::other(NOT_UTF8))?;
    match matching.len() {
        0..=ABOVE_MAX => Ok(matching),
        bytes => Err(io::Error::other(format!(
            "{ABOVE_TOO_LONG}: {bytes} of {ABOVE_MAX}"
        ))),
    }
}

pub(super) fn matching(folders: &[PathBuf]) -> Option<String> {
    #[derive(Default)]
    struct Name {
        named: bool,
        inside: Vec<(String, Name)>,
    }
    let mut tree = Name::default();
    for folder in folders {
        let mut at = &mut tree;
        for part in folder.components() {
            let std::path::Component::Normal(name) = part else {
                continue;
            };
            let mut one = String::new();
            for c in name.to_str()?.chars() {
                if ".[]()*+?{}|^$\\".contains(c) {
                    one.push('\\');
                }
                one.push(c);
            }
            let found = at.inside.iter().position(|(known, _)| *known == one);
            let index = found.unwrap_or_else(|| {
                at.inside.push((one, Name::default()));
                at.inside.len() - 1
            });
            at = &mut at.inside[index].1;
        }
        at.named = true;
    }
    fn written(inside: &[(String, Name)]) -> String {
        let each = inside
            .iter()
            .map(|(name, at)| match (at.inside.is_empty(), at.named) {
                (true, _) => format!("/{name}"),
                (false, true) => format!("/{name}({})?", written(&at.inside)),
                (false, false) => format!("/{name}({})", written(&at.inside)),
            });
        each.collect::<Vec<_>>().join("|")
    }
    Some(format!("^({})$", written(&tree.inside)))
}

fn ancestors<'a>(paths: impl Iterator<Item = &'a Path>) -> Vec<PathBuf> {
    let mut ups: Vec<PathBuf> = Vec::new();
    for path in paths {
        for up in path.ancestors().skip(1) {
            if up.parent().is_some() && !ups.iter().any(|known| known == up) {
                ups.push(up.to_path_buf());
            }
        }
    }
    ups
}

#[cfg(test)]
mod tests;
