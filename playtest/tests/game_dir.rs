//! Where the game directory comes from (README.md, "Settings").
use std::path::Path;
use std::process::{Command, Stdio};

/// The error of a run that stops at its arguments: --host with no map, once the game directory is found.
fn error(home: &Path, ta_dir: Option<&Path>, args: &[&str]) -> String {
    let mut c = Command::new(env!("CARGO_BIN_EXE_btm-playtest"));
    c.env("HOME", home).env_remove("TA_DIR").stdin(Stdio::null());
    if let Some(d) = ta_dir {
        c.env("TA_DIR", d);
    }
    let out = c.arg("--config").arg(home.join("c.toml")).arg("--net-out").arg(home.join("out")).arg("--host").args(args).output().unwrap();
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn the_flag_then_the_variable_then_the_file_and_no_other() {
    let home = std::env::temp_dir().join(format!("btm-playtest-game-dir-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let missing = home.join("variable");
    std::fs::write(home.join("c.toml"), format!("game_dir = '{}'\n", home.display())).unwrap();
    let found = "--host needs --map";
    let of_file = error(&home, None, &[]);
    assert!(of_file.contains(found), "{of_file}");
    let of_variable = error(&home, Some(&missing), &[]);
    assert!(of_variable.contains(&format!("no game directory {}", missing.display())), "{of_variable}");
    let of_empty = error(&home, Some(Path::new("")), &[]);
    assert!(of_empty.contains(found), "{of_empty}");
    let of_flag = error(&home, Some(&missing), &["--game", home.to_str().unwrap()]);
    assert!(of_flag.contains(found), "{of_flag}");
    std::fs::write(home.join("c.toml"), format!("game_dir = '{}'\n", missing.display())).unwrap();
    error(&home, None, &[]);
    let why = std::fs::read_to_string(home.join("out/lockstep.txt")).unwrap();
    assert!(why.contains(&format!("no game directory {}", missing.display())), "{why}");
    std::fs::write(home.join("c.toml"), "").unwrap();
    std::fs::create_dir_all(home.join(".ta")).unwrap();
    let of_none = error(&home, None, &[]);
    assert!(of_none.contains("no game directory given") && of_none.contains(&format!("set game_dir in {}", home.join("c.toml").display())), "{of_none}");
    let _ = std::fs::remove_dir_all(&home);
}
