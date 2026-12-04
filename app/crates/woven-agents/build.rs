use std::path::PathBuf;

include!("../../build_branding.rs");

fn main() {
    let app = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    branding(&app);
    helpers(&app);
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        wall_launcher(&app);
    }
}

fn wall_launcher(app: &std::path::Path) {
    for file in [
        "platform/mac/wall_launcher.sh",
        "platform/mac/wall_launcher.c",
    ] {
        println!("cargo:rerun-if-changed={}", app.join(file).display());
    }
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("wall-launcher");
    let built = std::process::Command::new("bash")
        .arg(app.join("platform/mac/wall_launcher.sh"))
        .arg(&out)
        .status();
    assert!(
        built.is_ok_and(|status| status.success()),
        "the files wall's launcher didn't compile: platform/mac/wall_launcher.sh needs cc"
    );
    println!("cargo:rustc-env=WALL_LAUNCHER={}", out.display());
}

fn helpers(app: &std::path::Path) {
    let tokens = app.join("design/tokens.toml");
    println!("cargo:rerun-if-changed={}", tokens.display());
    let text = std::fs::read_to_string(&tokens).expect("no design/tokens.toml");
    let text = format!("\n{text}");
    let table = text
        .split("\n[")
        .find(|table| table.starts_with("agents.helpers]"));
    let most = (table.into_iter().flat_map(str::lines))
        .find_map(|line| line.strip_prefix("most = "))
        .expect("no agents.helpers.most in design/tokens.toml");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("helpers.rs");
    std::fs::write(out, format!("pub const MOST: usize = {};\n", most.trim())).unwrap();
}
