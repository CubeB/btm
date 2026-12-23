//! The base set changes nothing (`specs/mods.md`, section 4.12), and a set that only adds a file nobody reads changes the record
//! and the sync hash but not the match. Needs the game data: `TA_DIR` names it, and the test does nothing without it. With
//! `BTM_BASE_CORE` naming a `core` built without the `mods` feature, the base set's trace, events and record must be its.
#![cfg(feature = "mods")]
mod common;
use common::*;
use std::path::{Path, PathBuf};

#[test]
fn the_base_set_changes_nothing_and_a_set_changes_only_the_sync_hash() {
    let Some(game) = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir()) else {
        eprintln!("TA_DIR names no game data: nothing is played");
        return;
    };
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = std::env::temp_dir().join(format!("btm-mods-base-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let duel = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../netplay/scenarios/duel.txt")).unwrap();
    let text: String = duel.lines().map(|l| if l.starts_with("ticks ") { "ticks 300".to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    std::fs::write(dir.join("scenario.txt"), text).unwrap();

    let base = play(&core, &game, &dir, "base", "", &[]);
    assert!(base.said.contains("reached tick 300"), "{}", base.said);
    assert!(base.record.starts_with("btmrec 1\n"));
    if let Ok(other) = std::env::var("BTM_BASE_CORE") {
        let without = play(Path::new(&other), &game, &dir, "without", "", &[]);
        assert!(without.trace == base.trace && without.events == base.events, "the base set's trace or events differ from the build without mods");
        assert_eq!(without.record, base.record);
    }

    let store = dir.join("store");
    let data = put(&store, b"a note no game file reads\n");
    let manifest = format!(
        r#"{{"format": 1, "name": "Notes", "version": "0.1", "parts": [{{"kind": "data", "digest": "{data}", "path": "btm/notes.txt"}}], "settings": [{{"name": "bonus", "type": "int", "default": 0, "min": 0, "max": 100}}], "store": 1000}}"#
    );
    let m = put(&store, manifest.as_bytes());
    let args = vec!["--mod-store".to_string(), store.display().to_string(), "--mod-set".to_string(), m.clone(), "--mod-setting".to_string(), "1:bonus=25".to_string()];
    let set = play(&core, &game, &dir, "set", "", &args);
    assert!(set.said.contains("reached tick 300"), "{}", set.said);
    assert!(set.trace == base.trace && set.events == base.events, "a set that changes no rule changed the match");
    assert!(set.record.starts_with("btmrec 2\n"));
    let lines: Vec<&str> = set.record.lines().collect();
    assert!(lines[4].starts_with("scenario ") && lines[5].starts_with("mod_set ") && lines[6].starts_with("game_data "));
    let (hb, hs) = (hashes(&base.record), hashes(&set.record));
    assert_eq!(hb.len(), hs.len());
    assert!(hb.iter().zip(&hs).all(|(a, b)| a != b), "the sync hash with mods covers the mod-set digest");

    let replay = play(&core, &game, &dir, "replay", &format!("replay:{}", dir.join("set.btmrec").display()), &args[..2]);
    assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
    let hides = put(&store, br#"{"format": 1, "name": "Unarmed", "version": "0.1", "parts": [], "hides": ["Weapons"]}"#);
    let hides = play(&core, &game, &dir, "hides", "", &[&args[..2], &["--mod-set".to_string(), hides]].concat());
    assert!(hides.said.contains("reached tick 300"), "{}", hides.said);
    assert!(hides.trace != base.trace, "a match without the game's weapon files is the same");
    let replay = play(&core, &game, &dir, "hides-replay", &format!("replay:{}", dir.join("hides.btmrec").display()), &args[..2]);
    assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
    // unsynced data is no file of the match: every player may have its own
    let broken = put(&store, b"no model");
    let look = put(&store, format!(r#"{{"format": 1, "name": "Look", "version": "0.1", "parts": [{{"kind": "data", "digest": "{broken}", "path": "objects3d/armcom.3do", "synced": false}}]}}"#).as_bytes());
    let look = play(&core, &game, &dir, "look", "", &[&args[..], &["--client-mod".to_string(), look]].concat());
    assert!(look.trace == base.trace && look.events == base.events, "unsynced data changed the match");
    assert_eq!(hashes(&look.record), hs);

    let missing = play(&core, &game, &dir, "missing", &format!("replay:{}", dir.join("set.btmrec").display()), &["--mod-store".to_string(), dir.join("none").display().to_string()]);
    assert!(missing.said.contains(&format!("{m} is not in the store")), "{}", missing.said);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_set_with_custom_keys_and_value_set_1_reaches_the_mods_builds() {
    let Some(game) = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir()) else {
        eprintln!("TA_DIR names no game data: nothing is played");
        return;
    };
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = std::env::temp_dir().join(format!("btm-mods-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let duel = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../netplay/scenarios/duel.txt")).unwrap();
    let text: String = duel.lines().map(|l| if l.starts_with("ticks ") { "ticks 300".to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    std::fs::write(dir.join("scenario.txt"), text).unwrap();

    let mut files = files::vfs::GameFiles::new(&game);
    files.mount();
    let files::vfs::LoadOutcome::Data(fbi) = files.load(b"units\\ARMCOM.FBI") else { panic!("the game data has no units/ARMCOM.FBI") };
    let open = fbi.iter().position(|b| *b == b'{').expect("a section");
    let mut keyed = fbi[..=open].to_vec();
    keyed.extend_from_slice(b"\r\n\tBtmNote= hello btm ;");
    keyed.extend_from_slice(&fbi[open + 1..]);

    let store = dir.join("store");
    let data = put(&store, &keyed);
    let notes = put(&store, format!(r#"{{"format": 1, "name": "Notes", "version": "0.1", "parts": [{{"kind": "data", "digest": "{data}", "path": "units/ARMCOM.FBI"}}]}}"#).as_bytes());
    let keys = put(&store, br#"{"format": 1, "name": "Keys", "version": "0.1", "parts": [], "data_keys": {"unit": ["btmnote"]}}"#);
    let values = put(&store, br#"{"format": 1, "name": "Values", "version": "0.1", "parts": [], "options": {"cob_value_sets": [1]}}"#);
    let args = |list: &[&String]| {
        let l: Vec<&str> = list.iter().map(|s| s.as_str()).collect();
        vec!["--mod-store".to_string(), store.display().to_string(), "--mod-set".to_string(), l.join(",")]
    };
    let base_addr = 689569792;

    let base = play(&core, &game, &dir, "base", "", &[]);
    assert!(base.said.contains("reached tick 300"), "{}", base.said);

    // the mods builds and the custom-key area change nothing, nor do the custom keys a file holds; the file's other bytes
    // do, as any data file's
    let area = play(&core, &game, &dir, "area", "", &args(&[&keys]));
    assert!(area.trace == base.trace && area.events == base.events, "the mods builds or the custom-key area changed the match");
    let unkept = play(&core, &game, &dir, "unkept", "", &args(&[&notes]));
    let dump = dir.join("keys.region");
    let keyed_run = play_env(&core, &game, &dir, "keys", "", &args(&[&notes, &keys]), &[("CORE_MOD_REGION_DUMP", dump.display().to_string())]);
    assert!(keyed_run.said.contains("reached tick 300"), "{}", keyed_run.said);
    assert!(keyed_run.trace == unkept.trace && keyed_run.events == unkept.events, "keeping the custom keys changed the match");
    let region = std::fs::read(&dump).unwrap();
    assert_eq!(&region[..4], b"BTMR");
    assert_eq!(word(&region, 68), 0, "set 1 is off");
    let lists = unit_custom_keys(&region, base_addr);
    let with_note: Vec<_> = lists.iter().filter(|(_, k)| k.iter().any(|(n, v)| n == "btmnote" && v == "hello btm")).collect();
    assert_eq!(with_note.len(), 1, "one type has the key: {lists:?}");

    let mut huge = fbi[..=open].to_vec();
    huge.extend_from_slice(b"\r\n\tbtmhuge=");
    huge.extend(std::iter::repeat_n(b'x', 4194304));
    huge.extend_from_slice(b";");
    huge.extend_from_slice(&fbi[open + 1..]);
    let huge_data = put(&store, &huge);
    let full = put(&store, format!(r#"{{"format": 1, "name": "Huge", "version": "0.1", "parts": [{{"kind": "data", "digest": "{huge_data}", "path": "units/ARMCOM.FBI"}}]}}"#).as_bytes());
    let overflow = play(&core, &game, &dir, "full", "", &args(&[&full, &keys]));
    assert!(overflow.said.contains("mods: the custom-key area is full"), "{}", overflow.said);

    let dump1 = dir.join("values.region");
    let valued = play_env(&core, &game, &dir, "values", "", &args(&[&notes, &keys, &values]), &[("CORE_MOD_REGION_DUMP", dump1.display().to_string())]);
    assert!(valued.said.contains("reached tick 300"), "{}", valued.said);
    let region = std::fs::read(&dump1).unwrap();
    assert_eq!(word(&region, 68), 1, "set 1 is on");
    assert_eq!(unit_custom_keys(&region, base_addr), lists);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A relocatable handler module of the test below (`specs/hooks.md`, section 2): the memory, `__memory_base` (global 0),
/// `__stack_pointer` and its `hooks` imports, a fuel counter, its data words at the start of its window, and its handlers,
/// each with two i32 locals past the five arguments.
fn handler_module(imports: &[(&str, usize, bool)], handlers: &[(&str, Vec<wasm_encoder::Instruction<'static>>)]) -> Vec<u8> {
    use wasm_encoder::*;
    let mut types = TypeSection::new();
    types.ty().function([ValType::I32; 5], [ValType::I32]);
    types.ty().function([ValType::I64], []);
    types.ty().function([], [ValType::I64]);
    let mut im = ImportSection::new();
    im.import("env", "memory", MemoryType { minimum: 1, maximum: None, memory64: false, shared: false, page_size_log2: None });
    im.import("env", "__memory_base", EntityType::Global(GlobalType { val_type: ValType::I32, mutable: false, shared: false }));
    im.import("env", "__stack_pointer", EntityType::Global(GlobalType { val_type: ValType::I32, mutable: true, shared: false }));
    for (k, (n, args, ret)) in imports.iter().enumerate() {
        types.ty().function(vec![ValType::I32; *args], ret.then_some(ValType::I32));
        im.import("hooks", n, EntityType::Function(3 + k as u32));
    }
    let first = imports.len() as u32;
    let (mut funcs, mut code, mut exports, mut globals) = (FunctionSection::new(), CodeSection::new(), ExportSection::new(), GlobalSection::new());
    globals.global(GlobalType { val_type: ValType::I64, mutable: true, shared: false }, &ConstExpr::i64_const(0));
    for (i, w) in engine_core::mods::hooks::DATA_WORDS.iter().enumerate() {
        globals.global(GlobalType { val_type: ValType::I32, mutable: false, shared: false }, &ConstExpr::i32_const(4 * i as i32));
        exports.export(w, ExportKind::Global, FUEL + 1 + i as u32);
    }
    funcs.function(1);
    let mut f = Function::new([]);
    f.instruction(&Instruction::LocalGet(0)).instruction(&Instruction::GlobalSet(FUEL)).instruction(&Instruction::End);
    code.function(&f);
    funcs.function(2);
    let mut f = Function::new([]);
    f.instruction(&Instruction::GlobalGet(FUEL)).instruction(&Instruction::End);
    code.function(&f);
    exports.export("__fuel_set", ExportKind::Func, first);
    exports.export("__fuel_get", ExportKind::Func, first + 1);
    for (k, (name, body)) in handlers.iter().enumerate() {
        funcs.function(0);
        let mut f = Function::new([(2, ValType::I32)]);
        for i in step().iter().chain(body) {
            f.instruction(i);
        }
        f.instruction(&Instruction::End);
        code.function(&f);
        exports.export(name, ExportKind::Func, first + 2 + k as u32);
    }
    let mut m = Module::new();
    m.section(&types).section(&im).section(&funcs).section(&globals).section(&exports).section(&code);
    m.finish()
}

/// The fuel counter, after the two imported globals.
const FUEL: u32 = 2;

/// Fuel rule v1's step on the counter: at every function entry and loop top.
fn step() -> Vec<wasm_encoder::Instruction<'static>> {
    use wasm_encoder::{BlockType, Instruction as I};
    vec![I::GlobalGet(FUEL), I::I64Const(1), I::I64Sub, I::GlobalSet(FUEL), I::GlobalGet(FUEL), I::I64Const(0), I::I64LtS, I::If(BlockType::Empty), I::Unreachable, I::End]
}

/// Adds 1 to the u32 at `offset` of the mod's store; imports are Self, Store, StoreWrite at 0, 1, 2.
fn count_in_store(offset: i32) -> Vec<wasm_encoder::Instruction<'static>> {
    use wasm_encoder::{Instruction as I, MemArg};
    let m = MemArg { offset: 0, align: 2, memory_index: 0 };
    let w = [I::GlobalGet(0), I::I32Const(64), I::I32Add];
    let mut v = w.to_vec();
    v.extend([
        I::Call(0),
        I::Call(1),
        I::I32Const(offset),
        I::I32Add,
        I::I32Load(m),
        I::I32Const(1),
        I::I32Add,
        I::I32Store(m),
        I::I32Const(offset),
    ]);
    v.extend(w);
    v.extend([I::I32Const(4), I::Call(2), I::Drop]);
    v
}

#[test]
fn a_handler_module_sees_the_units_created_and_its_refusals_change_the_targets() {
    use wasm_encoder::{BlockType, Instruction as I, MemArg};
    let Some(game) = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir()) else {
        eprintln!("TA_DIR names no game data: nothing is played");
        return;
    };
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = std::env::temp_dir().join(format!("btm-mods-hooks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let combat = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../netplay/scenarios/combat.txt")).unwrap();
    let text: String = combat.lines().map(|l| if l.starts_with("ticks ") { "ticks 1500".to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    std::fs::write(dir.join("scenario.txt"), text).unwrap();
    let store = dir.join("store");
    let imports = [("Self", 0, true), ("Store", 1, true), ("StoreWrite", 3, true)];
    let m = MemArg { offset: 0, align: 2, memory_index: 0 };
    let refuse_all = || {
        let mut v = count_in_store(4);
        v.extend([
            I::Block(BlockType::Empty),
            I::Loop(BlockType::Empty),
        ]);
        v.extend(step());
        v.extend([
            I::LocalGet(5),
            I::LocalGet(2),
            I::I32GeU,
            I::BrIf(1),
            I::LocalGet(4),
            I::LocalGet(5),
            I::I32Const(4),
            I::I32Mul,
            I::I32Add,
            I::I32Const(2),
            I::I32Store(m),
            I::LocalGet(5),
            I::I32Const(1),
            I::I32Add,
            I::LocalSet(5),
            I::Br(0),
            I::End,
            I::End,
            I::I32Const(0),
        ]);
        v
    };
    let put_set = |refuse: bool| -> String {
        let mut c = count_in_store(0);
        c.push(I::I32Const(0));
        let mut handlers = vec![("created", c)];
        let mut hooks = vec![r#"{"hook": "UnitCreated", "part": "h", "export": "created"}"#];
        if refuse {
            handlers.push(("refuse", refuse_all()));
            hooks.push(r#"{"hook": "CanTarget", "part": "h", "export": "refuse"}"#);
        }
        let wasm = put(&store, &handler_module(&imports, &handlers));
        let manifest = format!(
            r#"{{"format": 1, "name": "Watch", "version": "0.1", "requires": {{"hooks": 1}}, "parts": [{{"kind": "module", "digest": "{wasm}", "name": "h", "fuel_budget": 100000, "imports": ["Self", "Store", "StoreWrite"]}}], "hooks": [{}], "store": 8}}"#,
            hooks.join(", ")
        );
        put(&store, manifest.as_bytes())
    };
    let layout = |digest: &str| {
        use engine_core::mods::*;
        let d: Digest = (0..32).map(|i| u8::from_str_radix(&digest[2 * i..2 * i + 2], 16).unwrap()).collect::<Vec<_>>().try_into().unwrap();
        let r = resolve::resolve(&[input::Entry { digest: d, settings: Vec::new() }], &store::Store::at(&store), &resolve::build_base(), None).unwrap();
        let region = region::Region::new(&r, 689569792, 32768, 560).unwrap();
        region.layout.mods[0].store
    };
    let at = layout(&put_set(true));
    let args = |set: String| vec!["--mod-store".to_string(), store.display().to_string(), "--mod-set".to_string(), set];

    let plain = play(&core, &game, &dir, "plain", "", &[]);
    let dump = dir.join("watch.region");
    let watch = play_env(&core, &game, &dir, "watch", "", &args(put_set(false)), &[("CORE_MOD_REGION_DUMP", dump.display().to_string())]);
    assert!(watch.said.contains("reached tick 1500"), "{}", watch.said);
    assert!(watch.trace == plain.trace && watch.events == plain.events, "an Event handler that only counts changed the match");
    let region = std::fs::read(&dump).unwrap();
    assert_eq!(word(&region, at as usize), 2, "UnitCreated reached the handler for both commanders of the load");

    let refuse = play(&core, &game, &dir, "refuse", "", &args(put_set(true)));
    assert!(refuse.said.contains("reached tick 1500"), "{}", refuse.said);
    assert!(refuse.trace != plain.trace, "refusing every CanTarget candidate changed no target");
    let replay = play(&core, &game, &dir, "replay", &format!("replay:{}", dir.join("refuse.btmrec").display()), &args(String::new())[..2]);
    assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The nottoair mod of `specs/lua.md`, section 7, example 1, counting into its store the units created (offset 0) and the air
/// candidates it refused (offset 4).
const NOTTOAIR: &str = r#"
local created, refused = 0, 0
local function save() Store.write(0, string.pack("<i4i4", created, refused)) end
Mod.on("UnitCreated", function() created = created + 1 save() end)
Mod.on("CanTarget", function(shooter, slot, weapon, items, current)
  local def = WeaponDefs[weapon]
  if not def or def.custom.nottoair ~= "1" then return nil end
  local out = {}
  for i = 1, #items do
    if Unit.flying(items[i]) then out[i] = false refused = refused + 1 end
  end
  save()
  return out
end, {key = "nottoair"})
"#;

#[test]
fn a_synced_lua_mod_refuses_air_targets_and_counts_the_units_created() {
    let Some(game) = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir()) else {
        eprintln!("TA_DIR names no game data: nothing is played");
        return;
    };
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = std::env::temp_dir().join(format!("btm-mods-lua-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // combat, with two gunships of player 0 and two anti-air kbots of player 1 among the tanks
    let combat = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../netplay/scenarios/combat.txt")).unwrap();
    let mut text: String = combat.lines().map(|l| if l.starts_with("ticks ") { "ticks 1500".to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    text.push_str("spawn 5 0 ARMBRAWL 2000 1000\nspawn 5 0 ARMBRAWL 2050 1000\nspawn 5 1 CORCRASH 1900 1000\nspawn 5 1 CORCRASH 1900 1100\n");
    std::fs::write(dir.join("scenario.txt"), text).unwrap();

    let mut files = files::vfs::GameFiles::new(&game);
    files.mount();
    let (weapon, path, keyed) = weapon_with_key(&files, "CORCRASH", "nottoair");
    let store = dir.join("store");
    let data = put(&store, &keyed);
    let manifest = |name: &str, script: &str, hooks: &[(&str, &str)]| {
        let s = put(&store, script.as_bytes());
        let hooks: Vec<String> = hooks.iter().map(|(h, _)| format!(r#"{{"hook": "{h}", "part": "main.lua"}}"#)).collect();
        put(
            &store,
            format!(r#"{{"format": 1, "name": "{name}", "version": "0.1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{s}", "name": "main.lua"}}], "hooks": [{}], "store": 8, "lua_memory": 1048576}}"#, hooks.join(", ")).as_bytes(),
        )
    };
    let keys = put(&store, format!(r#"{{"format": 1, "name": "AirKeys", "version": "0.1", "parts": [{{"kind": "data", "digest": "{data}", "path": "{path}"}}], "data_keys": {{"weapon": ["nottoair"]}}}}"#).as_bytes());
    let nottoair = manifest("NotToAir", NOTTOAIR, &[("UnitCreated", ""), ("CanTarget", "")]);
    // a mod whose handler traps (the pattern match backtracks in C until the call's fuel runs out), and one whose handler raises a Lua error
    let trap = manifest("Trap", r#"Mod.on("UnitCreated", function() string.find(string.rep("a", 60000), ".-.-.-b") end)"#, &[("UnitCreated", "")]);
    let erring = manifest("Erring", r#"Mod.on("CanTarget", function() error("no answer") end, {key = "nottoair"})"#, &[("CanTarget", "")]);
    let args = |list: &[&String]| {
        let l: Vec<&str> = list.iter().map(|s| s.as_str()).collect();
        vec!["--mod-store".to_string(), store.display().to_string(), "--mod-set".to_string(), l.join(",")]
    };

    let base = play(&core, &game, &dir, "base", "", &[]);
    assert!(base.said.contains("reached tick 1500"), "{}", base.said);
    let keyed_only = play(&core, &game, &dir, "keyed", "", &args(&[&keys]));
    assert!(keyed_only.said.contains("reached tick 1500"), "{}", keyed_only.said);

    let dump = dir.join("air.region");
    let air = play_env(&core, &game, &dir, "air", "", &args(&[&keys, &nottoair]), &[("CORE_MOD_REGION_DUMP", dump.display().to_string())]);
    assert!(air.said.contains("reached tick 1500"), "{}", air.said);
    assert!(air.trace != keyed_only.trace, "refusing {weapon}'s air targets changed no target");
    let region = std::fs::read(&dump).unwrap();
    let r = {
        use engine_core::mods::*;
        let d = unhex32(&nottoair).unwrap();
        let k = unhex32(&keys).unwrap();
        let entries = [input::Entry { digest: k, settings: Vec::new() }, input::Entry { digest: d, settings: Vec::new() }];
        let set = resolve::resolve(&entries, &store::Store::at(&store), &resolve::build_base(), None).unwrap();
        region::Region::new(&set, 689569792, 32768, 560).unwrap()
    };
    assert_eq!(word(&region, r.layout.mods[1].store as usize), 2, "UnitCreated reached the script for both commanders of the load");
    let f = r.layout.filters[1] as usize;
    assert_eq!((word(&region, f), word(&region, f + 8)), (1, 2), "the CanTarget handler's filter is the key its script registered");
    assert_eq!(&region[f + 16..f + 24], b"nottoair");
    let subjects = &region[f + 80..f + 112];
    assert!(subjects.iter().map(|b| b.count_ones()).sum::<u32>() >= 1, "the key's weapon is in the filter");

    let replay = play(&core, &game, &dir, "replay", &format!("replay:{}", dir.join("air.btmrec").display()), &args(&[])[..2]);
    assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);

    let faulty = play(&core, &game, &dir, "faulty", "", &args(&[&trap, &keys, &erring, &nottoair]));
    assert!(faulty.said.contains("reached tick 1500"), "{}", faulty.said);
    assert!(faulty.said.contains("mods: Trap: dropped: the Lua runtime trapped"), "{}", faulty.said);
    assert!(faulty.said.contains("mods: Erring: main.lua:1: no answer") && !faulty.said.contains("mods: Erring: dropped"), "{}", faulty.said);
    assert!(faulty.trace == air.trace, "the trap and the error took nothing from the other mod");
    let replay = play(&core, &game, &dir, "replay2", &format!("replay:{}", dir.join("faulty.btmrec").display()), &args(&[])[..2]);
    assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A compiled unit script (`specs/scripts.md`, "Arguments outside the block"): the 11-word header, the code, then the script
/// entry, script name and piece name tables, then the names. Authored here: no game file is read or copied.
fn cob(code: &[u32], scripts: &[(&str, u32)], pieces: &[&str]) -> Vec<u8> {
    let at_code = 44;
    let at_entries = at_code + 4 * code.len();
    let at_names = at_entries + 4 * scripts.len();
    let at_pieces = at_names + 4 * scripts.len();
    let mut text = at_pieces + 4 * pieces.len();
    let header = [4, scripts.len(), pieces.len(), code.len(), 0, 0, at_entries, at_names, at_pieces, at_code, 0];
    let mut b: Vec<u8> = header.iter().flat_map(|w| (*w as u32).to_le_bytes()).collect();
    b.extend(code.iter().flat_map(|w| w.to_le_bytes()));
    b.extend(scripts.iter().flat_map(|(_, entry)| entry.to_le_bytes()));
    let names: Vec<&str> = scripts.iter().map(|(n, _)| *n).chain(pieces.iter().copied()).collect();
    for n in &names {
        b.extend((text as u32).to_le_bytes());
        text += n.len() + 1;
    }
    for n in &names {
        b.extend(n.as_bytes());
        b.push(0);
    }
    b
}

const PUSH: u32 = 0x1002_1001;
const STORE_LOCAL: u32 = 0x1002_3002;
const DROP: u32 = 0x1002_4000;
const RANDOM: u32 = 0x1004_1000;
const GET: u32 = 0x1004_2000;
const GET_4: u32 = 0x1004_3000;
const SET: u32 = 0x1008_2000;
const SLEEP: u32 = 0x1001_3000;
const JUMP: u32 = 0x1006_4000;
const RETURN: u32 = 0x1006_5000;

/// A unit script whose `Create` loops every 500 ms: it adds 1 to value 5001, then sets 5003 to the read of 5000, 5004 to
/// GET_UNIT_VALUE_4 of 5002 with the arguments 11, 22, 33, 44, and 5005 to 5008 to the reads of 71 (value set 1), 370 (set 2),
/// 4 (built in) and 6000; its `SweetSpot` sets 5009 to 1, draws a random number and answers piece 0.
fn values_script() -> Vec<u8> {
    let mut create = vec![PUSH, 5001, PUSH, 1, SET, PUSH, 5003, PUSH, 5000, GET, SET];
    create.extend([PUSH, 5004, PUSH, 5002, PUSH, 11, PUSH, 22, PUSH, 33, PUSH, 44, GET_4, SET]);
    for (to, from) in [(5005, 71), (5006, 370), (5007, 4), (5008, 6000)] {
        create.extend([PUSH, to, PUSH, from, GET, SET]);
    }
    create.extend([PUSH, 500, SLEEP, JUMP, 0]);
    let sweet = create.len() as u32;
    create.extend([PUSH, 5009, PUSH, 1, SET, PUSH, 1, PUSH, 100, RANDOM, DROP, PUSH, 0, STORE_LOCAL, 0, RETURN]);
    cob(&create, &[("Create", 0), ("SweetSpot", sweet)], &["base"])
}

/// What the unit script above told value 5003 to 5008 (words 0 to 5), the unit of the last set of 5003 and its type (6
/// and 7), the sets of 5003 (8) and of 5009, one for each run of `SweetSpot` (9); it answers 5002 with its four arguments as
/// decimal digits and 4, 71 and 370 with the value number negated.
const PROBE: &str = r#"
local function put(i, v) Store.write(4 * i, string.pack("<i4", v)) end
local function get(i) return (string.unpack("<i4", Store.read(Mod.index, 4 * i, 4))) end
Mod.on("CobGetValue", function(u, n, a, b, c, d)
  if n == 5002 then return a * 1000000 + b * 10000 + c * 100 + d end
  return -n
end, {subjects = {5002, 4, 71, 370}})
Mod.on("CobSetValue", function(u, n, v)
  if n == 5009 then put(9, get(9) + 1) return end
  put(n - 5003, v)
  if n == 5003 then put(6, u) put(7, Unit.type(u) or -1) put(8, get(8) + 1) end
end, {subjects = {5003, 5004, 5005, 5006, 5007, 5008, 5009}})
"#;

/// "GetSweetSpot: <calls> calls, <hits> answered from the memo" of a `CORE_PROFILE` run.
fn sweet_spot_calls(said: &str) -> (u64, u64) {
    let l = said.lines().find(|l| l.trim_start().starts_with("GetSweetSpot:")).unwrap_or_else(|| panic!("no profile line: {said}"));
    let n: Vec<u64> = l.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect();
    (n[0], n[1])
}

fn words(region: &[u8], at: u32, n: usize) -> Vec<i32> {
    (0..n).map(|i| word(region, at as usize + 4 * i) as i32).collect()
}

#[test]
fn a_unit_script_reads_and_sets_a_mods_own_values_through_lua() {
    let Some(game) = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir()) else {
        eprintln!("TA_DIR names no game data: nothing is played");
        return;
    };
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = std::env::temp_dir().join(format!("btm-mods-cob-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // combat: the raiders of player 1 attack player 0's ARMSTUMP tanks, whose script is the one above
    let combat = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../netplay/scenarios/combat.txt")).unwrap();
    let text: String = combat.lines().map(|l| if l.starts_with("ticks ") { "ticks 900".to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    std::fs::write(dir.join("scenario.txt"), text).unwrap();

    let store = dir.join("store");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods/examples/cob-values");
    let script = std::fs::read(example.join("main.lua")).unwrap();
    let manifest = std::fs::read(example.join("manifest.json")).unwrap();
    let digest = put(&store, &script);
    assert!(String::from_utf8_lossy(&manifest).contains(&digest), "mods/examples/cob-values/manifest.json names main.lua by its digest, {digest}");
    let tally = put(&store, &manifest);
    let data = put(&store, &values_script());
    let parts: Vec<String> = ["ARMSTUMP", "CORRAID", "ARMCOM", "CORCOM"].iter().map(|t| format!(r#"{{"kind": "data", "digest": "{data}", "path": "scripts/{t}.COB"}}"#)).collect();
    let unit_script = put(&store, format!(r#"{{"format": 1, "name": "Script", "version": "0.1", "parts": [{}]}}"#, parts.join(", ")).as_bytes());
    let s = put(&store, PROBE.as_bytes());
    let probe = put(
        &store,
        format!(r#"{{"format": 1, "name": "Probe", "version": "0.1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{s}", "name": "main.lua"}}], "hooks": [{{"hook": "CobGetValue", "part": "main.lua"}}, {{"hook": "CobSetValue", "part": "main.lua"}}], "store": 40, "lua_memory": 1048576}}"#).as_bytes(),
    );
    let sets = put(&store, br#"{"format": 1, "name": "Sets", "version": "0.1", "parts": [], "options": {"cob_value_sets": [1, 2]}}"#);
    let args = |list: &[&String]| {
        let l: Vec<&str> = list.iter().map(|s| s.as_str()).collect();
        vec!["--mod-store".to_string(), store.display().to_string(), "--mod-set".to_string(), l.join(",")]
    };
    let stores = |list: &[&String]| {
        use engine_core::mods::*;
        let entries: Vec<input::Entry> = list.iter().map(|d| input::Entry { digest: unhex32(d).unwrap(), settings: Vec::new() }).collect();
        let set = resolve::resolve(&entries, &store::Store::at(&store), &resolve::build_base(), None).unwrap();
        let region = region::Region::new(&set, 689569792, 32768, 560).unwrap();
        region.layout.mods.iter().map(|m| m.store).collect::<Vec<u32>>()
    };
    // the region after the last tick, from the state dump of tick 900
    let run = |tag: &str, list: &[&String]| {
        let dumps = dir.join(format!("{tag}-dump"));
        let env = [("CORE_STATEDUMP_DIR", dumps.display().to_string()), ("CORE_STATEDUMP_TICKS", "900".to_string()), ("CORE_PROFILE", "1".to_string())];
        let r = play_env(&core, &game, &dir, tag, "", &args(list), &env);
        assert!(r.said.contains("reached tick 900"), "{}", r.said);
        let region = std::fs::read(dumps.join("region-900.bin")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dumps);
        (r, region)
    };

    // the set's own unit script draws a random number in its sweet-spot query, so no query is answered from the memo
    let (plain, _) = run("plain", &[&unit_script]);
    let (calls, hits) = sweet_spot_calls(&plain.said);
    assert!(calls > 0 && hits == 0, "the memo answered {hits} of the {calls} queries");
    let (alone, region) = run("alone", &[&unit_script, &probe]);
    assert!(alone.trace == plain.trace, "handlers that only answer values no script acts on changed the match");
    let p = words(&region, stores(&[&unit_script, &probe])[1], 10);
    assert!(p[8] > 0, "the script's sets reached the handler: {p:?}");
    assert_eq!(p[0], 0, "no handler answers 5000: it reads 0");
    assert_eq!(p[1], 11223344, "GET_UNIT_VALUE_4's arguments a, b, c, d reach the handler in order");
    assert_eq!((p[2], p[3]), (-71, -370), "with the value sets off, the handler answers their numbers");
    assert!(p[4] >= 0 && p[4] <= 100, "value 4 is built in, never raised: {}", p[4]);
    assert_eq!(p[5], 0, "6000 is in no filter: 0");
    assert!(p[6] > 0 && p[7] > 0, "a set's unit number is the script's unit: {p:?}");
    let (calls, hits) = sweet_spot_calls(&alone.said);
    assert_eq!(hits, 0, "with a COB value handler every sweet-spot query runs its script");
    assert_eq!(p[9] as u64, calls, "and each run raised CobSetValue once");

    // the example mod's tallies, with the value sets on: their built-in numbers win
    let list = [&unit_script, &tally, &probe, &sets];
    let (on, region) = run("on", &list);
    let at = stores(&list);
    let p = words(&region, at[2], 10);
    let u = p[6] as u32;
    let t = words(&region, at[1] + 4 * u, 1)[0];
    assert!(t > 1 && p[0] == t, "the script read its unit's tally {t} from the example mod: {p:?}");
    assert_eq!((p[2], p[3]), (u as i32, 0), "value 71 is the unit's id and 370 of 0 is 0: the sets answer, the handler is not raised");
    let replay = play(&core, &game, &dir, "replay", &format!("replay:{}", dir.join("on.btmrec").display()), &args(&[])[..2]);
    assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
    let _ = on;
    let _ = std::fs::remove_dir_all(&dir);
}

/// Counts each event, checks what it is told against the readers, and tells the counts as the error of its last GameFrame.
const LISTENER: &str = r#"
local n = {[0] = 0, 0, 0, 0, 0, 0, 0, 0}
local function count(i, by) n[i] = n[i] + (by or 1) end
Mod.on("GameFrame", function(tick, phase)
  assert(tick == Game.tick() and tick % 30 == phase)
  count(0)
  if tick == 2970 then error("counts " .. table.concat(n, " ", 0, 7) .. " end") end
end, {subjects = {0}})
Mod.on("UnitFinished", function(u, ty, player, builder)
  assert(Unit.type(u) == ty and Unit.player(u) == player and Unit.finished(u) and Unit.player(builder) == player)
  count(1)
end)
Mod.on("UnitDestroyed", function(u, ty, player, attacker, cause)
  assert(Unit.type(u) == ty and Unit.player(u) == player and Unit.findType(Unit.typeName(ty)) == ty)
  if cause == 1 then assert(Unit.health(u) <= 0) count(2) end
end)
Mod.on("UnitTransfer", function(u, ty, player, old, from)
  assert(Unit.type(u) == ty and Unit.type(old) == ty and Unit.player(u) == player and from ~= player)
  count(3)
end)
Mod.on("UnitDamaged", function(u, ty, amount, attacker, kind)
  assert(Unit.type(u) == ty)
  if kind == 1 then count(4) count(5, amount) end
end)
Mod.on("DamageAmount", function(u, ty, attacker, kind)
  assert(Unit.type(u) == ty)
  if kind == 1 then count(7) end
end)
Mod.on("WeaponFired", function(u, slot, weapon, target)
  assert(Weapon.name(weapon) and Unit.type(u))
  count(6)
end)
"#;

#[test]
fn a_mod_hears_a_match_and_changes_nothing_until_it_answers() {
    let Some(game) = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir()) else {
        eprintln!("TA_DIR names no game data: nothing is played");
        return;
    };
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = std::env::temp_dir().join(format!("btm-mods-events-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let build = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../netplay/scenarios/build.txt")).unwrap();
    let mut text: String = build.lines().map(|l| if l.starts_with("ticks ") { "ticks 3000".to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    // tanks that fight away from the builders, and a structure the commander captures
    for (player, unit, x, y) in [(0, "ARMSTUMP", 3000, 3000), (0, "ARMSTUMP", 3060, 3000), (1, "CORRAID", 3150, 3100), (1, "CORSOLAR", 1700, 1000)] {
        text.push_str(&format!("spawn 5 {player} {unit} {x} {y}\n"));
    }
    text.push_str("order 30 0:ARMSTUMP:1 attack 1:CORRAID:1\norder 31 0:ARMSTUMP:2 attack 1:CORRAID:1\norder 32 0:ARMCOM:1 capture 1:CORSOLAR:1\n");
    std::fs::write(dir.join("scenario.txt"), text).unwrap();

    let store = dir.join("store");
    let script = |name: &str, lua: &str, hooks: &[&str]| {
        let s = put(&store, lua.as_bytes());
        let hooks: Vec<String> = hooks.iter().map(|h| format!(r#"{{"hook": "{h}", "part": "main.lua"}}"#)).collect();
        put(&store, format!(r#"{{"format": 1, "name": "{name}", "version": "0.1", "parts": [{{"kind": "lua", "digest": "{s}", "name": "main.lua"}}], "hooks": [{}]}}"#, hooks.join(", ")).as_bytes())
    };
    let listener = script("Listener", LISTENER, &["GameFrame", "UnitFinished", "UnitDestroyed", "UnitTransfer", "UnitDamaged", "DamageAmount", "WeaponFired"]);
    let shield = script("Shield", r#"Mod.on("DamageAmount", function(u, ty, attacker, kind, amount) return 0 end)"#, &["DamageAmount"]);
    let run = |tag: &str, list: &[&str]| {
        let args = ["--mod-store".to_string(), store.display().to_string(), "--mod-set".to_string(), list.join(",")];
        let r = play(&core, &game, &dir, tag, "", &args);
        assert!(r.said.contains("reached tick 3000"), "{}", r.said);
        assert_eq!(r.said.matches("mods: Listener:").count(), 1, "only the last frame's error: {}", r.said);
        let counts = r.said.split("counts ").nth(1).and_then(|s| s.split(" end").next()).unwrap_or_default();
        let counts: Vec<u32> = counts.split(' ').map(|c| c.parse().unwrap()).collect();
        (r, counts)
    };
    let base = play(&core, &game, &dir, "base", "", &[]);
    let (heard, n) = run("heard", &[&listener]);
    assert!(heard.trace == base.trace && heard.events == base.events, "listening changed the match");
    assert_eq!(n[0], 99, "one GameFrame of phase 0 in every 30 ticks: {n:?}");
    assert!(n[1] >= 2, "the builders finished their buildings: {n:?}");
    assert!(n[2] >= 1 && n[4] >= 2 && n[5] > 0 && n[6] >= 2, "the tanks fought: {n:?}");
    assert_eq!(n[3], 1, "the commander captured one unit: {n:?}");
    assert_eq!(n[7], n[4], "DamageAmount is asked for the hits that damage a unit, and no others: {n:?}");

    let (shielded, n) = run("shielded", &[&listener, &shield]);
    assert!(shielded.trace != base.trace);
    assert!(n[4] >= 2 && n[5] == 0 && n[2] == 0, "no hit takes health: {n:?}");
    let replay = play(&core, &game, &dir, "replay", &format!("replay:{}", dir.join("shielded.btmrec").display()), &["--mod-store".to_string(), store.display().to_string()]);
    assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
    let _ = std::fs::remove_dir_all(&dir);
}
