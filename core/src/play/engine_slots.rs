//! The slots the manifest keeps in the engine (`engine` of a module's entry) and the engine's own load work.
//!
//! A native slot is a generic function `fn<C: AsContextMut<Data = Host>>(c: &mut C, args: &[Val], res: &mut [Val]) -> Result<(), crate::wasm::Error>`:
//! the arguments are the slot's kinds as the manifest gives them (`int`, `block`, `linear` as `Val::I32`, `f32`, `f64`), the result goes in `res[0]`.
//! `Module::X` and the slot's name register it in one of the area files below with the `engine_slots!` macro, and then a module's import of that
//! slot reaches it, and the engine calls it with `call_engine_slot`.
use super::machine::*;
use super::routes::Module;
use crate::wasm::{AsContextMut, Val};

macro_rules! engine_slots {
    ($( ($module:ident, $name:literal, $f:ident) ),* $(,)?) => {
        #[cfg(test)]
        pub const NATIVE: &[(Module, &str)] = &[$( (Module::$module, $name) ),*];
        pub fn native(m: Module, name: &str) -> Option<Native> {
            match (m, name) {
                $( (Module::$module, $name) => Some(|c, a, r| $f(c, a, r)), )*
                _ => { let _ = (m, name); None }
            }
        }
        pub fn call<C: AsContextMut<Data = Host>>(c: &mut C, m: Module, name: &str, a: &[Val], r: &mut [Val]) -> Option<Result<(), crate::wasm::Error>> {
            match (m, name) {
                $( (Module::$module, $name) => Some($f(c, a, r)), )*
                _ => { let _ = (c, a, r); None }
            }
        }
    };
}
pub(crate) use engine_slots;
use super::host::Host;

pub fn native_slot(m: Module, name: &str) -> Option<Native> {
    super::eslots_mission::native(m, name)
        .or_else(|| super::eslots_players::native(m, name))
        .or_else(|| super::eslots_ai::native(m, name))
        .or_else(|| super::eslots_misc::native(m, name))
}

/// Calls the engine's native slot `name` of module `m`, or None when the engine has no such slot.
pub fn call_engine_slot<C: AsContextMut<Data = Host>>(c: &mut C, m: Module, name: &str, a: &[Val], r: &mut [Val]) -> Option<Result<(), crate::wasm::Error>> {
    super::eslots_mission::call(c, m, name, a, r)
        .or_else(|| super::eslots_players::call(c, m, name, a, r))
        .or_else(|| super::eslots_ai::call(c, m, name, a, r))
        .or_else(|| super::eslots_misc::call(c, m, name, a, r))
}
