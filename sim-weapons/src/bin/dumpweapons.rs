//! `dumpweapons --game DIR [UNIT...]`: loads the unit and weapon definitions into a scratch block and
//! prints each unit's weapons with the written fields read back, then the totals.
use files::vfs::Fs;
use sim::alloc::SimHeap;
use sim::layout::{game, sim_globals, unit_def as ud, weapon_def as wd};
use sim::manifest::manifest;
use sim::mem::Mem;
use sim_defs::{load_defs, DefsOptions};
use sim_weapons::{load_weapons, UnitsIn, WeaponsOptions, FLAG_KEYS};

fn main() {
    let mut args = std::env::args().skip(1);
    let mut dir = None;
    let mut names: Vec<String> = Vec::new();
    let mut all = false;
    while let Some(a) = args.next() {
        if a == "--game" {
            dir = args.next();
        } else if a == "--all-weapons" {
            all = true;
        } else {
            names.push(a);
        }
    }
    let Some(dir) = dir else {
        eprintln!("usage: dumpweapons --game DIR [--all-weapons] [UNIT...]");
        std::process::exit(2);
    };
    if names.is_empty() {
        names = ["ARMCOM", "CORCOM", "ARMPW", "ARMLLT"].iter().map(|s| s.to_string()).collect();
    }
    let m = manifest();
    let mut fs = Fs::new();
    if let Err(e) = fs.mount_game_directory(&dir) {
        eprintln!("cannot mount {dir}: {e}");
        std::process::exit(1);
    }
    let mut buf = vec![0u8; m.memory_bytes()];
    let base = m.block_base;
    let game_addr = base;
    let globals = (game_addr + game::SIZE as u32 + 15) & !15;
    let heap_base = (globals + sim_globals::SIZE as u32 + 15) & !15;
    let heap_end = base + m.block_size;
    let mut heap = SimHeap::new(heap_base, heap_end - heap_base);
    let mut mem = Mem::new(&mut buf);
    let drep = match load_defs(&mut mem, &mut heap, game_addr, globals, &fs, &DefsOptions::default()) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("load_defs failed: {e}");
            std::process::exit(1);
        }
    };
    let units = UnitsIn::from_defs(&drep);
    let rep = match load_weapons(&mut mem, &mut heap, game_addr, globals, base, &fs, &units, &WeaponsOptions::standard()) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("load_weapons failed: {e}");
            std::process::exit(1);
        }
    };
    println!(
        "unit types {}, weapon records {}, damage table entries {}, type sets {}, debris arena {:#x}, warnings {}",
        drep.unit_count, rep.count, rep.damage_entries, rep.type_sets, rep.debris_arena, rep.warnings.len()
    );
    for w in rep.warnings.iter().take(15) {
        println!("warning: {w}");
    }
    let dump_weapon = |mem: &Mem, a: u32| {
        let idx = mem.r8(a + wd::INDEX as u32);
        let fl = mem.r32(a + wd::FLAGS as u32);
        let tags: Vec<&str> = FLAG_KEYS.iter().filter(|(_, b)| fl & (1 << b) != 0).map(|(k, _)| *k).collect();
        let f32at = |o: usize| f32::from_bits(mem.r32(a + o as u32));
        println!(
            "    [{idx}] {} ({:?}) flags {fl:#010x} {:?} fire {}",
            mem.cstr(a + wd::NAME as u32),
            mem.cstr(a + wd::DESCRIPTION as u32),
            tags,
            mem.r32(a + wd::FIRE as u32)
        );
        println!(
            "        range {} reload {}t speed {} ({:.2}/s) start {} accel {} turn {} burst {} burstrate {} spread {} accuracy {} tol {}/{} lifetime {} pitch {:.4}",
            mem.ri32(a + wd::RANGE as u32),
            mem.r16(a + wd::RELOAD_TIME as u32),
            mem.ri32(a + wd::SPEED as u32),
            mem.ri32(a + wd::SPEED as u32) as f64 * 30.0 / 65536.0,
            mem.ri32(a + wd::START_SPEED as u32),
            mem.ri32(a + wd::ACCELERATION as u32),
            mem.r16(a + wd::TURN_RATE as u32),
            mem.r16(a + wd::BURST as u32),
            mem.r16(a + wd::BURST_RATE as u32),
            mem.r16(a + wd::SPREAD as u32),
            mem.r16(a + wd::ACCURACY as u32),
            mem.r16(a + wd::TOLERANCE as u32),
            mem.r16(a + wd::PITCH_TOLERANCE as u32),
            mem.r16(a + wd::LIFETIME as u32),
            f32at(wd::PITCH)
        );
        let t = mem.r32(a + wd::TABLE as u32);
        let mut tab = String::from("none");
        if t != 0 {
            let first = mem.r32(t + base + 5);
            let last = mem.r32(t + base + 9);
            let n = (last - first) / 8;
            let es: Vec<String> = (0..n.min(4))
                .map(|k| {
                    let e = first + base + k * 8;
                    format!("{}={}", mem.cstr(mem.r32(e)), mem.ri32(e + 4))
                })
                .collect();
            tab = format!("{n} entries {:?}{}", es, if n > 4 { " ..." } else { "" });
        }
        println!(
            "        damage {} aoe {} edge {:.2} energy {} metal {} table: {}",
            mem.r16(a + wd::DAMAGE as u32),
            mem.r16(a + wd::AREA_OF_EFFECT as u32),
            f32at(wd::EDGE_DAMAGE),
            f32at(wd::ENERGY_PER_SHOT),
            f32at(wd::METAL_PER_SHOT),
            tab
        );
    };
    for n in &names {
        let Some(i) = drep.unit_index(n) else {
            println!("{n}: not found");
            continue;
        };
        let d = drep.unit_def_addr(i);
        println!("--- {n}: type {i}, flags1 {:#010x} (armed {})", mem.r32(d + ud::FLAGS1 as u32), mem.r32(d + ud::FLAGS1 as u32) & 0x10000 != 0);
        let w0 = rep.table_addr - base;
        for w in 0..3 {
            let o = mem.r32(d + (ud::WEAPONS + 4 * w) as u32);
            println!("  weapon{} -> block offset {o:#x} (record {})", w + 1, (o - w0) / wd::SIZE as u32);
            if o != w0 {
                dump_weapon(&mem, o + base);
            }
        }
        for (label, o) in [("explodeas", ud::EXPLODEAS), ("selfdestructas", ud::SELFDESTRUCTAS)] {
            let v = mem.r32(d + o as u32);
            let a = v + base;
            println!(
                "  {label} -> record {} {:?} damage {} aoe {}",
                (v - w0) / wd::SIZE as u32,
                mem.cstr(a + wd::NAME as u32),
                mem.r16(a + wd::DAMAGE as u32),
                mem.r16(a + wd::AREA_OF_EFFECT as u32)
            );
        }
        let set_count = |o: u32| -> u32 { (0..16).map(|k| mem.r32(o + base + 4 * k).count_ones()).sum() };
        println!(
            "  categories (nochase) set {:#x} holds {} types; weaponCategories {:?}",
            mem.r32(d + ud::CATEGORIES as u32),
            set_count(mem.r32(d + ud::CATEGORIES as u32)),
            (0..3).map(|w| set_count(mem.r32(d + (ud::WEAPON_CATEGORIES + 4 * w) as u32))).collect::<Vec<_>>()
        );
    }
    let armed = rep.units.iter().filter(|u| u.armed).count();
    println!("units with a weapon: {armed} of {}", rep.units.len());
    if all {
        for k in 0..256u32 {
            if !rep.names[k as usize].is_empty() {
                dump_weapon(&mem, rep.weapon_addr(k));
            }
        }
    }
}
