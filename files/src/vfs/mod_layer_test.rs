//! Tests of the mods' data files layered over the game namespace (`specs/mods.md`, section 4.4).

#![allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

use std::sync::Arc;

use super::hpi_write::ArchiveFile;
use super::test_support::{authored_archive, write_file, TempDir};
use super::{FindSource, GameFiles, LoadOutcome};

fn names(entries: &[super::FindEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|e| String::from_utf8_lossy(&e.name).into_owned())
        .collect()
}

fn game() -> (TempDir, GameFiles) {
    let dir = TempDir::new();
    let files: Vec<ArchiveFile> = [
        ("units\\ARMX.FBI", "game armx"),
        ("units\\ARMY.FBI", "game army"),
    ]
    .iter()
    .map(|(p, d)| ArchiveFile::new(p, d))
    .collect();
    write_file(dir.join("rev31.gp3"), authored_archive(&files, false));
    let mut f = GameFiles::new(dir.path());
    f.mount();
    (dir, f)
}

fn layer(f: &mut GameFiles, files: &[(&str, &str)]) {
    f.set_mod_files(
        files
            .iter()
            .map(|(p, d)| (p.as_bytes().to_vec(), Arc::new(d.as_bytes().to_vec())))
            .collect(),
    );
}

#[test]
fn the_latest_mod_wins_a_lookup_and_reads_as_archived() {
    let (_dir, mut f) = game();
    // the latest mod first: mod 2's units/armx.fbi, then mod 1's units/ARMX.FBI
    layer(
        &mut f,
        &[("units/armx.fbi", "mod two"), ("units/ARMX.FBI", "mod one")],
    );
    assert_eq!(
        f.load(b"UNITS\\armx.fbi"),
        LoadOutcome::Data(b"mod two".to_vec())
    );
    assert_eq!(f.length_by_name(b"units/ArmX.fbi"), 7);
    let h = f.open(b"units\\ARMX.FBI").unwrap();
    assert_eq!(f.in_archive(h), 1);
    assert_eq!(f.length(h), 7);
    assert_eq!(
        f.load(b"units\\ARMY.FBI"),
        LoadOutcome::Data(b"game army".to_vec())
    );
}

#[test]
fn a_search_lists_the_mods_files_first_and_hides_what_they_replace() {
    let (_dir, mut f) = game();
    layer(
        &mut f,
        &[("units/armx.fbi", "mod two"), ("units/ARMX.FBI", "mod one")],
    );
    let found = f.find(b"units\\*.fbi", -1, 1);
    assert_eq!(names(&found), ["armx.fbi", "ARMY.FBI"]);
    assert_eq!(found[0].source, FindSource::Mod);
    assert_eq!(
        f.list(b"units\\*.*", false),
        [b"armx.fbi".to_vec(), b"ARMY.FBI".to_vec()]
    );
}

#[test]
fn a_directory_only_a_mod_implies_is_listed_and_walked() {
    let (_dir, mut f) = game();
    layer(
        &mut f,
        &[("scripts/new/a.lua", "x"), ("units/armz.fbi", "z")],
    );
    let top = f.find(b"*", -1, 1);
    assert_eq!(names(&top)[0], "scripts");
    assert!(top[0].is_dir());
    assert_eq!(
        names(&top)
            .iter()
            .filter(|n| n.eq_ignore_ascii_case("units"))
            .count(),
        1
    );
    let all = f.tree(b"units", b"*.fbi", -1, 1);
    assert_eq!(
        all,
        [
            b"units\\armz.fbi".to_vec(),
            b"units\\ARMX.FBI".to_vec(),
            b"units\\ARMY.FBI".to_vec()
        ]
    );
    let deep = f.tree(b"scripts", b"*", -1, 1);
    assert_eq!(deep, [b"scripts\\new\\a.lua".to_vec()]);
}

#[test]
fn only_the_presentation_reads_the_view_files() {
    let (_dir, mut f) = game();
    let bytes = |s: &str| Arc::new(s.as_bytes().to_vec());
    f.set_mod_files(vec![(b"units/armx.fbi".to_vec(), bytes("synced"))]);
    f.set_view_files(vec![
        (b"sounds/bell.wav".to_vec(), bytes("bell")),
        (b"units/armx.fbi".to_vec(), bytes("synced")),
    ]);
    assert_eq!(f.load(b"sounds\\bell.wav"), LoadOutcome::Nothing);
    assert!(f.find(b"sounds\\*.wav", -1, 1).is_empty());
    f.set_viewing(true);
    assert_eq!(
        f.load(b"SOUNDS\\BELL.WAV"),
        LoadOutcome::Data(b"bell".to_vec())
    );
    assert_eq!(names(&f.find(b"sounds\\*.wav", -1, 1)), ["bell.wav"]);
    let h = f.open(b"sounds/bell.wav").unwrap();
    // a handle keeps the file it was opened on, whoever reads next
    f.set_viewing(false);
    assert_eq!(f.length(h), 4);
    assert_eq!(f.read(h, 9), super::ReadOutcome::Bytes(b"bell".to_vec()));
    assert_eq!(f.open(b"sounds/bell.wav"), None);
    assert_eq!(
        f.load(b"units/armx.fbi"),
        LoadOutcome::Data(b"synced".to_vec())
    );
}

#[test]
fn a_mods_file_seeks_as_an_archived_one() {
    let (dir, mut f) = game();
    write_file(dir.join("units/LOOSE.FBI"), "loose");
    layer(&mut f, &[("units/armx.fbi", "mod")]);
    for (path, position) in [
        ("units\\LOOSE.FBI", 1),
        ("units\\ARMX.FBI", 0),
        ("units\\ARMY.FBI", 0),
    ] {
        let h = f.open(path.as_bytes()).unwrap();
        assert_eq!(f.seek(h, 1), position, "{path}");
    }
}

#[test]
fn hidden_paths_leave_only_the_mods_files() {
    let dir = TempDir::new();
    let files: Vec<ArchiveFile> = [
        ("weapons\\OLD.TDF", "old"),
        ("weaponsets\\A.TDF", "set"),
        ("download\\OLD.TDF", "old"),
        ("features\\all worlds\\A.TDF", "a"),
        ("features\\all worlds\\B.TDF", "b"),
    ]
    .iter()
    .map(|(p, d)| ArchiveFile::new(p, d))
    .collect();
    write_file(dir.join("rev31.gp3"), authored_archive(&files, false));
    write_file(dir.join("weapons/loose.tdf"), b"loose");
    let mut f = GameFiles::new(dir.path());
    f.mount();
    let hidden = ["Weapons", "download", "features/all worlds/a.tdf"];
    f.set_hidden(hidden.map(|p| p.as_bytes().to_vec()).into());
    assert_eq!(f.load(b"weapons\\loose.tdf"), LoadOutcome::Nothing);
    assert!(f.list(b"weapons\\*", false).is_empty());
    layer(
        &mut f,
        &[
            ("weapons/new.tdf", "new"),
            ("features/all worlds/c.tdf", "c"),
        ],
    );
    assert_eq!(f.list(b"weapons\\*.tdf", false), [b"new.tdf".to_vec()]);
    assert_eq!(f.length_by_name(b"WEAPONS/old.tdf"), 0);
    assert_eq!(f.length_by_name(b"weaponsets\\a.tdf"), 3);
    assert_eq!(
        f.list(b"features\\all worlds\\*", false),
        [b"c.tdf".to_vec(), b"B.TDF".to_vec()]
    );
    let root = f.list(b"*", false);
    assert!(!root.contains(&b"download".to_vec()) && root.contains(&b"weaponsets".to_vec()));
}
