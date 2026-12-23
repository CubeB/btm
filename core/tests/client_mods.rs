//! The client mods of the folder mods/: each manifest names its files by their digests, and is a client mod's (`specs/mods.md`,
//! section 4.16).
#![cfg(feature = "mods")]

#[test]
fn manifests() {
    let mods = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods");
    let mut checked = 0;
    for dir in std::fs::read_dir(mods).unwrap().map(|e| e.unwrap().path()) {
        let Ok(manifest) = std::fs::read(dir.join("mod.json")) else { continue };
        let m: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
        if m["requires"].get("client_lua").is_none() {
            continue;
        }
        let mut names = Vec::new();
        for part in m["parts"].as_array().unwrap() {
            let name = part["name"].as_str().or(part["path"].as_str()).unwrap();
            let digest = engine_core::mods::hex(&engine_core::mods::sha256(&std::fs::read(dir.join(name)).unwrap()));
            assert_eq!(part["digest"], digest.as_str(), "{}/mod.json names {name} by a digest that is not its file's", dir.display());
            names.push(name.to_string());
        }
        for e in std::fs::read_dir(&dir).unwrap() {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            assert!(!name.ends_with(".lua") || names.contains(&name), "{}/{name} is not a part of the mod", dir.display());
        }
        assert!(engine_core::mods::manifest::read(&manifest).ok().unwrap().is_client_mod(), "{}", dir.display());
        checked += 1;
    }
    assert!(checked >= 4);
}
