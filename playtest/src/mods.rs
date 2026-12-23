//! The commands for a program that manages mods, such as btm-lobby (`specs/mods.md`, section 4.19).
use engine_core::mods::check;
use engine_core::mods::input::LaunchArgs;

/// Each starts the command line, and no match starts.
pub const COMMANDS: [&str; 2] = ["--mod-interfaces", "--check-mods"];

/// Runs one of COMMANDS and gives its exit status. None when the command line is not one.
pub fn command(argv: &[String]) -> Option<i32> {
    let (flag, rest) = argv.split_first()?;
    let done = match flag.as_str() {
        "--mod-interfaces" if rest.is_empty() => Ok(format!("{:#}\n", check::interfaces(btm_netplay::version_text("btm-playtest").trim_end()))),
        "--mod-interfaces" => Err("--mod-interfaces takes nothing else".to_string()),
        "--check-mods" => check_mods(rest),
        _ => return None,
    };
    Some(match done {
        Ok(text) => {
            print!("{text}");
            0
        }
        Err(e) => {
            if flag == "--check-mods" && rest.iter().any(|a| a == "--json") {
                println!("{:#}", check::refusal(&e));
            }
            eprintln!("{e}");
            btm_netplay::Outcome::Error.code()
        }
    })
}

fn check_mods(rest: &[String]) -> Result<String, String> {
    let mut a = LaunchArgs::default();
    let mut json = false;
    let mut it = rest.iter();
    while let Some(k) = it.next() {
        if k == "--json" {
            json = true;
        } else if !LaunchArgs::FLAGS.contains(&k.as_str()) {
            return Err(format!("--check-mods takes the mod arguments and --json, not {k}"));
        } else {
            a.take(k, it.next().map(String::as_str))?;
        }
    }
    engine_core::play::machine::use_presentation_mp(true);
    // The stack of a match's thread: the modules are checked and loaded as for one.
    let checked = std::thread::Builder::new().stack_size(1 << 30).spawn(move || check::check(&a, btm_netplay::MAX_MATCH_TEXT)).map_err(|e| e.to_string())?;
    let r = checked.join().map_err(|_| "the check panicked".to_string())??;
    Ok(if json { format!("{:#}\n", r.json()) } else { r.text() })
}
