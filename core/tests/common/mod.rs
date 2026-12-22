//! What the tests of the mods builds share: a mod store, a played match and its outputs, and the game's files with keys added.
#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn put(store: &Path, bytes: &[u8]) -> String {
    let h = engine_core::mods::hex(&engine_core::mods::sha256(bytes));
    let dir = store.join("blobs").join(&h[..2]);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(&h), bytes).unwrap();
    h
}

pub struct Run {
    pub trace: Vec<u8>,
    pub events: Vec<u8>,
    pub record: String,
    pub said: String,
}

pub fn play(core: &Path, game: &str, dir: &Path, tag: &str, lockstep: &str, extra: &[String]) -> Run {
    play_env(core, game, dir, tag, lockstep, extra, &[])
}

pub fn play_env(core: &Path, game: &str, dir: &Path, tag: &str, lockstep: &str, extra: &[String], env: &[(&str, String)]) -> Run {
    let out = dir.join(tag);
    let rec = dir.join(format!("{tag}.btmrec"));
    let mode = if lockstep.is_empty() { format!("record:{}", rec.display()) } else { lockstep.to_string() };
    let o = Command::new(core)
        .args(["play", "--game", game])
        .arg(dir.join("scenario.txt"))
        .arg("--out")
        .arg(&out)
        .args(extra)
        .env("CORE_NOPRES", "1")
        .env("CORE_LOCKSTEP", mode)
        .envs(env.iter().map(|(k, v)| (*k, v.as_str())))
        .output()
        .expect("core");
    let read = |p: PathBuf| std::fs::read(p).unwrap_or_default();
    Run { trace: read(out.join("trace.txt")), events: read(out.join("events.txt")), record: String::from_utf8_lossy(&read(rec)).into_owned(), said: String::from_utf8_lossy(&o.stderr).into_owned() }
}

pub fn hashes(record: &str) -> Vec<&str> {
    record.lines().filter(|l| l.starts_with("h ")).collect()
}

pub fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// The custom keys of every unit type, as the unit custom-key table of a region dump holds them (`specs/units.md`, "The custom
/// keys"): the table found through the header's `unitCustomKeys`, every address read as one of the region's.
pub fn unit_custom_keys(region: &[u8], base: u32) -> Vec<(u32, Vec<(String, String)>)> {
    custom_keys(region, base, 48)
}

/// The custom keys of every weapon ID, through the header's `weaponCustomKeys` (`specs/weapons.md`, "The custom keys").
pub fn weapon_custom_keys(region: &[u8], base: u32) -> Vec<(u32, Vec<(String, String)>)> {
    custom_keys(region, base, 52)
}

fn custom_keys(region: &[u8], base: u32, header: usize) -> Vec<(u32, Vec<(String, String)>)> {
    let at = |a: u32| (a - base) as usize;
    let text = |a: u32, n: u32| String::from_utf8_lossy(&region[at(a)..at(a) + n as usize]).into_owned();
    let table = word(region, header);
    if table == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for k in 0..word(region, at(table)) {
        let list = word(region, at(table) + 4 + 4 * k as usize);
        if list == 0 {
            continue;
        }
        let n = word(region, at(list));
        let keys = (0..n)
            .map(|i| {
                let e = at(list) + 4 + 16 * i as usize;
                (text(word(region, e), word(region, e + 4)), text(word(region, e + 8), word(region, e + 12)))
            })
            .collect();
        out.push((k, keys));
    }
    out
}

/// A unit's first weapon and the game's weapon file that defines it, with `key=1;` added at the start of the weapon's section:
/// the weapon's name, the file's path and its new bytes.
pub fn weapon_with_key(files: &files::vfs::GameFiles, unit: &str, key: &str) -> (String, String, Vec<u8>) {
    let weapon = first_weapon(files, unit);
    for name in files.list(b"weapons\\*.tdf", false) {
        let path = format!("weapons/{}", String::from_utf8_lossy(&name));
        let files::vfs::LoadOutcome::Data(tdf) = files.load(path.replace('/', "\\").as_bytes()) else { continue };
        if let Some((keyed, _)) = with_key(&tdf, std::slice::from_ref(&weapon), key) {
            return (weapon, path, keyed);
        }
    }
    panic!("no weapon file defines {weapon}");
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// A weapon file's bytes with `key=1;` added at the start of the section of each of `weapons` (lower case) that it defines, and
/// how many it defines; None when it defines none. The file is searched as bytes, since its comments need not be UTF-8.
pub fn with_key(tdf: &[u8], weapons: &[String], key: &str) -> Option<(Vec<u8>, usize)> {
    with_text(tdf, weapons, &format!("{key}=1;"))
}

/// As `with_key`, with the lines `text` in place of the key.
pub fn with_text(tdf: &[u8], weapons: &[String], text: &str) -> Option<(Vec<u8>, usize)> {
    let lower = tdf.to_ascii_lowercase();
    let mut opens: Vec<usize> = weapons
        .iter()
        .filter_map(|w| find(&lower, format!("[{w}]").as_bytes()).map(|s| s + find(&lower[s..], b"{").expect("a section")))
        .collect();
    if opens.is_empty() {
        return None;
    }
    opens.sort_unstable();
    let mut keyed = tdf.to_vec();
    for o in opens.iter().rev() {
        keyed.splice(o + 1..o + 1, format!("\r\n\t{text}").bytes());
    }
    Some((keyed, opens.len()))
}

/// A unit's `weapon1`, in lower case.
fn first_weapon(files: &files::vfs::GameFiles, unit: &str) -> String {
    let files::vfs::LoadOutcome::Data(fbi) = files.load(format!("units\\{unit}.FBI").as_bytes()) else { panic!("the game data has no units/{unit}.FBI") };
    let text = String::from_utf8_lossy(&fbi).to_ascii_lowercase();
    let at = text.find("weapon1").expect("a weapon1 key");
    let rest = &text[at..];
    rest[rest.find('=').unwrap() + 1..rest.find(';').unwrap()].trim().to_string()
}

/// The game's weapon files that define the first weapons of `units`, with `key=1;` added at the start of each of those
/// weapons' sections: the weapons' names, and each changed file's path and new bytes.
pub fn weapons_with_key(files: &files::vfs::GameFiles, units: &[&str], key: &str) -> (Vec<String>, Vec<(String, Vec<u8>)>) {
    let mut weapons: Vec<String> = units.iter().map(|u| first_weapon(files, u)).collect();
    weapons.sort();
    weapons.dedup();
    let (mut changed, mut found) = (Vec::new(), 0);
    for name in files.list(b"weapons\\*.tdf", false) {
        let path = format!("weapons/{}", String::from_utf8_lossy(&name));
        let files::vfs::LoadOutcome::Data(tdf) = files.load(path.replace('/', "\\").as_bytes()) else { continue };
        let Some((keyed, n)) = with_key(&tdf, &weapons, key) else { continue };
        found += n;
        changed.push((path, keyed));
    }
    assert!(found >= weapons.len(), "a weapon of {units:?} is in no weapon file");
    (weapons, changed)
}
