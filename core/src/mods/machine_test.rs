//! The mod region in a machine: nothing of it with the base set, and the region of a set past the second load region.
use super::resolve::{Mod, Resolved};
use super::session::{activate, Session};
use crate::play::host::HOST_PAGES;
use crate::play::machine::{call_i, Machine};
use crate::play::routes::Module;
use std::sync::{Arc, Mutex};

/// The machines of these tests read the process's active set; a test elsewhere that makes a machine takes it too, so it never
/// makes one while a set is active.
pub(crate) static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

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
    let v = crate::play::lockstep::sync_hash(&mut m.store).unwrap();
    assert_eq!(crate::play::lockstep::sync_hash(&mut m.store), Ok(v));
}

fn set_with(options: &[u32], data_keys: bool) -> Resolved {
    let text = if data_keys { r#"{"format": 1, "name": "Keys", "version": "0.1", "parts": [], "data_keys": {"unit": ["btmnote"]}}"# } else { r#"{"format": 1, "name": "Notes", "version": "0.1", "parts": [], "store": 64}"# };
    let manifest = super::manifest::read(text.as_bytes()).unwrap();
    let mut r = Resolved { mods: vec![Mod { digest: [3; 32], manifest, values: vec![], files: vec![] }], modules: vec![], handlers: vec![], options: [0; 16], has_lua: false, encoding: vec![], digest: [5; 32] };
    r.options[0] = 1;
    for o in options {
        r.options[*o as usize] = 1;
    }
    r
}

fn machine_with(set: Option<Resolved>) -> Machine {
    activate(set.map(|r| Session { set: Some(Arc::new(r)), ..Default::default() }));
    let m = Machine::new();
    activate(None);
    let mut m = m.expect("the machine");
    m.init_state();
    m
}

fn data_word(m: &Machine, module: Module, name: &str) -> Option<u32> {
    m.store.data().mods.iter().find(|i| i.module == module)?.data_words.iter().find(|(n, _)| n == name).map(|(_, a)| *a)
}

/// Runs, through the scripts module's `QueryScript`, a one-script COB that reads unit value 69 (`specs/scripts.md`,
/// "The value sets") into its first local and returns it. The script has no unit: value 69 needs none.
fn query_value_69(m: &mut Machine) -> i32 {
    let sc = crate::play::machine::sim_alloc(&mut m.store, 1348).unwrap();
    let t = crate::play::machine::sim_alloc(&mut m.store, 48).unwrap();
    let code = crate::play::machine::sim_alloc(&mut m.store, 64).unwrap();
    let names = crate::play::machine::sim_alloc(&mut m.store, 32).unwrap();
    let out = crate::play::machine::sim_alloc(&mut m.store, 16).unwrap();
    let h = crate::play::machine::host(&mut m.store);
    let mem = h.mem;
    mem.fill(sc, 1348, 0);
    mem.fill(t, 48, 0);
    mem.fill(out, 16, 0);
    let ops: [u32; 9] = [0x1002_1001, 69, 0x1004_2000, 0x1002_3002, 0, 0x1002_1001, 0, 0x1006_5000, 0];
    for (i, w) in ops.iter().enumerate() {
        mem.w32(code + 4 * i as u32, *w);
    }
    mem.write(names + 8, b"Probe\0");
    mem.w32(names, names + 8);
    mem.w32(names + 4, 0);
    mem.w32(t + 4, 1);
    mem.w32(t + 24, names + 4);
    mem.w32(t + 28, names);
    mem.w32(t + 36, code);
    mem.w32(sc + 8, t);
    let found = call_i(&mut m.store, Module::Scripts, "QueryScript", &[sc as i32, (names + 8) as i32, out as i32, 0, 0, 0]).unwrap();
    assert_eq!(found, 1);
    m.store.data().mem.r32(out) as i32
}

#[test]
fn a_set_other_than_the_base_set_loads_the_mods_builds() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let base = HOST_PAGES * 65536;
    let mut plain = machine_with(None);
    for m in [Module::Scripts, Module::Units, Module::Weapons] {
        assert_eq!(data_word(&plain, m, "g_modRegion"), None, "{m:?}");
    }
    assert_eq!(query_value_69(&mut plain), 0);
    let mut off = machine_with(Some(set_with(&[], false)));
    for m in [Module::Scripts, Module::Units, Module::Weapons] {
        assert!(data_word(&off, m, "g_modRegion").is_some(), "{m:?} has no g_modRegion");
    }
    assert_eq!(query_value_69(&mut off), 0, "set 1 off");
    let at = data_word(&off, Module::Scripts, "g_modRegion").unwrap();
    assert_eq!(off.store.data().mem.r32(at), base);
    let mut on = machine_with(Some(set_with(&[1], false)));
    assert_eq!(on.store.data().mem.r32(base + 68), 1);
    assert_eq!(query_value_69(&mut on), 1, "set 1 on");
}

#[test]
fn the_custom_key_area_is_ready_for_the_loaders() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let m = machine_with(Some(set_with(&[], true)));
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    let (b, mem) = (r.base, h.mem);
    let (count, dir) = (mem.r32(b + 56), b + mem.r32(b + 60));
    let e = (0..count).map(|i| dir + 16 * i).find(|e| mem.r32(*e) == 5).expect("a directory entry of id 5");
    let (at, len) = (b + mem.r32(e + 4), mem.r32(e + 8));
    assert_eq!(len, 4194304);
    assert_eq!(at % 8, 0);
    assert_eq!(mem.r32(at), 64);
    mem.w32(at, 4000);
    mem.w32(b + 48, at + 64);
    r.start_match(&mem, 1);
    assert_eq!((mem.r32(at), mem.r32(b + 48), mem.r32(b + 52)), (64, 0, 0));
    assert!(mem.read(at + 4, 4096).iter().all(|x| *x == 0));
}

#[test]
fn a_reused_host_takes_the_default_cadence_at_each_load() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut m = machine_with(Some(set_with(&[], false)));
    m.store.data_mut().hash_every = 7;
    crate::play::load::begin_mods(m.store.data_mut(), 1);
    let h = m.store.data();
    assert_eq!(h.hash_every, 30);
    let r = h.mod_region.as_ref().unwrap();
    let a = r.layout.mods[0];
    h.mem.write(r.base + a.store, &[1; 64]);
    r.mark_store(&h.mem, 0);
    crate::play::lockstep::end_of_tick(&mut m.store, 7).unwrap();
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    assert_eq!(h.mem.read(r.base + a.store_digest, 32), super::h_sync(&[1; 64]), "tick 7 is no sync tick at 30");
}
