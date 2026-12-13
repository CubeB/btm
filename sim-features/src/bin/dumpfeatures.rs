//! `dumpfeatures --game DIR --map NAME [--no-void] [--all] [--tdf NAME]`: loads the map with sim-map, then the
//! feature types and the map's features (no modules), and prints counts, the commonest types and a
//! preview. `--tdf NAME` prints the raw record of a feature definition (all its keys).
use files::tdf::Document;
use files::vfs::Fs;
use sim::alloc::SimHeap;
use sim::layout::{cell, game};
use sim::mem::Mem;
use sim_features::{load_features, FeaturesOptions};
use sim_map::{load_map, MapOptions};

fn main() {
    if let Err(e) = run() {
        eprintln!("dumpfeatures: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut dir, mut map, mut tdf) = (None, None, None);
    let mut keys = false;
    let mut scan = false;
    let mut opts = FeaturesOptions::default();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--game" => dir = args.next(),
            "--map" => map = args.next(),
            "--tdf" => tdf = args.next(),
            "--keys" => keys = true,
            "--scan" => scan = true,
            "--no-void" => opts.stamp_void = false,
            "--all" => opts.load_all_types = true,
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    let usage = "usage: dumpfeatures --game DIR --map NAME [--no-void] [--all] [--tdf NAME]";
    let dir = dir.ok_or(usage)?;
    let mut fs = Fs::new();
    fs.mount_game_directory(&dir).map_err(|e| format!("mount {dir}: {e}"))?;

    if scan {
        return scan_maps(&fs);
    }
    if keys {
        return print_keys(&fs);
    }
    if let Some(name) = tdf {
        return print_tdf(&fs, &name);
    }
    let map = map.ok_or(usage)?;

    let man = sim::manifest::manifest();
    let mut buf = vec![0u8; man.memory_bytes()];
    let mut mem = Mem::new(&mut buf);
    let game_addr = man.block_base;
    let globals_addr = game_addr + ((game::SIZE as u32 + 4095) & !4095);
    let heap_base = globals_addr + 0x20000;
    let heap_size = man.block_base + man.block_size - heap_base;
    let mut heap = SimHeap::new(heap_base, heap_size);
    let r = load_map(&mut mem, &mut heap, game_addr, globals_addr, &fs, &map, &MapOptions::default())?;
    let rep = load_features(&mut mem, &mut heap, game_addr, globals_addr, man.block_base, &fs, &map, &opts)?;

    println!("map {}: {} x {} cells", r.map_name, r.width, r.height);
    println!(
        "feature types {} ({} from the TNT table), instances {}, void markers 0xfffc {}, border 0xfffd {}, refused {}, metal-stamped {}",
        rep.type_count, rep.tnt_type_count, rep.instance_count, rep.marker_cells, rep.border_cells, rep.refused, rep.metal_stamped
    );
    let mut order: Vec<usize> = (0..rep.type_count).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(rep.instances_by_type[i]));
    println!("10 most common types:");
    for &i in order.iter().take(10) {
        println!("  {:5}  #{:<4} {}", rep.instances_by_type[i], i, rep.names[i]);
    }
    for w in rep.warnings.iter().take(12) {
        println!("warning: {w}");
    }
    if rep.warnings.len() > 12 {
        println!("... {} more warnings", rep.warnings.len() - 12);
    }

    // Preview, read back from the written cells. '#' blocking feature, 'o' other feature, '%' void marker,
    // '.' none.
    let cells_addr = man.block_base + mem.r32(game_addr + game::CELLS as u32);
    let (w, h) = (r.width as usize, r.height as usize);
    let feats = man.block_base + mem.r32(game_addr + game::FEATURES as u32);
    let cols = 100usize.min(w);
    let rows = (cols * h / w / 2).max(1);
    println!("feature preview ({cols} columns; '#' blocking, 'o' non-blocking, '%' void, '.' none):");
    for ry in 0..rows {
        let mut line = String::new();
        for rx in 0..cols {
            let (x0, x1) = (rx * w / cols, ((rx + 1) * w / cols).max(rx * w / cols + 1));
            let (y0, y1) = (ry * h / rows, ((ry + 1) * h / rows).max(ry * h / rows + 1));
            let mut ch = b'.';
            for y in y0..y1.min(h) {
                for x in x0..x1.min(w) {
                    let v = mem.r16(cells_addr + ((y * w + x) * cell::SIZE) as u32 + cell::FEATURE as u32);
                    let c = if v == 0xffff {
                        b'.'
                    } else if v >= 0xfffb {
                        if v == 0xfffe {
                            b'.'
                        } else {
                            b'%'
                        }
                    } else if mem.r16(feats + v as u32 * 256 + 254) & 0x40 != 0 {
                        b'#'
                    } else {
                        b'o'
                    };
                    let rank = |c: u8| match c {
                        b'#' => 3,
                        b'o' => 2,
                        b'%' => 1,
                        _ => 0,
                    };
                    if rank(c) > rank(ch) {
                        ch = c;
                    }
                }
            }
            line.push(ch as char);
        }
        println!("{line}");
    }
    Ok(())
}

fn print_tdf(fs: &Fs, name: &str) -> Result<(), String> {
    let cat = sim_features::FeatureCatalog::load(fs);
    println!("{} definitions in features/**/*.tdf", cat.defs.len());
    let Some(d) = cat.get(name) else { return Err(format!("no feature named {name}")) };
    println!("{d:#?}");
    let bytes = fs.read_file(d.file.as_str()).map_err(|e| e.to_string())?;
    let doc = Document::parse(&bytes).map_err(|e| e.to_string())?;
    for s in doc.root().sections() {
        if s.original_name().eq_ignore_ascii_case(name.as_bytes()) {
            for a in s.assignments() {
                println!("  {} = {}", String::from_utf8_lossy(&a.original_key), String::from_utf8_lossy(&a.value));
            }
            break;
        }
    }
    Ok(())
}

/// `--keys`: every key used by the feature records, with its count and, for a few keys, its value histogram.
fn print_keys(fs: &Fs) -> Result<(), String> {
    use std::collections::BTreeMap;
    let mut files = Vec::new();
    sim_features::collect_tdf(fs, "features", &mut files, 0);
    let mut keys: BTreeMap<String, u32> = BTreeMap::new();
    let mut vals: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();
    let mut records = 0;
    for f in &files {
        let Ok(bytes) = fs.read_file(f.as_str()) else { continue };
        let Ok(doc) = Document::parse(&bytes) else { continue };
        for s in doc.root().sections() {
            records += 1;
            for a in s.assignments() {
                let k = String::from_utf8_lossy(&a.key).into_owned();
                *keys.entry(k.clone()).or_default() += 1;
                if ["autoreclaimable", "reclaimable", "blocking", "indestructible", "flamable", "geothermal", "animating", "nodisplayinfo", "permanent", "burnweapon"].contains(&k.as_str()) {
                    *vals.entry(k).or_default().entry(String::from_utf8_lossy(&a.value).into_owned()).or_default() += 1;
                }
            }
        }
    }
    println!("{} files, {records} records", files.len());
    for (k, n) in &keys {
        println!("{k:22} {n}");
    }
    for (k, h) in &vals {
        println!("{k}: {h:?}");
    }
    Ok(())
}

/// `--scan`: over every maps/*.tnt + .ota, the maps with mission features or sentinel cells.
fn scan_maps(fs: &Fs) -> Result<(), String> {
    let entries = fs.read_dir("maps").map_err(|e| e.to_string())?;
    for e in entries {
        let n = String::from_utf8_lossy(&e.name).into_owned();
        let Some(stem) = n.strip_suffix(".ota").or_else(|| n.strip_suffix(".OTA")) else { continue };
        let (Ok(ob), Ok(tb)) = (fs.read_file(format!("maps/{stem}.ota")), fs.read_file(format!("maps/{stem}.tnt"))) else { continue };
        let (Ok(ota), Ok(tnt)) = (files::ota::Ota::parse(&ob), files::tnt::Tnt::parse(&tb)) else { continue };
        let f = sim_features::ota_features(&ota);
        let mut cnt = std::collections::BTreeMap::new();
        for a in &tnt.attributes {
            if a.feature >= 0xfffb {
                *cnt.entry(a.feature).or_insert(0u32) += 1;
            }
        }
        let sent: Vec<_> = cnt.iter().filter(|(k, _)| **k != 0xffff).collect();
        if !f.is_empty() || !sent.is_empty() {
            println!("{stem}: {}x{} mission features {} {:?} sentinels {:x?}", tnt.width, tnt.height, f.len(), f.iter().take(3).collect::<Vec<_>>(), sent);
        }
    }
    Ok(())
}
