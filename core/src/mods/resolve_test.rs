//! Tests of resolving a mod set, its encoding and digest (`specs/mods.md`, sections 4.3, 5.1 and 7).
use super::input::Entry;
use super::resolve::*;
use super::store::TestStore;
use super::{hex, sha256, short, Digest};

const NAMES: [&str; 15] = ["ai", "economy", "features", "los_radar", "map", "mission", "movement", "orders", "pathfinding", "players", "scripts", "targeting", "units", "weapons", "wind_meteors"];

fn base(raises: &[(&str, &str)]) -> Vec<Base> {
    NAMES
        .iter()
        .map(|n| Base { name: n.to_string(), digest: sha256(n.as_bytes()), mods_digest: None, raises: raises.iter().filter(|(m, _)| m == n).map(|(_, h)| h.to_string()).collect(), imports_raise: true })
        .collect()
}

fn entry(d: Digest) -> Entry {
    Entry { digest: d, settings: Vec::new() }
}

fn manifest(name: &str, extra: &str) -> String {
    format!(r#"{{"format": 1, "name": "{name}", "version": "0.1", "parts": [{extra}]"#)
}

/// A WebAssembly module with these function exports.
fn wasm_with(exports: &[&str]) -> Vec<u8> {
    use wasm_encoder::*;
    let mut m = Module::new();
    let mut t = TypeSection::new();
    t.ty().function([], []);
    m.section(&t);
    let mut f = FunctionSection::new();
    for _ in exports {
        f.function(0);
    }
    m.section(&f);
    let mut e = ExportSection::new();
    for (i, n) in exports.iter().enumerate() {
        e.export(n, ExportKind::Func, i as u32);
    }
    m.section(&e);
    let mut c = CodeSection::new();
    for _ in exports {
        let mut b = Function::new([]);
        b.instruction(&Instruction::End);
        c.function(&b);
    }
    m.section(&c);
    m.finish()
}

#[test]
fn the_base_sets_encoding_is_example_1() {
    let t = TestStore::new("ex1");
    let r = resolve(&[], &t.store(), &base(&[]), None).unwrap();
    let e = &r.encoding;
    assert_eq!(&e[..15], b"btm mod set\x01\0\0\0");
    assert_eq!(&e[15..19], &[0x0f, 0, 0, 0]);
    assert_eq!(&e[19..25], &[2, 0, 0, 0, b'a', b'i']);
    assert_eq!(&e[25..57], &sha256(b"ai"));
    let tail = &e[e.len() - 68..];
    assert_eq!(&tail[..8], &[0, 0, 0, 0, 1, 0, 0, 0]);
    assert!(tail[8..].iter().all(|b| *b == 0));
    assert_eq!(r.digest, sha256(e));
    assert!(r.is_base());
    let names: Vec<&str> = r.modules.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, NAMES);
}

#[test]
fn a_setting_is_encoded_as_example_2() {
    let t = TestStore::new("ex2");
    let m = t.put(format!(r#"{}, "settings": [{{"name": "range_bonus", "type": "int", "default": 0, "min": 0, "max": 100}}]}}"#, manifest("Bonus", "")).as_bytes());
    let b = base(&[]);
    let with = |v: Option<&str>| {
        let settings = v.map(|v| vec![("range_bonus".to_string(), v.to_string())]).unwrap_or_default();
        resolve(&[Entry { digest: m, settings }], &t.store(), &b, None).unwrap()
    };
    let r = with(Some("25"));
    let at = r.encoding.windows(32).position(|w| w == m).unwrap() + 32;
    let mut want = vec![1, 0, 0, 0, 0x0b, 0, 0, 0];
    want.extend_from_slice(b"range_bonus");
    want.extend_from_slice(&[2, 0x19, 0, 0, 0]);
    assert_eq!(&r.encoding[at..at + want.len()], &want[..]);
    assert_eq!(with(None).digest, with(Some("0")).digest);
    assert_ne!(with(None).digest, r.digest);
    assert_eq!(r.mods[0].values[0].word(), 25);
    assert!(resolve(&[Entry { digest: m, settings: vec![("range_bonus".into(), "101".into())] }], &t.store(), &b, None).unwrap_err().contains("setting range_bonus can't be"));
    assert!(resolve(&[Entry { digest: m, settings: vec![("range_bonus".into(), "+5".into())] }], &t.store(), &b, None).is_err());
    assert!(resolve(&[Entry { digest: m, settings: vec![("nope".into(), "1".into())] }], &t.store(), &b, None).unwrap_err().contains("setting nope is not one of the mod's"));
}

#[test]
fn a_version_refusal_is_example_5() {
    let t = TestStore::new("ex5");
    let m = t.put(format!(r#"{}, "requires": {{"hooks": 2}}}}"#, manifest("TADR keys", "")).as_bytes());
    let e = resolve(&[entry(m)], &t.store(), &base(&[]), None).unwrap_err();
    assert_eq!(e, format!("mods: TADR keys 0.1 ({}) needs hooks version 2; this btm has hooks version 1", short(&m)));
}

#[test]
fn missing_and_mismatching_files_are_named() {
    let t = TestStore::new("missing");
    let b = base(&[]);
    let none = sha256(b"nothing");
    let e = resolve(&[entry(none)], &t.store(), &b, None).unwrap_err();
    assert_eq!(e, format!("mods: {}: the manifest {} is not in the store", short(&none), hex(&none)));
    let part = sha256(b"part");
    let m = t.put(manifest("P", &format!(r#"{{"kind": "data", "digest": "{}", "path": "a.txt"}}"#, hex(&part))).replace("]", "]}").as_bytes());
    let e = resolve(&[entry(m)], &t.store(), &b, None).unwrap_err();
    assert_eq!(e, format!("mods: P 0.1 ({}): the part {} is not in the store", short(&m), hex(&part)));
    let bad = t.put(b"{}");
    std::fs::write(t.store().path_of(&bad).unwrap(), b"{ }").unwrap();
    assert!(resolve(&[entry(bad)], &t.store(), &b, None).unwrap_err().contains("doesn't match its digest"));
    let notjson = t.put(b"not json");
    assert_eq!(resolve(&[entry(notjson)], &t.store(), &b, None).unwrap_err(), format!("mods: {}: the manifest is not a JSON text", short(&notjson)));
}

#[test]
fn the_list_is_checked() {
    let t = TestStore::new("list");
    let b = base(&[]);
    let a = t.put(format!("{}}}", manifest("A", "")).as_bytes());
    assert!(resolve(&[entry(a), entry(a)], &t.store(), &b, None).unwrap_err().ends_with("is in the list twice"));
    let lua = t.put(b"-- client");
    let c = t.put(format!("{}}}", manifest("Megamap", &format!(r#"{{"kind": "lua", "digest": "{}", "name": "m.lua", "synced": false}}"#, hex(&lua)))).as_bytes());
    // a set may hold a mod with unsynced parts alone
    assert_eq!(resolve(&[entry(c)], &t.store(), &b, None).unwrap().mods.len(), 1);
    let synced = t.put(format!("{}}}", manifest("Scripted", &format!(r#"{{"kind": "lua", "digest": "{}", "name": "m.lua"}}"#, hex(&lua)))).as_bytes());
    let r = resolve(&[entry(synced)], &t.store(), &b, None).unwrap();
    let lua_digest = super::sha256(super::resolve::LUA_MODULE.unwrap());
    assert!(r.has_lua && r.modules.iter().any(|m| m.name == "lua" && m.digest == lua_digest));
    assert!(super::session::runnable(&r).is_ok());
}

#[test]
fn the_module_set_and_the_handler_order() {
    let t = TestStore::new("modules");
    let w = t.put(&wasm_with(&["can_target", "created"]));
    let parts = format!(
        r#"{{"kind": "module", "digest": "{h}", "name": "guard", "fuel_budget": 10, "imports": []}}, {{"kind": "module", "digest": "{h}", "name": "t2", "replaces": "targeting"}}"#,
        h = hex(&w)
    );
    let hooks = r#", "hooks": [{"hook": "UnitCreated", "part": "guard", "export": "created"}, {"hook": "CanTarget", "part": "guard", "export": "can_target"}], "options": {"cob_value_sets": [2]}}"#;
    let a = t.put(format!("{}{hooks}", manifest("A", &parts)).as_bytes());
    let none = base(&[]);
    assert!(resolve(&[entry(a)], &t.store(), &none, None).unwrap_err().contains("hook UnitCreated is raised by no module of the set"));
    let b = base(&[("units", "UnitCreated"), ("targeting", "CanTarget")]);
    let r = resolve(&[entry(a)], &t.store(), &b, None).unwrap();
    let h: Vec<(usize, usize, u32)> = r.handlers.iter().map(|h| (h.mod_index, h.index, h.hook)).collect();
    assert_eq!(h, [(0, 0, 4), (0, 1, 1)]);
    let names: Vec<&str> = r.modules.iter().map(|m| m.name.as_str()).collect();
    assert!(names.contains(&"mod0.guard"));
    assert_eq!(r.modules.iter().find(|m| m.name == "targeting").unwrap().source, Source::Replacement { mod_index: 0, part: 1 });
    assert_eq!(r.handler_modules().len(), 1);
    assert_eq!(r.options[..3], [1, 0, 1]);
    assert!(super::session::runnable(&r).unwrap_err().contains("can't be run by this build"));
    let again = t.put(format!(r#"{}}}"#, manifest("B", &format!(r#"{{"kind": "module", "digest": "{}", "name": "x", "replaces": "targeting"}}"#, hex(&w)))).as_bytes());
    assert!(resolve(&[entry(a), entry(again)], &t.store(), &b, None).unwrap_err().contains("module targeting is replaced by A 0.1"));
    let nobase = t.put(format!(r#"{}}}"#, manifest("C", &format!(r#"{{"kind": "module", "digest": "{}", "name": "x", "replaces": "radar"}}"#, hex(&w)))).as_bytes());
    assert!(resolve(&[entry(nobase)], &t.store(), &b, None).unwrap_err().contains("no base module of that name"));
    let noexp = t.put(format!(r#"{}, "hooks": [{{"hook": "CanTarget", "part": "g", "export": "nope"}}]}}"#, manifest("D", &format!(r#"{{"kind": "module", "digest": "{}", "name": "g", "fuel_budget": 1, "imports": []}}"#, hex(&w)))).as_bytes());
    assert!(resolve(&[entry(noexp)], &t.store(), &b, None).unwrap_err().contains("has no export nope"));
}

#[test]
fn the_largest_unit_limit_and_search_steps_of_the_set_count() {
    let t = TestStore::new("sizes");
    let b = base(&[]);
    let put = |name: &str, options: &str| t.put(format!(r#"{}, "options": {options}}}"#, manifest(name, "")).as_bytes());
    let words = |list: &[Entry]| {
        let r = resolve(list, &t.store(), &b, None).unwrap();
        (r.options[OPTION_MAX_UNITS], r.options[OPTION_SEARCH_STEPS], r.digest)
    };
    let none = put("None", r#"{"cob_value_sets": [1]}"#);
    let some = put("Some", r#"{"sizes": {"max_units": 1000}, "search_steps": 6665}"#);
    let more = put("More", r#"{"sizes": {"max_units": 3200}}"#);
    let (units, steps, _) = words(&[entry(none)]);
    assert_eq!((units, steps), (0, 0));
    let (units, steps, one) = words(&[entry(some)]);
    assert_eq!((units, steps), (1000, 6665));
    let (units, steps, both) = words(&[entry(more), entry(some), entry(none)]);
    assert_eq!((units, steps), (3200, 6665));
    // players with different limits have different sets
    assert_ne!(one, both);
    let example = t.put(include_bytes!("../../../mods/examples/large-armies/manifest.json"));
    let (units, steps, _) = words(&[entry(example)]);
    assert_eq!((units, steps), (1500, 6665));
}

#[test]
fn the_encoding_reads_back_and_the_mod_set_key_is_checked() {
    let t = TestStore::new("decode");
    let m = t.put(format!(r#"{}, "settings": [{{"name": "on", "type": "bool", "default": false}}, {{"name": "mode", "type": "choice", "default": "a", "choices": ["a", "b c"]}}, {{"name": "n", "type": "int", "default": -3, "min": -5, "max": 5}}]}}"#, manifest("S", "")).as_bytes());
    let b = base(&[]);
    let r = resolve(&[Entry { digest: m, settings: vec![("mode".into(), "b c".into())] }], &t.store(), &b, None).unwrap();
    let d = decode(&r.encoding).unwrap();
    assert_eq!(d.modules.len(), 15);
    assert_eq!(d.list[0].settings, [("on".to_string(), "0".to_string()), ("mode".to_string(), "b c".to_string()), ("n".to_string(), "-3".to_string())]);
    let again = resolve(&d.list, &t.store(), &b, Some(&r.digest)).unwrap();
    assert_eq!(again.encoding, r.encoding);
    assert!(resolve(&d.list, &t.store(), &b, Some(&sha256(b"x"))).unwrap_err().contains("the base modules differ"));
    assert!(decode(&r.encoding[..r.encoding.len() - 1]).is_err());
    let s = super::session::from_encoding(&r.encoding, &t.store(), &b).unwrap();
    assert_eq!(s.digest, r.digest);
    let other: Vec<Base> = b.iter().map(|x| Base { digest: if x.name == "ai" { sha256(b"other ai") } else { x.digest }, ..x.clone() }).collect();
    assert!(super::session::from_encoding(&r.encoding, &t.store(), &other).unwrap_err().contains("module ai"));
    let lines = super::session::match_text_lines(&r);
    assert_eq!(lines, format!("mod {}\nmod_setting 1 mode b c\nmod_set {}\n", hex(&m), hex(&r.digest)));
    let k = super::input::match_keys(&lines).unwrap();
    assert_eq!(resolve(&k.list, &t.store(), &b, k.mod_set.as_ref()).unwrap().digest, r.digest);
}

#[test]
fn a_set_other_than_the_base_set_names_the_mods_builds() {
    let t = TestStore::new("mods-builds");
    let m = t.put((manifest("Notes", "") + "}").as_bytes());
    let mut b = base(&[]);
    let units = b.iter().position(|x| x.name == "units").unwrap();
    b[units].mods_digest = Some(sha256(b"units_mods"));
    let plain = resolve(&[], &t.store(), &b, None).unwrap();
    assert_eq!(plain.modules.iter().find(|x| x.name == "units").unwrap().digest, sha256(b"units"));
    let with = resolve(&[entry(m)], &t.store(), &b, None).unwrap();
    assert_eq!(with.modules.iter().find(|x| x.name == "units").unwrap().digest, sha256(b"units_mods"));
    assert_eq!(with.modules.iter().find(|x| x.name == "ai").unwrap().digest, sha256(b"ai"));
}

#[test]
fn a_guest_compares_its_set_with_the_hosts() {
    use super::input::LaunchArgs;
    use super::session::guest_check;
    let t = TestStore::new("guest");
    let m = t.put((manifest("Notes", "") + r#", "settings": [{"name": "bonus", "type": "int", "default": 0, "min": 0, "max": 100}]}"#).as_bytes());
    let k = t.put((manifest("Keys", "") + "}").as_bytes());
    let args = |set: &[Digest], settings: &[&str]| {
        let mut a = LaunchArgs::default();
        a.take("--mod-store", Some(t.dir.to_str().unwrap())).unwrap();
        if !set.is_empty() {
            a.take("--mod-set", Some(&set.iter().map(|d| hex(d)).collect::<Vec<_>>().join(","))).unwrap();
        }
        for s in settings {
            a.take("--mod-setting", Some(s)).unwrap();
        }
        a
    };
    let (ms, mh) = (short(&m), hex(&m));
    assert_eq!(guest_check(&args(&[], &[]), "ticks 9\n"), Ok(()));
    let host = format!("ticks 9\nmod {mh}\nmod_setting 1 bonus 25\n");
    assert_eq!(guest_check(&args(&[m], &["1:bonus=25"]), &host), Ok(()));
    assert_eq!(guest_check(&args(&[m], &[]), &host), Err(format!("mods: the host's mod set differs at mod 1, Notes 0.1 ({ms}): setting bonus: host 25, this player 0")));
    assert_eq!(
        guest_check(&args(&[m, k], &["1:bonus=25"]), &host),
        Err(format!("mods: the host's mod set differs at mod 2: the host has no mod, this player has Keys 0.1 ({})", short(&k)))
    );
    assert_eq!(guest_check(&args(&[m], &[]), "ticks 9\n"), Err(format!("mods: the host's mod set differs at mod 1: the host has no mod, this player has Notes 0.1 ({ms})")));
    let wrong = format!("{host}mod_set {}\n", "00".repeat(32));
    assert_eq!(guest_check(&args(&[m], &["1:bonus=25"]), &wrong), Err("mods: the host's base modules differ from this player's".to_string()));
    let lua = t.put(b"-- nothing");
    let c = t.put((manifest("Look", &format!(r#"{{"kind": "lua", "digest": "{}", "name": "look", "synced": false}}"#, hex(&lua))) + "}").as_bytes());
    let with_client = |d: Digest| {
        let mut a = args(&[m], &["1:bonus=25"]);
        a.take("--client-mod", Some(&hex(&d))).unwrap();
        a
    };
    assert_eq!(guest_check(&with_client(c), &host), Ok(()));
    assert_eq!(guest_check(&with_client(c), &format!("{host}client_mod_policy none\n")), Err(format!("mods: client mod Look 0.1 ({}) is not allowed by the host", short(&c))));
    assert_eq!(guest_check(&with_client(k), &host), Err(format!("mods: Keys 0.1 ({}) is not a client mod", short(&k))));
    let gone = sha256(b"gone");
    assert_eq!(guest_check(&with_client(gone), &host), Err(format!("mods: {}: the manifest {} is not in the store", short(&gone), hex(&gone))));
    let mut base_only = args(&[], &[]);
    base_only.take("--client-mod", Some(&hex(&gone))).unwrap();
    assert!(guest_check(&base_only, "ticks 9\n").is_err());
    let other = TestStore::new("guest-empty");
    let mut a = LaunchArgs::default();
    a.take("--mod-store", Some(other.dir.to_str().unwrap())).unwrap();
    assert_eq!(guest_check(&a, &host), Err(format!("mods: {ms}: the manifest {mh} is not in the store")));
}

#[test]
fn the_data_files_are_layered_latest_first() {
    let t = TestStore::new("data");
    let f1 = t.put(b"one");
    let f2 = t.put(b"two");
    let m1 = t.put(format!("{}}}", manifest("M1", &format!(r#"{{"kind": "data", "digest": "{}", "path": "units/ARMX.FBI"}}"#, hex(&f1)))).as_bytes());
    let m2 = t.put(format!("{}}}", manifest("M2", &format!(r#"{{"kind": "data", "digest": "{}", "path": "units/armx.fbi"}}, {{"kind": "data", "digest": "{}", "path": "b.txt"}}"#, hex(&f2), hex(&f1)))).as_bytes());
    let r = resolve(&[entry(m1), entry(m2)], &t.store(), &base(&[]), None).unwrap();
    let d: Vec<(String, String)> = r.data_files().into_iter().map(|(p, b)| (String::from_utf8(p).unwrap(), String::from_utf8(b.to_vec()).unwrap())).collect();
    assert_eq!(d, [("units/armx.fbi".to_string(), "two".to_string()), ("b.txt".to_string(), "one".to_string()), ("units/ARMX.FBI".to_string(), "one".to_string())]);
    assert_eq!(first_difference(&r, &r), None);
    let shorter = resolve(&[entry(m1)], &t.store(), &base(&[]), None).unwrap();
    assert_eq!(first_difference(&r, &shorter), Some(2));
}

/// A mod with a synced and three unsynced data files, one of them under a client setting.
fn christmas(t: &TestStore) -> Digest {
    let part = |bytes: &[u8], rest: &str| format!(r#"{{"kind": "data", "digest": "{}", {rest}}}"#, hex(&t.put(bytes)));
    let parts = [
        part(b"rules", r#""path": "objects3d/tree.3do""#),
        part(b"bell", r#""path": "sounds/bell.wav", "synced": false"#),
        part(b"snow", r#""path": "anims/snow.gaf", "synced": false, "when": "snow""#),
        part(b"shown", r#""path": "objects3d/tree.3do", "synced": false"#),
    ];
    let settings = r#"[{"name": "gifts", "type": "int", "default": 1, "min": 0, "max": 9}, {"name": "snow", "type": "bool", "default": true, "scope": "client"}]"#;
    t.put(format!(r#"{}, "settings": {settings}}}"#, manifest("Christmas", &parts.join(", "))).as_bytes())
}

fn texts(files: super::session::Files) -> Vec<(String, String)> {
    files.into_iter().map(|(p, b)| (String::from_utf8(p).unwrap(), String::from_utf8(b.to_vec()).unwrap())).collect()
}

fn pairs(p: &[(&str, &str)]) -> Vec<(String, String)> {
    p.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

fn launch(t: &TestStore, args: &[(&str, String)]) -> super::input::LaunchArgs {
    let mut a = super::input::LaunchArgs::default();
    a.take("--mod-store", Some(t.dir.to_str().unwrap())).unwrap();
    for (f, v) in args {
        a.take(f, Some(v)).unwrap();
    }
    a
}

#[test]
fn each_player_picks_the_client_settings_and_the_set_stays_the_same() {
    use super::session::{match_text_lines, start};
    let t = TestStore::new("client-settings");
    let m = christmas(&t);
    let set = ("--mod-set", hex(&m));
    let on = start(&launch(&t, std::slice::from_ref(&set)), None, None).unwrap();
    let off = start(&launch(&t, &[set.clone(), ("--client-setting", format!("{}:snow=0", hex(&m)))]), None, None).unwrap();
    let none = start(&launch(&t, &[set.clone(), ("--mod-unsynced-off", "1".to_string())]), None, None).unwrap();
    let rules = ("objects3d/tree.3do", "rules");
    assert_eq!(texts(on.view.unwrap()), pairs(&[("sounds/bell.wav", "bell"), ("anims/snow.gaf", "snow"), ("objects3d/tree.3do", "shown"), rules]));
    assert_eq!(texts(off.view.unwrap()), pairs(&[("sounds/bell.wav", "bell"), ("objects3d/tree.3do", "shown"), rules]));
    assert_eq!(none.view, None);
    let (a, b) = (on.set.unwrap(), off.set.unwrap());
    assert_eq!(texts(a.data_files()), pairs(&[rules]));
    assert_eq!((a.digest, &a.encoding), (b.digest, &b.encoding));
    assert_eq!(match_text_lines(&a), match_text_lines(&b));
    assert_eq!(a.mods[0].values.len(), 1);

    let refused = |args: &[(&str, String)]| start(&launch(&t, args), None, None).unwrap_err();
    assert!(refused(&[set.clone(), ("--mod-setting", "1:snow=0".to_string())]).contains("is each player's own"));
    assert!(refused(&[set.clone(), ("--client-setting", format!("{}:gifts=2", hex(&m)))]).contains("client setting gifts is not one of the mod's"));
    assert!(refused(&[set.clone(), ("--client-setting", format!("{}:snow=yes", hex(&m)))]).contains("can't be \"yes\""));
    assert!(refused(&[("--client-setting", format!("{}:snow=0", hex(&m)))]).starts_with("mods: client setting snow is given for "));
}

#[test]
fn a_client_mods_data_is_read_before_the_sets() {
    let t = TestStore::new("client-data");
    let m = christmas(&t);
    let part = format!(r#"{{"kind": "data", "digest": "{}", "path": "Sounds/Bell.wav", "synced": false}}"#, hex(&t.put(b"gong")));
    let c = t.put(format!("{}}}", manifest("Gong", &part)).as_bytes());
    let s = super::session::start(&launch(&t, &[("--mod-set", hex(&m)), ("--client-mod", hex(&c))]), None, None).unwrap();
    assert_eq!(texts(s.view.unwrap())[..2], pairs(&[("Sounds/Bell.wav", "gong"), ("sounds/bell.wav", "bell")]));
    let alone = super::session::start(&launch(&t, &[("--client-mod", hex(&c))]), None, None).unwrap();
    assert!(alone.set.is_none());
    assert_eq!(texts(alone.view.unwrap()), pairs(&[("Sounds/Bell.wav", "gong")]));
}

#[test]
fn a_script_mod_is_kept_with_its_scripts_off() {
    use super::session::{start, Change};
    let t = TestStore::new("script-mods");
    let part = |kind: &str, name: &str, when: &str| format!(r#"{{"kind": "{kind}", "digest": "{}", {name}, "synced": false{when}}}"#, hex(&t.put(name.as_bytes())));
    let parts = [
        part("lua", r#""name": "main.lua""#, ""),
        part("lua", r#""name": "more.lua""#, r#", "when": "more""#),
        part("data", r#""path": "anims/snow.gaf""#, r#", "when": "snow""#),
    ];
    let client = |name: &str| format!(r#"{{"name": "{name}", "type": "bool", "default": false, "scope": "client"}}"#);
    let settings = format!(r#"[{{"name": "rules", "type": "bool", "default": true}}, {}, {}]"#, client("snow"), client("more"));
    let m = t.put(format!(r#"{}, "settings": {settings}}}"#, manifest("Scripts", &parts.join(", "))).as_bytes());
    let mods = |more: &[(&str, String)]| start(&launch(&t, &[&[("--mod-set", hex(&m))], more].concat()), None, None).unwrap().script_mods;
    let used = |more: &[(&str, String)]| mods(more)[0].used().map(|s| s.name.clone()).collect::<Vec<_>>();
    assert_eq!(used(&[]), ["main.lua"]);
    assert_eq!(used(&[("--client-setting", format!("{}:more=1", hex(&m)))]), ["main.lua", "more.lua"]);
    assert_eq!(used(&[("--mod-unsynced-off", "1".to_string())]), [""; 0]);
    let all: Vec<(String, u32, Change)> = mods(&[])[0].settings.iter().map(|s| (s.name.clone(), s.word, s.change)).collect();
    assert_eq!(all, [("rules".to_string(), 1, Change::Never), ("snow".to_string(), 0, Change::BeforeMatch), ("more".to_string(), 0, Change::Any)]);
}
