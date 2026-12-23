//! The core as a library, for a host that plays a live session (`play::session::live`).
#![allow(dead_code)]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub mod bigalloc;
pub mod commands;
pub mod console;
pub mod engine;
pub mod events;
pub mod hash;
pub mod host;
pub mod linkcheck;
pub mod loader;
#[cfg(feature = "mods")]
pub mod mods;
pub mod nan;
pub mod play;
pub mod rand;
pub mod runtime;
pub mod statehash;
pub mod wasm;

/// One call of a vector: the name and its tab separated arguments.
pub struct Call {
    pub name: String,
    pub args: Vec<String>,
}
