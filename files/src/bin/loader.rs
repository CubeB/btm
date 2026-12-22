//! The loader of the files gate: `btm-files-loader files --game DIR CALLS OUT`.
//!
//! It answers the calls of `CALLS` on the game directory `DIR` and writes one line for
//! each to `OUT` (see `btm_files::loader`).

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [suite, flag, game, calls, out] = args.as_slice() else {
        eprintln!("usage: btm-files-loader files --game DIR CALLS OUT");
        return ExitCode::from(2);
    };
    if suite != "files" || flag != "--game" {
        eprintln!("usage: btm-files-loader files --game DIR CALLS OUT");
        return ExitCode::from(2);
    }
    let calls = match std::fs::read(calls) {
        Ok(calls) => calls,
        Err(error) => {
            eprintln!("btm-files-loader: {calls}: {error}");
            return ExitCode::from(2);
        }
    };
    let output = btm_files::loader::run(&PathBuf::from(game), &calls);
    if let Err(error) = std::fs::write(out, output) {
        eprintln!("btm-files-loader: {out}: {error}");
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}
