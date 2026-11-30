// Adapted from OpenAI Codex (https://github.com/openai/codex),
// codex-rs/sandboxing/src/seatbelt_read_only_platform_defaults.sbpl at rust-v0.172.0, commit
// 3d86e43b075adeba2193ec5c22ac92f55afd82e6: its platform defaults for a restricted read.
// Copyright 2025 OpenAI, licensed under the Apache License, Version 2.0; see NOTICE.
//
// Taken as it is: every read, map and special file below. Changed: its one `path-ancestors` is
// written as the literal names it matches, and its firmlinks' parents lose the
// `(vnode-type DIRECTORY)` beside each, which as a second filter allows every folder's metadata.
// Left out: its metadata of all of `/var` and
// `/private/var`, which hold every user's temporary folders; `/opt/homebrew/lib` and
// `/usr/local/lib`, which aren't the system's; the app sandbox's extensions, which another
// program hands out; the syslog socket and the notification memory; and its lookups, of which
// rules.rs takes the trust ones. Added: the one name of `/private/var` a shell's start reads,
// the system's Perl, and the developer tools' pointer, their own folder and the names above it.

pub struct Allow {
    pub ops: &'static str,
    pub filter: &'static str,
    pub roots: &'static [&'static str],
}

const fn allow(ops: &'static str, filter: &'static str, roots: &'static [&'static str]) -> Allow {
    Allow { ops, filter, roots }
}

const READ: &str = "file-read* file-test-existence";
const METADATA: &str = "file-read-metadata file-test-existence";

const FRAMEWORKS: &[&str] = &[
    "/Library/Apple/System/Library/Frameworks",
    "/Library/Apple/System/Library/PrivateFrameworks",
    "/Library/Apple/usr/lib",
    "/System/Library/Frameworks",
    "/System/Library/PrivateFrameworks",
    "/System/Library/SubFrameworks",
    "/System/iOSSupport/System/Library/Frameworks",
    "/System/iOSSupport/System/Library/PrivateFrameworks",
    "/System/iOSSupport/System/Library/SubFrameworks",
    "/usr/lib",
];

pub const SYSTEM: &[Allow] = &[
    allow(
        READ,
        "subpath",
        &[
            "/Library/Apple",
            "/Library/Filesystems/NetFSPlugins",
            "/Library/Preferences/Logging",
            "/private/var/db/DarwinDirectory/local/recordStore.data",
            "/private/var/db/timezone",
            "/usr/lib",
            "/usr/share",
            "/Library/Preferences",
            "/var/db",
            "/private/var/db",
        ],
    ),
    allow("file-map-executable", "subpath", FRAMEWORKS),
    allow(
        "file-map-executable",
        "subpath",
        &["/System/Library/Extensions"],
    ),
    allow(READ, "subpath", FRAMEWORKS),
    allow(
        "file-read* file-test-existence file-map-executable",
        "subpath",
        &["/System/Library/Perl"],
    ),
    allow(
        METADATA,
        "literal",
        &[
            "/etc",
            "/tmp",
            "/var",
            "/private/etc/localtime",
            "/System",
            "/System/Volumes",
            "/System/Volumes/Data",
            "/System/Volumes/Data/private",
            "/System/Volumes/Data/Users",
        ],
    ),
    allow(METADATA, "literal", &["/private/var/select/sh"]),
    allow(METADATA, "literal", &["/private/var/select/developer_dir"]),
    allow(METADATA, "literal", &["/Library", "/Library/Developer"]),
    allow(
        "file-read* file-test-existence file-map-executable",
        "subpath",
        &["/Library/Developer/CommandLineTools"],
    ),
    allow(READ, "literal", &["/"]),
    allow(
        READ,
        "literal",
        &[
            "/dev/autofs_nowait",
            "/dev/random",
            "/dev/urandom",
            "/private/etc/master.passwd",
            "/private/etc/passwd",
            "/private/etc/protocols",
            "/private/etc/services",
        ],
    ),
    allow(
        "file-read* file-test-existence file-write-data",
        "literal",
        &["/dev/null", "/dev/zero"],
    ),
    allow(
        "file-read-data file-test-existence file-write-data",
        "subpath",
        &["/dev/fd"],
    ),
    allow(
        "file-read* file-test-existence file-write-data file-ioctl",
        "literal",
        &["/dev/dtracehelper"],
    ),
    allow("file-read*", "subpath", &["/etc", "/private/etc"]),
    allow(
        READ,
        "literal",
        &[
            "/System/Library/CoreServices",
            "/System/Library/CoreServices/.SystemVersionPlatform.plist",
            "/System/Library/CoreServices/SystemVersion.plist",
        ],
    ),
    allow(
        "file-read*",
        "literal",
        &["/private/var/db/eligibilityd/eligibility.plist"],
    ),
    allow(
        "file-read-data file-read-metadata",
        "subpath",
        &["/bin", "/sbin", "/usr/bin", "/usr/sbin", "/usr/libexec"],
    ),
    allow("file-read*", "regex", &["^/dev/fd/(0|1|2)$"]),
    allow("file-write*", "regex", &["^/dev/fd/(1|2)$"]),
    allow(
        "file-read* file-write*",
        "literal",
        &["/dev/null", "/dev/tty"],
    ),
    allow(
        "file-read-metadata",
        "literal",
        &["/dev", "/dev/stdin", "/dev/stdout", "/dev/stderr"],
    ),
    allow(
        "file-read-metadata",
        "regex",
        &["^/dev/.*$", "^/dev/tty[^/]*$", "^/dev/pty[^/]*$"],
    ),
];

const CALLS: &str = "\
(allow system-mac-syscall (mac-policy-name \"vnguard\"))
(allow system-mac-syscall (require-all (mac-policy-name \"Sandbox\") (mac-syscall-number 67)))
(allow system-fsctl (fsctl-command FSIOC_CAS_BSDFLAGS))
";

pub fn text() -> String {
    let mut text = String::from(CALLS);
    for allow in SYSTEM {
        let filters: Vec<String> = (allow.roots.iter())
            .map(|root| format!("({} \"{root}\")", allow.filter))
            .collect();
        text.push_str(&format!("(allow {} {})\n", allow.ops, filters.join(" ")));
    }
    text
}
