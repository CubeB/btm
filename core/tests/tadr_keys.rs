//! The reference TADR keys mod of mods/tadr-keys (#196, `specs/hooks.md`, `specs/lua.md`): it resolves as the repository has it,
//! its nottoair script keeps a keyed weapon off flying units but not off landed aircraft, and a match with it replays with
//! equal sync hashes. No game file is in the repository, so the tests add `nottoair=1` to weapons of the game's data at run
//! time, in a content mod of their own; the match tests need `TA_DIR` and do nothing without it. The ignored tests `cost`
//! and `sync_ticks` measure the script and the sync ticks in bench/air-battle.txt:
//!
//!     cargo test --release --features mods[,jit] --test tadr_keys -- --ignored --nocapture
#![cfg(feature = "mods")]
mod common;
use common::*;
use engine_core::play::layout_gen as L;
use std::path::{Path, PathBuf};

const REGION: u32 = 689569792;

fn game() -> Option<String> {
    let g = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir());
    if g.is_none() {
        eprintln!("TA_DIR names no game data: nothing is played");
    }
    g
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("btm-tadr-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Puts mods/tadr-keys into the store as the repository has it, and gives its mod digest. Every part must be named by its
/// file's digest, and every script of the folder must be a part.
fn put_tadr_keys(store: &Path) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods/tadr-keys");
    let manifest = std::fs::read(dir.join("mod.json")).unwrap();
    let m: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    let mut names = Vec::new();
    for p in m["parts"].as_array().unwrap() {
        let name = p["name"].as_str().unwrap();
        let digest = put(store, &std::fs::read(dir.join(name)).unwrap());
        assert_eq!(digest, p["digest"].as_str().unwrap(), "mods/tadr-keys/mod.json names {name} by a digest that is not its file's");
        names.push(name.to_string());
    }
    for e in std::fs::read_dir(&dir).unwrap() {
        let name = e.unwrap().file_name().to_string_lossy().into_owned();
        assert!(!name.ends_with(".lua") || names.contains(&name), "mods/tadr-keys/{name} is not a part of the mod");
    }
    put(store, &manifest)
}

/// A content mod of the game's weapon files with `nottoair=1` on the first weapons of `units`: its digest.
fn put_keyed_weapons(store: &Path, game: &str, units: &[&str]) -> String {
    let mut files = files::vfs::GameFiles::new(game);
    files.mount();
    let (_, changed) = weapons_with_key(&files, units, "nottoair");
    let parts: Vec<String> = changed.iter().map(|(path, bytes)| format!(r#"{{"kind": "data", "digest": "{}", "path": "{path}"}}"#, put(store, bytes))).collect();
    put(store, format!(r#"{{"format": 1, "name": "Keyed weapons", "version": "0.1", "parts": [{}]}}"#, parts.join(", ")).as_bytes())
}

/// A mod of the tests, after TADR keys in the set: for every `CanTarget` raise of a weapon with the key, it counts into its
/// store the raises, the candidates, the flying candidates, and the flying ones whose answer so far is not refused (0). It declares
/// the key itself, so that a set without TADR keys keeps it too.
const WATCH: &str = r#"
local raises, items, flying, missed = 0, 0, 0, 0
Mod.on("CanTarget", function(shooter, slot, weapon, list, current)
  raises = raises + 1
  items = items + #list
  for i = 1, #list do
    if Unit.flying(list[i]) then
      flying = flying + 1
      if current[i] ~= 0 then missed = missed + 1 end
    end
  end
  Store.write(0, string.pack("<i4i4i4i4", raises, items, flying, missed))
end, {key = "nottoair"})
"#;

fn put_watch(store: &Path) -> String {
    let s = put(store, WATCH.as_bytes());
    put(
        store,
        format!(r#"{{"format": 1, "name": "Watch", "version": "0.1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{s}", "name": "watch.lua"}}], "hooks": [{{"hook": "CanTarget", "part": "watch.lua"}}], "data_keys": {{"weapon": ["nottoair"]}}, "store": 16, "lua_memory": 1048576}}"#).as_bytes(),
    )
}

fn mod_args(store: &Path, set: &[&String]) -> Vec<String> {
    let l: Vec<&str> = set.iter().map(|s| s.as_str()).collect();
    vec!["--mod-store".to_string(), store.display().to_string(), "--mod-set".to_string(), l.join(",")]
}

/// The watch mod's four counts in a region dump of the set `set` (`CORE_STATEDUMP_DIR`'s `region-<tick>.bin`), the watch mod being
/// its last.
fn watch_counts(region: &[u8], store: &Path, set: &[&String]) -> [u32; 4] {
    let at = store_at(store, set);
    [0, 4, 8, 12].map(|o| word(region, at + o))
}

/// Where the region has the store of the last mod of `set`.
fn store_at(store: &Path, set: &[&String]) -> usize {
    use engine_core::mods::*;
    let entries: Vec<input::Entry> = set.iter().map(|d| input::Entry { digest: unhex32(d).unwrap(), settings: Vec::new() }).collect();
    let r = resolve::resolve(&entries, &store::Store::at(store), &resolve::build_base(), None).unwrap();
    region::Region::new(&r, REGION, 32768, 560).unwrap().layout.mods[set.len() - 1].store as usize
}

#[test]
fn a_key_lands_in_its_section_after_bytes_that_are_not_utf8() {
    let tdf = b"// caf\xe9 \xa0\xff\r\n[GUN]\r\n{\r\n\trange=600;\r\n}\r\n[Other]\r\n{\r\n}\r\n";
    let (keyed, n) = with_key(tdf, &["gun".to_string(), "other".to_string()], "nottoair").unwrap();
    assert_eq!(n, 2);
    let want = b"// caf\xe9 \xa0\xff\r\n[GUN]\r\n{\r\n\tnottoair=1;\r\n\trange=600;\r\n}\r\n[Other]\r\n{\r\n\tnottoair=1;\r\n}\r\n";
    assert_eq!(keyed, want.to_vec());
    assert!(with_key(tdf, &["none".to_string()], "nottoair").is_none());
}

#[test]
fn the_tadr_keys_mod_resolves() {
    use engine_core::mods::*;
    let dir = scratch("resolve");
    let m = put_tadr_keys(&dir);
    let set = resolve::resolve(&[input::Entry { digest: unhex32(&m).unwrap(), settings: Vec::new() }], &store::Store::at(&dir), &resolve::build_base(), None).unwrap();
    let tadr = &set.mods[0].manifest;
    assert_eq!((tadr.name.as_str(), tadr.version.as_str()), ("TADR keys", "0.2"));
    assert!(set.has_lua, "the set has the Lua runtime");
    assert_eq!(tadr.data_keys.as_ref().map(|k| k.1.clone()), Some(["nottoair", "nottounderwater", "surfacefire", "notoverwater", "notoverland"].map(String::from).to_vec()), "the set keeps the weapons' keys");
    assert_eq!(set.handlers.len(), 10, "one handler for each script and hook of mod.json");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A unit of a state dump: its index, `unitDefIndex`, movement mode (`flags` AND 3), and for each weapon slot its weapon ID and
/// its unit target's index, when it has them; and which slots are reloading.
struct Seen {
    index: u32,
    def: u16,
    mode: u32,
    slots: [(Option<u32>, Option<u32>); 3],
    reloading: [bool; 3],
    pos: (i32, i32),
}

/// The units of the state dump `CORE_STATEDUMP_DIR` wrote after `tick` (core/src/play/syncdiag.rs), read as `kit:layout.json` and
/// `specs/targeting.md`, "The weapon slots", lay them out. The dump is deleted once read.
fn units_at(dir: &Path, tick: u32) -> Vec<Seen> {
    let (bin, txt) = (dir.join(format!("state-{tick}.bin")), dir.join(format!("state-{tick}.txt")));
    let info: std::collections::HashMap<String, u32> = std::fs::read_to_string(&txt).unwrap().lines().filter_map(|l| l.split_once(' ').map(|(k, v)| (k.to_string(), v.parse().unwrap_or(0)))).collect();
    let b = std::fs::read(&bin).unwrap();
    let _ = (std::fs::remove_file(&bin), std::fs::remove_file(&txt));
    let (units, pool, block, weapons) = (info["units"] as usize, info["pool"], info["block_base"], info["game"] + L::Game::weapons);
    let r16 = |a: usize| u16::from_le_bytes([b[a], b[a + 1]]);
    let mut out = Vec::new();
    for k in 0..pool {
        let a = units + (L::Unit::SIZE * k) as usize;
        let def = r16(a + L::Unit::unitDefIndex as usize);
        if def == 0 {
            continue;
        }
        let slots = [0, 1, 2].map(|w| {
            let s = a + L::Unit::weapons as usize + 28 * w;
            let wdef = word(&b, s + 12);
            let id = (wdef != 0).then(|| (block + wdef - weapons) / L::WeaponDef::SIZE);
            let (x, z) = (r16(s) as i16, r16(s + 2) as i16);
            (id, (z == -32768 && x != 0).then_some(x as u32))
        });
        out.push(Seen { index: k, def, mode: word(&b, a + L::Unit::flags as usize) & 3, slots, reloading: [0, 1, 2].map(|w| r16(a + L::Unit::weapons as usize + 28 * w + L::UnitWeaponSlot::reloadTimer as usize) != 0), pos: (r16(a + L::Unit::xWhole as usize) as i16 as i32, r16(a + L::Unit::zWhole as usize) as i16 as i32) });
    }
    out
}

/// For the keyed weapons' unit targets in the dumps at `ticks`: how many were flying, and how many were landed aircraft (units of
/// a type that some dump shows flying). Without `reloading`, a reloading slot, whose target no raise judges until it is ready, is
/// left out.
fn keyed_targets(dir: &Path, ticks: &[u32], keyed: &[u32], reloading: bool) -> (usize, usize) {
    let dumps: Vec<Vec<Seen>> = ticks.iter().map(|t| units_at(dir, *t)).collect();
    let air: Vec<u16> = dumps.iter().flatten().filter(|u| u.mode == 2).map(|u| u.def).collect();
    let (mut flying, mut landed) = (0, 0);
    for units in &dumps {
        for u in units {
            for ((id, target), busy) in u.slots.into_iter().zip(u.reloading) {
                if busy && !reloading {
                    continue;
                }
                let (Some(id), Some(t)) = (id, target) else { continue };
                if !keyed.contains(&id) {
                    continue;
                }
                let Some(t) = units.iter().find(|v| v.index == t) else { continue };
                if t.mode == 2 {
                    flying += 1;
                } else if air.contains(&t.def) {
                    landed += 1;
                }
            }
        }
    }
    (flying, landed)
}

#[test]
fn nottoair_keeps_a_keyed_weapon_off_flying_units_but_not_off_landed_aircraft() {
    let Some(game) = game() else { return };
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = scratch("nottoair");
    // ARM ground units; CORE scouts, three landed beside them and three patrolling over them, and two gunships landed far off
    let mut text = String::from("ticks 400\ngame_type 2\nmap Painted Desert\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\nplayer0.controller human\nplayer0.side ARM\nplayer1.controller human\nplayer1.side CORE\n");
    for (i, u) in ["ARMSAM", "ARMSTUMP", "ARMPW", "ARMJETH", "ARMHAM", "ARMFLASH"].iter().enumerate() {
        for k in 0..2 {
            text.push_str(&format!("spawn 5 0 {u} {} {}\n", 3000 + 80 * i, 3000 + 80 * k));
        }
    }
    for k in 0..3 {
        text.push_str(&format!("spawn 5 1 CORFINK {} 3300\nspawn 5 1 CORFINK {} 4500\n", 3100 + 60 * k, 3100 + 60 * k));
    }
    text.push_str("spawn 5 1 CORAPE 3300 4600\nspawn 5 1 CORAPE 3360 4600\n");
    for k in [2, 4, 6] {
        text.push_str(&format!("order 40 1:CORFINK:{k} patrol 3200 3000\n"));
    }
    std::fs::write(dir.join("scenario.txt"), text).unwrap();

    let store = dir.join("store");
    let keyed = put_keyed_weapons(&store, &game, &["ARMSAM", "ARMPW"]);
    let (tadr, watch) = (put_tadr_keys(&store), put_watch(&store));
    let ticks = [100, 150, 200, 250, 300, 350];
    let dump_env = |tag: &str| {
        vec![
            ("CORE_STATEDUMP_DIR", dir.join(format!("{tag}.dumps")).display().to_string()),
            ("CORE_STATEDUMP_TICKS", ticks.map(|t| t.to_string()).join(",")),
        ]
    };

    // the keys without the script: the weapons keep shooting at the patrolling scouts
    let plain_set = [&keyed, &watch];
    let plain = play_env(&core, &game, &dir, "plain", "", &mod_args(&store, &plain_set), &dump_env("plain"));
    assert!(plain.said.contains("reached tick 400"), "{}", plain.said);
    let region = std::fs::read(dir.join("plain.dumps/region-350.bin")).unwrap();
    let ids: Vec<u32> = weapon_custom_keys(&region, REGION).into_iter().filter(|(_, k)| k.iter().any(|(n, v)| n == "nottoair" && v == "1")).map(|(id, _)| id).collect();
    assert_eq!(ids.len(), 2, "the two weapons have the key");
    let (flying, _) = keyed_targets(&dir.join("plain.dumps"), &ticks, &ids, true);
    assert!(flying > 0, "without the script, no keyed weapon targeted a flying scout");
    let [raises, _, seen, missed] = watch_counts(&region, &store, &plain_set);
    assert!(raises > 0 && seen > 0 && missed == seen, "without the script no flying candidate is refused: {raises} {seen} {missed}\n{}", plain.said);

    let set = [&keyed, &tadr, &watch];
    let with = play_env(&core, &game, &dir, "with", "", &mod_args(&store, &set), &dump_env("with"));
    assert!(with.said.contains("reached tick 400"), "{}", with.said);
    assert!(!with.said.contains("mods: TADR keys"), "{}", with.said);
    let region = std::fs::read(dir.join("with.dumps/region-350.bin")).unwrap();
    let [raises, items, seen, missed] = watch_counts(&region, &store, &set);
    assert!(raises > 0 && seen > 0, "the keyed weapons met flying candidates: {raises} raises, {items} candidates, {seen} flying");
    assert_eq!(missed, 0, "a flying candidate of a keyed weapon was not refused");
    let (flying, landed) = keyed_targets(&dir.join("with.dumps"), &ticks, &ids, true);
    assert_eq!(flying, 0, "a keyed weapon targeted a flying unit");
    assert!(landed > 0, "no keyed weapon targeted a landed aircraft");

    let replay = play(&core, &game, &dir, "replay", &format!("replay:{}", dir.join("with.btmrec").display()), &mod_args(&store, &[])[..2]);
    assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
    let _ = std::fs::remove_dir_all(&dir);
}

/// One timed run of `dir`/scenario.txt in the test mode, with `CORE_TIMES` and `env`: what the core said on stderr.
fn timed(core: &Path, game: &str, dir: &Path, extra: &[String], env: &[(&str, String)]) -> String {
    let o = std::process::Command::new(core)
        .args(["play", "--game", game])
        .arg(dir.join("scenario.txt"))
        .arg("--out")
        .arg(dir.join("timed"))
        .args(extra)
        .env("CORE_NOPRES", "1")
        .env("CORE_TIMES", "1")
        .envs(env.iter().map(|(k, v)| (*k, v.as_str())))
        .output()
        .expect("core");
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(said.contains("reached tick"), "{said}");
    said
}

/// The number before `unit` in the line of `said` that starts with `line`.
fn number(said: &str, line: &str, unit: &str) -> f64 {
    let l = said.lines().find(|l| l.trim_start().starts_with(line)).unwrap_or_else(|| panic!("no line {line} in {said}"));
    let w: Vec<&str> = l.split_whitespace().collect();
    let i = w.iter().position(|x| *x == unit).unwrap_or_else(|| panic!("no {unit} in {l}"));
    w[i - 1].trim_start_matches('(').parse().unwrap()
}

/// A mod of the tests, last in the set: it hears every hook of catalogue 1.1 for every subject and counts into its store, as
/// 32-bit words: 0 to 6, the `VeterancyLevel` raises of each use that VeterancyThresholds has answered 3; 7 and 8, the
/// `CanFire` raises and those refused; 9 and 10, the `CanReachOutOfWater` raises and those allowed; 11 and 12, the same of
/// `ProjectileLeavesWater`; 13, the `DeathWeapon` raises of a carried unit; 14, those the keys gave ARMCOM's death weapon.
const PROBE: &str = r#"
local n = {}
for i = 0, 14 do n[i] = 0 end
local function count(i)
  n[i] = n[i] + 1
  Store.write(4 * i, string.pack("<i4", n[i]))
end
Mod.on("VeterancyLevel", function(unit, use, ty, current)
  if current == 3 and Unit.kills(unit) < 3 then count(use) end
end)
Mod.on("CanFire", function(unit, slot, weapon, target, current)
  count(7)
  if current == 0 then count(8) end
end)
Mod.on("CanReachOutOfWater", function(unit, slot, weapon, target, current)
  count(9)
  if current == 1 then count(10) end
end)
Mod.on("ProjectileLeavesWater", function(unit, weapon, target, current)
  count(11)
  if current == 1 then count(12) end
end)
local blast = Weapon.find("commander_blast")
Mod.on("DeathWeapon", function(unit, selfdestruct, carried, ty, current)
  if carried == 1 then count(13) end
  if carried == 1 and current == blast then count(14) end
end)
"#;

const PROBED: [&str; 5] = ["VeterancyLevel", "CanFire", "CanReachOutOfWater", "ProjectileLeavesWater", "DeathWeapon"];

/// Plays `scenario` with the game files `parts` changed, TADR keys (or not) and the probe, replays it, and gives the probe's counts.
fn probe(name: &str, scenario: &str, last: u32, parts: &[(String, Vec<u8>)], keys: bool) -> Option<[u32; 15]> {
    let game = game()?;
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = scratch(name);
    std::fs::write(dir.join("scenario.txt"), scenario).unwrap();
    let store = dir.join("store");
    let list: Vec<String> = parts.iter().map(|(path, bytes)| format!(r#"{{"kind": "data", "digest": "{}", "path": "{path}"}}"#, put(&store, bytes))).collect();
    let data = put(&store, format!(r#"{{"format": 1, "name": "Keyed files", "version": "0.1", "parts": [{}]}}"#, list.join(", ")).as_bytes());
    let tadr = put_tadr_keys(&store);
    let s = put(&store, PROBE.as_bytes());
    let hooks: Vec<String> = PROBED.iter().map(|h| format!(r#"{{"hook": "{h}", "part": "probe.lua"}}"#)).collect();
    let watch = put(
        &store,
        format!(r#"{{"format": 1, "name": "Probe", "version": "0.1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{s}", "name": "probe.lua"}}], "hooks": [{}], "store": 64, "lua_memory": 1048576}}"#, hooks.join(", ")).as_bytes(),
    );
    let set: Vec<&String> = if keys { vec![&data, &tadr, &watch] } else { vec![&data, &watch] };
    let env = [("CORE_STATEDUMP_DIR", dir.join("dumps").display().to_string()), ("CORE_STATEDUMP_TICKS", last.to_string())];
    let run = play_env(&core, &game, &dir, "run", "", &mod_args(&store, &set), &env);
    assert!(run.said.contains("reached tick") && !run.said.contains("mods: "), "{}", run.said);
    let region = std::fs::read(dir.join(format!("dumps/region-{last}.bin"))).unwrap();
    let at = store_at(&store, &set);
    let replay = play(&core, &game, &dir, "replay", &format!("replay:{}", dir.join("run.btmrec").display()), &mod_args(&store, &[])[..2]);
    assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
    let _ = std::fs::remove_dir_all(&dir);
    Some(std::array::from_fn(|i| word(&region, at + 4 * i)))
}

/// `units/<unit>.FBI` with `text` added to its UNITINFO section.
fn keyed_unit(files: &files::vfs::GameFiles, unit: &str, text: &str) -> (String, Vec<u8>) {
    let files::vfs::LoadOutcome::Data(fbi) = files.load(format!("units\\{unit}.FBI").as_bytes()) else { panic!("no units/{unit}.FBI") };
    (format!("units/{unit}.FBI"), with_text(&fbi, &["unitinfo".to_string()], text).unwrap().0)
}

const HEAD: &str = "game_type 2\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\nplayer0.controller human\nplayer0.side ARM\nplayer1.controller human\nplayer1.side CORE\n";

#[test]
fn the_unit_keys_and_notoverland_answer_at_their_raise_points() {
    let Some(game) = game() else { return };
    let mut files = files::vfs::GameFiles::new(&game);
    files.mount();
    let (_, mut parts) = weapons_with_key(&files, &["ARMSTUMP"], "notoverland");
    let level3 = "VeterancyThresholds=0 0 0;";
    for u in ["ARMSAM", "ARMHAM", "ARMCK", "CORSOLAR"] {
        parts.push(keyed_unit(&files, u, level3));
    }
    parts.push(keyed_unit(&files, "ARMPW", "TransportedExplodeAs=COMMANDER_BLAST; TransportedSelfDestructAs=COMMANDER_BLAST;"));
    let mut text = format!("ticks 1500\nmap Painted Desert\n{HEAD}");
    for (i, u) in ["ARMSAM", "ARMHAM", "ARMSTUMP"].iter().enumerate() {
        for k in 0..3 {
            text.push_str(&format!("spawn 5 0 {u} {} {}\n", 3000 + 80 * i, 3000 + 60 * k));
        }
    }
    for k in 0..6 {
        text.push_str(&format!("spawn 5 1 CORAK {} 3300\n", 2950 + 60 * k));
    }
    // a construction kbot reclaims one solar collector, the commander captures another, and a transport self-destructs with its load
    text.push_str("spawn 5 1 CORSOLAR 4000 4000\nspawn 5 0 ARMCK 4060 4060\norder 40 0:ARMCK:1 reclaim 1:CORSOLAR:1\n");
    text.push_str("spawn 5 1 CORSOLAR 4400 4000\nspawn 5 0 ARMCOM 4460 4060\norder 40 0:ARMCOM:2 capture 1:CORSOLAR:2\n");
    text.push_str("spawn 5 0 ARMATLAS 5000 5000\nspawn 5 0 ARMPW 5060 5000\norder 40 0:ARMATLAS:1 load 0:ARMPW:1\norder 700 0:ARMATLAS:1 selfdestruct\n");
    // a second transport and its load, both with a self-destruction of the same tick
    text.push_str("spawn 5 0 ARMATLAS 5600 5000\nspawn 5 0 ARMPW 5660 5000\norder 40 0:ARMATLAS:2 load 0:ARMPW:2\norder 700 0:ARMATLAS:2 selfdestruct\norder 700 0:ARMPW:2 selfdestruct\n");
    let with = probe("raises", &text, 1400, &parts, true).unwrap();
    let without = probe("raises-plain", &text, 1400, &parts, false).unwrap();
    eprintln!("with {with:?}\nwithout {without:?}");
    for (use_, what) in [(0, "damage"), (1, "armour"), (2, "reload"), (4, "lead"), (5, "capture"), (6, "reclaim")] {
        assert!(with[use_] > 0 && without[use_] == 0, "{what}: {} raises answered by the thresholds, {} without the keys", with[use_], without[use_]);
    }
    assert_eq!(with[3], 0, "the thresholds leave the accuracy");
    assert!(with[8] > 0 && with[7] > with[8] && without[8] == 0, "notoverland refuses its weapon and no other: {with:?}");
    assert!(with[14] == 2 && with[13] == 2 && without[13] == 2 && without[14] == 0, "a carried unit's death weapon: {with:?} {without:?}");
}

#[test]
fn surfacefire_lets_a_torpedo_leave_the_water() {
    let Some(game) = game() else { return };
    let mut files = files::vfs::GameFiles::new(&game);
    files.mount();
    let (_, parts) = weapons_with_key(&files, &["ARMSUB"], "surfacefire");
    let mut text = format!("ticks 900\nmap Ring Atoll\n{HEAD}");
    for k in 0..4 {
        text.push_str(&format!("spawn 5 0 ARMSUB {} 3000\nspawn 5 1 CORFINK {} 3100\norder {} 1:CORFINK:{} patrol {} 2900\n", 3000 + 100 * k, 3000 + 100 * k, 40 + 20 * k, k + 1, 3000 + 100 * k));
    }
    let with = probe("surface", &text, 800, &parts, true).unwrap();
    let without = probe("surface-plain", &text, 800, &parts, false).unwrap();
    eprintln!("with {with:?}\nwithout {without:?}");
    assert!(without[9] > 0 && without[10] == 0 && without[12] == 0, "the engine's refusals stand without the key: {without:?}");
    assert!(with[10] > 0 && with[10] == with[9], "every target above the water is reached: {with:?}");
    assert!(with[12] > 0 && with[12] == with[11], "a torpedo above the water keeps its propulsion: {with:?}");
}

#[test]
fn nottoair_holds_when_a_target_takes_off_and_when_aircraft_attack() {
    let Some(game) = game() else { return };
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = scratch("chase");
    // two groups of keyed kbots: one shooting landed transports that take off at tick 120, one that gunships attack, a third kbot guarding it
    let mut text = format!("ticks 700\nmap Painted Desert\n{HEAD}");
    for k in 0..4 {
        text.push_str(&format!("spawn 5 0 ARMPW {} 3000\nspawn 5 1 CORVALK {} 3120\norder 120 1:CORVALK:{} patrol {} 3040\n", 3000 + 50 * k, 3000 + 50 * k, k + 1, 3000 + 50 * k));
    }
    for k in 0..3 {
        text.push_str(&format!("spawn 5 0 ARMPW {} 4500\nspawn 5 1 CORAPE {} 4900\norder 40 1:CORAPE:{} attack 0:ARMPW:5\n", 3000 + 60 * k, 3000 + 60 * k, k + 1));
    }
    text.push_str("order 30 0:ARMPW:6 guard 0:ARMPW:5\n");
    std::fs::write(dir.join("scenario.txt"), text).unwrap();
    let store = dir.join("store");
    let keyed = put_keyed_weapons(&store, &game, &["ARMPW"]);
    let (tadr, watch) = (put_tadr_keys(&store), put_watch(&store));
    let ticks: Vec<u32> = (90..=690).step_by(20).collect();
    let run = |tag: &str, set: &[&String]| {
        let env = [("CORE_STATEDUMP_DIR", dir.join(format!("{tag}.dumps")).display().to_string()), ("CORE_STATEDUMP_TICKS", ticks.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(","))];
        let r = play_env(&core, &game, &dir, tag, "", &mod_args(&store, set), &env);
        assert!(r.said.contains("reached tick 700"), "{}", r.said);
        let region = std::fs::read(dir.join(format!("{tag}.dumps/region-90.bin"))).unwrap();
        let ids: Vec<u32> = weapon_custom_keys(&region, REGION).into_iter().filter(|(_, k)| k.iter().any(|(n, _)| n == "nottoair")).map(|(id, _)| id).collect();
        keyed_targets(&dir.join(format!("{tag}.dumps")), &ticks, &ids, false)
    };
    let (plain, with) = (run("plain", &[&keyed, &watch]), run("with", &[&keyed, &tadr, &watch]));
    eprintln!("plain {plain:?} with {with:?}");
    assert!(plain.0 > 0, "without the script the keyed weapons target flying units");
    assert_eq!(with.0, 0, "a keyed weapon keeps or takes a flying target");
    assert!(with.1 > 0, "no keyed weapon targeted a landed aircraft");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Plays `text` with the game files `parts` changed and TADR keys, and gives the units at each of `ticks`.
fn seen(name: &str, text: &str, parts: &[(String, Vec<u8>)], ticks: &[u32]) -> Option<Vec<Vec<Seen>>> {
    let game = game()?;
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = scratch(name);
    std::fs::write(dir.join("scenario.txt"), text).unwrap();
    let store = dir.join("store");
    let list: Vec<String> = parts.iter().map(|(path, bytes)| format!(r#"{{"kind": "data", "digest": "{}", "path": "{path}"}}"#, put(&store, bytes))).collect();
    let data = put(&store, format!(r#"{{"format": 1, "name": "Keyed files", "version": "0.1", "parts": [{}]}}"#, list.join(", ")).as_bytes());
    let tadr = put_tadr_keys(&store);
    let env = [("CORE_STATEDUMP_DIR", dir.join("dumps").display().to_string()), ("CORE_STATEDUMP_TICKS", ticks.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(","))];
    let run = play_env(&core, &game, &dir, "run", "", &mod_args(&store, &[&data, &tadr]), &env);
    assert!(run.said.contains("reached tick") && !run.said.contains("mods: "), "{}", run.said);
    let out = ticks.iter().map(|t| units_at(&dir.join("dumps"), *t)).collect();
    let _ = std::fs::remove_dir_all(&dir);
    Some(out)
}

#[test]
fn a_players_order_is_obeyed_by_a_weapon_in_the_second_slot() {
    let Some(game) = game() else { return };
    let mut files = files::vfs::GameFiles::new(&game);
    files.mount();
    let (_, mut parts) = weapons_with_key(&files, &["ARMPW"], "nottoair");
    let files::vfs::LoadOutcome::Data(fbi) = files.load(b"units\\ARMPW.FBI") else { panic!("no ARMPW") };
    let at = fbi.to_ascii_lowercase().windows(8).position(|w| w == b"weapon1=").unwrap();
    let mut second = fbi.clone();
    second[at + 6] = b'2';
    parts.push(("units/ARMPW.FBI".to_string(), second));
    let text = format!("ticks 300\nmap Painted Desert\n{HEAD}spawn 5 0 ARMPW 3000 3000\nspawn 5 1 CORVALK 3060 3100\norder 10 1:CORVALK:1 patrol 3060 3040\norder 100 0:ARMPW:1 attack 1:CORVALK:1\n");
    let ticks: Vec<u32> = (100..300).step_by(5).collect();
    let dumps = seen("second-slot", &text, &parts, &ticks).unwrap();
    let flying = |d: &[Seen], t: u32| d.iter().any(|v| v.index == t && v.mode == 2);
    let held = dumps.iter().filter(|d| d.iter().any(|u| !u.reloading[1] && u.slots[1].1.is_some_and(|t| flying(d, t)))).count();
    assert!(held > 1, "the ordered target is dropped: held in {held} of {} dumps", dumps.len());
}

#[test]
fn a_unit_whose_weapon_may_not_fire_still_follows_its_target() {
    let Some(game) = game() else { return };
    let mut files = files::vfs::GameFiles::new(&game);
    files.mount();
    let (_, parts) = weapons_with_key(&files, &["ARMSTUMP"], "notoverland");
    let text = format!("ticks 1500\nmap Painted Desert\n{HEAD}spawn 5 0 ARMSTUMP 3000 3000\nspawn 5 1 CORCK 3100 3000\norder 40 0:ARMSTUMP:1 attack 1:CORCK:1\norder 200 1:CORCK:1 move 4200 3000\n");
    let dumps = seen("follow", &text, &parts, &[100, 1400]).unwrap();
    let first = dumps[0].iter().find(|u| (u.pos.0 - 3000).abs() < 80 && (u.pos.1 - 3000).abs() < 80).map(|u| (u.index, u.pos)).unwrap();
    let last = dumps[1].iter().find(|u| u.index == first.0).unwrap().pos;
    assert!(last.0 - first.1.0 > 300, "the tank stayed: {first:?} to {last:?}");
}

/// The cost of the nottoair script in bench/air-battle.txt: the tick logic's time with no mod, with the keys kept and no
/// script, with a script on the same raises that has no opinion (so the match is the one with the keys kept), and with TADR keys,
/// whose refusals change the match (the least of five runs each); the `CanTarget` raises and their candidates, which the watch mod
/// counts; and the time of each raise, which `CORE_PROFILE` gives for the import `hooks.Raise`, the handler's run included.
#[test]
#[ignore]
fn cost() {
    let Some(game) = game() else { return };
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = scratch("cost");
    let bench = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bench/air-battle.txt");
    std::fs::copy(&bench, dir.join("scenario.txt")).unwrap();
    let ticks = std::fs::read_to_string(&bench).unwrap().lines().find_map(|l| l.strip_prefix("ticks ").map(|t| t.trim().parse::<u32>().unwrap())).unwrap();
    let store = dir.join("store");
    let keyed = put_keyed_weapons(&store, &game, &["ARMSTUMP", "ARMSAM", "ARMPW", "CORRAID", "CORMIST", "CORAK"]);
    let keys = put(&store, br#"{"format": 1, "name": "Keys", "version": "0.1", "parts": [], "data_keys": {"weapon": ["nottoair"]}}"#);
    let (tadr, watch) = (put_tadr_keys(&store), put_watch(&store));
    let null_script = put(&store, br#"Mod.on("CanTarget", function() return nil end, {key = "nottoair"})"#);
    let null = put(
        &store,
        format!(r#"{{"format": 1, "name": "Null", "version": "0.1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{null_script}", "name": "null.lua"}}], "hooks": [{{"hook": "CanTarget", "part": "null.lua"}}], "data_keys": {{"weapon": ["nottoair"]}}, "lua_memory": 1048576}}"#).as_bytes(),
    );

    let least = |extra: &[String]| -> f64 { (0..5).map(|_| number(&timed(&core, &game, &dir, extra, &[]), "TIMES tick logic", "ms")).fold(f64::MAX, f64::min) };
    let runtime = timed(&core, &game, &dir, &[], &[]).lines().find_map(|l| l.strip_prefix("TIMES runtime ").map(String::from)).unwrap();
    let base = least(&[]);
    let kept = least(&mod_args(&store, &[&keyed, &keys]));
    let nulled = least(&mod_args(&store, &[&keyed, &null]));
    let with = least(&mod_args(&store, &[&keyed, &tadr]));

    let set = [&keyed, &tadr, &watch];
    let env = [("CORE_STATEDUMP_DIR", dir.join("dumps").display().to_string()), ("CORE_STATEDUMP_TICKS", ticks.to_string())];
    timed(&core, &game, &dir, &mod_args(&store, &set), &env);
    let [raises, items, flying, missed] = watch_counts(&std::fs::read(dir.join(format!("dumps/region-{ticks}.bin"))).unwrap(), &store, &set);
    assert_eq!(missed, 0);
    let profiled = timed(&core, &game, &dir, &mod_args(&store, &[&keyed, &tadr]), &[("CORE_PROFILE", "1".to_string()), ("CORE_PROFILE_SHOW", "import hooks.Raise".to_string())]);
    let calls = number(&profiled, "import hooks.Raise", "self");
    let raise_ms = number(&profiled, "import hooks.Raise", "ms");
    assert_eq!(calls as u32, raises, "the watch saw every raise");

    let t = ticks as f64;
    let per_raise_us = raise_ms * 1e3 / calls;
    println!("nottoair in bench/air-battle.txt, {ticks} ticks, runtime {runtime}");
    println!("  tick logic: no mod {:.3} ms a tick; keys kept, no script {:.3} ms; a script with no opinion {:.3} ms; TADR keys {:.3} ms (+{:.3} ms, {:.1}%, over the keys kept)", base / t, kept / t, nulled / t, with / t, (with - kept) / t, 100.0 * (with - kept) / kept);
    println!("  CanTarget raises {raises} ({:.1} a tick), candidates {items} ({:.1} a tick, {:.1} a raise), flying candidates {flying}", raises as f64 / t, items as f64 / t, items as f64 / raises as f64);
    println!("  a raise, the handler included (CORE_PROFILE): {per_raise_us:.2} us, {:.3} ms a tick, {:.1}% of the tick logic with TADR keys", raise_ms / t, 100.0 * raise_ms / with);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The tick times of bench/air-battle.txt as a lockstep match (`CORE_TICK_TIMES`, the least of three runs for each tick), with no
/// mod, with the keys kept and no script, and with TADR keys: a mod set adds nothing a tick but its digest step, and a sync tick
/// costs what it costs without mods but the hash of the sync span. Each record has a sync hash on the sync ticks alone.
#[test]
#[ignore]
fn sync_ticks() {
    let Some(game) = game() else { return };
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = scratch("sync-ticks");
    let bench = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bench/air-battle.txt");
    std::fs::copy(&bench, dir.join("scenario.txt")).unwrap();
    let store = dir.join("store");
    let keyed = put_keyed_weapons(&store, &game, &["ARMSTUMP", "ARMSAM", "ARMPW", "CORRAID", "CORMIST", "CORAK"]);
    let keys = put(&store, br#"{"format": 1, "name": "Keys", "version": "0.1", "parts": [], "data_keys": {"weapon": ["nottoair"]}}"#);
    let tadr = put_tadr_keys(&store);
    let sync = |n: u32| n <= 1 || n % 30 == 0;
    println!("bench/air-battle.txt as a lockstep match, sync ticks every 30; times in ms, the least of three runs for each tick, ticks 0 and 1 left out");
    println!("  {:<10} {:>14} {:>16} {:>16} {:>16} {:>16} {:>16} {:>16}", "set", "logic a tick", "end, other ticks", "end+hash, sync", "max end+hash", "max tick, sync", "max, sync ± 1", "max tick, other");
    for (name, extra) in [("no mod", vec![]), ("keys", mod_args(&store, &[&keyed, &keys])), ("TADR keys", mod_args(&store, &[&keyed, &tadr]))] {
        let mut best: Vec<[u128; 3]> = Vec::new();
        for k in 0..3 {
            let times = dir.join(format!("times-{k}.txt"));
            let run = play_env(&core, &game, &dir, "sync", "", &extra, &[("CORE_TICK_TIMES", times.display().to_string())]);
            assert!(run.said.contains("reached tick"), "{}", run.said);
            for h in hashes(&run.record) {
                let n: u32 = h.split_whitespace().nth(1).unwrap().parse().unwrap();
                assert!(sync(n), "{name}: a sync hash at tick {n}");
            }
            for (i, l) in std::fs::read_to_string(&times).unwrap().lines().enumerate() {
                let w: Vec<u128> = l.split_whitespace().skip(1).map(|x| x.parse().unwrap()).collect();
                let t = [w[0], w[1], w[2]];
                if k == 0 {
                    best.push(t);
                } else {
                    best[i] = [0, 1, 2].map(|j| best[i][j].min(t[j]));
                }
            }
        }
        let ms = |ns: u128| ns as f64 / 1e6;
        let rows: Vec<(u32, [u128; 3])> = best.iter().enumerate().map(|(i, t)| (i as u32 + 1, *t)).collect();
        let pick = |f: &dyn Fn(u32) -> bool| -> Vec<&(u32, [u128; 3])> { rows.iter().filter(|r| r.0 > 1 && f(r.0)).collect() };
        let (on, off) = (pick(&|n| sync(n)), pick(&|n| !sync(n)));
        let near = pick(&|n| n % 30 == 1 || n % 30 == 29);
        let mean = |v: &[&(u32, [u128; 3])], f: &dyn Fn(&[u128; 3]) -> u128| ms(v.iter().map(|(_, t)| f(t)).sum::<u128>()) / v.len() as f64;
        let max = |v: &[&(u32, [u128; 3])], f: &dyn Fn(&[u128; 3]) -> u128| ms(v.iter().map(|(_, t)| f(t)).max().unwrap_or(0));
        let all: Vec<&(u32, [u128; 3])> = rows.iter().collect();
        println!(
            "  {:<10} {:>14.3} {:>16.4} {:>16.3} {:>16.3} {:>16.3} {:>16.3} {:>16.3}",
            name,
            mean(&all, &|t| t[0]),
            mean(&off, &|t| t[1] + t[2]),
            mean(&on, &|t| t[1] + t[2]),
            max(&on, &|t| t[1] + t[2]),
            max(&on, &|t| t.iter().sum()),
            max(&near, &|t| t.iter().sum()),
            max(&off, &|t| t.iter().sum())
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
