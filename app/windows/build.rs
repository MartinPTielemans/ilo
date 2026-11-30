fn main() {
    let engine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.deps/engine");
    println!(
        "cargo:rustc-link-arg={}",
        engine.join("chrome.dll.lib").display()
    );
    let name = std::fs::read_to_string("../branding/name").expect("no branding/name");
    println!("cargo:rustc-env=APP_NAME={}", name.trim());
    println!("cargo:rerun-if-changed=../branding/name");
    let product = std::fs::read_to_string("../branding/product").expect("no branding/product");
    println!("cargo:rustc-env=PRODUCT_NAME={}", product.trim());
    println!("cargo:rerun-if-changed=../branding/product");
    let sync_server = std::fs::read_to_string("../branding/sync-server");
    println!(
        "cargo:rustc-env=SYNC_SERVER={}",
        sync_server.unwrap_or_default().trim()
    );
    println!("cargo:rerun-if-changed=../branding");
    println!("cargo::rustc-check-cfg=cfg(engine_header_mismatch)");
}
