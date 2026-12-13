//! The builds the tests do not make themselves: the dev-dependency on the crate itself switches `fixtures` on for every test
//! build, so the player's build (no features) and the check's program (with them) are built here, as cargo's own command.

use std::process::Command;

fn cargo(args: &[&str]) {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = Command::new(cargo)
        .args(args)
        .args([
            "--locked",
            "--manifest-path",
            concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"),
        ])
        .output()
        .expect("cargo runs");
    assert!(
        out.status.success(),
        "cargo {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn the_players_build_has_no_fixtures_and_builds() {
    cargo(&["build", "--lib", "--no-default-features"]);
}

#[test]
fn the_check_builds_with_its_fixtures() {
    cargo(&["build", "--features", "fixtures", "--bin", "smoke"]);
}
