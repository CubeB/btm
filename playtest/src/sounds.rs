//! The sound table (host-display.md, "The sound table") and the sound requests.
use files::tdf::Document;
use files::vfs::{GameFiles, LoadOutcome};
use host_window::requests;

fn same(a: &str, b: &str) -> bool {
    a.chars().take(32).map(|c| c.to_ascii_lowercase()).eq(b.chars().take(32).map(|c| c.to_ascii_lowercase()))
}

fn text(b: &[u8]) -> String {
    b.iter().map(|c| *c as char).collect()
}

pub fn set_table(game: &str) -> usize {
    let mut f = GameFiles::new(game);
    engine_core::play::session::live::mount_all(&mut f);
    let load = |n: &[u8]| match f.load(n) {
        LoadOutcome::Data(d) => Document::parse(&d).ok(),
        _ => None,
    };
    let mut table: Vec<(Option<String>, String)> = Vec::new();
    if let Some(d) = load(b"gamedata\\allsound.tdf") {
        for s in d.root().sections() {
            if let Some(v) = s.raw_value("sound") {
                let v = text(v);
                if !table.iter().any(|e| same(&e.1, &v)) {
                    table.push((Some(text(s.original_name())), v));
                }
            }
        }
    }
    for e in f.find(b"weapons\\*.tdf", -1, 1) {
        if e.is_dir() {
            continue;
        }
        let Some(d) = load(&[b"weapons\\".as_slice(), &e.name].concat()) else { continue };
        for s in d.root().sections() {
            for k in ["soundstart", "soundhit", "soundwater"] {
                let Some(v) = s.raw_value(k).map(text).filter(|v| !v.is_empty()) else { continue };
                if !table.iter().any(|e| same(&e.1, &v)) && table.len() < 255 {
                    table.push((None, v));
                }
            }
        }
    }
    requests::set_sound_table(&table, "");
    table.len()
}

/// Plays one line of the sound log: `<tick> <kind> <name> <volume> <x> <y> <z>`, whose name may hold spaces.
pub fn play(line: &str) {
    let w: Vec<&str> = line.split(' ').collect();
    if w.len() < 7 {
        return;
    }
    let n = w.len();
    let name = w[2..n - 4].join(" ");
    let num = |i: usize| w[i].parse::<i32>().ok();
    let pos = match (num(n - 3), num(n - 2), num(n - 1)) {
        (Some(x), Some(y), Some(z)) => Some((x, y, z)),
        _ => None,
    };
    requests::sound_request(w[1], &name, num(n - 4).unwrap_or(0), pos, "");
}
