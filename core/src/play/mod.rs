//! `CORE play`: plays a scenario with the modules of the game.
#![allow(dead_code)]
pub mod cmds;
pub mod scenario;
pub mod setup;
pub mod events_digest;
pub mod run;
pub mod refframes;
pub mod refcheck;
pub mod refviews;
pub mod load;
pub mod tick;
pub mod present;
pub mod client_sound;
pub mod frame_types;
pub mod view;
pub mod iface_cmds;
pub mod unit_refs_gen;
pub mod removal;
pub mod gaf_tables;
pub mod initial_missions;
pub mod session;
pub mod engine_slots;
pub mod eslots_ai;
pub mod eslots_misc;
pub mod eslots_mission;
pub mod eslots_players;
pub mod files_svc;
pub mod host;
pub mod layout_gen;
pub mod machine;
pub mod mem;
pub mod routes;
pub mod routes_gen;
pub mod services;
pub mod worlds;
pub mod lockstep;
pub mod lockstep_hook;
pub mod syncdiag;
pub mod viewer;
pub mod netlobby;
#[cfg(feature = "mods")]
pub mod client;
pub mod client_kind;
pub mod fastimports;

pub fn run(args: &[String]) -> i32 {
    let child = std::thread::Builder::new().name("match".to_string()).stack_size(1 << 30).spawn({
        let args = args.to_vec();
        move || run::run(&args)
    });
    match child {
        Ok(h) => h.join().unwrap_or(2),
        Err(_) => 2,
    }
}
