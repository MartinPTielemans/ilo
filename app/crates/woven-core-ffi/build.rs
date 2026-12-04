use std::path::PathBuf;

include!("../../build_branding.rs");

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    branding(&root.join("../.."));
    let header = root.join("../../../core/public/browser_core.h");
    println!("cargo:rerun-if-changed={}", header.display());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("browser_core.rs");
    bindgen::Builder::default()
        .header(header.to_string_lossy())
        .allowlist_function("bc_.*")
        .allowlist_type("bc_.*")
        .allowlist_var("BC_.*")
        .derive_default(true)
        .rust_edition(bindgen::RustEdition::Edition2024)
        .generate()
        .expect("couldn't read the core's header")
        .write_to_file(out)
        .unwrap();
}
