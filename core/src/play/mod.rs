//! `CORE play`: plays a scenario with the modules of the game.
#![allow(dead_code)]
pub mod engine_slots;
pub mod files_svc;
pub mod host;
pub mod layout_gen;
pub mod machine;
pub mod mem;
pub mod routes;
pub mod routes_gen;
pub mod services;
pub mod worlds;

pub fn run(args: &[String]) -> i32 {
    let child = std::thread::Builder::new().stack_size(1 << 30).spawn({
        let args = args.to_vec();
        move || run_inner(&args)
    });
    match child {
        Ok(h) => h.join().unwrap_or(2),
        Err(_) => 2,
    }
}

fn run_inner(_args: &[String]) -> i32 {
    match machine::Machine::new() {
        Ok(_m) => {
            eprintln!("machine ok");
            0
        }
        Err(e) => {
            eprintln!("machine: {e}");
            2
        }
    }
}
