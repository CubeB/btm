//! probe --modules DIR [--ticks N] [--verbose]: loads the simulation modules, prints the import summary and calls a few
//! harmless queries on a zeroed block, reporting each result or trap.
use sim::manifest::manifest;
use sim_engine::{Engine, Options};
use std::path::PathBuf;

fn main() {
    let mut dir = PathBuf::from("modules");
    let mut ticks = 0u32;
    let mut verbose = false;
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < a.len() {
        match a[i].as_str() {
            "--modules" => {
                i += 1;
                dir = PathBuf::from(&a[i]);
            }
            "--ticks" => {
                i += 1;
                ticks = a[i].parse().expect("--ticks N");
            }
            "--verbose" => verbose = true,
            _ => {
                eprintln!("usage: probe --modules DIR [--ticks N] [--verbose]");
                std::process::exit(2);
            }
        }
        i += 1;
    }
    let mut e = match Engine::new(&dir, Options { verbose, ..Options::default() }) {
        Ok(e) => e,
        Err(m) => {
            eprintln!("probe: load failed: {m}");
            std::process::exit(1);
        }
    };
    println!("probe: loaded {} modules: {}", e.loaded_modules().len(), e.loaded_modules().join(" "));
    println!("probe: game at {:#x}, globals at {:#x}, sim event queue at {:#x}", e.game_addr(), e.globals_addr(), e.queue_addr());

    // harmless queries: zero-argument int slots whose name starts with Get/Count/Is, plus mission.GetGameType
    let mut list: Vec<(String, String)> = vec![("mission".into(), "GetGameType".into())];
    for m in &manifest().modules {
        for s in &m.exports {
            if let Some((args, res)) = m.slots.get(s).cloned().or_else(|| manifest().signatures.get(&m.interface).and_then(|t| t.get(s).cloned())) {
                if args.is_empty() && res == "int" && (s.starts_with("Get") || s.starts_with("Count") || s.starts_with("Is")) && !list.iter().any(|(a, b)| a == &m.name && b == s) {
                    list.push((m.name.clone(), s.clone()));
                }
            }
        }
    }
    for (m, s) in list {
        if !e.has_export(&m, &s) {
            continue;
        }
        match e.call(&m, &s, &[]) {
            Ok(v) => println!("probe: {m}.{s}() = {v}"),
            Err(t) => println!("probe: {m}.{s}() TRAP: {}", first_line(&t)),
        }
    }
    for t in 0..ticks {
        let a = e.game_addr() + sim::layout::game::TICKS as u32;
        e.mem().w32(a, t + 1);
        match e.call("wind_meteors", "UpdateWind", &[]) {
            Ok(v) => println!("probe: tick {}: wind_meteors.UpdateWind() = {v}", t + 1),
            Err(m) => println!("probe: tick {}: wind_meteors.UpdateWind() TRAP: {}", t + 1, first_line(&m)),
        }
    }
    let ev = e.drain_sim_events();
    println!("probe: {} sim events pending", ev.len());
    println!("probe: done");
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").chars().take(300).collect()
}
