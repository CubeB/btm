//! The client mod of mods/hook: its manifest names the script by its digest, and is a client mod's (`specs/mods.md`, section 4.16).
#![cfg(feature = "mods")]

#[test]
fn manifest() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods/hook");
    let m: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("mod.json")).unwrap()).unwrap();
    let parts = m["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 1);
    let script = std::fs::read(dir.join(parts[0]["name"].as_str().unwrap())).unwrap();
    let digest = engine_core::mods::hex(&engine_core::mods::sha256(&script));
    assert_eq!(parts[0]["digest"], digest.as_str(), "mods/hook/mod.json names main.lua by a digest that is not its file's");
    assert_eq!(parts[0]["synced"], false);
    assert!(m["settings"].as_array().unwrap().iter().all(|s| s["scope"] == "client"));
}
