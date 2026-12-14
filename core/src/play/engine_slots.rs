//! The slots the manifest keeps in the engine, that a module imports.
use super::machine::*;
use super::routes::Module;

pub fn native_slot(_m: Module, _name: &str) -> Option<Native> {
    None
}
