//! `btm-made-data DIR`: writes the made game directory to DIR.

fn main() -> std::process::ExitCode {
    let mut args = std::env::args_os().skip(1);
    let (Some(dir), None) = (args.next(), args.next()) else {
        eprintln!("usage: btm-made-data DIR");
        return std::process::ExitCode::from(2);
    };
    let dir = std::path::PathBuf::from(dir);
    if let Err(e) = btm_made_data::write(&dir) {
        eprintln!("btm-made-data: {}: {e}", dir.display());
        return std::process::ExitCode::FAILURE;
    }
    println!("{}", dir.join(btm_made_data::ARCHIVE).display());
    std::process::ExitCode::SUCCESS
}
