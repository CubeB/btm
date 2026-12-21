//! The base set changes nothing (`specs/mods.md`, section 4.12), and a set that only adds a file nobody reads changes the record
//! and the sync hash but not the match. Needs the game data: `TA_DIR` names it, and the test does nothing without it. With
//! `BTM_BASE_CORE` naming a `core` built without the `mods` feature, the base set's trace, events and record must be its.
#![cfg(feature = "mods")]
use std::path::{Path, PathBuf};
use std::process::Command;

fn put(store: &Path, bytes: &[u8]) -> String {
    let h = engine_core::mods::hex(&engine_core::mods::sha256(bytes));
    let dir = store.join("blobs").join(&h[..2]);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(&h), bytes).unwrap();
    h
}

struct Run {
    trace: Vec<u8>,
    events: Vec<u8>,
    record: String,
    said: String,
}

fn play(core: &Path, game: &str, dir: &Path, tag: &str, lockstep: &str, extra: &[String]) -> Run {
    play_env(core, game, dir, tag, lockstep, extra, &[])
}

fn play_env(core: &Path, game: &str, dir: &Path, tag: &str, lockstep: &str, extra: &[String], env: &[(&str, String)]) -> Run {
    let out = dir.join(tag);
    let rec = dir.join(format!("{tag}.btmrec"));
    let mode = if lockstep.is_empty() { format!("record:{}", rec.display()) } else { lockstep.to_string() };
    let o = Command::new(core)
        .args(["play", "--game", game])
        .arg(dir.join("scenario.txt"))
        .arg("--out")
        .arg(&out)
        .args(extra)
        .env("CORE_NOPRES", "1")
        .env("CORE_LOCKSTEP", mode)
        .envs(env.iter().map(|(k, v)| (*k, v.as_str())))
        .output()
        .expect("core");
    let read = |p: PathBuf| std::fs::read(p).unwrap_or_default();
    Run { trace: read(out.join("trace.txt")), events: read(out.join("events.txt")), record: String::from_utf8_lossy(&read(rec)).into_owned(), said: String::from_utf8_lossy(&o.stderr).into_owned() }
}

fn hashes(record: &str) -> Vec<&str> {
    record.lines().filter(|l| l.starts_with("h ")).collect()
}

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
    let missing = play(&core, &game, &dir, "missing", &format!("replay:{}", dir.join("set.btmrec").display()), &["--mod-store".to_string(), dir.join("none").display().to_string()]);
    assert!(missing.said.contains(&format!("{m} is not in the store")), "{}", missing.said);
    let _ = std::fs::remove_dir_all(&dir);
}

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// The custom keys of every unit type, as the unit custom-key table of a region dump holds them (`specs/units.md`, "The custom
/// keys"): the table found through the header's `unitCustomKeys`, every address read as one of the region's.
fn unit_custom_keys(region: &[u8], base: u32) -> Vec<(u32, Vec<(String, String)>)> {
    let at = |a: u32| (a - base) as usize;
    let text = |a: u32, n: u32| String::from_utf8_lossy(&region[at(a)..at(a) + n as usize]).into_owned();
    let table = word(region, 48);
    if table == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for k in 0..word(region, at(table)) {
        let list = word(region, at(table) + 4 + 4 * k as usize);
        if list == 0 {
            continue;
        }
        let n = word(region, at(list));
        let keys = (0..n)
            .map(|i| {
                let e = at(list) + 4 + 16 * i as usize;
                (text(word(region, e), word(region, e + 4)), text(word(region, e + 8), word(region, e + 12)))
            })
            .collect();
        out.push((k, keys));
    }
    out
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

/// A unit's first weapon and the game's weapon file that defines it, with `key=1;` added at the start of the weapon's section:
/// the weapon's name, the file's path and its new bytes.
fn weapon_with_key(files: &files::vfs::GameFiles, unit: &str, key: &str) -> (String, String, Vec<u8>) {
    let files::vfs::LoadOutcome::Data(fbi) = files.load(format!("units\\{unit}.FBI").as_bytes()) else { panic!("the game data has no units/{unit}.FBI") };
    let text = String::from_utf8_lossy(&fbi).to_ascii_lowercase();
    let at = text.find("weapon1").expect("a weapon1 key");
    let rest = &text[at..];
    let weapon = rest[rest.find('=').unwrap() + 1..rest.find(';').unwrap()].trim().to_string();
    for name in files.list(b"weapons\\*.tdf", false) {
        let path = format!("weapons/{}", String::from_utf8_lossy(&name));
        let files::vfs::LoadOutcome::Data(tdf) = files.load(path.replace('/', "\\").as_bytes()) else { continue };
        let lower = String::from_utf8_lossy(&tdf).to_ascii_lowercase();
        let Some(s) = lower.find(&format!("[{weapon}]")) else { continue };
        let open = s + lower[s..].find('{').expect("a section");
        let mut keyed = tdf[..=open].to_vec();
        keyed.extend_from_slice(format!("\r\n\t{key}=1;").as_bytes());
        keyed.extend_from_slice(&tdf[open + 1..]);
        return (weapon, path, keyed);
    }
    panic!("no weapon file defines {weapon}");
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
