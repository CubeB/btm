//! The world views of economy and pathfinding, and the network group (no network in a test-mode run).
use super::machine::*;
use wasmi::{Caller, Val};

pub fn network_stub(_c: &mut Caller<'_, super::host::Host>, _p: &[Val], r: &mut [Val]) -> Result<(), wasmi::Error> {
    if let Some(x) = r.first_mut() {
        *x = Val::I32(0);
    }
    Ok(())
}

pub fn resolve_econ(_name: &str) -> Option<Native> {
    Some(network_stub as Native)
}

pub fn resolve_path(_name: &str) -> Option<Native> {
    Some(network_stub as Native)
}
