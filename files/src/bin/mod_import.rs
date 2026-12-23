//! `btm-mod-import ARCHIVE --store DIR [--name NAME] [--version VERSION] [--leave-out]`: makes a mod of the files of an
//! `.hpi`, `.ufo`, `.ccx` or `.gp3` archive, in the mod store `DIR` (see `btm_files::vfs::import`).
//!
//! It prints the mod digest on the standard output and everything else on the error stream.

use std::path::PathBuf;
use std::process::ExitCode;

use btm_files::vfs::{import, ImportOptions};

const USAGE: &str =
    "usage: btm-mod-import ARCHIVE --store DIR [--name NAME] [--version VERSION] [--leave-out]";

fn arguments() -> Option<(PathBuf, PathBuf, ImportOptions)> {
    let mut options = ImportOptions::default();
    let (mut archive, mut store) = (None, None);
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--store") => store = Some(PathBuf::from(args.next()?)),
            Some("--name") => options.name = Some(args.next()?.into_string().ok()?),
            Some("--version") => options.version = Some(args.next()?.into_string().ok()?),
            Some("--leave-out") => options.leave_out = true,
            Some(flag) if flag.starts_with("--") => return None,
            _ if archive.is_none() => archive = Some(PathBuf::from(arg)),
            _ => return None,
        }
    }
    Some((archive?, store?, options))
}

fn main() -> ExitCode {
    let Some((archive, store, options)) = arguments() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match import(&archive, &store, &options) {
        Ok(made) => {
            for path in &made.left_out {
                eprintln!("left out, so the game's own file is used if it has one: {path}");
            }
            eprintln!("{} {}: {} files", made.name, made.version, made.parts);
            // Backslashes before the closing quote are doubled, or Windows reads the quote as part of the path.
            let shown = store.display().to_string();
            let end = "\\".repeat(shown.len() - shown.trim_end_matches('\\').len());
            eprintln!(
                "play it with: --mod-store \"{shown}{end}\" --mod-set {}",
                made.digest
            );
            println!("{}", made.digest);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("btm-mod-import: {error}");
            ExitCode::FAILURE
        }
    }
}
