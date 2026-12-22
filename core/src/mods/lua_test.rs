//! The Lua runtime in a machine (`specs/lua.md`): Start, Load and Filter at the mods' load point, Lua handlers of each kind,
//! a Lua error, a trap that drops only its mod, and a mod's Lua state through a region round trip.
use super::hooks_test::{get, machine, reclaim, record, region_bytes, relocatable_entry, run_cob, set, store_bytes, units, POP_LOCAL, PUSH, RETURN};
use super::input::Entry;
use super::machine_test::ONE_AT_A_TIME;
use super::resolve::{build_base, resolve, Resolved};
use super::store::TestStore;
use super::{h_sync, hex};
use crate::play::machine::Machine;

/// A mod of one synced script, `main.lua`, a Lua handler of the script on each hook given, a store of 16 bytes and an
/// arena of 1 MiB.
pub(super) fn lua_mod(ts: &TestStore, name: &str, script: &str, hooks: &[&str]) -> Entry {
    let s = ts.put(script.as_bytes());
    let hooks: Vec<String> = hooks.iter().map(|h| format!(r#"{{"hook": "{h}", "part": "main.lua"}}"#)).collect();
    let manifest = format!(
        r#"{{"format": 1, "name": "{name}", "version": "0.1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{}", "name": "main.lua"}}], "hooks": [{}], "store": 16, "lua_memory": 1048576}}"#,
        hex(&s),
        hooks.join(", ")
    );
    Entry { digest: ts.put(manifest.as_bytes()), settings: Vec::new() }
}

pub(super) fn set_of(ts: &TestStore, mods: &[Entry]) -> Resolved {
    resolve(mods, &ts.store(), &build_base(), None).unwrap()
}

fn dropped(m: &Machine, i: usize) -> bool {
    m.store.data().mem.r32(record(m, i)) != 0
}

fn arena(m: &Machine, i: usize) -> (u32, u32) {
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    (r.base + r.layout.mods[i].arena, r.layout.mods[i].arena_size)
}

fn filter_kind(m: &Machine, k: usize) -> (u32, Vec<u8>) {
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    let f = r.base + r.layout.filters[k];
    (h.mem.r32(f + 8), h.mem.read(f + 80, 8192))
}

const NOTES: &str = r#"
local sets = 0
Mod.on("CobGetValue", function(a, value) return value + 1000 end, {subjects = {5000}})
Mod.on("CobSetValue", function(a, value, v)
  sets = sets + 1
  Store.write(0, string.pack("<i4i4", v, sets))
end)
Mod.on("AllowReclaim", function() return true end)
"#;

#[test]
fn lua_handlers_answer_each_kind_of_hook() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-kinds");
    let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Notes", NOTES, &["CobGetValue", "CobSetValue", "AllowReclaim"])]));
    assert!(!dropped(&m, 0));
    let (a, size) = arena(&m, 0);
    let mark = m.store.data().mem.r32(a);
    assert!(mark > 64 && mark < size, "Start and Load raised the in-use mark: {mark}");
    let (kind, bits) = filter_kind(&m, 0);
    assert_eq!((kind, bits[5000 / 8]), (1, 1 << (5000 % 8)), "Filter wrote the listed subject");
    assert_eq!(filter_kind(&m, 1).0, 0, "no filter: every subject");
    assert_eq!(get(&mut m, 5000), 6000, "Value: the handler's value");
    assert_eq!(get(&mut m, 5001), get_base(5001), "a subject outside the filter calls no handler");
    set(&mut m, 5000, 7);
    set(&mut m, 5000, 8);
    assert_eq!(store_bytes(&m, 0, 8), [8, 0, 0, 0, 2, 0, 0, 0], "Event: the handler wrote its store, and its state lasts");
    let us = units(&mut m);
    assert_eq!(reclaim(&mut m, us[1], us[2]), 1, "Allow: true is a yes");
}

/// What the engine's own answer to CobGetValue is for a value number no handler hears.
fn get_base(_n: u32) -> i32 {
    0
}

#[test]
fn a_lua_error_fails_the_handler_and_the_mod_runs_on() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-error");
    let script = r#"
local calls = 0
Mod.on("CobGetValue", function(a, value)
  calls = calls + 1
  if calls == 1 then error("first call") end
  if calls == 2 then return "no" end
  return value + calls
end)
"#;
    let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Erring", script, &["CobGetValue"])]));
    assert_eq!(get(&mut m, 5000), 0, "an error: no value");
    assert_eq!(get(&mut m, 5000), 0, "a bad answer: no value");
    assert_eq!(get(&mut m, 5000), 5003);
    assert!(!dropped(&m, 0));
}

#[test]
fn a_trap_drops_only_its_mod_and_the_runtime_runs_on() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-trap");
    // the pattern match backtracks in C, uncounted by the instruction limit, until the call's fuel runs out
    let spin = r#"
Mod.on("CobGetValue", function(a, value)
  if value == 5001 then string.find(string.rep("a", 60000), ".-.-.-b") end
  return value + 1
end)
"#;
    let other = r#"Mod.on("CobGetValue", function(...) return select(7, ...) + select(2, ...) end)"#;
    let set_ = set_of(&ts, &[lua_mod(&ts, "Spin", spin, &["CobGetValue"]), lua_mod(&ts, "Other", other, &["CobGetValue"])]);
    let mut m = machine(&set_);
    assert_eq!(get(&mut m, 5000), 10001);
    assert_eq!(get(&mut m, 5001), 5001, "the trapping handler fails, and the other adds the value number to the engine's value");
    assert!(dropped(&m, 0) && !dropped(&m, 1));
    assert_eq!(get(&mut m, 5000), 5000, "the dropped mod's handler is skipped");
    assert_eq!(get(&mut m, 5007), 5007);
    let mut twin = machine(&set_);
    get(&mut twin, 5000);
    get(&mut twin, 5001);
    get(&mut twin, 5000);
    get(&mut twin, 5007);
    assert_eq!(region_bytes(&m), region_bytes(&twin), "the trap left the same state on both machines");
}

#[test]
fn a_failed_load_drops_the_mod_and_its_handlers_have_the_empty_set() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-load");
    let bad = r#"
Mod.on("AllowReclaim", function() return false end)
error("stops here")
"#;
    let unregistered = r#"Mod.on("CobGetValue", function(a, value) return 1 end)"#;
    let set_ = set_of(&ts, &[lua_mod(&ts, "Bad", bad, &["AllowReclaim"]), lua_mod(&ts, "Some", unregistered, &["CobGetValue", "AllowReclaim"])]);
    let mut m = machine(&set_);
    assert!(dropped(&m, 0) && !dropped(&m, 1));
    for k in [0, 2] {
        let (kind, bits) = filter_kind(&m, k);
        assert!(kind == 1 && bits.iter().all(|b| *b == 0), "handler {k}: the empty set");
    }
    let us = units(&mut m);
    assert_eq!(reclaim(&mut m, us[1], us[2]), 0, "no handler answers: the engine's overrulable refusal stays");
    assert_eq!(get(&mut m, 5009), 1);
}

#[test]
fn a_lua_state_lives_in_its_arena_through_a_region_round_trip() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-trip");
    let counter = r#"
local n = 0
Mod.on("CobGetValue", function() n = n + 1 return n end)
"#;
    let set_ = set_of(&ts, &[lua_mod(&ts, "Counter", counter, &["CobGetValue"])]);
    let mut a = machine(&set_);
    assert_eq!(get(&mut a, 5000), 1);
    crate::play::lockstep::end_of_tick(&mut a.store, 31).unwrap();
    let (at, _) = arena(&a, 0);
    let mark = a.store.data().mem.r32(at) as usize;
    let digest = {
        let h = a.store.data();
        let r = h.mod_region.as_ref().unwrap();
        h.mem.read(r.base + r.layout.mods[0].arena_digest, 32)
    };
    assert_eq!(digest, h_sync(&a.store.data().mem.read(at, mark)), "mod 0's arena is hashed at position 1, tick 31, up to its in-use mark");
    let bytes = region_bytes(&a);
    assert_eq!(get(&mut a, 5000), 2);
    let mut b = machine(&set_);
    {
        let h = b.store.data();
        h.mem.write(h.mod_region.as_ref().unwrap().base, &bytes);
    }
    assert_eq!(get(&mut b, 5000), 2, "the restored arena goes on from the saved state");
    assert_eq!(region_bytes(&a), region_bytes(&b));
}

#[test]
fn a_trap_in_message_drops_its_mod_and_another_lua_mod_runs_on() {
    use std::sync::atomic::Ordering;
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-message-trap");
    let erring = r#"Mod.on("CobGetValue", function(a, value) if value == 5001 then error("told by Message") end return 1 end)"#;
    let other = r#"Mod.on("CobGetValue", function(...) return select(7, ...) + select(2, ...) end)"#;
    let set_ = set_of(&ts, &[lua_mod(&ts, "Erring", erring, &["CobGetValue"]), lua_mod(&ts, "Other", other, &["CobGetValue"])]);
    let mut m = machine(&set_);
    assert_eq!(get(&mut m, 5000), 5001);
    super::lua::MESSAGE_FUEL.store(0, Ordering::SeqCst);
    let got = get(&mut m, 5001);
    super::lua::MESSAGE_FUEL.store(110_000_000, Ordering::SeqCst);
    assert_eq!(got, 5001, "the error fails the handler; the other mod answers");
    assert!(dropped(&m, 0) && !dropped(&m, 1), "Message trapped after the run: its mod is dropped");
    assert_eq!(get(&mut m, 5000), 5000, "the runtime was put back and runs the other mod");
    assert_eq!(get(&mut m, 5007), 5007);
}

#[test]
fn a_value_number_out_of_range_reaches_only_a_handler_of_every_subject() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-cob-range");
    let listed = lua_mod(&ts, "Listed", r#"Mod.on("CobGetValue", function() return 1 end, {subjects = {5000, 65535}})"#, &["CobGetValue"]);
    let every = lua_mod(&ts, "Every", r#"Mod.on("CobGetValue", function(u, n, a, b, c, d, current) return current + 10 end)"#, &["CobGetValue"]);
    let mut m = machine(&set_of(&ts, &[listed.clone(), every]));
    assert_eq!(get(&mut m, 5000), 11);
    assert_eq!(get(&mut m, 65535), 11);
    for n in [5001, 65536, 70000, u32::MAX] {
        assert_eq!(get(&mut m, n), 10, "value {n}: only the handler of every subject");
    }
    let mut m = machine(&set_of(&ts, &[listed]));
    assert_eq!(get(&mut m, 70000), 0, "an out-of-range number is in no list");
}

#[test]
fn a_lua_cob_set_value_send_is_applied_after_the_scripts_run() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-cob-send");
    let script = r#"
local t
Mod.on("CobSetValue", function(u, n, v) t = Mod.send(string.pack("<I4I4I4", 99, v, 0)) end, {subjects = {5000}})
Mod.on("CobGetValue", function() return t and Mod.outcome(t) or -2 end, {subjects = {5001}})
"#;
    let s = ts.put(script.as_bytes());
    let manifest = format!(
        r#"{{"format": 1, "name": "Resetter", "version": "0.1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{}", "name": "main.lua"}}], "hooks": [{{"hook": "CobSetValue", "part": "main.lua"}}, {{"hook": "CobGetValue", "part": "main.lua"}}], "sends": [99], "lua_memory": 1048576}}"#,
        hex(&s)
    );
    let mut m = machine(&set_of(&ts, &[Entry { digest: ts.put(manifest.as_bytes()), settings: Vec::new() }]));
    let us = units(&mut m);
    let off = m.store.data().off(us[1]);
    // one script: SET_UNIT_VALUE 5000 to unit 1's offset, then GET_UNIT_VALUE 5001 into its first local
    let outcome = run_cob(&mut m, &[PUSH, 5000, PUSH, off, 0x1008_2000, PUSH, 5001, 0x1004_2000, POP_LOCAL, 0, PUSH, 0, RETURN, 0]);
    assert_eq!(outcome, 2, "the reset the SET's handler sent is not yet applied while the script runs");
    let mem = m.store.data().mem;
    assert_eq!((mem.r16(us[1] + 4), mem.r16(us[1] + 6)), (0, 0x8000), "it is applied when the scripts run ends");
    assert_eq!(get(&mut m, 5001), 1);
}

#[test]
fn one_relocatable_handler_module_answers_below_and_above_the_lua_window() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-pic");
    let lua = lua_mod(&ts, "Beside", r#"Mod.on("CobGetValue", function(a, value) return 42 end, {subjects = {5001}})"#, &["CobGetValue"]);
    let without = set_of(&ts, &[relocatable_entry(&ts)]);
    let with = set_of(&ts, &[relocatable_entry(&ts), lua]);
    let mut seen = Vec::new();
    for set_ in [&without, &with] {
        let hm = set_.handler_modules();
        assert_eq!(hm.len(), 1);
        let mut m = machine(set_);
        let base = m.store.data().mod_region.as_deref().unwrap().handler_base(0);
        seen.push((hm[0].digest, base));
        assert_eq!(get(&mut m, 5000), 7001, "the handler module's answer from its window at {base}");
        assert_eq!(m.store.data().mem.r32(base + 260), base + 256, "its pointer relocated to that window");
        if set_.mods.len() == 2 {
            assert_eq!(get(&mut m, 5001), 42, "and the Lua mod's");
        }
    }
    assert_eq!(seen[0].0, seen[1].0, "one module, one digest");
    assert_eq!(seen[1].1 - seen[0].1, 3 * 1024 * 1024, "the Lua window between them");
}

/// The cost of one call of the nottoair handler of `specs/lua.md`, section 7, example 1, on a raise of four candidates, one in
/// the air, through the runtime's `Allow`. `cargo test --release --features mods[,jit] -- --ignored --nocapture lua_cost`.
#[test]
#[ignore]
fn lua_cost_of_the_nottoair_handler() {
    use super::hooks::{Kind, HOOK_BUFFER};
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-cost");
    let script = r#"
Mod.on("CanTarget", function(shooter, slot, weapon, items, current)
  local def = WeaponDefs[weapon]
  if not def or def.custom.nottoair ~= "1" then return nil end
  local out = {}
  for i = 1, #items do
    if Unit.flying(items[i]) then out[i] = false end
  end
  return out
end, {subjects = {16}})
"#;
    let s = ts.put(script.as_bytes());
    let manifest = format!(
        r#"{{"format": 1, "name": "NotToAir", "version": "0.1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{}", "name": "main.lua"}}], "hooks": [{{"hook": "CanTarget", "part": "main.lua"}}], "data_keys": {{"weapon": ["nottoair"]}}, "lua_memory": 1048576}}"#,
        hex(&s)
    );
    let set_ = set_of(&ts, &[Entry { digest: ts.put(manifest.as_bytes()), settings: Vec::new() }]);
    let mut m = machine(&set_);
    let us = units(&mut m);
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    let area = r.base + r.layout.custom_keys;
    // weapon 16's list holds nottoair = 1: the table of 256 lists, the list, its name and value
    let (table, list, text) = (area + 64, area + 64 + 4 + 4 * 256, area + 64 + 4 + 4 * 256 + 32);
    h.mem.w32(table, 256);
    h.mem.w32(table + 4 + 4 * 16, list);
    h.mem.w32(list, 1);
    h.mem.write(text, b"nottoair1");
    for (i, v) in [text, 8, text + 8, 1].iter().enumerate() {
        h.mem.w32(list + 4 + 4 * i as u32, *v);
    }
    h.mem.w32(r.base + 52, table);
    h.mem.w32(us[2] + crate::play::layout_gen::Unit::flags, 2);
    let pool = h.mem.r32(h.game + crate::play::layout_gen::Game::units);
    let unit = |a: u32| (a - (pool + crate::play::host::BLOCK_BASE)) / 280;
    let (args, cur, out) = (HOOK_BUFFER, HOOK_BUFFER + 64, HOOK_BUFFER + 128);
    for (i, w) in [unit(us[0]), 0, 16, unit(us[1]), unit(us[2]), unit(us[3]), unit(us[0])].iter().enumerate() {
        h.mem.w32(args + 4 * i as u32, *w);
    }
    let call = |m: &mut Machine| {
        let h = m.store.data();
        for j in 0..4 {
            h.mem.w32(cur + 4 * j, 1);
            h.mem.w32(out + 4 * j, 0);
        }
        super::lua::handler(&mut m.store, 0, 0, 1, Kind::Allow, args, 4, cur, out).unwrap()
    };
    assert_eq!(call(&mut m), 0);
    let h = m.store.data();
    assert_eq!((0..4).map(|j| h.mem.r32(out + 4 * j)).collect::<Vec<_>>(), [0, 2, 0, 0], "the candidate in the air is refused");
    let n = 20000;
    let t0 = std::time::Instant::now();
    for _ in 0..n {
        call(&mut m);
    }
    let ns = t0.elapsed().as_nanos() / n;
    eprintln!("nottoair handler, {}: {ns} ns a call", crate::wasm::NAME);
}

#[test]
fn the_tick_0_hash_covers_what_the_lua_load_left() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-load-hash");
    let script = "Store.save(41)\nlocal t = {1, 2, 3}\nMod.on(\"CobGetValue\", function() return #t end)\n";
    let set_ = set_of(&ts, &[lua_mod(&ts, "Loader", script, &["CobGetValue"])]);
    let loaded = |poke: bool| {
        let mut m = machine(&set_);
        if poke {
            let (at, _) = arena(&m, 0);
            let mem = m.store.data().mem;
            let last = at + mem.r32(at) - 1;
            mem.write(last, &[mem.read(last, 1)[0] ^ 1]);
        }
        crate::play::load::end_load(&mut m.store).unwrap();
        let v = crate::play::lockstep::sync_hash(&mut m.store).unwrap();
        (m, v)
    };
    let (m, v) = loaded(false);
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    let a = r.layout.mods[0];
    assert_ne!(store_bytes(&m, 0, 16), [0; 16], "Load saved to the store");
    assert_eq!(h.mem.read(r.base + a.store_digest, 32), h_sync(&store_bytes(&m, 0, 16)));
    assert_eq!(h.mem.r32(record(&m, 0) + 20), 0, "the mark is cleared");
    let (at, _) = arena(&m, 0);
    assert_eq!(h.mem.read(r.base + a.arena_digest, 32), h_sync(&h.mem.read(at, h.mem.r32(at) as usize)));
    assert_eq!(loaded(false).1, v);
    assert_ne!(loaded(true).1, v, "an arena that Load left different gives another tick-0 hash");
}

/// The cost of one GET_UNIT_VALUE that raises `CobGetValue` to a Lua handler, from the unit script's opcode to the answer on its
/// stack: a script that reads value 5000 in a loop, timed against the same loop reading a value no handler hears.
/// `cargo test --release --features mods[,jit] -- --ignored --nocapture lua_cost`.
#[test]
#[ignore]
fn lua_cost_of_a_cob_get_value() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("lua-cob-cost");
    let n: u32 = 20000;
    // stack[0] counts the reads: read the value, drop it, add 1, and loop while below n
    let reads = |value: u32| {
        vec![PUSH, value, 0x1004_2000, 0x1002_4000, 0x1002_1002, 0, PUSH, 1, 0x1003_1000, POP_LOCAL, 0, 0x1002_1002, 0, PUSH, n, 0x1005_1000, 0x1006_6000, 21, 0x1006_4000, 0, 0, RETURN, 0]
    };
    for (what, script) in [
        ("a constant", r#"Mod.on("CobGetValue", function(u, n) return n end, {subjects = {5000}})"#),
        ("a store read", r#"Mod.on("CobGetValue", function(u, n) return (string.unpack("<i4", Store.read(Mod.index, 0, 4))) end, {subjects = {5000}})"#),
    ] {
        let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Cost", script, &["CobGetValue"])]));
        assert_eq!(run_cob(&mut m, &reads(5000)), n as i32);
        let time = |m: &mut Machine, value: u32| {
            let t0 = std::time::Instant::now();
            for _ in 0..5 {
                run_cob(m, &reads(value));
            }
            t0.elapsed().as_nanos() / (5 * n as u128)
        };
        let (raised, unheard) = (time(&mut m, 5000), time(&mut m, 6000));
        eprintln!("CobGetValue to a Lua handler answering {what}, {}: {} ns a read ({raised} ns, less {unheard} ns for a read no handler hears)", crate::wasm::NAME, raised - unheard);
    }
}
