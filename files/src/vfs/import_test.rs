//! Tests of the archive importer (`specs/mods.md`, sections 2 and 4.2).

#![allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

use std::path::PathBuf;
use std::sync::Arc;

use super::hpi_write::ArchiveFile;
use super::test_support::{authored_archive, write_file, TempDir};
use super::{import, GameFiles, ImportOptions, Imported};
use crate::digest::{hex, sha256};

fn archive(dir: &TempDir, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let files: Vec<ArchiveFile> = files.iter().map(|(p, d)| ArchiveFile::new(p, d)).collect();
    let path = dir.join(name);
    write_file(&path, authored_archive(&files, true));
    path
}

fn blob(dir: &TempDir, digest: &str) -> Vec<u8> {
    let bytes = std::fs::read(dir.join("store/blobs").join(&digest[..2]).join(digest)).unwrap();
    assert_eq!(hex(&sha256(&bytes)), digest);
    bytes
}

/// The `(path, bytes)` of every part of an imported mod, in order.
fn parts(dir: &TempDir, made: &Imported) -> Vec<(Vec<u8>, Arc<Vec<u8>>)> {
    let manifest = String::from_utf8(blob(dir, &made.digest)).unwrap();
    let field = |line: &str, key: &str| {
        let rest = line.split_once(&format!("\"{key}\": \"")).unwrap().1;
        rest.split_once('"').unwrap().0.to_string()
    };
    manifest
        .lines()
        .filter(|l| l.contains("\"kind\": \"data\""))
        .map(|l| {
            let bytes = blob(dir, &field(l, "digest"));
            (field(l, "path").into_bytes(), Arc::new(bytes))
        })
        .collect()
}

const PATCH: [(&str, &str); 5] = [
    ("units\\NEW.FBI", "new unit"),
    ("units\\ARMX.FBI", "patched armx"),
    ("gamedata\\LOS.TDF", "bigger table"),
    ("features\\corpses\\new_dead.tdf", "wreck"),
    ("ai\\empty.txt", ""),
];

#[test]
fn an_imported_archive_reads_and_lists_as_the_archive_mounted_first() {
    let dir = TempDir::new();
    let patch = archive(&dir, "patched/rev31.gp3", &PATCH);
    for root in ["patched", "stock"] {
        archive(
            &dir,
            &format!("{root}/base.hpi"),
            &[("units\\ARMX.FBI", "stock"), ("units\\ARMY.FBI", "stock")],
        );
    }
    let made = import(&patch, &dir.join("store"), &ImportOptions::default()).unwrap();
    assert_eq!((made.name.as_str(), made.parts), ("rev31.gp3", 5));

    let mut patched = GameFiles::new(dir.join("patched"));
    patched.mount();
    let mut modded = GameFiles::new(dir.join("stock"));
    modded.mount();
    modded.set_mod_files(parts(&dir, &made));
    for (path, _) in PATCH.iter().chain(&[("units\\ARMY.FBI", "")]) {
        assert_eq!(
            modded.load(path.as_bytes()),
            patched.load(path.as_bytes()),
            "{path}"
        );
    }
    for search in ["units\\*.fbi", "features\\*", "features\\corpses\\*.tdf"] {
        let list = |f: &GameFiles| f.list(search.as_bytes(), false);
        assert_eq!(list(&modded), list(&patched), "{search}");
        assert!(!list(&modded).is_empty(), "{search}");
    }
}

#[test]
fn the_digest_follows_from_the_archive_and_a_second_import_changes_nothing() {
    let dir = TempDir::new();
    let one = archive(&dir, "a/patch.ufo", &PATCH);
    let two = archive(&dir, "b/patch.ufo", &PATCH);
    let store = dir.join("store");
    let made = import(&one, &store, &ImportOptions::default()).unwrap();
    assert_eq!(
        import(&two, &store, &ImportOptions::default()),
        Ok(made.clone())
    );
    let named = ImportOptions {
        name: Some("A \"patch\"".to_string()),
        ..Default::default()
    };
    let other = import(&one, &store, &named).unwrap();
    assert_ne!(other.digest, made.digest);
    let manifest = String::from_utf8(blob(&dir, &other.digest)).unwrap();
    assert!(manifest.contains(r#""name": "A \"patch\"""#), "{manifest}");
    // Nothing but the blobs is left in the store.
    assert_eq!(std::fs::read_dir(&store).unwrap().count(), 1);
}

#[test]
fn a_damaged_blob_is_written_again() {
    let dir = TempDir::new();
    let patch = archive(&dir, "patch.ufo", &PATCH);
    let store = dir.join("store");
    let made = import(&patch, &store, &ImportOptions::default()).unwrap();
    write_file(
        store
            .join("blobs")
            .join(&made.digest[..2])
            .join(&made.digest),
        "half",
    );
    import(&patch, &store, &ImportOptions::default()).unwrap();
    blob(&dir, &made.digest);
}

#[test]
fn a_path_a_manifest_cannot_hold_refuses_the_archive_unless_left_out() {
    let dir = TempDir::new();
    let patch = archive(
        &dir,
        "patch.ufo",
        &[
            ("maps\\What?.ota", "map"),
            ("features\\all worlds\\A.TDF", "a"),
        ],
    );
    let store = dir.join("store");
    let refused = import(&patch, &store, &ImportOptions::default()).unwrap_err();
    assert!(refused.contains("maps/What?.ota"), "{refused}");
    assert!(!store.exists());
    let options = ImportOptions {
        leave_out: true,
        ..Default::default()
    };
    let made = import(&patch, &store, &options).unwrap();
    assert_eq!((made.parts, made.left_out.len()), (1, 1));
    let paths: Vec<Vec<u8>> = parts(&dir, &made).into_iter().map(|(p, _)| p).collect();
    assert_eq!(paths, [b"features/all worlds/A.TDF"]);
}

#[test]
fn a_file_that_cannot_be_unpacked_refuses_the_archive_unless_left_out() {
    let dir = TempDir::new();
    let files = [("units\\A.FBI", "good"), ("units\\B.FBI", "damaged")]
        .map(|(p, d)| ArchiveFile::new(p, d));
    let mut data = authored_archive(&files, true);
    // The last chunk is the second file's: its marker is broken.
    let at = data.windows(4).rposition(|w| w == b"SQSH").unwrap();
    data[at] = b'X';
    let patch = dir.join("patch.ufo");
    write_file(&patch, data);
    let store = dir.join("store");
    let refused = import(&patch, &store, &ImportOptions::default()).unwrap_err();
    assert!(refused.contains("units/B.FBI"), "{refused}");
    assert!(!refused.contains("units/A.FBI"), "{refused}");
    assert!(!store.exists());
    let options = ImportOptions {
        leave_out: true,
        ..Default::default()
    };
    let made = import(&patch, &store, &options).unwrap();
    assert_eq!((made.parts, made.left_out.len()), (1, 1));
    assert_eq!(*parts(&dir, &made)[0].1, b"good");
}

#[test]
fn only_the_files_that_are_imported_count_against_the_limit() {
    let dir = TempDir::new();
    let files: Vec<ArchiveFile> = (0..4097)
        .map(|n| ArchiveFile::new(format!("units\\U{n:04}.FBI"), "a unit"))
        .collect();
    let mut data = authored_archive(&files, true);
    let store = dir.join("store");
    let options = ImportOptions {
        leave_out: true,
        ..Default::default()
    };
    let patch = dir.join("patch.ufo");
    write_file(&patch, &data);
    let refused = import(&patch, &store, &options).unwrap_err();
    assert!(refused.contains("at most 4096"), "{refused}");
    assert!(!store.exists());
    let at = data.windows(4).rposition(|w| w == b"SQSH").unwrap();
    data[at] = b'X';
    write_file(&patch, &data);
    let made = import(&patch, &store, &options).unwrap();
    assert_eq!((made.parts, made.left_out.len()), (4096, 1));
}

#[test]
fn a_file_that_is_no_archive_and_a_bad_name_are_refused() {
    let dir = TempDir::new();
    write_file(dir.join("no.ufo"), "not an archive at all, only some text");
    let store = dir.join("store");
    assert!(import(&dir.join("no.ufo"), &store, &ImportOptions::default()).is_err());
    let patch = archive(&dir, "patch.ufo", &PATCH);
    let long = ImportOptions {
        version: Some("v".repeat(33)),
        ..Default::default()
    };
    assert!(import(&patch, &store, &long).is_err());
    assert!(!store.exists());
}

#[test]
fn of_entries_with_one_name_the_last_is_imported_as_the_game_reads_it() {
    let dir = TempDir::new();
    let files = [
        ("unitr/OLD.FBI", "old"),
        ("units/ARMW.FBI", "first"),
        ("units/ARMX.FBI", "last"),
        ("units/NEW.FBI", "new"),
    ]
    .map(|(p, d)| ArchiveFile::new(p, d));
    // The writer takes a name once, so the duplicates are made by renaming in the bytes.
    let mut data = authored_archive(&files, false);
    for (from, to) in [
        (b"unitr\0".as_slice(), b"UNITS\0".as_slice()),
        (b"ARMW.FBI", b"armx.fbi"),
    ] {
        let at = data.windows(from.len()).position(|w| w == from).unwrap();
        data[at..at + to.len()].copy_from_slice(to);
    }
    write_file(dir.join("game/rev31.gp3"), &data);
    let archive = dir.join("game/rev31.gp3");
    let made = import(&archive, &dir.join("store"), &ImportOptions::default()).unwrap();
    let parts = parts(&dir, &made);
    let paths: Vec<&[u8]> = parts.iter().map(|(p, _)| p.as_slice()).collect();
    assert_eq!(paths, [b"units/ARMX.FBI".as_slice(), b"units/NEW.FBI"]);

    let mut game = GameFiles::new(dir.join("game"));
    game.mount();
    let mut modded = GameFiles::new(dir.join("empty"));
    modded.set_mod_files(parts);
    for path in ["units\\ARMX.FBI", "units\\NEW.FBI", "units\\OLD.FBI"] {
        let path = path.as_bytes();
        assert_eq!(modded.load(path), game.load(path));
    }
}
