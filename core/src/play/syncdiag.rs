//! Debug aids for the viewer-invariance study of docs/multiplayer-implementation.md, section 8: raw dumps of the state and a file of sync hashes.
//! Both are off unless their environment variables are set, and neither changes a judged output.
//!
//!  * `CORE_STATEDUMP_DIR=DIR` with `CORE_STATEDUMP_TICKS=t1,t2,...`: after each named tick, `DIR/state-<tick>.bin` (the memory from 0 to
//!    the top of the block) and `DIR/state-<tick>.txt` (where the records are); with a mod region, `DIR/region-<tick>.bin` (its bytes).
//!  * `CORE_SYNC=FILE`: one line `<tick> <sync hash>` for each tick, the hash of `lockstep::sync_hash`.
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use std::sync::OnceLock;
use crate::wasm::AsContextMut;

struct Cfg {
    dump_dir: Option<String>,
    dump_ticks: Vec<u32>,
    sync: Option<String>,
}

fn cfg() -> &'static Cfg {
    static C: OnceLock<Cfg> = OnceLock::new();
    C.get_or_init(|| Cfg {
        dump_dir: std::env::var("CORE_STATEDUMP_DIR").ok(),
        dump_ticks: std::env::var("CORE_STATEDUMP_TICKS").ok().map(|v| v.split(',').filter_map(|t| t.trim().parse().ok()).collect()).unwrap_or_default(),
        sync: std::env::var("CORE_SYNC").ok(),
    })
}

thread_local! {
    static SYNC: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Called after each tick of a test-mode run.
pub fn after_tick<C: AsContextMut<Data = Host>>(c: &mut C, tick: u32) {
    let k = cfg();
    if k.dump_dir.is_none() && k.sync.is_none() {
        return;
    }
    if let Some(dir) = &k.dump_dir {
        if k.dump_ticks.contains(&tick) {
            let h = host(c);
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(format!("{dir}/state-{tick}.bin"), h.mem.read(0, h.block_extent() as usize));
            let text = format!(
                "game {}\ngame_size {}\nsim {}\nsim_size {}\nblock_base {}\nalloc_top {}\nunits {}\nunit_size {}\npool {}\nplayers {}\nplayer_size {}\nlocal {}\n",
                h.game,
                L::Game::SIZE,
                h.sim,
                L::SimGlobals::SIZE,
                BLOCK_BASE,
                h.block_extent(),
                h.blk(h.g32(L::Game::units)),
                L::Unit::SIZE,
                h.g16(L::Game::poolCount),
                h.game + L::Game::players,
                L::Player::SIZE,
                h.g8(L::Game::localPlayer),
            );
            let _ = std::fs::write(format!("{dir}/state-{tick}.txt"), text);
            let secs: String = super::lockstep::sync_sections(c).iter().map(|(n, v)| format!("{n} {v:016x}\n")).collect();
            let _ = std::fs::write(format!("{dir}/sections-{tick}.txt"), secs);
            #[cfg(feature = "mods")]
            let h = host(c);
            #[cfg(feature = "mods")]
            if let Some(r) = &h.mod_region {
                let _ = std::fs::write(format!("{dir}/region-{tick}.bin"), h.mem.read(r.base, r.layout.size as usize));
            }
        }
    }
    if let Some(path) = &k.sync {
        let line = match super::lockstep::sync_hash(c) {
            Ok(v) => format!("{tick} {v:016x}\n"),
            Err(e) => format!("{tick} error {e}\n"),
        };
        SYNC.with(|s| s.borrow_mut().push_str(&line));
        // written whole each time the run may end: cheap enough for a debug aid
        if tick % 100 == 0 {
            flush(path);
        }
    }
}

fn flush(path: &str) {
    SYNC.with(|s| {
        let _ = std::fs::write(path, s.borrow().as_bytes());
    });
}

/// Called when a test-mode run ends.
pub fn finish() {
    if let Some(path) = &cfg().sync {
        flush(path);
    }
}
