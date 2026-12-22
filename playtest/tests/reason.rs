//! The reason a networked run ended, in lockstep.txt of its --net-out folder (docs/multiplayer-implementation.md, 5.1).
use std::path::Path;
use std::process::{Command, Stdio};

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, Option<String>) {
    let out = dir.join("out");
    let status = Command::new(env!("CARGO_BIN_EXE_btm-playtest"))
        .arg("--game")
        .arg(dir)
        .args(args)
        .arg("--net-out")
        .arg(&out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    (status.code(), std::fs::read_to_string(out.join("lockstep.txt")).ok())
}

#[test]
fn a_failed_networked_run_says_why() {
    let dir = std::env::temp_dir().join(format!("btm-playtest-reason-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // the first run, with no --net-out folder yet: connect refuses an address with no secret
    let (code, why) = run(&dir, &["--join", "127.0.0.1:9"]);
    assert_eq!(code, Some(1));
    assert!(why.as_deref().is_some_and(|w| w.starts_with("lockstep: error: ") && w.contains("--secret") && w.lines().count() == 1), "{why:?}");
    std::fs::write(dir.join("out/lockstep.txt"), "lockstep: reached tick 900\n").unwrap();
    let (code, why) = run(&dir, &["--host", "--map", "M", "--players", "4", "--ai", "3", "--slot", "3"]);
    assert_eq!(code, Some(1));
    assert!(why.as_deref().is_some_and(|w| w.contains("--ai gives that seat to the computer") && w.lines().count() == 1), "{why:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
