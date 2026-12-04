use super::*;
use crate::agents::wall::leftovers::CONTROL;
use crate::agents::wall::leftovers::Place as Places;
use proptest::prelude::*;

fn balanced_parens(text: &str) -> bool {
    let mut depth = 0isize;
    let mut in_string = false;
    let mut escaped = false;
    for c in text.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    !in_string && depth == 0
}

proptest! {
    #[test]
    fn wall_matching_regex_matches_exact_folders_only_even_with_metachars(
        paths in proptest::collection::vec(
            proptest::collection::vec(
                "[a-z0-9._+()\\[\\]{}^$|-]{1,6}"
                    .prop_filter("normal path component", |name| name != "." && name != ".."),
                1..=4,
            ),
            1..=8,
        )
    ) {
        let folders: Vec<PathBuf> = paths
            .iter()
            .map(|parts| PathBuf::from(format!("/{}", parts.join("/"))))
            .collect();
        let pattern = matching(&folders).expect("utf-8 folders build regex");
        let regex = fancy_regex::Regex::new(&pattern).expect("matching produces valid regex");
        let set: std::collections::HashSet<String> = folders
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();

        for path in &set {
            prop_assert!(regex.is_match(path).unwrap(), "{path} missed {pattern}");
            let sibling = format!("{path}_other");
            if !set.contains(&sibling) {
                prop_assert!(!regex.is_match(&sibling).unwrap(), "{sibling} matched {pattern}");
            }
            let child = format!("{path}/child");
            if !set.contains(&child) {
                prop_assert!(!regex.is_match(&child).unwrap(), "{child} matched {pattern}");
            }
            if path.contains('.') {
                let substituted = path.replacen('.', "x", 1);
                if !set.contains(&substituted) {
                    prop_assert!(
                        !regex.is_match(&substituted).unwrap(),
                        "unescaped dot {substituted} matched {pattern}"
                    );
                }
            }
        }

        let mut doubled = folders.clone();
        doubled.extend(folders);
        prop_assert_eq!(matching(&doubled), Some(pattern));
    }

    #[test]
    fn wall_text_has_balanced_parens_and_denies_all_kept_out(
        cli_index in 0usize..2,
        project in any::<bool>(),
        program_folder in any::<bool>(),
        port in 1024u16..65535,
        above in any::<bool>(),
        developer in any::<bool>(),
        sign_in in any::<bool>(),
    ) {
        let cli = Cli::ALL[cli_index];
        let shape = Shape {
            cli,
            project,
            program_folder,
            port,
            above,
            developer,
            sign_in,
        };
        let sbpl = text(&shape);
        prop_assert!(balanced_parens(&sbpl));
        for name in kept_out(cli) {
            prop_assert!(sbpl.contains(&kept_out_filter(name)), "missing deny for {name}");
        }
    }
}

fn write_allows(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| line.starts_with("(allow file-write"))
        .collect()
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("ilo-rules-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn codex_writes_in_its_home_its_four_sign_in_names_alone_each_directly_in_it() {
    let text = home(Cli::Codex);
    let allows = write_allows(&text);
    assert_eq!(
        allows,
        [
            "(allow file-write* (regex (string-append \"^\" (regex-quote (param \"CLI_HOME\")) \
             \"/\\\\.auth-[^/]+$\")))",
            "(allow file-write* (literal (string-append (param \"CLI_HOME\") \"/auth.json\")))",
            "(allow file-write* (literal (string-append (param \"CLI_HOME\") \"/auth.lock\")))",
            "(allow file-write* (literal (string-append (param \"CLI_HOME\") \"/auth.json.lock\")))",
        ]
    );
    let text = home(Cli::Claude);
    let lock = "(literal (string-append (param \"CLI_HOME\") \"/.storage-write.lock\"))";
    assert_eq!(
        write_allows(&text),
        [
            "(allow file-write* (regex (string-append \"^\" (regex-quote (param \"CLI_HOME\")) \
             \"/\\\\.credentials\\\\.json\\\\.tmp\\\\.[^/]+$\")))",
            "(allow file-write* (literal (string-append (param \"CLI_HOME\") \"/.credentials.json\")))",
            &format!("(allow file-write* {lock})"),
        ]
    );
    let folder_alone = format!(
        "(deny file-write-create (require-all {lock} (require-not (vnode-type DIRECTORY))))"
    );
    assert!(text.lines().any(|line| line == folder_alone));
    assert!(!home(Cli::Codex).contains("storage-write"));
}

#[test]
fn no_allow_reaches_a_name_a_later_start_reads() {
    for cli in Cli::ALL {
        let text = home(cli);
        let denied = (text.lines())
            .find(|line| line.starts_with("(deny file-write* (") && line.contains("subpath"))
            .unwrap();
        for name in kept_out(cli) {
            assert!(denied.contains(&kept_out_filter(name)), "{name}");
            let bare = name.trim_end_matches(['/', '*']);
            assert!(
                !sign_in(cli).iter().any(|allowed| allowed.starts_with(bare)),
                "{name}"
            );
            assert!(
                sign_in_temp(cli).is_none_or(|start| !bare.starts_with(start)),
                "{name}"
            );
        }
        let at = |line: &str| text.lines().position(|l| l == line).unwrap();
        assert!(
            write_allows(&text)
                .iter()
                .all(|allow| at(allow) < at(denied))
        );
    }
    assert!(home(Cli::Claude).contains("(deny file-write* (literal (param \"CLAUDE_CONFIG\")))"));
}

#[test]
fn nothing_but_a_plain_file_is_made_under_a_sign_in_name_and_that_rule_is_last() {
    for cli in Cli::ALL {
        let text = home(cli);
        let last = text.lines().last().unwrap();
        let filters = sign_in_filters(cli).join(" ");
        assert_eq!(
            last,
            format!(
                "(deny file-write-create (require-all (require-any {filters}) \
                 (require-not (vnode-type REGULAR-FILE))))"
            )
        );
        assert!(!text.contains("SYMBOLIC-LINK"));
    }
}

#[test]
fn every_parameter_inside_a_regex_is_quoted() {
    let shapes = shapes();
    let texts = shapes.iter().map(text);
    for text in [home(Cli::Codex), home(Cli::Claude), mark()]
        .into_iter()
        .chain(texts)
    {
        let above = format!("(regex (param \"{ABOVE}\"))");
        assert!(text.matches(&above).count() <= 1);
        let text = text.replace(&above, "");
        let mut rest = text.as_str();
        while let Some(at) = rest.find("(regex ") {
            rest = &rest[at + "(regex ".len()..];
            let regex = &rest[..rest.find('\n').unwrap_or(rest.len())];
            let regex = &regex[..regex.find(")) ").map_or(regex.len(), |end| end + 2)];
            assert_eq!(
                regex.matches("(param ").count(),
                regex.matches("(regex-quote (param ").count(),
                "{regex}"
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn each_parameter_is_where_its_links_lead() {
    let folder = Folder::new("params");
    let real = folder.0.join("home");
    std::fs::create_dir(&real).unwrap();
    let link = folder.0.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let place = Places::make(&folder.0.join("places")).unwrap();
    let params = params(
        vec![
            (CLI_HOME, link.clone()),
            (CLAUDE_CONFIG, link.join("not-yet.json")),
        ],
        place.mark(),
    )
    .unwrap();
    let real = std::fs::canonicalize(&real).unwrap();
    assert_eq!(params[0], (CLI_HOME, real.clone()));
    assert_eq!(params[1], (CLAUDE_CONFIG, real.join("not-yet.json")));
    assert_eq!(params[2].0, MARK);
}

#[test]
fn the_mark_is_a_parameter_alone_and_no_line_allows_the_control() {
    let folder = Folder::new("mark");
    let place = Places::make(&folder.0.join("places")).unwrap();
    let mark_name = place.mark().as_cstr().to_str().unwrap().to_string();
    let params = params(Vec::new(), place.mark()).unwrap();
    assert_eq!(params, [(MARK, PathBuf::from(&mark_name))]);
    let control = CONTROL.to_str().unwrap();
    let shapes = shapes();
    let texts = shapes.iter().map(|shape| ours(&text(shape)).to_string());
    for text in [home(Cli::Codex), home(Cli::Claude), mark()]
        .into_iter()
        .chain(texts)
    {
        assert!(!text.contains(&mark_name) && !text.contains(control));
        for line in text
            .lines()
            .filter(|line| line.starts_with("(allow mach-lookup"))
        {
            assert!(
                line.starts_with("(allow mach-lookup (global-name "),
                "{line}"
            );
            assert!(!line.contains("global-name-prefix") && !line.contains("global-name-regex"));
            assert!(!line.contains("\"ilo.mark."), "{line}");
        }
    }
    assert_eq!(
        mark(),
        "(deny mach-lookup (global-name-prefix \"ilo.mark.\"))\n\
         (allow mach-lookup (global-name (param \"MARK\")))\n"
    );
}

#[test]
fn every_line_closes_what_it_opens() {
    let shapes = shapes();
    let texts = shapes.iter().map(|shape| ours(&text(shape)).to_string());
    for text in [home(Cli::Codex), home(Cli::Claude), mark()]
        .into_iter()
        .chain(texts)
    {
        for line in text.lines() {
            let mut depth = 0i32;
            let mut quoted = false;
            let mut escaped = false;
            for c in line.chars() {
                match (quoted, escaped, c) {
                    (true, false, '\\') => escaped = true,
                    (true, true, _) => escaped = false,
                    (_, false, '"') => quoted = !quoted,
                    (false, _, '(') => depth += 1,
                    (false, _, ')') => depth -= 1,
                    _ => {}
                }
                assert!(depth >= 0, "{line}");
            }
            assert!(depth == 0 && !quoted, "{line}");
        }
    }
}

fn shapes() -> Vec<Shape> {
    let mut shapes = Vec::new();
    for cli in Cli::ALL {
        let projects: &[bool] = if cli == Cli::Claude {
            &[false, true]
        } else {
            &[false]
        };
        for &project in projects {
            for (program_folder, developer) in [true, false]
                .into_iter()
                .flat_map(|one| [(one, false), (one, true)])
            {
                shapes.push(Shape {
                    cli,
                    project,
                    program_folder,
                    port: 49152,
                    above: true,
                    developer,
                    sign_in: false,
                });
            }
        }
    }
    shapes
}

fn aboves(rules: &Rules) -> Vec<PathBuf> {
    let Some((_, regex)) = rules.params.iter().find(|(key, _)| *key == ABOVE) else {
        return Vec::new();
    };
    let regex = fancy_regex::Regex::new(regex.to_str().unwrap()).unwrap();
    let mut tried: Vec<PathBuf> = Vec::new();
    for (key, path) in &rules.params {
        if *key == ABOVE {
            continue;
        }
        for each in path.ancestors() {
            if !tried.iter().any(|known| known == each) {
                tried.push(each.to_path_buf());
            }
        }
    }
    (tried.into_iter())
        .filter(|path| regex.is_match(path.to_str().unwrap()).unwrap())
        .collect()
}

#[test]
fn the_regex_above_matches_each_folder_alone() {
    let mut names = vec!["/a/b.c", "/x|y", "/p(q)*", "/t[u]$", "/v^{2}?", "/w x"];
    if cfg!(unix) {
        names.push("/r\\s+");
    }
    let folders: Vec<PathBuf> = names.iter().map(PathBuf::from).collect();
    let regex = fancy_regex::Regex::new(&matching(&folders).unwrap()).unwrap();
    for folder in &folders {
        assert!(
            regex.is_match(folder.to_str().unwrap()).unwrap(),
            "{folder:?}"
        );
    }
    for other in [
        "/a/bxc", "/a/b.c/d", "/a", "/x", "/y", "/p", "/pq", "/pqqq", "/rs", "/r\\ss", "/tu", "/t",
        "/v", "/v^2", "/w", "/", "",
    ] {
        assert!(!regex.is_match(other).unwrap(), "{other:?}");
    }
    let root_alone = matching(&[PathBuf::from("/a")]).unwrap();
    assert_eq!(root_alone, "^(/a)$");
}

#[test]
fn the_folders_above_are_one_tree_that_matches_each_alone() {
    let folders: Vec<PathBuf> = ["/a/b", "/a/b/c", "/a/d", "/x/y.z", "/x/y.z/w"]
        .iter()
        .map(PathBuf::from)
        .collect();
    let written = matching(&folders).unwrap();
    assert_eq!(written, "^(/a(/b(/c)?|/d)|/x(/y\\.z(/w)?))$");
    let regex = fancy_regex::Regex::new(&written).unwrap();
    for folder in &folders {
        assert!(
            regex.is_match(folder.to_str().unwrap()).unwrap(),
            "{folder:?}"
        );
    }
    for other in [
        "/a",
        "/x",
        "/a/b/c/e",
        "/a/bc",
        "/a/b/",
        "/a/d/c",
        "/x/yaz",
        "/x/y.z/w/v",
        "/b",
        "/",
        "",
    ] {
        assert!(!regex.is_match(other).unwrap(), "{other:?}");
    }
}

#[test]
fn a_folder_named_with_marks_and_an_accent_matches_only_itself() {
    let folder = PathBuf::from("/Users/someone/a+b (1) [x] café");
    let regex = fancy_regex::Regex::new(&above_of(std::slice::from_ref(&folder)).unwrap()).unwrap();
    assert!(regex.is_match(folder.to_str().unwrap()).unwrap());
    for other in [
        "a+b (1) [x] cafe",
        "aab (1) [x] café",
        "a+b (1) [x] café/x",
        "ab (1) [x] café",
        "a+b 1 [x] café",
        "a+b (1) x café",
        "a+b (1) [x] caf",
    ] {
        let other = format!("/Users/someone/{other}");
        assert!(!regex.is_match(&other).unwrap(), "{other:?}");
    }
    assert!(!regex.is_match("/Users/someone").unwrap());
}

#[test]
fn the_folders_above_fit_to_the_last_byte_the_launcher_has() {
    let folder = |bytes: usize| PathBuf::from(format!("/{}", "a".repeat(bytes - 1)));
    let fits = above_of(&[folder(ABOVE_MAX - 4)]).unwrap();
    assert_eq!(fits.len(), ABOVE_MAX);
    let why = above_of(&[folder(ABOVE_MAX - 3)]).unwrap_err().to_string();
    assert_eq!(
        why,
        format!("{ABOVE_TOO_LONG}: {} of {ABOVE_MAX}", ABOVE_MAX + 1)
    );
    assert!(says_why(&why));
    assert!(!why.contains('/') && !why.contains("aa"), "{why}");
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let not_utf8 = PathBuf::from(std::ffi::OsStr::from_bytes(b"/a\xff"));
        let why = above_of(&[not_utf8]).unwrap_err().to_string();
        assert_eq!(why, NOT_UTF8);
        assert!(says_why(&why));
    }
}

#[test]
fn a_program_named_alone_is_its_one_file_and_nothing_of_its_folder() {
    for shape in shapes() {
        let text = text(&shape);
        let file = format!("(literal (param \"{PROGRAM}\"))");
        let folder = format!("(subpath (param \"{PROGRAM_DIR}\"))");
        let line = |name: &str| {
            (text.lines())
                .find(|line| line.contains(name))
                .map(str::to_owned)
        };
        match shape.program_folder {
            true => {
                assert!(!text.contains(&format!("\"{PROGRAM}\"")), "{shape:?}");
                let line = line(&folder).expect("the folder's line");
                assert!(line.contains("file-map-executable"), "{line}");
            }
            false => {
                assert!(!text.contains(PROGRAM_DIR), "{shape:?}");
                let line = line(&file).expect("the program's line");
                assert_eq!(
                    line,
                    format!(
                        "(allow file-read-data file-read-metadata file-test-existence \
                         file-map-executable {file})"
                    )
                );
            }
        }
    }
}

fn ours(text: &str) -> &str {
    text.strip_prefix(BASE)
        .expect("the base comes first, whole")
}

#[test]
fn no_text_holds_a_folder_or_a_file_of_the_users() {
    let own = [TASK_DIR, TMP, PROGRAM_DIR, PROJECT, DEVELOPER, CLI_HOME];
    for shape in shapes() {
        let text = text(&shape);
        for (at, _) in ours(&text).match_indices("(subpath (param \"") {
            let rest = &ours(&text)[at + "(subpath (param \"".len()..];
            let key = &rest[..rest.find('"').unwrap()];
            assert!(own.contains(&key), "{shape:?} {key}");
        }
        for never in ["FOLDER", "ATTACHED", "Documents", "Desktop", "Downloads"] {
            assert!(!text.contains(never), "{shape:?} {never}");
        }
    }
}

#[test]
fn a_kept_run_writes_its_own_folder_of_projects_alone() {
    for shape in shapes() {
        let text = text(&shape);
        let lines: Vec<&str> = ours(&text).lines().collect();
        let named: Vec<usize> = (lines.iter().enumerate())
            .filter(|(_, line)| line.contains("\"PROJECT"))
            .map(|(at, _)| at)
            .collect();
        if !shape.project {
            assert!(named.is_empty(), "{shape:?}");
            continue;
        }
        assert_eq!(named.len(), 3, "{shape:?}");
        let denied = (lines.iter())
            .position(|line| line.starts_with("(deny file-write* (") && line.contains("projects"))
            .unwrap();
        assert!(named.iter().all(|at| *at > denied), "{shape:?}");
        assert_eq!(
            lines[named[0]],
            "(allow file-read* file-test-existence file-write* (subpath (param \"PROJECT\")))"
        );
        assert!(lines[named[1]].starts_with("(deny file-write-create (require-all (subpath"));
        assert!(lines[named[1]].contains("(require-not (vnode-type REGULAR-FILE))"));
        assert!(lines[named[1]].contains("(require-not (vnode-type DIRECTORY))"));
        assert_eq!(
            lines[named[2]],
            "(allow file-write-create (require-all (literal (param \"PROJECTS\")) \
             (vnode-type DIRECTORY)))"
        );
    }
}

#[test]
fn nothing_inside_looks_up_a_name() {
    for shape in shapes() {
        let text = text(&shape);
        assert!(!text.contains("DNSConfiguration"), "{shape:?}");
        assert!(!text.contains("mDNSResponder"), "{shape:?}");
        assert!(!text.contains("(remote udp"), "{shape:?}");
    }
}

#[test]
fn the_base_comes_first_whole_and_the_mark_last_of_the_lookups() {
    for shape in shapes() {
        let text = text(&shape);
        let ours = ours(&text);
        assert!(ours.ends_with(&mark()));
        let lines: Vec<&str> = text.lines().collect();
        let deny = lines
            .iter()
            .position(|line| line.contains("\"ilo.mark.\""))
            .unwrap();
        assert_eq!(deny, lines.len() - 2);
        assert_eq!(text.matches("ilo.mark.").count(), 1);
    }
}

#[test]
fn every_parameter_is_one_of_the_named() {
    let named = [
        PROJECTS,
        PROJECT,
        TASK_DIR,
        CONFIG,
        CONFIG_MD,
        TMP,
        SOCKET,
        PROGRAM_DIR,
        PROGRAM,
        BRIDGE,
        CLI_HOME,
        CLAUDE_CONFIG,
        MARK,
        DEVELOPER,
    ];
    for shape in shapes() {
        let text = text(&shape);
        for (at, _) in text.match_indices("(param \"") {
            let rest = &text[at + "(param \"".len()..];
            let key = &rest[..rest.find('"').unwrap()];
            assert!(named.contains(&key) || key == ABOVE, "{key}");
        }
    }
}

#[test]
fn the_folders_above_are_their_names_alone_in_one_regex() {
    for shape in shapes() {
        let text = text(&shape);
        let lines: Vec<&str> = (text.lines())
            .filter(|line| line.contains(&format!("(param \"{ABOVE}\")")))
            .collect();
        assert_eq!(
            lines,
            [format!(
                "(allow file-read-metadata file-test-existence (regex (param \"{ABOVE}\")))"
            )]
        );
        let none = super::text(&Shape {
            above: false,
            ..shape
        });
        assert!(!none.contains(ABOVE));
    }
    let above = ancestors(
        [
            Path::new("/a/b/folder"),
            Path::new("/a/b/c/file"),
            Path::new("/x"),
        ]
        .into_iter(),
    );
    let above: Vec<&str> = above.iter().map(|up| up.to_str().unwrap()).collect();
    assert_eq!(above, ["/a/b", "/a", "/a/b/c"]);
}

#[test]
fn no_system_root_is_a_users_or_a_volumes() {
    let mut roots = Vec::new();
    for allow in system::SYSTEM {
        for root in allow.roots {
            roots.push((allow.ops, allow.filter, *root));
        }
    }
    for (ops, filter, root) in roots {
        if filter == "regex" {
            assert!(root.starts_with("^/dev/"), "{root}");
            continue;
        }
        for kept in [
            "/Users",
            "/System/Volumes/Data/Users",
            "/Volumes",
            "/private/var/folders",
            "/var/folders",
            "/private/tmp",
            "/Applications",
        ] {
            let under = root
                .strip_prefix(kept)
                .is_some_and(|rest| rest.starts_with('/'));
            assert!(!under, "{root}");
            if root == kept {
                assert_eq!(
                    (ops, filter),
                    ("file-read-metadata file-test-existence", "literal")
                );
            }
        }
        if filter == "subpath" {
            let whole = [
                "/",
                "/var",
                "/private/var",
                "/private",
                "/System",
                "/System/Library",
            ];
            assert!(!whole.contains(&root));
        }
    }
}

#[test]
fn the_systems_perl_is_its_own_tree_read_and_mapped() {
    let text = system::text();
    let perl: Vec<&str> = (text.lines())
        .filter(|line| line.contains("Perl"))
        .collect();
    assert_eq!(
        perl,
        ["(allow file-read* file-test-existence file-map-executable \
             (subpath \"/System/Library/Perl\"))"]
    );
}

#[test]
fn the_developer_tools_are_read_where_the_systems_link_says() {
    let text = system::text();
    let lines =
        |word: &str| -> Vec<&str> { (text.lines()).filter(|line| line.contains(word)).collect() };
    assert_eq!(
        lines("developer_dir"),
        ["(allow file-read-metadata file-test-existence \
             (literal \"/private/var/select/developer_dir\"))"]
    );
    assert_eq!(
        lines("/Library/Developer"),
        [
            "(allow file-read-metadata file-test-existence \
             (literal \"/Library\") (literal \"/Library/Developer\"))",
            "(allow file-read* file-test-existence file-map-executable \
             (subpath \"/Library/Developer/CommandLineTools\"))"
        ]
    );
    assert_eq!(lines("(literal \"/Library\")").len(), 1);
    assert!(!text.contains("(subpath \"/Library\")"));
    assert!(!text.contains("(subpath \"/Library/Developer\")"));
    for shape in shapes() {
        let text = super::text(&shape);
        assert!(!text.contains("installondemand"), "{shape:?}");
        assert!(!text.contains("dt.CommandLineTools"), "{shape:?}");
        for folders in ["/var/folders", "xcrun"] {
            assert!(!text.contains(folders), "{shape:?} {folders}");
        }
    }
}

#[test]
fn a_walled_command_reads_by_pid_only_its_own_wall() {
    for shape in shapes() {
        let text = text(&shape);
        let lines: Vec<&str> = text.lines().collect();
        let named: Vec<(usize, &str)> = (lines.iter().copied().enumerate())
            .filter(|(_, line)| line.contains("process-info"))
            .collect();
        let base = (BASE.lines())
            .filter(|line| line.contains("process-info"))
            .count();
        let ours: Vec<&str> = named[base..].iter().map(|(_, line)| *line).collect();
        assert_eq!(
            ours,
            [
                "(deny process-info* (target others))",
                "(allow process-info* (target same-sandbox))"
            ],
            "{shape:?}"
        );
        let deny = named[base].0;
        assert!(
            lines[deny..]
                .iter()
                .all(|line| !line.starts_with("(allow process-info")
                    || *line == "(allow process-info* (target same-sandbox))"),
            "{shape:?}"
        );
        let signals: Vec<&str> = (lines.iter().copied())
            .filter(|line| line.contains("(allow signal") || line.contains("(deny signal"))
            .collect();
        assert_eq!(
            signals,
            ["(allow signal (target same-sandbox))"],
            "{shape:?}"
        );
    }
}

#[test]
fn the_network_is_the_listener_and_the_sockets_alone() {
    for shape in shapes() {
        let text = text(&shape);
        assert!(!text.contains("syslog"));
        let ours = ours(&text);
        let network: Vec<&str> = (ours.lines())
            .filter(|line| line.contains("(allow network"))
            .collect();
        assert_eq!(
            network,
            [
                "(allow network-outbound (remote ip \"localhost:49152\"))",
                "(allow network-outbound (remote unix-socket (path-literal (param \"SOCKET\"))))",
                "(allow network-bind (local unix-socket (subpath (param \"TMP\"))))",
                "(allow network-outbound (remote unix-socket (subpath (param \"TMP\"))))",
            ]
        );
        let deny = ours
            .lines()
            .position(|line| line == "(deny network*)")
            .unwrap();
        let first = ours
            .lines()
            .position(|line| network.contains(&line))
            .unwrap();
        assert!(deny < first);
    }
}

#[test]
fn only_a_sign_ins_box_takes_a_connection_and_only_on_this_computer() {
    let server = [
        "(allow network-bind (local ip \"localhost:*\"))",
        "(allow network-inbound (local ip \"localhost:*\"))",
    ];
    for shape in shapes() {
        let run = text(&shape);
        let ours = ours(&run);
        assert!(!ours.contains("network-inbound"));
        assert!(!(ours.lines()).any(|line| line.contains("network-bind") && line.contains("ip")));
        let sign_in = text(&Shape {
            sign_in: true,
            ..shape
        });
        let added: Vec<&str> = (sign_in.lines())
            .filter(|line| !run.lines().any(|each| each == *line))
            .collect();
        assert_eq!(added, server);
        let lines: Vec<&str> = sign_in.lines().collect();
        let at = |wanted: &str| lines.iter().position(|line| *line == wanted).unwrap();
        assert!(at("(deny network*)") < at(server[0]));
    }
}

#[test]
fn the_home_writes_come_after_every_other_write_allow() {
    for shape in shapes().into_iter().filter(|shape| !shape.project) {
        let text = text(&shape);
        let lines: Vec<&str> = ours(&text).lines().collect();
        let denied = lines
            .iter()
            .position(|line| line.starts_with("(deny file-write* ("))
            .unwrap();
        let last_allow = lines
            .iter()
            .rposition(|line| line.starts_with("(allow ") && line.contains("file-write"))
            .unwrap();
        assert!(last_allow < denied);
        let home_allows = write_allows(&home(shape.cli)).len();
        let others = lines[..denied - home_allows]
            .iter()
            .filter(|line| line.contains("file-write"))
            .count();
        assert!(others > 0);
    }
}

#[cfg(unix)]
#[test]
fn a_deep_profile_and_home_still_fit_the_launcher_at_any_depth() {
    let folder = Folder::new("deep");
    let made = |name: &str| {
        let path = folder.0.join(name);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::canonicalize(path).unwrap()
    };
    let program = made("Users/someone/.local/share/claude/versions").join("1.0.0");
    std::fs::write(&program, "").unwrap();
    let bridge = made("Applications/ilo.app/Contents/MacOS").join("mcp-bridge");
    std::fs::write(&bridge, "").unwrap();
    let granted = [
        made("Volumes/Disk/work"),
        made("Users/someone/Documents/a/b"),
    ];
    let place = Places::make(&folder.0.join("places")).unwrap();
    let count = |deeper: &str| {
        let profile = made(&format!(
            "Users/someone/{deeper}/Library/Application Support/ilo"
        ));
        let (task, tmp, home) = (
            made(&format!(
                "{}/Tasks/task-1",
                profile
                    .strip_prefix(&folder.0.canonicalize().unwrap())
                    .unwrap()
                    .display()
            )),
            profile.join("Tasks/.tmp/0123456789abcdef"),
            profile.join("Assistants/Claude"),
        );
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let (config, socket) = (
            profile.join("Tasks/task-1.json"),
            profile.join("Agents.sock"),
        );
        let (claude_config, project) = (home.join(".claude.json"), home.join("projects/-task-1"));
        let paths = Paths {
            task_dir: &task,
            config: &config,
            tmp: &tmp,
            socket: &socket,
            program: Program::File(&program),
            bridge: &bridge,
            cli_home: &home,
            claude_config: Some(&claude_config),
            project: Some(&project),
            developer: None,
        };
        let rules = rules(Cli::Claude, 49152, &paths, place.mark(), false).unwrap();
        for granted in &granted {
            assert!(
                !rules
                    .params
                    .iter()
                    .any(|(_, path)| path.starts_with(granted))
            );
        }
        assert!(rules.params.len() <= PARAMETERS_MAX);
        rules.params.len()
    };
    assert_eq!(count("a/b/c/d"), count("a/b/c/d/e/f/g/h/i/j"));
}

#[cfg(unix)]
#[test]
fn a_named_folder_above_another_spends_no_parameter_of_its_own() {
    let folder = Folder::new("named-above");
    let made = |name: &str| {
        let path = folder.0.join(name);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::canonicalize(path).unwrap()
    };
    let (task, tmp, program, home) = (
        made("Tasks/task"),
        made("Tasks/.tmp/0123456789abcdef"),
        made("program"),
        made("Assistants/Claude"),
    );
    let bridge = made("ilo.app/Contents/MacOS").join("mcp-bridge");
    std::fs::write(&bridge, "").unwrap();
    let place = Places::make(&folder.0.join("places")).unwrap();
    let (config, socket) = (
        folder.0.join("Tasks/task.json"),
        folder.0.join("Agents.sock"),
    );
    let (claude_config, project) = (home.join(".claude.json"), home.join("projects/-task"));
    let paths = Paths {
        task_dir: &task,
        config: &config,
        tmp: &tmp,
        socket: &socket,
        program: Program::Folder(&program),
        bridge: &bridge,
        cli_home: &home,
        claude_config: Some(&claude_config),
        project: Some(&project),
        developer: None,
    };
    let rules = rules(Cli::Claude, 49152, &paths, place.mark(), false).unwrap();
    let above = aboves(&rules);
    for folder in [
        &home,
        &home.join("projects"),
        &home.parent().unwrap().to_path_buf(),
    ] {
        assert!(above.contains(folder), "{folder:?}");
    }
    assert_eq!(rules.params.len(), 11 + 1 + 1);
}

#[cfg(unix)]
#[test]
fn the_rules_name_each_path_resolved_and_fit_the_launcher() {
    let folder = Folder::new("whole");
    let made = |name: &str| {
        let path = folder.0.join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    };
    let (task, tmp, program, home) = (
        made("Tasks/task"),
        made("Tasks/.tmp/0123456789abcdef"),
        made("program"),
        made("home"),
    );
    let bridge = made("ilo.app/Contents/MacOS").join("mcp-bridge");
    std::fs::write(&bridge, "").unwrap();
    let place = Places::make(&folder.0.join("places")).unwrap();
    let config = folder.0.join("Tasks/task.json");
    let paths = Paths {
        task_dir: &task,
        config: &config,
        tmp: &tmp,
        socket: &folder.0.join("Agents.sock"),
        program: Program::Folder(&program),
        bridge: &bridge,
        cli_home: &home,
        claude_config: None,
        project: None,
        developer: None,
    };
    let rules = rules(Cli::Codex, 49152, &paths, place.mark(), false).unwrap();
    let keys: Vec<&str> = rules.params.iter().map(|(key, _)| *key).collect();
    for (at, key) in keys.iter().enumerate() {
        assert!(!keys[..at].contains(key), "{key}");
    }
    assert!(keys.len() <= PARAMETERS_MAX);
    let root = std::fs::canonicalize(&folder.0).unwrap();
    let ups = aboves(&rules);
    assert!(ups.contains(&root) && ups.contains(&root.join("Tasks")));
    assert!(ups.contains(&root.join("Tasks/.tmp")));
    assert!(ups.contains(&root.join("ilo.app/Contents/MacOS")));
    assert_eq!(ups.len(), root.ancestors().count() - 1 + 2 + 3);
    assert!(rules.text.contains(&format!("(param \"{ABOVE}\")")));
    assert!(!rules.text.contains(root.to_str().unwrap()));
    let longest = shapes()
        .iter()
        .map(|shape| text(shape).len())
        .max()
        .unwrap();
    let named = 13 * (64 + 16);
    assert!(longest + named + 16 + ABOVE_MAX < super::super::launch::HANDOFF_MAX);
    let deep = (0..16).fold(task.clone(), |path, at| path.join(at.to_string()));
    std::fs::create_dir_all(&deep).unwrap();
    let deeper = rules_for(
        &Paths {
            task_dir: &deep,
            ..paths
        },
        place.mark(),
    )
    .unwrap();
    assert_eq!(deeper.params.len(), rules.params.len());
}

#[cfg(unix)]
#[test]
fn the_bridge_is_its_own_literal_and_nothing_of_the_bundle_is_a_subpath() {
    let bridge_line = format!(
        "(allow file-read-data file-read-metadata file-test-existence \
         (literal (param \"{BRIDGE}\")))"
    );
    for shape in shapes() {
        let text = text(&shape);
        let named: Vec<&str> = (text.lines())
            .filter(|line| line.contains(&format!("\"{BRIDGE}\"")))
            .collect();
        assert_eq!(named, [bridge_line.as_str()]);
        assert!(!text.contains("Contents/MacOS") && !text.contains("mcp-bridge"));
    }
    let folder = Folder::new("bridge");
    let made = |name: &str| {
        let path = folder.0.join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    };
    let (task, tmp, program, home) = (
        made("Tasks/task"),
        made("Tasks/.tmp/0123456789abcdef"),
        made("program"),
        made("home"),
    );
    let bundle = made("ilo.app");
    let bridge = made("ilo.app/Contents/MacOS").join("mcp-bridge");
    std::fs::write(&bridge, "").unwrap();
    let place = Places::make(&folder.0.join("places")).unwrap();
    let config = folder.0.join("Tasks/task.json");
    let paths = Paths {
        task_dir: &task,
        config: &config,
        tmp: &tmp,
        socket: &folder.0.join("Agents.sock"),
        program: Program::Folder(&program),
        bridge: &bridge,
        cli_home: &home,
        claude_config: None,
        project: None,
        developer: None,
    };
    let rules = rules_for(&paths, place.mark()).unwrap();
    let bridge = std::fs::canonicalize(&bridge).unwrap();
    let bundle = std::fs::canonicalize(&bundle).unwrap();
    for (key, path) in &rules.params {
        if *key == BRIDGE {
            assert_eq!(path, &bridge);
        } else if path.starts_with(&bundle) || bundle.starts_with(path) {
            assert_eq!(*key, ABOVE);
            assert!(!rules.text.contains(&format!("(subpath (param \"{key}\"))")));
        }
    }
    assert!(aboves(&rules).contains(&bridge.parent().unwrap().to_path_buf()));
    assert!(aboves(&rules).contains(&bundle));
}

fn rules_for(paths: &Paths, mark: &Mark) -> io::Result<Rules> {
    rules(Cli::Codex, 49152, paths, mark, false)
}

#[cfg(target_os = "macos")]
#[test]
fn a_shell_starts_inside_the_whole_text_and_reaches_no_folder_of_the_users() {
    use std::process::Stdio;
    let folder = Folder::new("shell");
    let made = |name: &str| {
        let path = folder.0.join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    };
    let (users, task, tmp, home) = (
        made("Documents"),
        made("Tasks/task"),
        made("Tasks/.tmp/0123456789abcdef"),
        made("home"),
    );
    let outside = folder.0.join("outside");
    std::fs::write(&outside, "kept out").unwrap();
    let place = Places::make(&folder.0.join("places")).unwrap();
    let config = folder.0.join("Tasks/task.json");
    let paths = Paths {
        task_dir: &task,
        config: &config,
        tmp: &tmp,
        socket: &folder.0.join("Agents.sock"),
        program: Program::Folder(Path::new("/bin")),
        bridge: Path::new("/bin/sh"),
        cli_home: &home,
        claude_config: None,
        project: None,
        developer: None,
    };
    let rules = rules_for(&paths, place.mark()).unwrap();
    let wall = super::super::Wall::inside(&rules, &[]).unwrap();
    let mut command = wall.command(Path::new("/bin/sh"));
    let script = "echo made > \"$0/new\" 2>/dev/null || echo refused; \
                  /bin/cat \"$1\" 2>/dev/null || echo refused; \
                  /bin/ls \"$0\" >/dev/null 2>&1 || echo refused; \
                  echo made > \"$2/new\" && /bin/cat \"$2/new\"";
    command
        .args(["-c", script])
        .args([&users, &outside, &tmp])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (mut child, rising) = wall.start(&mut command).unwrap();
    drop(child.stdin.take());
    let risen = rising.expect("a walled start").risen();
    let output = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(risen, Ok(()), "{err}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "refused\nrefused\nrefused\nmade\n",
        "{err}"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn a_sign_ins_box_saves_claudes_sign_in_as_its_file_store_does() {
    use std::process::Stdio;
    let folder = Folder::new("claude-save");
    let made = |name: &str| {
        let path = folder.0.join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    };
    let (task, tmp, home) = (made("task"), made("tmp/0123456789abcdef"), made("home"));
    let place = Places::make(&folder.0.join("places")).unwrap();
    let none = task.join("none");
    let paths = Paths {
        task_dir: &task,
        config: &none,
        tmp: &tmp,
        socket: &none,
        program: Program::Folder(Path::new("/bin")),
        bridge: Path::new("/bin/sh"),
        cli_home: &home,
        claude_config: Some(&home.join(".claude.json")),
        project: None,
        developer: None,
    };
    let rules = rules(Cli::Claude, 49152, &paths, place.mark(), true).unwrap();
    let wall = super::super::Wall::inside(&rules, &[]).unwrap();
    let mut command = wall.command(Path::new("/bin/sh"));
    let script = r#"set -C; home="$0"; lock="$home/.storage-write.lock"
        temp="$home/.credentials.json.tmp.0123abcd"
        /bin/mkdir "$lock" || echo no-lock
        /bin/mkdir "$lock/inside" 2>/dev/null && echo inside
        printf '{}' > "$temp" || echo no-temp
        /bin/chmod 600 "$temp" || echo no-mode
        /bin/mv "$temp" "$home/.credentials.json" || echo no-rename
        /bin/rmdir "$lock" || echo no-unlock
        /bin/ln -s /tmp "$lock" 2>/dev/null && echo linked
        /bin/mkdir "$home/.credentials.json.tmp.made" 2>/dev/null && echo temp-folder
        echo ended"#;
    command
        .args(["-c", script])
        .arg(&home)
        .current_dir(&task)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (mut child, rising) = wall.start(&mut command).unwrap();
    drop(child.stdin.take());
    let risen = rising.expect("a walled start").risen();
    let output = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(risen, Ok(()), "{err}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "ended\n", "{err}");
    let saved = std::fs::read_to_string(home.join(".credentials.json"));
    assert_eq!(saved.ok().as_deref(), Some("{}"));
    assert!(!home.join(".storage-write.lock").exists());
}

#[cfg(target_os = "macos")]
#[test]
fn a_program_named_alone_starts_inside_the_whole_text() {
    use std::process::Stdio;
    let folder = Folder::new("alone");
    let made = |name: &str| {
        let path = folder.0.join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    };
    let (task, tmp, home) = (
        made("Tasks/task"),
        made("Tasks/.tmp/0123456789abcdef"),
        made("home"),
    );
    let place = Places::make(&folder.0.join("places")).unwrap();
    let config = folder.0.join("Tasks/task.json");
    let paths = Paths {
        task_dir: &task,
        config: &config,
        tmp: &tmp,
        socket: &folder.0.join("Agents.sock"),
        program: Program::File(Path::new("/bin/sh")),
        bridge: Path::new("/bin/sh"),
        cli_home: &home,
        claude_config: None,
        project: None,
        developer: None,
    };
    let rules = rules_for(&paths, place.mark()).unwrap();
    assert!(!rules.text.contains(PROGRAM_DIR));
    let wall = super::super::Wall::inside(&rules, &[]).unwrap();
    let mut command = wall.command(Path::new("/bin/sh"));
    command
        .args(["-c", "echo started"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (mut child, rising) = wall.start(&mut command).unwrap();
    drop(child.stdin.take());
    let risen = rising.expect("a walled start").risen();
    let output = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(risen, Ok(()), "{err}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "started\n",
        "{err}"
    );
}

#[test]
fn no_tty_is_allowed_after_the_bases_pty_extension() {
    for shape in shapes() {
        let text = text(&shape);
        for line in ours(&text).lines() {
            for named in ["/dev/ttys", "/dev/ptmx", "/dev/pty"] {
                let opens = line.starts_with("(allow")
                    && !line.starts_with("(allow file-read-metadata")
                    && line.contains(named);
                assert!(!opens, "{shape:?} {line}");
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_walled_shell_opens_no_terminal_of_anothers() {
    use std::process::Stdio;
    let (mut master, mut slave) = (0, 0);
    let mut name = [0 as libc::c_char; 128];
    // SAFETY: openpty writes the two descriptors and the slave's name into what's passed.
    let made = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            name.as_mut_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(made, 0);
    // SAFETY: openpty wrote a terminated name.
    let tty = unsafe { std::ffi::CStr::from_ptr(name.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    assert!(tty.starts_with("/dev/ttys"), "{tty}");
    let folder = Folder::new("tty");
    let made = |name: &str| {
        let path = folder.0.join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    };
    let (task, tmp, home) = (
        made("Tasks/task"),
        made("Tasks/.tmp/0123456789abcdef"),
        made("home"),
    );
    let place = Places::make(&folder.0.join("places")).unwrap();
    let config = folder.0.join("Tasks/task.json");
    let paths = Paths {
        task_dir: &task,
        config: &config,
        tmp: &tmp,
        socket: &folder.0.join("Agents.sock"),
        program: Program::Folder(Path::new("/bin")),
        bridge: Path::new("/bin/sh"),
        cli_home: &home,
        claude_config: None,
        project: None,
        developer: None,
    };
    let rules = rules_for(&paths, place.mark()).unwrap();
    let wall = super::super::Wall::inside(&rules, &[]).unwrap();
    let mut command = wall.command(Path::new("/bin/sh"));
    let script = "(echo typed > \"$0\") 2>/dev/null && echo wrote || echo refused; \
                  (: < \"$0\") 2>/dev/null && echo read || echo refused";
    command
        .args(["-c", script, &tty])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (mut child, rising) = wall.start(&mut command).unwrap();
    drop(child.stdin.take());
    let risen = rising.expect("a walled start").risen();
    let output = child.wait_with_output().unwrap();
    // SAFETY: both are ours, from openpty, and closed once.
    unsafe {
        libc::close(slave);
        libc::close(master);
    }
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(risen, Ok(()), "{err}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "refused\nrefused\n",
        "{err}"
    );
}

#[test]
fn an_apps_developer_folder_is_taken_in_its_one_form_alone() {
    for taken in [
        "/Applications/Xcode.app/Contents/Developer",
        "/Applications/Xcode-beta.app/Contents/Developer",
    ] {
        assert_eq!(
            developer::developer_folder(Path::new(taken)),
            Some(Path::new(taken))
        );
    }
    for refused in [
        "/Library/Developer/CommandLineTools",
        "/Applications",
        "/Applications/Xcode.app",
        "/Applications/Xcode.app/Contents",
        "/Users/someone/Applications/Xcode.app/Contents/Developer",
        "/Applications/Tools/Xcode.app/Contents/Developer",
        "/Applications/A.app/B.app/Contents/Developer",
        "/Applications/Xcode.app/Contents/Developer/..",
        "/Applications/../Applications/Xcode.app/Contents/Developer",
        "/Applications/Xcode.app/Contents/Developer/.",
        "/Applications/Xcode.app/Contents/Developer/",
        "/Applications//Xcode.app/Contents/Developer",
        "/Applications/./Xcode.app/Contents/Developer",
        "Applications/Xcode.app/Contents/Developer",
        "/Applications/.Xcode.app/Contents/Developer",
        "/Applications/.app/Contents/Developer",
        "/Applications/Xcode/Contents/Developer",
        "/Volumes/Other/Applications/Xcode.app/Contents/Developer",
        "/private/Applications/Xcode.app/Contents/Developer",
        "/",
        "",
    ] {
        assert_eq!(
            developer::developer_folder(Path::new(refused)),
            None,
            "{refused}"
        );
    }
}

#[cfg(unix)]
#[test]
fn the_developer_folder_is_taken_only_as_an_administrator_left_it() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    let folder = Folder::new("developer");
    let root = std::fs::canonicalize(&folder.0).unwrap();
    let owner = std::fs::metadata(&root).unwrap().uid();
    let select = root.join("private/var/select");
    let app = root.join("Applications/Xcode.app");
    let developer_dir = app.join("Contents/Developer");
    std::fs::create_dir_all(&select).unwrap();
    std::fs::create_dir_all(&developer_dir).unwrap();
    let mode = |path: &Path, mode: u32| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap()
    };
    for each in [&select, &app, &app.join("Contents"), &developer_dir] {
        mode(each, 0o755);
    }
    let link = select.join("developer_dir");
    let point = |target: &str| {
        _ = std::fs::remove_file(&link);
        symlink(target, &link).unwrap();
    };
    let home = root.join("home");
    let taken = |owner: u32, home: &Path| developer::developer(&root, owner, home);
    assert_eq!(taken(owner, &home), None, "no link");
    point("/Applications/Xcode.app/Contents/Developer");
    assert_eq!(taken(owner, &home), Some(developer_dir.clone()));
    assert_eq!(taken(owner + 1, &home), None, "another owner");
    for each in [&select, &app, &app.join("Contents"), &developer_dir] {
        mode(each, 0o775);
        assert_eq!(taken(owner, &home), None, "{each:?} group");
        mode(each, 0o757);
        assert_eq!(taken(owner, &home), None, "{each:?} others");
        mode(each, 0o755);
    }
    for each in [app.clone(), app.join("Contents"), developer_dir.clone()] {
        let aside = each.with_extension("real");
        std::fs::rename(&each, &aside).unwrap();
        symlink(&aside, &each).unwrap();
        assert_eq!(taken(owner, &home), None, "{each:?} a link");
        std::fs::remove_file(&each).unwrap();
        std::fs::rename(&aside, &each).unwrap();
    }
    assert_eq!(taken(owner, &home), Some(developer_dir.clone()));
    for target in [
        "/Library/Developer/CommandLineTools",
        "/Applications/Xcode.app",
        "/Applications/Xcode.app/Contents/Developer/../Developer",
    ] {
        point(target);
        assert_eq!(taken(owner, &home), None, "{target}");
    }
    point("/Applications/Xcode.app/Contents/Developer");
    assert_eq!(
        taken(owner, &root.join("Applications")),
        None,
        "in the home"
    );
    assert_eq!(taken(owner, &root), None, "the home holds it");
    assert_eq!(taken(owner, &home), Some(developer_dir));
}

#[test]
fn the_developer_folder_is_its_parameter_and_never_in_the_text() {
    let line = format!(
        "(allow file-read* file-test-existence file-map-executable \
         (subpath (param \"{DEVELOPER}\")))"
    );
    for shape in shapes() {
        let text = text(&shape);
        let named: Vec<&str> = (text.lines())
            .filter(|each| each.contains(DEVELOPER))
            .collect();
        match shape.developer {
            true => assert_eq!(named, [line.as_str()], "{shape:?}"),
            false => assert!(named.is_empty(), "{shape:?}"),
        }
        for never in ["Applications", "Xcode", "SharedFrameworks", "/Contents/"] {
            assert!(!text.contains(never), "{shape:?} {never}");
        }
    }
}

#[cfg(unix)]
#[test]
fn the_developer_folder_joins_only_while_the_parameters_fit() {
    let folder = Folder::new("developer-rules");
    let made = |name: &str| {
        let path = folder.0.join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    };
    let (task, tmp, program, home) = (
        made("Tasks/task"),
        made("Tasks/.tmp/0123456789abcdef"),
        made("program"),
        made("home"),
    );
    let developer_dir = made("Applications/Xcode.app/Contents/Developer");
    let bridge = made("ilo.app/Contents/MacOS").join("mcp-bridge");
    std::fs::write(&bridge, "").unwrap();
    let place = Places::make(&folder.0.join("places")).unwrap();
    let config = folder.0.join("Tasks/task.json");
    let paths = Paths {
        task_dir: &task,
        config: &config,
        tmp: &tmp,
        socket: &folder.0.join("Agents.sock"),
        program: Program::Folder(&program),
        bridge: &bridge,
        cli_home: &home,
        claude_config: None,
        project: None,
        developer: Some(&developer_dir),
    };
    let root = std::fs::canonicalize(&folder.0).unwrap();
    let up = |rules: &Rules, path: &Path| aboves(rules).iter().any(|each| each == path);
    let with = rules_for(&paths, place.mark()).unwrap();
    let real = root.join("Applications/Xcode.app/Contents/Developer");
    assert!(with.params.contains(&(DEVELOPER, real.clone())));
    for above in real.ancestors().skip(1).take(3) {
        assert!(up(&with, above), "{above:?}");
    }
    assert!(with.text.contains(&format!("(param \"{DEVELOPER}\")")));
    assert!(!with.text.contains(root.to_str().unwrap()));
    assert!(!with.text.contains("Xcode") && !with.text.contains("Applications"));
    let without = rules_for(
        &Paths {
            developer: None,
            ..paths
        },
        place.mark(),
    )
    .unwrap();
    assert!(!(without.params.iter()).any(|(key, _)| *key == DEVELOPER));
    assert!(!without.text.contains(DEVELOPER));
    assert!(!up(&without, &root.join("Applications")));
    let deep = (0..16).fold(task.clone(), |path, at| path.join(at.to_string()));
    std::fs::create_dir_all(&deep).unwrap();
    let full = rules_for(
        &Paths {
            task_dir: &deep,
            ..paths
        },
        place.mark(),
    )
    .unwrap();
    assert!(full.params.contains(&(DEVELOPER, real.clone())));
    assert_eq!(full.params.len(), with.params.len());
}
