use std::path::{Path, PathBuf};

fn write_if_changed(path: &Path, text: &str) {
    if std::fs::read_to_string(path).is_ok_and(|current| current == text) {
        return;
    }
    std::fs::write(path, text).unwrap();
}

fn watch(root: &Path, files: &[&str]) {
    for file in files {
        println!("cargo:rerun-if-changed={}", root.join(file).display());
    }
}

fn wall_launcher(root: &Path) {
    watch(
        root,
        &[
            "platform/mac/wall_launcher.sh",
            "platform/mac/wall_launcher.c",
        ],
    );
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("wall-launcher");
    let built = std::process::Command::new("bash")
        .arg(root.join("platform/mac/wall_launcher.sh"))
        .arg(&out)
        .status();
    assert!(
        built.is_ok_and(|status| status.success()),
        "the files wall's launcher didn't compile: platform/mac/wall_launcher.sh needs cc"
    );
    println!("cargo:rustc-env=WALL_LAUNCHER={}", out.display());
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let header = root.join("../core/public/browser_core.h");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();

    println!("cargo::rustc-check-cfg=cfg(engine_header_mismatch)");
    let header_text = std::fs::read_to_string(&header).expect("couldn't read the core's header");
    native(&root, &header, &os);
    if os == "macos" {
        wall_launcher(&root);
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let bindings = out_dir.join("browser_core.rs");
    let seen = out_dir.join("browser_core.h.seen");
    if !bindings.exists() || std::fs::read_to_string(&seen).ok().as_deref() != Some(&header_text) {
        let generated = bindgen::Builder::default()
            .header(header.to_string_lossy())
            .allowlist_function("bc_.*")
            .allowlist_type("bc_.*")
            .allowlist_var("BC_.*")
            .derive_default(true)
            .rust_edition(bindgen::RustEdition::Edition2024)
            .generate()
            .expect("couldn't read the core's header");
        write_if_changed(&bindings, &generated.to_string());
        std::fs::write(&seen, &header_text).unwrap();
    }

    let name = match std::env::var_os("CARGO_FEATURE_REWORK") {
        Some(_) => root.join("branding/rework/name"),
        None => root.join("branding/name"),
    };
    let name_text = std::fs::read_to_string(&name).expect("no branding/name");
    println!("cargo:rustc-env=APP_NAME={}", name_text.trim());
    println!("cargo:rerun-if-changed={}", name.display());
    let id = match std::env::var_os("CARGO_FEATURE_REWORK") {
        Some(_) => root.join("branding/rework/id"),
        None => root.join("branding/id"),
    };
    let id_text = std::fs::read_to_string(&id).expect("no branding/id");
    println!("cargo:rustc-env=APP_ID={}", id_text.trim());
    println!("cargo:rerun-if-changed={}", id.display());
    if std::env::var_os("CARGO_FEATURE_REWORK").is_some() {
        println!("cargo:rustc-env=APP_REWORK=1");
    }
    let product = root.join("branding/product");
    let product_text = std::fs::read_to_string(&product).expect("no branding/product");
    println!("cargo:rustc-env=PRODUCT_NAME={}", product_text.trim());
    println!("cargo:rerun-if-changed={}", product.display());
    let command = match std::env::var_os("CARGO_FEATURE_REWORK") {
        Some(_) => {
            let file = root.join("branding/rework/command");
            println!("cargo:rerun-if-changed={}", file.display());
            std::fs::read_to_string(&file).expect("no branding/rework/command")
        }
        None => product_text.clone(),
    };
    let command = command.trim();
    println!("cargo:rustc-env=COMMAND_NAME={command}");
    println!(
        "cargo:rustc-env=PRODUCT_AS={}_AS",
        command.to_uppercase().replace('-', "_")
    );
    println!(
        "cargo:rustc-env=PRODUCT_SESSION={}_SESSION",
        command.to_uppercase().replace('-', "_")
    );
    for (file, variable) in [
        ("branding/site", "APP_SITE"),
        ("branding/issues", "APP_ISSUES"),
    ] {
        let path = root.join(file);
        let url = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no {file}"));
        println!("cargo:rustc-env={variable}={}", url.trim());
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let sync_server = std::fs::read_to_string(root.join("branding/sync-server"));
    println!(
        "cargo:rustc-env=SYNC_SERVER={}",
        sync_server.unwrap_or_default().trim()
    );
    println!("cargo:rerun-if-changed={}", root.join("branding").display());
    let lock = root.join("Cargo.lock");
    let lock_text = std::fs::read_to_string(&lock).expect("no Cargo.lock");
    let adblock = lock_text
        .split("[[package]]")
        .find(|package| {
            package
                .lines()
                .any(|line| line.trim() == "name = \"adblock\"")
        })
        .and_then(|package| {
            package
                .lines()
                .find_map(|line| line.trim().strip_prefix("version = \""))
        })
        .and_then(|version| version.strip_suffix('"'))
        .expect("no adblock in Cargo.lock");
    println!("cargo:rustc-env=ADBLOCK_VERSION={adblock}");
    println!("cargo:rerun-if-changed={}", lock.display());
    println!("cargo:rerun-if-changed={}", header.display());

    let tokens = root.join("design/tokens.toml");
    let tokens_text = std::fs::read_to_string(&tokens).expect("no design/tokens.toml");
    write_if_changed(&out_dir.join("tokens.rs"), &tokens_rs(&tokens_text));
    println!("cargo:rerun-if-changed={}", tokens.display());
}

fn native(root: &Path, header: &Path, os: &str) {
    let mut host = cc::Build::new();
    host.cpp(true)
        .include(root.join("../core/public"))
        .define("NDEBUG", None);
    match os {
        "macos" => {
            let sources = [
                "platform/mac/host.mm",
                "platform/mac/drive.mm",
                "platform/mac/menu_window.mm",
                "platform/mac/glass.mm",
                "platform/mac/emoji.mm",
                "platform/mac/needs_you.mm",
                "platform/mac/updates.mm",
                "platform/mac/scripting.mm",
            ];
            watch(
                root,
                &[
                    "platform/host.h",
                    "platform/mac/glass.h",
                    "platform/mac/menu_window.h",
                ],
            );
            watch(root, &sources);
            host.files(sources)
                .flag("-std=c++20")
                .flag("-fobjc-arc")
                .flag(format!("-F{}", root.join(".deps/Sparkle").display()));
        }
        "windows" => {
            let sources = [
                "platform/windows/host.cc",
                "platform/windows/drive.cc",
                "platform/windows/updates.cc",
                "platform/windows/ed25519.cc",
            ];
            watch(root, &["platform/host.h"]);
            watch(root, &sources);
            host.files(sources)
                .flag("/std:c++20")
                .flag("/utf-8")
                .flag("/EHsc")
                .flag("/bigobj")
                .define("UNICODE", None)
                .define("_UNICODE", None);
            for name in [
                "UPDATE_PUBLIC_KEY",
                "UPDATE_FEED",
                "UPDATE_FEED_NIGHTLY",
                "APP_TRACK",
            ] {
                println!("cargo:rerun-if-env-changed={name}");
            }
            let key_file = root.join("branding/update-key");
            println!("cargo:rerun-if-changed={}", key_file.display());
            println!("cargo:rerun-if-changed={}", root.join("branding").display());
            let key = match std::env::var("UPDATE_PUBLIC_KEY") {
                Ok(key) if !key.is_empty() => key,
                _ => std::fs::read_to_string(&key_file)
                    .map(|key| key.split_whitespace().collect())
                    .unwrap_or_default(),
            };
            let env = |name| {
                std::env::var(name)
                    .ok()
                    .filter(|value: &String| !value.is_empty())
            };
            let prod = std::env::var_os("CARGO_FEATURE_PROD").is_some();
            let local = |feed: String| feed.starts_with("http://127.0.0.1:");
            let check = !prod && env("UPDATE_FEED").is_some_and(local);
            if (prod || check) && !key.is_empty() {
                let feed = env("UPDATE_FEED").unwrap_or_else(|| {
                    std::fs::read_to_string(root.join("branding/update-feed"))
                        .expect("no branding/update-feed")
                });
                let nightly = match check {
                    true => env("UPDATE_FEED_NIGHTLY").unwrap_or_default(),
                    false => env("UPDATE_FEED_NIGHTLY").unwrap_or_else(|| {
                        std::fs::read_to_string(root.join("branding/update-feed-nightly"))
                            .unwrap_or_default()
                    }),
                };
                let quoted = |value: &str| format!("\"{value}\"");
                host.define("UPDATE_FEED", quoted(feed.trim()).as_str())
                    .define("UPDATE_FEED_NIGHTLY", quoted(nightly.trim()).as_str())
                    .define("UPDATE_PUBLIC_KEY", quoted(&key).as_str())
                    .define("APP_VERSION", quoted(env!("CARGO_PKG_VERSION")).as_str())
                    .define("APP_BUILD", quoted(&build_number(&root)).as_str());
                if check {
                    host.define("UPDATE_CHECK_BUILD", None);
                }
            }
            if env("APP_TRACK").as_deref() == Some("nightly") {
                host.define("APP_NIGHTLY", None);
            }
        }
        "linux" => {
            let id = std::fs::read_to_string(root.join("branding/id")).expect("no branding/id");
            println!(
                "cargo:rerun-if-changed={}",
                root.join("branding/id").display()
            );
            watch(root, &["platform/host.h", "platform/linux/host.cc"]);
            host.file("platform/linux/host.cc")
                .flag("-std=c++20")
                .define("APP_ID", format!("\"{}\"", id.trim()).as_str());
        }
        other => panic!("no host for {other}"),
    }
    host.compile("host");

    if os == "windows" {
        let engine = root.join(".deps/engine");
        println!(
            "cargo:rustc-link-arg-bin=Browser={}",
            engine.join("chrome.dll.lib").display()
        );
        for lib in [
            "user32",
            "gdi32",
            "dwmapi",
            "shell32",
            "ole32",
            "comctl32",
            "comdlg32",
            "windowscodecs",
            "uuid",
            "windowsapp",
            "advapi32",
            "winhttp",
            "bcrypt",
        ] {
            println!("cargo:rustc-link-lib={lib}");
        }
    } else if os == "macos" {
        let frameworks = root.join(".deps/Chromium.app/Contents/Frameworks");
        for arg in [
            format!("-F{}", frameworks.display()),
            "-framework".into(),
            "Chromium Framework".into(),
            "-Wl,-rpath,@executable_path/../Frameworks".into(),
        ] {
            println!("cargo:rustc-link-arg-bin=Browser={arg}");
        }
        println!("cargo:rustc-link-lib=framework=Cocoa");
        println!("cargo:rustc-link-lib=framework=UserNotifications");
        println!("cargo:rustc-link-lib=framework=CoreServices");
        println!("cargo:rustc-link-lib=framework=Security");
        println!("cargo:rustc-link-lib=framework=CoreText");
        println!("cargo:rustc-link-lib=framework=ImageIO");
        println!("cargo:rustc-link-lib=framework=UniformTypeIdentifiers");
        println!("cargo:rustc-link-lib=framework=AVFoundation");
        println!("cargo:rustc-link-lib=framework=CoreMedia");
        println!("cargo:rustc-link-lib=framework=VideoToolbox");
        translator_swift(root);
    }

    if let Some(why) = engine_mismatch(&root.join(".deps/Chromium.app"), header) {
        println!("cargo:rustc-cfg=engine_header_mismatch");
        println!("cargo:rustc-env=ENGINE_HEADER_MISMATCH={why}");
    }
}

fn translator_swift(root: &Path) {
    let source = root.join("platform/mac/translate.swift");
    println!("cargo:rerun-if-changed={}", source.display());
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let library = out.join("libilo_translate.a");
    let xcrun = |args: &[&str]| -> String {
        let run = std::process::Command::new("xcrun").args(args).output();
        let run = run.expect("no xcrun, for the translator's Swift");
        assert!(run.status.success(), "xcrun {args:?} failed");
        String::from_utf8_lossy(&run.stdout).trim().to_owned()
    };
    let sdk = xcrun(&["--sdk", "macosx", "--show-sdk-path"]);
    let swiftc = PathBuf::from(xcrun(&["--find", "swiftc"]));
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        other => other,
    }
    .to_owned();
    let minimum = std::env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_else(|_| "15.0".into());
    let stamp = out.join("libilo_translate.stamp");
    let compiler = std::fs::metadata(&swiftc).ok();
    let wanted = format!(
        "{arch} {minimum} {sdk} {} {:?} {:?}",
        swiftc.display(),
        compiler.as_ref().and_then(|meta| meta.modified().ok()),
        compiler.as_ref().map(|meta| meta.len()),
    );
    let modified = |path: &Path| {
        std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok()
    };
    let current = modified(&library)
        .zip(modified(&source))
        .is_some_and(|(built, edited)| built >= edited)
        && std::fs::read_to_string(&stamp).is_ok_and(|text| text == wanted);
    if !current {
        build_translator(&swiftc, &sdk, &arch, &minimum, &library, &source);
        std::fs::write(&stamp, &wanted).unwrap();
    }
    let toolchain = swiftc.parent().and_then(Path::parent).unwrap();
    for arg in [
        library.display().to_string(),
        format!("-L{sdk}/usr/lib/swift"),
        format!("-L{}", toolchain.join("lib/swift/macosx").display()),
        "-Wl,-rpath,/usr/lib/swift".into(),
    ] {
        println!("cargo:rustc-link-arg-bin=Browser={arg}");
    }
}

fn build_translator(
    swiftc: &Path,
    sdk: &str,
    arch: &str,
    minimum: &str,
    library: &Path,
    source: &Path,
) {
    let status = std::process::Command::new(swiftc)
        .args([
            "-parse-as-library",
            "-O",
            "-swift-version",
            "5",
            "-static",
            "-emit-library",
        ])
        .args(["-module-name", "IloTranslate", "-sdk", sdk])
        .arg("-target")
        .arg(format!("{arch}-apple-macos{minimum}"))
        .arg("-o")
        .arg(library)
        .arg(source)
        .status()
        .expect("couldn't run swiftc");
    assert!(
        status.success(),
        "swiftc couldn't build {}",
        source.display()
    );
}

fn engine_mismatch(link: &Path, header: &Path) -> Option<String> {
    let engine = std::fs::canonicalize(link).ok()?;
    println!("cargo:rerun-if-changed={}", link.display());
    if engine
        .components()
        .any(|part| part.as_os_str() == "prebuilt")
    {
        return None;
    }
    let built = engine.parent()?.join("browser_core.h.built");
    println!("cargo:rerun-if-changed={}", built.display());
    let engine = engine.display();
    let header_text = std::fs::read(header).ok()?;
    match std::fs::read(&built) {
        Ok(text) if text == header_text => None,
        Ok(_) if keeps_abi(header, &built) => {
            println!(
                "cargo:warning=the engine at {engine} was built from a core/public/browser_core.h \
                 that differs from this checkout's only in comments, spacing, new constants and \
                 types, and what this checkout appends to bc_host and bc_api, so it fits; it \
                 lacks those additions until engine/build.sh [dev]"
            );
            None
        }
        Ok(_) => Some(format!(
            "the engine at {engine} was built from another core/public/browser_core.h than this \
             checkout's, so the app would call it with shifted functions and layouts. Build it \
             from this checkout with engine/build.sh [dev], or link another with ./setup.sh."
        )),
        Err(_) => Some(format!(
            "the engine at {engine} doesn't say which core/public/browser_core.h it was built \
             from. Run engine/build.sh [dev] to record it."
        )),
    }
}

fn keeps_abi(header: &Path, built: &Path) -> bool {
    let Some(checkout) = header.ancestors().nth(3) else {
        return false;
    };
    let script = checkout.join("tools/core-same.sh");
    println!("cargo:rerun-if-changed={}", script.display());
    std::process::Command::new("bash")
        .arg(&script)
        .arg("--abi-files")
        .arg(built)
        .arg(header)
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn build_number(root: &std::path::Path) -> String {
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(root)
            .output();
        let out = out.expect("a release build needs git");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    assert!(
        git(&["rev-parse", "--is-shallow-repository"]) == "false",
        "a release build needs the whole history: git fetch --unshallow"
    );
    for path in [
        git(&["rev-parse", "--git-path", "HEAD"]),
        git(&["rev-parse", "--git-path", "refs"]),
    ] {
        println!("cargo:rerun-if-changed={}", root.join(path).display());
    }
    git(&["rev-list", "--count", "HEAD"])
}

fn tokens_rs(toml: &str) -> String {
    let mut out =
        String::from("// Generated by build.rs from design/tokens.toml; edit that file.\n");
    let (mut path, mut closed, mut docs) =
        (Vec::<&str>::new(), Vec::<String>::new(), String::new());
    for (n, line) in toml.lines().enumerate() {
        let line = line.trim();
        let ident = |name: &str| {
            if !name.starts_with(|c: char| c.is_ascii_lowercase())
                || !name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                fail(n, line, "names are kebab-case");
            }
            name.replace('-', "_")
        };
        let number = |value: &str| match value.strip_prefix("0x") {
            Some(hex) if hex.chars().all(|c| c.is_ascii_hexdigit() || c == '_') => "u32",
            Some(_) => fail(n, line, "not a hex number"),
            None if value.chars().all(|c| c.is_ascii_digit() || c == '_') => "u32",
            None if value.replace('_', "").parse::<f64>().is_ok() => "f32",
            None => match value
                .strip_prefix('"')
                .and_then(|value| value.strip_suffix('"'))
            {
                Some(word) if word.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ') => "&str",
                _ => fail(n, line, "not a number or a word"),
            },
        };
        if line.is_empty() {
            docs.clear();
        } else if let Some(comment) = line.strip_prefix('#') {
            docs += &format!("///{comment}\n");
        } else if let Some(table) = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'))
        {
            let table: Vec<&str> = table.split('.').collect();
            let shared = path.iter().zip(&table).take_while(|(a, b)| a == b).count();
            for depth in (shared..path.len()).rev() {
                closed.push(path[..=depth].join("."));
                out += "}\n";
            }
            if shared == table.len() || closed.contains(&table.join(".")) {
                fail(
                    n,
                    line,
                    "a table comes once, with the tables inside it right after it",
                );
            }
            for name in &table[shared..] {
                out += &format!("{docs}pub mod {} {{\n", ident(name));
            }
            (path, docs) = (table, String::new());
        } else if let Some((key, value)) = line.split_once('=') {
            if path.is_empty() {
                fail(n, line, "a key outside a table");
            }
            let value = value
                .split_once('#')
                .map_or(value, |(value, _)| value)
                .trim();
            let (ty, value) = match value
                .strip_prefix('[')
                .and_then(|value| value.strip_suffix(']'))
            {
                Some(items) => {
                    let items: Vec<&str> = items
                        .split(',')
                        .map(str::trim)
                        .filter(|i| !i.is_empty())
                        .collect();
                    let Some(ty) = items.first().map(|i| number(i)) else {
                        fail(n, line, "an empty array")
                    };
                    if items.iter().any(|i| number(i) != ty) {
                        fail(n, line, "an array of one type");
                    }
                    (
                        format!("[{ty}; {}]", items.len()),
                        format!("[{}]", items.join(", ")),
                    )
                }
                None => (number(value).to_string(), value.to_string()),
            };
            let name = ident(key.trim()).to_uppercase();
            out += &format!("{docs}pub const {name}: {ty} = {value};\n");
            docs.clear();
        } else {
            fail(n, line, "not a table, a key or a comment");
        }
    }
    out + &"}\n".repeat(path.len())
}

fn fail(n: usize, line: &str, why: &str) -> ! {
    panic!("design/tokens.toml:{}: {why}: {line}", n + 1)
}
