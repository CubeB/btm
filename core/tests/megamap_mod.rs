//! The client mod of mods/megamap: its manifest names each script by its digest, and is a client mod's (`specs/mods.md`, section 4.16).
#![cfg(feature = "mods")]

#[test]
fn manifest() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods/megamap");
    let manifest = std::fs::read(dir.join("mod.json")).unwrap();
    let m: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    let mut names = Vec::new();
    for part in m["parts"].as_array().unwrap() {
        let name = part["name"].as_str().unwrap();
        let script = std::fs::read(dir.join(name)).unwrap();
        let digest = engine_core::mods::hex(&engine_core::mods::sha256(&script));
        assert_eq!(part["digest"], digest.as_str(), "mods/megamap/mod.json names {name} by a digest that is not its file's");
        assert_eq!(part["synced"], false);
        names.push(name.to_string());
    }
    for e in std::fs::read_dir(&dir).unwrap() {
        let name = e.unwrap().file_name().to_string_lossy().into_owned();
        assert!(!name.ends_with(".lua") || names.contains(&name), "mods/megamap/{name} is not a part of the mod");
    }
    assert!(engine_core::mods::manifest::read(&manifest).ok().unwrap().is_client_mod());
}
