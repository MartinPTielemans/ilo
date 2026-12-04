use std::path::PathBuf;

include!("../../build_tokens.rs");

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tokens = root.join("design/tokens.toml");
    println!("cargo:rerun-if-changed={}", tokens.display());
    let tokens_text = std::fs::read_to_string(&tokens).expect("no design/tokens.toml");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("tokens.rs");
    let generated = tokens_rs(&tokens_text);
    if std::fs::read_to_string(&out).is_ok_and(|current| current == generated) {
        return;
    }
    std::fs::write(out, generated).unwrap();
}
