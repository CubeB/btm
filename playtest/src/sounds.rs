//! The sound table (host-display.md, "The sound table") and the sound requests.
use files::tdf::Document;
use files::vfs::{GameFiles, LoadOutcome};
use engine_core::play::client_sound::{ClientSound, Pcm};
use host_window::requests;
use host_window::sound::Sound;
use std::sync::Arc;

fn same(a: &str, b: &str) -> bool {
    a.chars().take(32).map(|c| c.to_ascii_lowercase()).eq(b.chars().take(32).map(|c| c.to_ascii_lowercase()))
}

fn text(b: &[u8]) -> String {
    b.iter().map(|c| *c as char).collect()
}

/// The table's entries: the logical name (none for a weapon's sound) and the file name.
type Table = Vec<(Option<String>, String)>;

/// A record of `allsound.tdf` with a `sound` field: one entry, unless an entry already has its logical name. Two records
/// that name the same file are two entries (SPECIALORDERS and IMMEDIATEORDERS both play `button5`).
fn add_named(table: &mut Table, logical: String, file: String) {
    if !table.iter().any(|e| e.0.as_deref().is_some_and(|l| same(l, &logical))) {
        table.push((Some(logical), file));
    }
}

/// A weapon's sound: an entry with no logical name, unless an entry (of either source) already plays its file. One that
/// would be the 256th entry is entry 0, which the presentation names in its request, so the host adds nothing for it.
fn add_weapon(table: &mut Table, file: String) {
    if !table.iter().any(|e| same(&e.1, &file)) && table.len() < 255 {
        table.push((None, file));
    }
}

pub fn set_table(game: &str) -> usize {
    let mut f = GameFiles::new(game);
    engine_core::play::session::live::mount_all(&mut f);
    // the sounds the presentation names are of its own view of the mods' files
    #[cfg(feature = "mods")]
    {
        f.set_mod_files(engine_core::mods::session::view_files());
        f.set_hidden(engine_core::mods::session::hidden());
    }
    let load = |n: &[u8]| match f.load(n) {
        LoadOutcome::Data(d) => Document::parse(&d).ok(),
        _ => None,
    };
    let mut table: Table = Vec::new();
    if let Some(d) = load(b"gamedata\\allsound.tdf") {
        for s in d.root().sections() {
            if let Some(v) = s.raw_value("sound") {
                add_named(&mut table, text(s.original_name()), text(v));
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
                add_weapon(&mut table, v);
            }
        }
    }
    requests::set_sound_table(&table, "");
    table.len()
}

/// Plays one line of the sound log: `<tick> <kind> <name> <volume> <x> <y> <z>`, whose name may hold spaces.
pub fn play(line: &str) {
    let w: Vec<&str> = line.split(' ').collect();
    // the music player has taken these from the module's calls (music.rs), and `Player` has the scripts' own
    if w.len() < 7 || w[1] == "narration" || w[1] == "client_sound" || w[1].starts_with("music_") {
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

/// Plays the client scripts' own sounds, whose samples the host's mixer takes once.
#[derive(Default)]
pub struct Player(std::collections::HashMap<usize, (Arc<Pcm>, Arc<Sound>)>);

impl Player {
    /// More than the core keeps in a match.
    const MOST: usize = 128;

    pub fn play(&mut self, s: &ClientSound) {
        if self.0.len() >= Self::MOST {
            self.0.clear();
        }
        // the entry keeps the samples, so their address stays theirs
        let (_, sound) = self.0.entry(Arc::as_ptr(&s.sound) as usize).or_insert_with(|| {
            let p = &s.sound;
            (p.clone(), Arc::new(Sound { rate: p.rate, channels: p.channels, data: p.data.clone() }))
        });
        requests::client_sound(sound.clone(), s.volume, s.place);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(t: &Table) -> Vec<(Option<&str>, &str)> {
        t.iter().map(|(l, f)| (l.as_deref(), f.as_str())).collect()
    }

    #[test]
    fn records_that_share_a_file_are_each_an_entry() {
        let mut t = Table::new();
        add_named(&mut t, "SPECIALORDERS".into(), "button5".into());
        add_named(&mut t, "IMMEDIATEORDERS".into(), "button5".into());
        add_named(&mut t, "ORDERSBUTTON".into(), "butnmbl1".into());
        add_named(&mut t, "BUILDBUTTON".into(), "butnmbl1".into());
        assert_eq!(
            named(&t),
            [
                (Some("SPECIALORDERS"), "button5"),
                (Some("IMMEDIATEORDERS"), "button5"),
                (Some("ORDERSBUTTON"), "butnmbl1"),
                (Some("BUILDBUTTON"), "butnmbl1"),
            ]
        );
    }

    #[test]
    fn a_record_whose_logical_name_is_taken_adds_nothing() {
        let mut t = Table::new();
        add_named(&mut t, "BigButton".into(), "butmain1".into());
        add_named(&mut t, "BIGBUTTON".into(), "other".into());
        assert_eq!(named(&t), [(Some("BigButton"), "butmain1")]);
    }

    #[test]
    fn a_weapon_sound_shares_the_entry_of_its_file() {
        let mut t = Table::new();
        add_named(&mut t, "SPECIALORDERS".into(), "button5".into());
        add_weapon(&mut t, "BUTTON5".into());
        add_weapon(&mut t, "lasrfir3".into());
        add_weapon(&mut t, "LASRFIR3".into());
        assert_eq!(named(&t), [(Some("SPECIALORDERS"), "button5"), (None, "lasrfir3")]);
    }

    #[test]
    fn a_weapon_sound_past_the_cap_adds_nothing() {
        let mut t = Table::new();
        for i in 0..255 {
            add_weapon(&mut t, format!("w{i}"));
        }
        add_weapon(&mut t, "late".into());
        assert_eq!(t.len(), 255);
        assert!(!t.iter().any(|e| e.1 == "late"));
    }
}
