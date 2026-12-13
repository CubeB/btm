//! runmatch --modules DIR --game DIR --map NAME --ticks N [--move SLOT X Z AT_TICK] [--build SLOT UNITNAME X Z AT_TICK] [--fbi NAME] [--verbose]
use sim_match::{Match, MatchConfig, PlayerCfg};
use std::path::PathBuf;

fn usage() -> ! {
    eprintln!("usage: runmatch --modules DIR --game DIR --map NAME --ticks N [--move SLOT X Z AT_TICK] [--build SLOT UNITNAME X Z AT_TICK] [--fbi NAME] [--verbose] [--pools] [--digest] [--seeds GAME CRT] [--randstart]");
    std::process::exit(2);
}

fn print_units(m: &mut Match, tag: &str) {
    for u in m.units_alive() {
        println!(
            "{tag} slot {} type {} owner {} pos ({:.2}, {:.2}, {:.2}) heading {} health {}",
            u.slot,
            u.type_index,
            u.owner,
            u.x as f64 / 65536.0,
            u.y as f64 / 65536.0,
            u.z as f64 / 65536.0,
            u.heading,
            u.health
        );
    }
}

fn main() {
    let mut a = std::env::args().skip(1);
    let (mut modules, mut game, mut map, mut ticks) = (None, None, None, 0u32);
    let mut mv: Option<(u32, i32, i32, u32)> = None;
    let mut moves: Vec<(u32, i32, i32, u32)> = vec![];
    let mut verbose = false;
    let mut pools = false;
    let mut digest = false;
    let mut fbi: Option<String> = None;
    let mut metal = false;
    let mut defat: Option<u32> = None;
    let mut cellsat: Option<(i32, i32)> = None;
    let mut findsite: Option<(String, i32, i32)> = None;
    let mut queue: Vec<(u32, String, u32)> = vec![];
    let mut events = false;
    let mut aidbg = false;
    let mut watch: Option<u32> = None;
    let mut spawns: Vec<(u32, String, i32, i32)> = vec![];
    let mut attacks: Vec<(u32, u32, u32)> = vec![];
    let mut build: Option<(u32, String, i32, i32, u32)> = None;
    while let Some(x) = a.next() {
        let mut next = || a.next().unwrap_or_else(|| usage());
        match x.as_str() {
            "--modules" => modules = Some(PathBuf::from(next())),
            "--game" => game = Some(PathBuf::from(next())),
            "--map" => map = Some(next()),
            "--ticks" => ticks = next().parse().unwrap_or_else(|_| usage()),
            "--move" => {
                let p = |s: String| s.parse::<i32>().unwrap_or_else(|_| usage());
                let t = (p(next()) as u32, p(next()), p(next()), p(next()) as u32);
                if mv.is_none() { mv = Some(t); }
                moves.push(t);
            }
            "--verbose" => verbose = true,
            "--pools" => pools = true,
            "--digest" => digest = true,
            "--randstart" => sim_match::set_random_starts(true),
            "--seeds" => {
                let g: u32 = next().parse().unwrap_or_else(|_| usage());
                let c: u32 = next().parse().unwrap_or_else(|_| usage());
                sim_match::set_seeds(g, c);
            }
            "--scripts" => sim_match::set_scripts(true),
            "--noscripts" => sim_match::set_scripts(false),
            "--noweapons" => sim_match::set_weapons(false),
            "--noai" => sim_match::set_ai(false),
            "--nofeatures" => sim_match::set_features(false),
            "--build" => {
                let p = |s: String| s.parse::<i32>().unwrap_or_else(|_| usage());
                let (slot, name) = (p(next()) as u32, next());
                build = Some((slot, name, p(next()), p(next()), p(next()) as u32));
            }
            "--fbi" => fbi = Some(next()),
            "--metal" => metal = true,
            "--defat" => defat = Some(next().parse().unwrap_or_else(|_| usage())),
            "--cells" => {
                let x: i32 = next().parse().unwrap_or_else(|_| usage());
                cellsat = Some((x, next().parse().unwrap_or_else(|_| usage())));
            }
            "--findsite" => {
                let n = next();
                let x: i32 = next().parse().unwrap_or_else(|_| usage());
                findsite = Some((n, x, next().parse().unwrap_or_else(|_| usage())));
            }
            "--queue" => {
                let slot: u32 = next().parse().unwrap_or_else(|_| usage());
                let name = next();
                queue.push((slot, name, next().parse().unwrap_or_else(|_| usage())));
            }
            "--events" => events = true,
            "--aidbg" => aidbg = true,
            "--watch" => watch = Some(next().parse().unwrap_or_else(|_| usage())),
            "--spawn" => {
                let pl: u32 = next().parse().unwrap_or_else(|_| usage());
                let name = next();
                let x: i32 = next().parse().unwrap_or_else(|_| usage());
                spawns.push((pl, name, x, next().parse().unwrap_or_else(|_| usage())));
            }
            "--attack" => {
                let a: u32 = next().parse().unwrap_or_else(|_| usage());
                let t: u32 = next().parse().unwrap_or_else(|_| usage());
                attacks.push((a, t, next().parse().unwrap_or_else(|_| usage())));
            }
            _ => usage(),
        }
    }
    let (Some(modules_dir), Some(game_dir), Some(map)) = (modules, game, map) else { usage() };
    if let Some(name) = fbi {
        let mut fs = files::vfs::Fs::new();
        fs.mount_game_directory(&game_dir).expect("mount");
        println!("{}", sim_defs::unit_fbi_text(&fs, &format!("units/{name}.fbi")).unwrap_or_else(|| "not found".into()));
        return;
    }
    let cfg = MatchConfig {
        modules_dir,
        game_dir,
        map,
        players: vec![PlayerCfg { side: 0, human: true }, PlayerCfg { side: 1, human: false }],
        verbose,
    };
    let mut m = match Match::new(cfg) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("runmatch: Match::new failed: {e}");
            std::process::exit(1);
        }
    };
    println!("seeds game {} crt {}; load stream draws by InitExplosions {}; start positions {:?}", m.seeds.0, m.seeds.1, sim_match::EXPLOSION_DRAWS.load(std::sync::atomic::Ordering::Relaxed), m.start_slots);
    if let Ok(n) = std::env::var("BTM_CORPSE") {
        for name in n.split(',') {
            if let Some(t) = m.defs.unit_index(name) { println!("corpse of {name} (type {t}): {:?} chain {:?}", m.corpse_of(t), m.corpse_chain(t)); }
        }
    }
    println!("match ready: {} unit types, map {}x{}", m.defs.unit_count, m.map.width, m.map.height);
    print_units(&mut m, "start");
    for (slot, player) in m.commanders.clone() {
        let ty = m.units_alive().iter().find(|u| u.slot == slot).map(|u| u.type_index).unwrap_or(0);
        let d = m.def_economy(ty);
        println!("def p{player} type {ty}: energymake {} metalmake {} energystorage {} metalstorage {} energyuse {} buildtime {} cost m {} e {}", d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]);
    }
    if let Some((slot, ..)) = mv {
        let u = m.unit_addr(slot);
        let cell = m.engine.mem().r32(u + 118);
        let (cx, cz) = ((cell & 0xffff) as i16 as i32, (cell >> 16) as i16 as i32);
        for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (5, 0), (10, 0)] {
            println!("can_place cell ({}, {}) = {:?}", cx + dx, cz + dz, m.can_place(slot, cx + dx, cz + dz));
        }
    }
    if let Some((n, x, z)) = &findsite {
        if let Some(t) = m.defs.unit_index(n) { println!("def addr of {n} = {} (type {t})", m.defs.unit_def_addr(t)); }
        println!("findsite {n} near ({x}, {z}) = {:?}", m.find_site(n, *x, *z));
    }
    if let Some((x, z)) = cellsat {
        for dz in -4..=4 {
            let row: Vec<String> = (-4..=4).map(|dx| format!("{:04x}", m.cell_feature(x / 16 + dx, z / 16 + dz))).collect();
            println!("cells z{}: {}", z / 16 + dz, row.join(" "));
        }
    }
    if let Some(a) = defat {
        for t in 1..=m.defs.unit_count {
            if m.defs.unit_def_addr(t) == a {
                println!("def at {a} = {} (type {t})", m.defs.names[t as usize]);
            }
        }
    }
    if metal {
        let v = m.metal_cells();
        println!("metal cells: {}", v.len());
        let mut last = (-99, -99);
        for (x, z, c) in v.iter().filter(|t| t.2 > 10) {
            if (x - last.0).abs() > 3 || (z - last.1).abs() > 3 {
                println!("  metal cell ({x}, {z}) = {c}  world ({}, {})", x * 16, z * 16);
                last = (*x, *z);
            }
        }
    }
    for (pl, name, x, z) in &spawns {
        match m.spawn(*pl, name, *x, *z) {
            Ok(s) => println!("spawned {name} for player {pl} at ({x}, {z}) in slot {s}"),
            Err(e) => println!("spawn {name} failed: {e}"),
        }
    }
    let mut code = 0;
    let mut ev_counts: std::collections::BTreeMap<u16, u32> = Default::default();
    for _ in 0..ticks {
        for &(slot, x, z, at) in &moves {
            if m.ticks() == at {
                let payload = m.group_command(slot, 2, x, z, 0);
                match m.send_command(&payload) {
                    Ok(()) => println!("tick {}: sent move for slot {slot} to ({x}, {z})", m.ticks()),
                    Err(e) => {
                        println!("tick {}: send_command failed: {e}", m.ticks());
                        code = 1;
                        break;
                    }
                }
            }
        }
        for &(slot, t, at) in &attacks {
            if m.ticks() == at {
                let payload = m.group_attack(slot, t);
                match m.send_command(&payload) {
                    Ok(()) => println!("tick {}: sent attack slot {slot} -> slot {t}", m.ticks()),
                    Err(e) => println!("tick {}: attack send failed: {e}", m.ticks()),
                }
            }
        }
        for (slot, name, at) in &queue {
            if m.ticks() == *at {
                let payload = m.queue_build(*slot, 1, name);
                match m.send_command(&payload) {
                    Ok(()) => println!("tick {}: sent queue {name} for factory slot {slot}", m.ticks()),
                    Err(e) => {
                        println!("tick {}: queue send failed: {e}", m.ticks());
                        code = 1;
                        break;
                    }
                }
            }
        }
        if let Some((slot, name, x, z, at)) = &build {
            if m.ticks() == *at {
                match m.defs.unit_index(name) {
                    None => println!("tick {}: unit type {name} not found", m.ticks()),
                    Some(ty) => {
                        let payload = m.group_build(*slot, ty, *x, *z);
                        match m.send_command(&payload) {
                            Ok(()) => println!("tick {}: sent build {name} (type {ty}) at ({x}, {z}) for slot {slot}; unit: {}", m.ticks(), m.debug_unit(*slot)),
                            Err(e) => {
                                println!("tick {}: send_command failed: {e}", m.ticks());
                                code = 1;
                                break;
                            }
                        }
                    }
                }
            }
        }
        let _ = 0;
        if let Err(e) = m.tick() {
            println!("runmatch: tick failed: {e}");
            code = 1;
            break;
        }
        if aidbg && m.ticks() % 100 == 0 {
            println!("ai: {}", m.debug_ai(1, 501));
        }
        if events {
            for r in m.take_sim_events() {
                let k = u16::from_le_bytes([r[0], r[1]]);
                *ev_counts.entry(k).or_insert(0u32) += 1;
            }
        }
        if digest && m.ticks() % 500 == 0 {
            println!("digest tick {}: {:016x} (units and resources only {:016x})", m.ticks(), m.digest(), m.digest_state());
        }
        if pools && m.ticks() % 100 == 0 {
            let s = m.pool_stats();
            println!("pools tick {}: features {} (placed {}) projectiles {} (live {}) explosions {}/300 (debris objs {}, animating {}) pieces {}/300 exploded {}/100", m.ticks(), m.feature_count(), m.features_placed(), s.projectiles, s.projectiles_live, s.explosions, s.debris_obj, s.animating, s.pieces, s.exploded);
            if std::env::var("BTM_EXPL").is_ok() {
                for x in m.explosions().iter().take(8) {
                    println!("   expl {} obj {:#x} pos ({:.1},{:.1},{:.1}) ref1 {:?} ref2 {:?} flags {:#x}", x.index, x.obj, x.pos[0] as f64 / 65536.0, x.pos[1] as f64 / 65536.0, x.pos[2] as f64 / 65536.0, x.ref1, x.ref2, x.flags);
                }
            }
        }
        if m.ticks() % 30 == 0 {
            println!("tick {}", m.ticks());
            if let Some(w) = watch {
                println!("  dbg {}", m.debug_unit(w));
            }
            if let Some((slot, ..)) = mv {
                println!("  dbg {}", m.debug_unit(slot));
            }
            if let Some((slot, ..)) = &build {
                println!("  dbg {}", m.debug_unit(*slot));
            }
            print_units(&mut m, "  ");
            { let w = m.wind(); println!("  wind speed {} dir {} strength {:.4} x {} z {}", w.0, w.1, w.2, w.3, w.4); }
            for p in 0..m.num_players() {
                let r = m.player_res(p);
                println!(
                    "  res p{p} metal {:.1}/{:.1} (+{:.2} -{:.2}) energy {:.1}/{:.1} (+{:.2} -{:.2})",
                    r.metal, r.metal_capacity, r.metal_income, r.metal_usage, r.energy, r.energy_capacity, r.energy_income, r.energy_usage
                );
            }
        }
    }
    if events {
        println!("sim events by kind: {}", ev_counts.iter().map(|(k, c)| format!("{k}:{c}")).collect::<Vec<_>>().join(" "));
    }
    if let Some((x, z)) = cellsat {
        for dz in -2..=2 {
            let row: Vec<String> = (-2..=2).map(|dx| format!("{:04x}", m.cell_feature(x / 16 + dx, z / 16 + dz))).collect();
            println!("cells at end z{}: {}", z / 16 + dz, row.join(" "));
        }
    }
    println!("feature 90 {} 299 {}", m.feature_type_name(90), m.feature_type_name(299));
    println!("ended at tick {}", m.ticks());
    print_units(&mut m, "end");
    if let Some(s) = stub_calls(&m) {
        println!("{s}");
    }
    std::process::exit(code);
}

fn stub_calls(m: &Match) -> Option<String> {
    let v = m.engine.stub_calls();
    if v.is_empty() {
        return Some("stub calls: none".into());
    }
    Some(format!("stub calls: {}", v.iter().map(|(k, c)| format!("{k} x{c}")).collect::<Vec<_>>().join(", ")))
}
