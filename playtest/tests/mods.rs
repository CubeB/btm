//! The commands for a program that manages mods (specs/mods.md, section 4.19), run as that program runs them.
#![cfg(feature = "mods")]
use std::process::Command;

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_btm-playtest")).args(args).env_remove("TA_DIR").output().unwrap();
    (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

#[test]
fn the_interfaces_are_json_and_need_no_game() {
    let (code, out, _) = run(&["--mod-interfaces"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &v["schema"], &v["requires"]["hooks"]), (Some(0), &1.into(), &1.into()));
    assert!(v["version"].as_str().unwrap().starts_with("btm-playtest "));
    assert_eq!(run(&["--mod-interfaces", "x"]).0, Some(1));
}

#[test]
fn a_refused_set_exits_with_1_and_says_why() {
    let set = "7".repeat(64);
    let args = ["--check-mods", "--mod-store", "no-such-store", "--mod-set", &set];
    let (code, out, err) = run(&args);
    assert_eq!((code, out.as_str(), err.starts_with("mods: 777777777777: ")), (Some(1), "", true), "{err}");
    let (code, out, _) = run(&[&args[..], &["--json"]].concat());
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &v["ok"], v["error"].as_str()), (Some(1), &false.into(), Some(err.trim_end())));
    let (code, out, _) = run(&["--check-mods", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &v["ok"]), (Some(0), &true.into()));
    assert_eq!(run(&["--check-mods", "--game", "."]).0, Some(1));
}
