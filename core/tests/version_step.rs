//! The version step of every build script (specs/TEMPLATE.md, NaNs item): a build whose WASM_TOOLS names a program that is not
//! wasm-tools 1.262.0 stops at the version step, even when 1.262.0 is first on PATH. The step runs before any compile, so this is quick.
use std::path::{Path, PathBuf};
use std::process::Command;

const CRATES: [&str; 16] = [
    "wind_meteors", "economy", "features", "ai", "pathfinding", "weapons", "targeting", "los_radar", "orders", "units", "players", "map",
    "scripts", "movement", "mission", "presentation",
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// A program that answers `--version` with `line` and does nothing else.
fn fake(dir: &Path, name: &str, line: &str) -> PathBuf {
    let path = dir.join(name);
    {
        use std::os::unix::fs::OpenOptionsExt;
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o755).open(&path).unwrap();
        f.write_all(format!("#!/bin/sh\necho '{line}'\n").as_bytes()).unwrap();
    }
    path
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("version_step_{}_{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn every_build_stops_on_another_wasm_tools() {
    let dir = scratch("other");
    for (i, line) in ["wasm-tools 1.100.0", "wasm-tools 1.262.01", "wasm-tools 1.262", "not wasm-tools"].iter().enumerate() {
        let program = fake(&dir, &format!("other{i}"), line);
        for c in CRATES {
            let out = Command::new("sh").arg(repo().join(c).join("build.sh")).env("WASM_TOOLS", &program).output().unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(!out.status.success(), "{c} built with WASM_TOOLS={line}");
            assert!(err.contains("wasm-tools 1.262.0 is required"), "{c}: {err}");
        }
        let out = Command::new("sh")
            .arg(repo().join("playtest/build-modules.sh"))
            .env("WASM_TOOLS", &program)
            .env("KIT", repo())
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "playtest/build-modules.sh built with WASM_TOOLS={line}");
        assert!(err.contains("wasm-tools 1.262.0 is required"), "playtest: {err}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_unset_or_empty_wasm_tools_uses_path() {
    // An empty WASM_TOOLS is the same as an unset one, as the kit's passes read it; the one on PATH is the one checked.
    let dir = scratch("path").join("bin");
    std::fs::create_dir_all(&dir).unwrap();
    fake(&dir, "wasm-tools", "wasm-tools 1.100.0");
    let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
    let out = Command::new("sh").arg(repo().join("wind_meteors/build.sh")).env("WASM_TOOLS", "").env("PATH", path).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("wasm-tools 1.262.0 is required"));
    std::fs::remove_dir_all(dir.parent().unwrap()).ok();
}
