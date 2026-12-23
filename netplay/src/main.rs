//! `btm-netplay`: a headless peer of a multiplayer match. The library (`lib.rs`) says what it does and holds the network side, which
//! `btm-playtest` uses too; this is the program that plays a match with no window.
use btm_netplay::{clear_reason, connect, is_mods_refusal, leave_reason, parse_args, Args, Start};
use engine_core::play::lockstep_hook::{self as ls, HeadlessOpts, Originate};

fn core_args(a: &Args, scenario: String) -> Vec<String> {
    #[allow(unused_mut)]
    let mut v = vec!["--game".to_string(), a.game.clone(), scenario, "--out".to_string(), a.out.clone()];
    #[cfg(feature = "mods")]
    v.extend(a.mods.to_args());
    v
}

fn run(a: &Args) -> Result<i32, String> {
    // the exit status of a match is read back from lockstep.txt
    clear_reason(&a.out)?;
    std::env::set_var("CORE_NOPRES", "1");
    let scenario_out = format!("{}/scenario.txt", a.out);
    let ended = |msg: &str| msg.contains("reached tick") || msg.contains("the match is over");
    if let Some(file) = &a.replay {
        // a record played with no network: the core's own replay hook checks every sync hash
        let rec = ls::read_record(file)?;
        std::fs::write(&scenario_out, format!("{}local_player {}\n", rec.scenario, if a.slot < 10 { a.slot } else { rec.slot })).map_err(|e| e.to_string())?;
        std::env::set_var("CORE_LOCKSTEP", format!("replay:{file}"));
        if a.to_end {
            std::env::set_var("CORE_LOCKSTEP_END", "1");
        }
        engine_core::play::run(&core_args(a, scenario_out));
        let msg = std::fs::read_to_string(format!("{}/lockstep.txt", a.out)).unwrap_or_default();
        // a match that was decided or left early has a record that ends before the scenario's last tick
        let played = ended(&msg) || msg.contains(ls::RECORD_ENDS);
        return Ok(if msg.contains("desync") || !played { 3 } else { 0 });
    }
    std::env::remove_var("CORE_LOCKSTEP");
    let c = match connect(a)? {
        Start::Connected(c) => *c,
        Start::Failed(m) if is_mods_refusal(&m) => return Ok(2),
        Start::Failed(_) => return Ok(4),
    };
    std::fs::write(&scenario_out, format!("{}local_player {}\n", c.shared, c.slot)).map_err(|e| e.to_string())?;
    ls::install(Box::new(c.hook), HeadlessOpts { originate: Originate::Own, hash_every: c.hash_every, poke: a.poke, dump_dir: Some(a.out.clone()), end_when_over: a.to_end });
    engine_core::play::run(&core_args(a, scenario_out));
    let _ = c.net.join();
    let msg = std::fs::read_to_string(format!("{}/lockstep.txt", a.out)).unwrap_or_default();
    Ok(if msg.contains("desync") {
        3
    } else if ended(&msg) {
        0
    } else {
        4
    })
}

fn main() {
    btm_netplay::install_crash_report();
    let v: Vec<String> = std::env::args().skip(1).collect();
    if v.iter().any(|a| a == "--version") {
        print!("{}", btm_netplay::version_text("btm-netplay"));
        return;
    }
    // `--digest FILE`: the digest a match names a computer-player mod by (`ai_mod` in its text)
    if let [flag, file] = &v[..] {
        if flag == "--digest" {
            match std::fs::read(file) {
                Ok(b) => println!("{}", btm_netplay::file_digest(&b)),
                Err(e) => {
                    eprintln!("netplay: cannot read {file}: {e}");
                    std::process::exit(2);
                }
            }
            return;
        }
    }
    let result = parse_args(&v).map(|a| {
        let r = run(&a);
        leave_reason(&a.out, &r);
        r
    });
    let code = match result.and_then(|r| r) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            2
        }
    };
    std::process::exit(code);
}
