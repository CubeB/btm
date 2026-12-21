fn main() {
    println!("cargo::rustc-check-cfg=cfg(compiled)");
    // wasmtime has no 32-bit ARM back end (Cargo.toml leaves it out there), so such a build keeps the interpreter
    if std::env::var_os("CARGO_FEATURE_JIT").is_some() && std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("arm") {
        println!("cargo::rustc-cfg=compiled");
    }
}
