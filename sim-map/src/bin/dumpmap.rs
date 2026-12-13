//! `dumpmap --game DIR --map NAME`: load a map into a scratch state block, print the report,
//! an ASCII height preview read back from the written cells, and cross-check sampled heights.
use files::tnt::Tnt;
use files::vfs::Fs;
use sim::alloc::SimHeap;
use sim::layout::{cell, game};
use sim::mem::Mem;
use sim_map::{load_map, MapOptions};

fn main() {
    if let Err(e) = run() {
        eprintln!("dumpmap: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut dir, mut map) = (None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--game" => dir = args.next(),
            "--map" => map = args.next(),
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    let dir = dir.ok_or("usage: dumpmap --game DIR --map NAME")?;
    let map = map.ok_or("usage: dumpmap --game DIR --map NAME")?;

    let mut fs = Fs::new();
    fs.mount_game_directory(&dir).map_err(|e| format!("mount {dir}: {e}"))?;
    if fs.stat(format!("maps/{map}.ota")).is_err() {
        let mut names: Vec<String> = fs
            .read_dir("maps")
            .map_err(|e| format!("list maps: {e}"))?
            .iter()
            .filter(|e| e.name.to_ascii_lowercase().ends_with(b".ota"))
            .map(|e| String::from_utf8_lossy(&e.name).into_owned())
            .collect();
        names.sort();
        return Err(format!("map {map:?} not found; maps/*.ota: {}", names.join(", ")));
    }

    let man = sim::manifest::manifest();
    let mut buf = vec![0u8; man.memory_bytes()];
    let mut mem = Mem::new(&mut buf);
    let game_addr = man.block_base;
    let globals_addr = game_addr + ((game::SIZE as u32 + 4095) & !4095);
    let heap_base = globals_addr + 0x20000;
    let heap_size = man.block_base + man.block_size - heap_base;
    let mut heap = SimHeap::new(heap_base, heap_size);
    let opts = MapOptions::default();
    let r = load_map(&mut mem, &mut heap, game_addr, globals_addr, &fs, &map, &opts)?;

    println!("map {}: {} x {} cells, {} x {} world units, sea level {}", r.map_name, r.width, r.height, r.base_x, r.base_y, r.sea_level);
    println!("start positions ({}): {:?}", r.start_positions.len(), r.start_positions);
    println!("wind {}..{}, tidal {}, gravity {:?}", r.wind_min, r.wind_max, r.tidal, r.gravity);
    println!(
        "cells @{:#x}  grid1 @{:#x} ({}x{})  visibilityMask @{:#x}  buckets @{:#x} ({}x{}, n={})  overflow @{:#x}  eyes @{:#x}  losTable @{:#x}",
        r.cells_addr, r.grid1_addr, r.grid1_width, r.grid1_height, r.visibility_mask_addr,
        r.bucket_grid_addr, r.bucket_grid_w, r.bucket_grid_h, r.bucket_count, r.overflow_bucket_addr, r.eyes_addr, r.los_table_addr
    );

    // Preview, read back from the written cells (Game.cells in the block).
    let cells_addr = man.block_base + mem.r32(game_addr + game::CELLS as u32);
    let (w, h) = (mem.r32(game_addr + game::WIDTH as u32) as usize, mem.r32(game_addr + game::HEIGHT as u32) as usize);
    let sea = mem.r8(game_addr + game::SEA_LEVEL as u32);
    let ramp = b" .:-=+*#%@";
    let cols = 40usize.min(w);
    let rows = (cols * h / w / 2).max(1);
    println!("height preview ({cols} columns, '~' = at or below sea level {sea}):");
    for ry in 0..rows {
        let mut line = String::new();
        for rx in 0..cols {
            let (x, y) = (rx * w / cols, ry * h / rows);
            let hgt = mem.r8(cells_addr + ((y * w + x) * cell::SIZE) as u32 + cell::HEIGHT as u32);
            line.push(if hgt <= sea { '~' } else { ramp[(hgt as usize * 9 / 255).min(9)] as char });
        }
        println!("{line}");
    }

    // Cross-check: 100 sampled cells against the raw TNT bytes (attribute record stride 8 for the
    // legacy 0x1020 version, 4 otherwise; height is byte 0 of the record).
    let raw = Tnt::parse(&fs.read_file(format!("maps/{map}.tnt")).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let stride = if raw.version == files::tnt::VERSION_LEGACY { 8 } else { 4 };
    let bytes = raw.raw();
    let (mut bad, mut seed) = (0, 12345u64);
    for _ in 0..100 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let idx = ((seed >> 33) as usize) % (w * h);
        let want = bytes[raw.ptr_map_attr as usize + idx * stride];
        let got = mem.r8(cells_addr + (idx * cell::SIZE) as u32 + cell::HEIGHT as u32);
        if want != got {
            bad += 1;
            println!("MISMATCH cell {idx}: raw {want} block {got}");
        }
    }
    if bad == 0 {
        println!("cross-check: 100 sampled cell heights match the raw TNT height map");
        Ok(())
    } else {
        Err(format!("cross-check failed: {bad} of 100 differ"))
    }
}
