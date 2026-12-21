//! The mod region in a machine: nothing of it with the base set, and the region of a set past the second load region.
use super::resolve::{Mod, Resolved};
use super::session::{activate, Session};
use crate::play::host::HOST_PAGES;
use crate::play::machine::Machine;
use std::sync::{Arc, Mutex};

/// The machines of these tests read the process's active set.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

#[test]
fn the_base_set_makes_the_machine_it_makes_without_mods() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    activate(None);
    let m = Machine::new().expect("the machine");
    let h = m.store.data();
    assert!(h.mod_region.is_none());
    assert_eq!(h.mem.len(), HOST_PAGES as usize * 65536);
    let mut m = m;
    assert_eq!(crate::play::lockstep::end_of_tick(&mut m.store, 0), Ok(()));
    assert!(m.store.data().mod_sync.is_none());
}

#[test]
fn a_set_adds_its_region_after_the_second_load_region() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let manifest = super::manifest::read(br#"{"format": 1, "name": "Notes", "version": "0.1", "parts": [], "store": 1000}"#).unwrap();
    let mut r = Resolved { mods: vec![Mod { digest: [3; 32], manifest, values: vec![], files: vec![] }], modules: vec![], handlers: vec![], options: [0; 16], has_lua: false, encoding: vec![], digest: [5; 32] };
    r.options[0] = 1;
    activate(Some(Session { set: Some(Arc::new(r)), ..Default::default() }));
    let m = Machine::new();
    activate(None);
    let mut m = m.expect("the machine");
    let h = m.store.data();
    let base = HOST_PAGES * 65536;
    assert_eq!(base, 689569792);
    assert_eq!(h.mem.len(), base as usize + 65536);
    assert_eq!(h.mem.r32(base), 0x524d_5442);
    assert_eq!(h.mod_region.as_ref().unwrap().base, base);
    crate::play::lockstep::end_of_tick(&mut m.store, 0).unwrap();
    let (t, v) = m.store.data().mod_sync.unwrap();
    assert_eq!(t, 0);
    assert_eq!(crate::play::lockstep::sync_hash(&mut m.store), Ok(v));
}
