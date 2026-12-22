fn main() {
    println!("cargo::rustc-check-cfg=cfg(compiled)");
    // the architectures Cranelift compiles for, as in Cargo.toml, which leaves wasmtime out elsewhere: those keep the interpreter
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if std::env::var_os("CARGO_FEATURE_JIT").is_some() && matches!(arch.as_str(), "x86_64" | "aarch64" | "riscv64" | "s390x") {
        println!("cargo::rustc-cfg=compiled");
    }
}
