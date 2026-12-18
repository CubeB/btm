//! Records the commit the program is built from, for the build digest (docs/multiplayer-implementation.md, section 7): `BTM_BUILD_COMMIT` is
//! `git rev-parse HEAD`, with `-dirty` when tracked files had changes, or `unknown` when git cannot say. Only the commit and the flag
//! are recorded, nothing of the changes.
//!
//! Cargo runs this again when HEAD moves (a commit, a checkout). An edit of a file alone does not run it: the flag stays as it was at
//! the last run, until the next commit or a clean build.
use std::path::Path;
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let head = git(&["rev-parse", "HEAD"]).filter(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    let commit = match head {
        Some(h) => {
            // tracked files only: what is built does not depend on files git does not know
            let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
            format!("{h}{}", if dirty { "-dirty" } else { "" })
        }
        None => "unknown".to_string(),
    };
    println!("cargo:rustc-env=BTM_BUILD_COMMIT={commit}");
    // the files whose change means another commit. `--git-path` finds them in a worktree too, where `.git` is a file that points
    // elsewhere; a path that is not there is not named, so that cargo does not run this every time
    let mut watch = vec!["HEAD".to_string(), "packed-refs".to_string()];
    if let Some(r) = git(&["symbolic-ref", "-q", "HEAD"]) {
        watch.push(r);
    }
    for w in watch {
        if let Some(p) = git(&["rev-parse", "--git-path", &w]) {
            if Path::new(&p).exists() {
                println!("cargo:rerun-if-changed={p}");
            }
        }
    }
}
