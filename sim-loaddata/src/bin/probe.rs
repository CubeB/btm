//! probe --modules DIR --game DIR [--unit armcom] [--all] [--ticks N]
//! Builds an engine with nothing but the fields `scripts` reads, loads one unit's data (or all with --all, loading
//! its own table first), then does what `units.CreateUnit` stage 6 does: NewUnitScript, SetCob,
//! CreatePlayerObjectState, SetObjectState, START "Create", and runs a few RunScripts steps.
use files::three_do::ThreeDo;
use files::vfs::Fs;
use sim::layout::{game, unit, unit_def as ud};
use sim::manifest::manifest;
use sim_engine::{Engine, Options};
use sim_loaddata::*;
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (mut modules, mut gamedir, mut name, mut ticks, mut all) = (PathBuf::from("modules"), None, "armcom".to_string(), 5u32, false);
    let mut i = 0;
    while i < a.len() {
        match a[i].as_str() {
            "--modules" => { i += 1; modules = PathBuf::from(&a[i]) }
            "--game" => { i += 1; gamedir = Some(PathBuf::from(&a[i])) }
            "--unit" => { i += 1; name = a[i].clone() }
            "--ticks" => { i += 1; ticks = a[i].parse().unwrap() }
            "--all" => all = true,
            _ => { eprintln!("usage: probe --modules DIR --game DIR [--unit NAME] [--all] [--ticks N]"); std::process::exit(2) }
        }
        i += 1;
    }
    let gamedir = gamedir.expect("--game DIR");
    let mut fs = Fs::new();
    fs.mount_game_directory(&gamedir).expect("mount game dir");
    let mut e = Engine::new(&modules, Options::default()).expect("engine");
    let (ld, ldsz) = manifest().load_data;
    let bb = e.block_base();

    // the types: every units/*.fbi unit name (sorted) with its objectname; the defs and types arrays are plain heap blocks
    let mut names: Vec<(String, String)> = Vec::new();
    for ent in fs.read_dir("units").expect("units dir") {
        let n = String::from_utf8_lossy(&ent.name).to_string();
        if !n.to_ascii_lowercase().ends_with(".fbi") { continue }
        let Ok(b) = fs.read_file(&ent.path) else { continue };
        let doc = files::tdf::Document::parse(&b);
        let Ok(doc) = doc else { continue };
        let Some(ui) = doc.root().section("unitinfo") else { continue };
        let un = String::from_utf8_lossy(ui.string_value("unitname", b"").0).to_string();
        let on = String::from_utf8_lossy(ui.string_value("objectname", b"").0).to_string();
        if un.is_empty() { continue }
        names.push((un.clone(), if on.is_empty() { un } else { on }));
    }
    names.sort_by_key(|n| n.0.to_ascii_lowercase());
    let count = names.len() as u32 + 1;
    let defs = e.alloc(count * ud::SIZE as u32);
    let types = e.alloc(count * 4);
    assert!(defs != 0 && types != 0);
    let units: Vec<UnitRef> = names.iter().enumerate().map(|(k, (u, o))| UnitRef {
        type_index: k as u32 + 1, unit_name: u.clone(), object_name: o.clone(),
        def_addr: defs + (k as u32 + 1) * ud::SIZE as u32, type_entry_addr: types + 4 * (k as u32 + 1),
    }).collect();
    {
        let mut m = e.mem();
        for u in &units { m.w16(u.def_addr + ud::FOOTPRINTX as u32, 2); m.w16(u.def_addr + ud::FOOTPRINTZ as u32, 2); }
    }
    let opts = LoadOptions { only: if all { None } else { Some(vec![name.clone()]) }, ..Default::default() };
    let rep = { let mut m = e.mem(); load_unit_data_with(&mut m, ld, ldsz, ld + 0x40000, bb, &fs, &units, &opts).expect("load") };
    let ok = rep.count(|s| matches!(s, UnitStatus::Ok));
    println!("probe: {} types; ok {ok}, no script {}, missing model {}, parse error {}, no room {}, skipped {}",
        units.len(), rep.count(|s| matches!(s, UnitStatus::OkNoScript)), rep.count(|s| matches!(s, UnitStatus::MissingModel)),
        rep.count(|s| matches!(s, UnitStatus::ParseError(_))), rep.count(|s| matches!(s, UnitStatus::NoRoom)), rep.count(|s| matches!(s, UnitStatus::Skipped)));
    println!("probe: load data used {} bytes ({:.1} MB) of region {} bytes; wanted {}; overflow {}", rep.bytes_used, rep.bytes_used as f64 / 1048576.0, ldsz - 0x40000, rep.bytes_wanted, rep.overflow);
    for u in rep.units.iter().filter(|u| matches!(u.status, UnitStatus::ParseError(_))).take(5) { println!("probe: parse error {}: {:?}", u.unit_name, u.status) }

    let Some(ur) = rep.units.iter().find(|u| u.unit_name.eq_ignore_ascii_case(&name)) else { println!("probe: unit {name} not found"); std::process::exit(1) };
    println!("probe: {name}: status {:?}, model {:#x} ({} bytes, {} nodes), script {:#x} ({} bytes, {} piece names), checksum {:#x}", ur.status, ur.model_addr, ur.model_bytes, ur.model_pieces, ur.script_addr, ur.script_bytes, ur.script_pieces, ur.checksum);
    if ur.script_addr == 0 { println!("probe: no script, stopping"); std::process::exit(1) }
    let u = units.iter().find(|u| u.type_index == ur.type_index).unwrap();
    let expect = ThreeDo::parse(&fs.read_file(format!("objects3d/{}.3do", u.object_name)).unwrap()).unwrap().objects.len() as u32;

    // a unit record by hand; the script slots take it by address
    let urec = e.alloc(unit::SIZE as u32);
    let g = e.game_addr();
    e.mem().w32(g + game::UNIT_DEF_COUNT as u32, count);
    let scr = e.call("scripts", "NewUnitScript", &[urec as i32]);
    println!("probe: NewUnitScript -> {scr:?}");
    let script = e.mem().r32(urec + unit::SCRIPT as u32) + bb;
    let model = e.mem().r32(u.type_entry_addr);
    let sd = e.mem().r32(u.def_addr + ud::DATA as u32);
    println!("probe: SetCob -> {:?}", e.call("scripts", "SetCob", &[script as i32, sd as i32]));
    let st = e.call("scripts", "CreatePlayerObjectState", &[model as i32, sd as i32, urec as i32]).expect("CreatePlayerObjectState");
    let state = st as u32;
    let count_pieces = e.mem().r32(state);
    println!("probe: CreatePlayerObjectState -> {state:#x}, piece count {count_pieces} (3DO nodes {expect}): {}", if count_pieces == expect { "MATCH" } else { "MISMATCH" });
    let sobj = state.wrapping_sub(bb);
    e.mem().w32(urec + unit::STATE as u32, sobj);
    println!("probe: SetObjectState -> {:?}", e.call("scripts", "SetObjectState", &[script as i32, state as i32]));
    // START "Create": event kind 416, unit offset, form 0, index 0, name[32], callback 0, update 1
    let (scr_addr, size) = manifest().scratch;
    let ev = scr_addr + size - 256;
    {
        let mut m = e.mem();
        m.fill(ev, 76, 0);
        m.w32(ev, 416);
        m.w32(ev + 4, urec - bb);
        m.write_cstr(ev + 16, "Create", 32);
        m.w32(ev + 52, 1);
    }
    println!("probe: Apply START Create -> {:?}", e.call("scripts", "Apply", &[ev as i32, 76]));
    let active = e.mem().r32(script + 1340);
    println!("probe: channels active after START: {active}");
    for t in 1..=ticks {
        let r = e.call("scripts", "RunScripts", &[script as i32, 33]);
        let a = e.mem().r32(script + 1340);
        println!("probe: tick {t}: RunScripts -> {r:?}, active channels {a}");
    }
    if count_pieces != expect { std::process::exit(1) }
}
