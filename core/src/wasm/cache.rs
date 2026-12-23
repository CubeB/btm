//! The compiled modules kept on disk, so that only the first start with a given build compiles them.
//!
//! Compiling every module takes a second or two on a desktop and far longer on a small board. The machine code of a module is
//! written to the cache directory under a name made of the module's bytes and of everything in the runtime that decides the
//! code (its version, the target, the settings), so a file is only ever read back by a build that would produce the same one.
//!
//! The directory is `BTM_CACHE` if set, else the user's cache directory (`%LOCALAPPDATA%\btm\cache`, `$XDG_CACHE_HOME/btm`,
//! `~/.cache/btm`). `BTM_CACHE=off` compiles every time. A file of the cache is machine code that the game runs as it is:
//! the directory deserves the same care as the game's own binary.

use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use wasmtime::{Engine, Module};

fn dir() -> Option<PathBuf> {
    match std::env::var_os("BTM_CACHE") {
        Some(v) if v == "off" || v.is_empty() => return None,
        Some(v) => return Some(PathBuf::from(v)),
        None => {}
    }
    if let Some(v) = std::env::var_os("LOCALAPPDATA") {
        return Some(PathBuf::from(v).join("btm").join("cache"));
    }
    if let Some(v) = std::env::var_os("XDG_CACHE_HOME") {
        return Some(PathBuf::from(v).join("btm"));
    }
    std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".cache").join("btm"))
}

/// FNV-1a over the module's bytes: the same on every build and host, unlike the standard hasher.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |x, b| (x ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

fn file(dir: Option<PathBuf>, engine: &Engine, name: &str, wasm: &[u8]) -> Option<PathBuf> {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    engine.precompile_compatibility_hash().hash(&mut h);
    Some(dir?.join(format!("{name}-{:016x}-{:016x}.cwasm", fnv(wasm), h.finish())))
}

/// Writes `bytes` to `path` through a file of its own, so that a reader only ever finds a whole file there. Threads of one
/// process can compile the same module at once (the tests do), so the name of that file is unique to the write.
fn store(path: &Path, bytes: &[u8]) {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let Some(d) = path.parent() else { return };
    if std::fs::create_dir_all(d).is_err() {
        return;
    }
    let thread: String = format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect();
    let tmp = path.with_extension(format!("tmp{}-{thread}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
    let written = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).and_then(|mut f| f.write_all(bytes));
    if written.is_err() || std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

pub fn module(engine: &Engine, name: &str, wasm: &[u8]) -> Result<Module, String> {
    module_in(dir(), engine, name, wasm)
}

fn module_in(dir: Option<PathBuf>, engine: &Engine, name: &str, wasm: &[u8]) -> Result<Module, String> {
    let path = file(dir, engine, name, wasm);
    if let Some(p) = &path {
        if p.is_file() {
            // Safety: the file is one this function wrote for the same module bytes and the same runtime (see the module's text
            // on the trust the directory needs); a file wasmtime refuses is compiled again below.
            if let Ok(m) = unsafe { Module::deserialize_file(engine, p) } {
                return Ok(m);
            }
        }
    }
    let m = Module::new(engine, wasm).map_err(|e| e.to_string())?;
    // a cache that cannot be written costs the next start its compile and nothing else
    if let (Some(p), Ok(bytes)) = (&path, m.serialize()) {
        store(p, &bytes);
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_encoder::{CodeSection, ExportKind, ExportSection, Function, FunctionSection, Instruction, TypeSection, ValType};

    fn wasm() -> Vec<u8> {
        let mut m = wasm_encoder::Module::new();
        let mut types = TypeSection::new();
        types.ty().function([ValType::I32], [ValType::I32]);
        m.section(&types);
        let mut funcs = FunctionSection::new();
        funcs.function(0);
        m.section(&funcs);
        let mut exports = ExportSection::new();
        exports.export("f", ExportKind::Func, 0);
        m.section(&exports);
        let mut code = CodeSection::new();
        let mut f = Function::new([]);
        for _ in 0..2000 {
            f.instruction(&Instruction::LocalGet(0)).instruction(&Instruction::I32Const(7)).instruction(&Instruction::I32Mul).instruction(&Instruction::LocalSet(0));
        }
        f.instruction(&Instruction::LocalGet(0)).instruction(&Instruction::End);
        code.function(&f);
        m.section(&code);
        m.finish()
    }

    #[test]
    fn threads_compiling_one_module_into_an_empty_cache() {
        let dir = std::env::temp_dir().join(format!("btm-cache-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let engine = crate::wasm::engine();
        let wasm = wasm();
        for round in 0..2 {
            let barrier = std::sync::Barrier::new(8);
            std::thread::scope(|s| {
                for _ in 0..8 {
                    s.spawn(|| {
                        barrier.wait();
                        let m = module_in(Some(dir.clone()), &engine, "t", &wasm).unwrap_or_else(|e| panic!("round {round}: {e}"));
                        let mut store = wasmtime::Store::new(&engine, ());
                        let i = wasmtime::Instance::new(&mut store, &m, &[]).unwrap();
                        let f = i.get_typed_func::<i32, i32>(&mut store, "f").unwrap();
                        assert_eq!(f.call(&mut store, 1).unwrap(), 7i32.wrapping_pow(2000));
                    });
                }
            });
            let names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
            assert_eq!(names.len(), 1, "{names:?}");
            assert!(names[0].ends_with(".cwasm"), "{names:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_reader_finds_only_whole_files_while_threads_write() {
        let dir = std::env::temp_dir().join(format!("btm-cache-store-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("m.cwasm");
        let contents: Vec<Vec<u8>> = (0..6u8).map(|i| vec![i; 200_000 + i as usize * 50_000]).collect();
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|s| {
            let writers: Vec<_> = contents.iter().map(|c| s.spawn(|| (0..40).for_each(|_| store(&path, c)))).collect();
            for _ in 0..2 {
                s.spawn(|| {
                    while !done.load(Ordering::Relaxed) {
                        if let Ok(b) = std::fs::read(&path) {
                            assert!(contents.contains(&b), "a file of {} bytes that no writer wrote whole", b.len());
                        }
                    }
                });
            }
            writers.into_iter().for_each(|w| w.join().unwrap());
            done.store(true, Ordering::Relaxed);
        });
        let names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["m.cwasm"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
