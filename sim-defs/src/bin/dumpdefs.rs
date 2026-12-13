//! `dumpdefs --game DIR [NAME...]`: loads the definitions into a scratch block and prints what was written.
use files::vfs::Fs;
use sim::alloc::SimHeap;
use sim::layout::{game, movement_class as mc, side_def as sd, sim_globals, unit_def as ud};
use sim::manifest::manifest;
use sim::mem::Mem;
use sim_defs::{load_defs, DefsOptions};

fn main() {
    let mut args = std::env::args().skip(1);
    let mut dir = None;
    let mut names: Vec<String> = Vec::new();
    while let Some(a) = args.next() {
        if a == "--game" {
            dir = args.next();
        } else {
            names.push(a);
        }
    }
    let Some(dir) = dir else {
        eprintln!("usage: dumpdefs --game DIR [NAME...]");
        std::process::exit(2);
    };
    if names.is_empty() {
        names = ["ARMCOM", "CORCOM", "ARMSOLAR", "ARMMEX", "ARMLAB"].iter().map(|s| s.to_string()).collect();
    }
    let m = manifest();
    let mut fs = Fs::new();
    if let Err(e) = fs.mount_game_directory(&dir) {
        eprintln!("cannot mount {dir}: {e}");
        std::process::exit(1);
    }
    if let Ok(k) = std::env::var("DUMPDEFS_FBI") {
        println!("{}", sim_defs::unit_fbi_text(&fs, &k).unwrap_or_default());
        return;
    }
    let mut buf = vec![0u8; m.memory_bytes()];
    let base = m.block_base;
    let game_addr = base;
    let globals = (game_addr + game::SIZE as u32 + 15) & !15;
    let heap_base = (globals + sim_globals::SIZE as u32 + 15) & !15;
    let heap_end = base + m.block_size;
    let mut heap = SimHeap::new(heap_base, heap_end - heap_base);
    let mut mem = Mem::new(&mut buf);
    let opts = DefsOptions::default();
    let rep = match load_defs(&mut mem, &mut heap, game_addr, globals, &fs, &opts) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("load_defs failed: {e}");
            std::process::exit(1);
        }
    };
    println!(
        "unit types: {} (unitDefCount {} in the block), skipped files: {}, movement classes: {}, builders with build lists: {}, weapons: {}",
        rep.unit_count,
        mem.r32(game_addr + game::UNIT_DEF_COUNT as u32),
        rep.skipped.len(),
        rep.movement_classes,
        rep.builders_with_ids,
        rep.weapons
    );
    for w in rep.warnings.iter().take(10) {
        println!("warning: {w}");
    }
    for (k, (n, c)) in rep.sides.iter().enumerate() {
        let e = game_addr + game::SIDE_DEFS as u32 + (k * sd::SIZE) as u32;
        println!("side {k}: name={} prefix={} commander={} (type {:?})", mem.cstr(e + sd::NAME as u32), mem.cstr(e + sd::NAMEPREFIX as u32), mem.cstr(e + sd::COMMANDER as u32), rep.unit_index(c));
        let _ = n;
    }
    let defs = mem.r32(game_addr + game::DEFS as u32) + base;
    for n in &names {
        let Some(i) = rep.unit_index(n) else {
            println!("{n}: not found");
            continue;
        };
        let d = defs + i * ud::SIZE as u32;
        let fx = |o: usize| mem.ri32(d + o as u32) as f64 / 65536.0;
        let ff = |o: usize| f32::from_bits(mem.r32(d + o as u32));
        println!("--- {n}: index {i}, def at {d:#x}");
        println!("  name={:?} unitname={} object={} side={}", mem.cstr(d + ud::NAME as u32), mem.cstr(d + ud::UNITNAME as u32), mem.cstr(d + ud::OBJECTNAME as u32), mem.cstr(d + ud::SIDE as u32));
        println!("  footprint {}x{}  id {}  maxHealth {}  buildtime {}  buildRate(workertime) {}", mem.ri16(d + ud::FOOTPRINTX as u32), mem.ri16(d + ud::FOOTPRINTZ as u32), mem.r16(d + ud::ID as u32), mem.r32(d + ud::MAX_HEALTH as u32), mem.ri32(d + ud::BUILDTIME as u32), mem.r16(d + ud::BUILD_RATE as u32));
        println!("  maxvelocity {} ({:.3}) accel {:.4} brake {:.3} turnrate {}", mem.ri32(d + ud::MAXVELOCITY as u32), fx(ud::MAXVELOCITY), fx(ud::ACCELERATION), fx(ud::BRAKERATE), mem.r16(d + ud::TURNRATE as u32));
        println!("  cost metal {} energy {}  make e {} m {}  use e {} m-extract {}  store e {} m {}", ff(ud::METAL_COST), ff(ud::ENERGY_COST), ff(ud::ENERGYMAKE), ff(ud::METALMAKE), ff(ud::ENERGYUSE), ff(ud::EXTRACTS_METAL), ff(ud::ENERGYSTORAGE), ff(ud::METALSTORAGE));
        println!("  sight {} radar {} sonar {}  maxslope {} water {}..{}  mobile {}", mem.ri16(d + ud::RANGE as u32), mem.ri16(d + ud::RADARDISTANCE as u32), mem.ri16(d + ud::SONARDISTANCE as u32), mem.r8(d + ud::MAXSLOPE as u32), mem.ri16(d + ud::MINWATERDEPTH as u32), mem.ri16(d + ud::MAXWATERDEPTH as u32), mem.r8(d + ud::MOBILE as u32));
        let mco = mem.r32(d + ud::MOVEMENTCLASS as u32);
        if mco != 0 {
            let e = mco + base;
            let k = (e - (globals + sim_globals::G_MOVEMENT_CLASSES as u32)) / mc::SIZE as u32;
            let nm = mem.r32(e + mc::NAME as u32);
            println!("  movementclass #{k} {:?} footprint {}x{} water {}..{} slope {}/{}", if nm != 0 { mem.cstr(nm + base) } else { String::new() }, mem.ri16(e + mc::FOOTPRINT_X as u32), mem.ri16(e + mc::FOOTPRINT_Z as u32), mem.ri16(e + mc::MIN_WATER_DEPTH as u32), mem.ri16(e + mc::MAX_WATER_DEPTH as u32), mem.r8(e + mc::MAX_SLOPE as u32), mem.r8(e + mc::BAD_SLOPE as u32));
        } else {
            println!("  movementclass none");
        }
        let cnt = mem.r32(d + ud::COUNT as u32);
        let ids = mem.r32(d + ud::IDS as u32);
        let mut list = Vec::new();
        if ids != 0 {
            for k in 0..cnt.min(8) {
                let t = mem.r16(ids + base + k * 2) as usize;
                list.push(rep.names.get(t).cloned().unwrap_or_default());
            }
        }
        println!("  flags1 {:#010x} flags2 {:#010x}  yardmap {}  builds {} types {:?}{}", mem.r32(d + ud::FLAGS1 as u32), mem.r32(d + ud::FLAGS2 as u32), if mem.r32(d + ud::YARDMAP as u32) != 0 { "yes" } else { "no" }, cnt, list, if cnt > 8 { " ..." } else { "" });
    }
}
