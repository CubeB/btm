//! Tests of what btm tells a program that manages mods (`specs/mods.md`, section 4.19).
use super::check::*;
use super::input::LaunchArgs;
use super::machine_test::ONE_AT_A_TIME;
use super::manifest::read;
use super::store::TestStore;
use super::{hex, sha256, Digest};

fn args(t: &TestStore, mods: &[Digest], more: &[(&str, &str)]) -> LaunchArgs {
    let mut a = LaunchArgs::default();
    a.take("--mod-store", t.dir.to_str()).unwrap();
    if !mods.is_empty() {
        a.take("--mod-set", Some(&mods.iter().map(|d| hex(d)).collect::<Vec<_>>().join(","))).unwrap();
    }
    for (f, v) in more {
        a.take(f, Some(v)).unwrap();
    }
    a
}

fn checked(a: &LaunchArgs) -> Result<serde_json::Value, String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let r = check(a, 300).map(|r| r.json());
    assert!(super::session::active_session().is_none());
    r
}

fn manifest(name: &str, parts: &str, more: &str) -> String {
    format!(r#"{{"format": 1, "name": "{name}", "version": "0.1", "parts": [{parts}]{more}}}"#)
}

#[test]
fn what_is_published_is_what_a_manifest_may_ask() {
    let v = interfaces("btm-playtest 1.2.3 (abc1234)");
    assert_eq!((&v["schema"], &v["version"]), (&1.into(), &"btm-playtest 1.2.3 (abc1234)".into()));
    let take = |more: String| {
        let text = manifest("x", &format!(r#"{{"kind": "lua", "digest": "{}", "name": "m"}}"#, hex(&sha256(b""))), &more).replace(r#""format": 1"#, &format!(r#""format": {}"#, v["format"]));
        read(text.as_bytes()).map_err(|b| b.what).and_then(|m| m.check_requires().and_then(|()| m.check_rest()))
    };
    assert_eq!(take(format!(r#", "requires": {}"#, v["requires"])), Ok(()));
    for (name, limits) in v["options"].as_object().unwrap() {
        let with = |n: i64| {
            let value = if name == "cob_value_sets" { format!("[{n}]") } else { n.to_string() };
            take(match name.split_once('.') {
                Some((outer, inner)) => format!(r#", "options": {{"{outer}": {{"{inner}": {value}}}}}"#),
                None => format!(r#", "options": {{"{name}": {value}}}"#),
            })
        };
        let (min, max) = (limits["min"].as_i64().unwrap(), limits["max"].as_i64().unwrap());
        assert_eq!((with(min), with(max)), (Ok(()), Ok(())), "{name}");
        assert!(with(min - 1).is_err() && with(max + 1).is_err(), "{name}");
    }
    let d = hex(&sha256(b""));
    let module = format!(r#"{{"kind": "module", "digest": "{d}", "name": "g", "fuel_budget": 1, "imports": {}}}"#, v["imports"]);
    let m = read(manifest("x", &module, "").as_bytes()).unwrap();
    assert!(m.keys.iter().all(|k| v["keys"].as_array().unwrap().contains(&k.as_str().into())));
    let hooks = v["hooks"].as_array().unwrap();
    assert!(hooks.contains(&"CanTarget".into()));
    for h in hooks {
        assert_eq!(take(format!(r#", "hooks": [{{"hook": {h}, "part": "m"}}]"#)), Ok(()));
    }
}

#[test]
fn the_report_says_whose_option_and_file_is_used() {
    let t = TestStore::new("check");
    let d = hex(&t.put(b"[UNITINFO]"));
    let data = |path: &str, more: &str| format!(r#"{{"kind": "data", "digest": "{d}", "path": "{path}"{more}}}"#);
    let a = t.put(manifest("A", &data("units/ARMX.FBI", ""), r#", "options": {"sizes": {"max_units": 1500}, "cob_value_sets": [1]}"#).as_bytes());
    let b = t.put(manifest("B", &data("Units/armx.fbi", ""), r#", "options": {"sizes": {"max_units": 3200}, "cob_value_sets": [1, 2]}, "settings": [{"name": "n", "type": "int", "default": 1, "min": 0, "max": 9}]"#).as_bytes());
    let v = checked(&args(&t, &[a, b], &[("--mod-setting", "2:n=7")])).unwrap();
    assert_eq!((&v["schema"], &v["ok"]), (&1.into(), &true.into()));
    assert_eq!(v["mod_set"].as_str().unwrap().len(), 64);
    assert_eq!(v["mods"][1], serde_json::json!({"digest": hex(&b), "name": "B", "version": "0.1", "settings": {"n": 7}}));
    assert_eq!(v["options"]["max_units"], serde_json::json!({"value": 3200, "from": 2, "overrides": [{"mod": 1, "value": 1500}]}));
    assert_eq!(v["options"]["cob_value_sets"], serde_json::json!([{"set": 1, "mods": [1, 2]}, {"set": 2, "mods": [2]}]));
    assert!(v["options"].get("search_steps").is_none());
    assert_eq!(v["warnings"], serde_json::json!([{"kind": "data_overlap", "path": "UNITS/ARMX.FBI", "mods": [1, 2]}]));
}

#[test]
fn a_set_too_long_for_a_match_between_people_is_warned_of() {
    let t = TestStore::new("check-long");
    let mods: Vec<Digest> = (0..4).map(|i| t.put(manifest(&format!("M{i}"), "", "").as_bytes())).collect();
    assert_eq!(checked(&args(&t, &mods[..3], &[])).unwrap()["warnings"], serde_json::json!([]));
    assert_eq!(checked(&args(&t, &mods, &[])).unwrap()["warnings"], serde_json::json!([{"kind": "match_text", "bytes": 349, "max": 300}]));
}

#[test]
fn unsynced_files_count_only_when_the_player_has_them_on() {
    let t = TestStore::new("check-unsynced");
    let d = hex(&t.put(b"x"));
    let part = |more: &str| format!(r#"{{"kind": "data", "digest": "{d}", "path": "anims/a.gaf", "synced": false{more}}}"#);
    let a = t.put(manifest("A", &part(""), "").as_bytes());
    let b = t.put(manifest("B", &part(r#", "when": "on""#), r#", "settings": [{"name": "on", "type": "bool", "scope": "client", "default": true}]"#).as_bytes());
    let warnings = |more: &[(&str, &str)]| checked(&args(&t, &[a, b], more)).unwrap()["warnings"].as_array().unwrap().len();
    assert_eq!(warnings(&[]), 1);
    assert_eq!(warnings(&[("--client-setting", &format!("{}:on=0", hex(&b)))]), 0);
    assert_eq!(warnings(&[("--mod-unsynced-off", "1")]), 0);
}

#[test]
fn a_set_is_loaded_and_not_only_resolved() {
    let t = TestStore::new("check-load");
    // resolves, as it has the export, and is no module that btm loads
    let wasm = [0, 0x61, 0x73, 0x6d, 1, 0, 0, 0, 1, 4, 1, 0x60, 0, 0, 3, 2, 1, 0, 7, 5, 1, 1, b'f', 0, 0, 10, 4, 1, 2, 0, 0x0b];
    let w = hex(&t.put(&wasm));
    let m = t.put(manifest("H", &format!(r#"{{"kind": "module", "digest": "{w}", "name": "h", "fuel_budget": 100, "imports": []}}"#), r#", "hooks": [{"hook": "CanTarget", "part": "h", "export": "f"}]"#).as_bytes());
    let e = checked(&args(&t, &[m], &[])).unwrap_err();
    assert!(e.starts_with("mods: H 0.1 (") && e.contains("module h"), "{e}");
}

#[test]
fn the_base_game_and_a_refusal() {
    let t = TestStore::new("check-base");
    let v = checked(&args(&t, &[], &[])).unwrap();
    assert_eq!((&v["ok"], &v["mod_set"], &v["mods"]), (&true.into(), &serde_json::Value::Null, &serde_json::json!([])));
    let e = checked(&args(&t, &[[7; 32]], &[])).unwrap_err();
    assert!(e.starts_with("mods: 070707070707: the manifest "), "{e}");
    assert_eq!(refusal(&e), serde_json::json!({"schema": 1, "ok": false, "error": e}));
}
