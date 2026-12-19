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
use std::path::PathBuf;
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

fn file(engine: &Engine, name: &str, wasm: &[u8]) -> Option<PathBuf> {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    engine.precompile_compatibility_hash().hash(&mut h);
    Some(dir()?.join(format!("{name}-{:016x}-{:016x}.cwasm", fnv(wasm), h.finish())))
}

pub fn module(engine: &Engine, name: &str, wasm: &[u8]) -> Result<Module, String> {
    let path = file(engine, name, wasm);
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
    if let Some(p) = &path {
        // a cache that cannot be written costs the next start its compile and nothing else
        if let (Some(d), Ok(bytes)) = (p.parent(), m.serialize()) {
            let tmp = p.with_extension(format!("tmp{}", std::process::id()));
            if std::fs::create_dir_all(d).is_ok() && std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, p).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        }
    }
    Ok(m)
}
