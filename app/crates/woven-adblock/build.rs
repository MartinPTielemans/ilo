use std::path::PathBuf;

fn main() {
    let lock = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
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
}
