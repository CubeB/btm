//! The base set changes nothing (`specs/mods.md`, section 4.12), and a set that only adds a file nobody reads changes the record
//! and the sync hash but not the match. Needs the game data: `TA_DIR` names it, and the test does nothing without it. With
//! `BTM_BASE_CORE` naming a `core` built without the `mods` feature, the base set's trace, events and record must be its.
#![cfg(feature = "mods")]
use std::path::{Path, PathBuf};
use std::process::Command;

fn put(store: &Path, bytes: &[u8]) -> String {
    let h = engine_core::mods::hex(&engine_core::mods::sha256(bytes));
    let dir = store.join("blobs").join(&h[..2]);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(&h), bytes).unwrap();
    h
}

struct Run {
    trace: Vec<u8>,
    events: Vec<u8>,
    record: String,
    said: String,
}

fn play(core: &Path, game: &str, dir: &Path, tag: &str, lockstep: &str, extra: &[String]) -> Run {
    let out = dir.join(tag);
    let rec = dir.join(format!("{tag}.btmrec"));
    let mode = if lockstep.is_empty() { format!("record:{}", rec.display()) } else { lockstep.to_string() };
    let o = Command::new(core)
        .args(["play", "--game", game])
        .arg(dir.join("duel300.txt"))
        .arg("--out")
        .arg(&out)
        .args(extra)
        .env("CORE_NOPRES", "1")
        .env("CORE_LOCKSTEP", mode)
        .output()
        .expect("core");
    let read = |p: PathBuf| std::fs::read(p).unwrap_or_default();
    Run { trace: read(out.join("trace.txt")), events: read(out.join("events.txt")), record: String::from_utf8_lossy(&read(rec)).into_owned(), said: String::from_utf8_lossy(&o.stderr).into_owned() }
}

fn hashes(record: &str) -> Vec<&str> {
    record.lines().filter(|l| l.starts_with("h ")).collect()
}

#[test]
fn the_base_set_changes_nothing_and_a_set_changes_only_the_sync_hash() {
    let Some(game) = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir()) else {
        eprintln!("TA_DIR names no game data: nothing is played");
        return;
    };
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    let dir = std::env::temp_dir().join(format!("btm-mods-base-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let duel = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../netplay/scenarios/duel.txt")).unwrap();
    let text: String = duel.lines().map(|l| if l.starts_with("ticks ") { "ticks 300".to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    std::fs::write(dir.join("duel300.txt"), text).unwrap();

    let base = play(&core, &game, &dir, "base", "", &[]);
    assert!(base.said.contains("reached tick 300"), "{}", base.said);
    assert!(base.record.starts_with("btmrec 1\n"));
    if let Ok(other) = std::env::var("BTM_BASE_CORE") {
        let without = play(Path::new(&other), &game, &dir, "without", "", &[]);
        assert!(without.trace == base.trace && without.events == base.events, "the base set's trace or events differ from the build without mods");
        assert_eq!(without.record, base.record);
    }

    let store = dir.join("store");
    let data = put(&store, b"a note no game file reads\n");
    let manifest = format!(
        r#"{{"format": 1, "name": "Notes", "version": "0.1", "parts": [{{"kind": "data", "digest": "{data}", "path": "btm/notes.txt"}}], "settings": [{{"name": "bonus", "type": "int", "default": 0, "min": 0, "max": 100}}], "store": 1000}}"#
    );
    let m = put(&store, manifest.as_bytes());
    let args = vec!["--mod-store".to_string(), store.display().to_string(), "--mod-set".to_string(), m.clone(), "--mod-setting".to_string(), "1:bonus=25".to_string()];
    let set = play(&core, &game, &dir, "set", "", &args);
    assert!(set.said.contains("reached tick 300"), "{}", set.said);
    assert!(set.trace == base.trace && set.events == base.events, "a set that changes no rule changed the match");
    assert!(set.record.starts_with("btmrec 2\n"));
    let lines: Vec<&str> = set.record.lines().collect();
    assert!(lines[4].starts_with("scenario ") && lines[5].starts_with("mod_set ") && lines[6].starts_with("game_data "));
    let (hb, hs) = (hashes(&base.record), hashes(&set.record));
    assert_eq!(hb.len(), hs.len());
    assert!(hb.iter().zip(&hs).all(|(a, b)| a != b), "the sync hash with mods covers the mod-set digest");

    let replay = play(&core, &game, &dir, "replay", &format!("replay:{}", dir.join("set.btmrec").display()), &args[..2]);
    assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
    let missing = play(&core, &game, &dir, "missing", &format!("replay:{}", dir.join("set.btmrec").display()), &["--mod-store".to_string(), dir.join("none").display().to_string()]);
    assert!(missing.said.contains(&format!("{m} is not in the store")), "{}", missing.said);
    let _ = std::fs::remove_dir_all(&dir);
}
