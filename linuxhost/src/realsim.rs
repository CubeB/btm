//! `RealSim`: a `MatchSource` over the real simulation modules (`sim_match::Match`, which loads them into one wasmtime
//! memory). Built only with the cargo feature `realsim`, since it needs the `sim-match` crate.

use std::path::PathBuf;

use crate::matchsrc::{GameFiles, MatchSetup, MatchSource};
use crate::view::ViewWriter;
use crate::viewbuild;

pub struct RealSim {
    modules_dir: PathBuf,
    game_dir: PathBuf,
    verbose: bool,
    m: Option<sim_match::Match>,
    /// (side, colour) of each slot, for what the block does not tell.
    over: Vec<(u8, u8)>,
    /// Set once the simulation has failed: it ticks no more and the last view stays.
    failed: bool,
    first: bool,
    tick_ns: u128,
    tick_n: u32,
    last_features: u32,
}

impl RealSim {
    pub fn new(modules_dir: PathBuf, game_dir: PathBuf, verbose: bool) -> RealSim {
        RealSim { modules_dir, game_dir, verbose, m: None, over: Vec::new(), failed: false, first: true, tick_ns: 0, tick_n: 0, last_features: 0 }
    }

    fn fail(&mut self, what: &str, e: String) {
        if !self.failed {
            eprintln!("btm-linux: the simulation failed ({}): {}; it stops ticking and the last view stays", what, e);
        }
        self.failed = true;
    }
}

impl MatchSource for RealSim {
    fn start(&mut self, setup: &MatchSetup, game: &mut GameFiles) -> Result<(), String> {
        // the side numbers (0 ARM, 1 CORE) of the menus' names
        let side_of = |p: &crate::matchsrc::PlayerSetup| -> u32 {
            if p.side >= 0 {
                p.side as u32
            } else if p.side_name.eq_ignore_ascii_case("core") {
                1
            } else {
                0
            }
        };
        let players: Vec<sim_match::PlayerCfg> = setup
            .players
            .iter()
            .filter(|p| p.controller != 0)
            .map(|p| sim_match::PlayerCfg { side: side_of(p), human: p.controller == 2 })
            .collect();
        self.over = setup.players.iter().map(|p| (side_of(p) as u8, p.color as u8)).collect();
        let cfg = sim_match::MatchConfig {
            modules_dir: self.modules_dir.clone(),
            game_dir: self.game_dir.clone(),
            map: setup.map.clone(),
            players,
            verbose: self.verbose,
        };
        // feature definitions that are 3DO objects (wrecks) and not sprites
        {
            let low = |v: Vec<String>, ext: &str| -> std::collections::HashSet<String> {
                v.into_iter().map(|n| n.to_ascii_lowercase()).filter_map(|n| n.strip_suffix(ext).map(|s| s.to_string())).collect()
            };
            let objs = low(game.list("objects3d"), ".3do");
            let gafs = low(game.list("anims"), ".gaf");
            crate::viewbuild::MODEL_NAMES.with(|s| *s.borrow_mut() = objs.difference(&gafs).cloned().collect());
        }
        let mut m = sim_match::Match::new(cfg)?;
        // debugging aid: BTM_SPAWN="armlab:200:944,..." makes finished units of the viewer's side at a world position
        if let Ok(spec) = std::env::var("BTM_SPAWN") {
            for item in spec.split(',') {
                let f: Vec<&str> = item.split(':').collect();
                if let (Some(ty), Some(x), Some(z)) = (f.first().and_then(|n| crate::fakesim::def_index(game, n)), f.get(1).and_then(|v| v.parse().ok()), f.get(2).and_then(|v| v.parse().ok())) {
                    match m.create_unit(setup.local_player as u32, ty, x, z) {
                        Ok(slot) => eprintln!("btm-linux: spawned {} in slot {}", f[0], slot),
                        Err(e) => eprintln!("btm-linux: cannot spawn {}: {}", f[0], e),
                    }
                }
            }
        }
        self.m = Some(m);
        self.failed = false;
        self.first = true;
        Ok(())
    }

    fn step(&mut self, steps: u32, commands: &[Vec<u8>], _mem: &mut [u8]) {
        if self.failed {
            return;
        }
        let verbose = self.verbose;
        let Some(m) = self.m.as_mut() else { return };
        let bb = m.engine.block_base();
        let (mut self_ns, mut self_n) = (0u128, 0u32);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), String> {
            for c in commands {
                // presentation refers to a unit by its absolute address (3315584 + 280 * slot); the simulation's command
                // handler takes block offsets (the pointers of the block), so the refs at +4 and +20 lose the block base
                let mut c = c.clone();
                let kind = c.get(0..4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).unwrap_or(0);
                if (kind == 297 || kind == 298 || kind == 289) && c.len() >= 24 {
                    for o in if kind == 289 { &[4usize][..] } else { &[4usize, 20][..] } {
                        let (o, v) = (*o, u32::from_le_bytes(c[*o..*o + 4].try_into().unwrap()));
                        if v >= bb {
                            c[o..o + 4].copy_from_slice(&(v - bb).to_le_bytes());
                        }
                    }
                }
                if verbose {
                    eprintln!("btm-linux: sim <- command kind {} ({} bytes)", kind, c.len());
                }
                m.send_command(&c)?;
            }
            for _ in 0..steps {
                let t0 = std::time::Instant::now();
                m.tick()?;
                self_ns += t0.elapsed().as_nanos();
                self_n += 1;
            }
            Ok(())
        }));
        self.tick_ns += self_ns;
        self.tick_n += self_n;
        if self.verbose && self.tick_n >= 30 {
            eprintln!("btm-linux: sim {} ticks, {:.2} ms a tick", self.tick_n, self.tick_ns as f64 / self.tick_n as f64 / 1e6);
            self.tick_ns = 0;
            self.tick_n = 0;
        }
        match r {
            Ok(Ok(())) => {}
            Ok(Err(e)) => self.fail("tick", e),
            Err(_) => self.fail("tick", "panic".into()),
        }
    }

    fn write_view(&mut self, viewer: u32, mem: &mut [u8]) -> (u32, bool) {
        let Some(m) = self.m.as_mut() else { return (0, false) };
        let Some(mut w) = ViewWriter::new(mem) else { return (m.ticks(), false) };
        if self.first {
            self.first = false;
            w.clear_all();
        }
        let (ga, bb) = (m.engine.game_addr(), m.engine.block_base());
        let over = self.over.clone();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut sm = m.engine.mem();
            viewbuild::fill_view_with(&mut sm, ga, bb, viewer, &mut w, &over);
        }));
        let t = m.ticks();
        if self.verbose {
            let nf = u32::from_le_bytes(mem[crate::view::VIEW_ADDR + 68..crate::view::VIEW_ADDR + 72].try_into().unwrap());
            if nf != self.last_features {
                eprintln!("btm-linux: tick {} placed features {} -> {}", t, self.last_features, nf);
                self.last_features = nf;
            }
        }
        // the units' own figures (metalMake/Use, energyMake/Use): economy's `UnitAccount` query for each of the viewer's units; the
        // last settled period (`makePrev`, `usePrev`) is what the bottom bar shows
        if !self.failed {
            let vb = crate::view::VIEW_ADDR;
            let n = u32::from_le_bytes(mem[vb + 52..vb + 56].try_into().unwrap()).min(5001) as usize;
            let (scratch, size) = sim::manifest::manifest().scratch;
            let out = scratch + size - 512;
            let bbase = m.engine.block_base();
            for i in 0..n {
                let o = vb + 1144 + i * 84;
                if mem[o + 4] as u32 != viewer {
                    continue;
                }
                let id = u16::from_le_bytes([mem[o], mem[o + 1]]) as u32;
                let ua = m.unit_addr(id);
                if m.engine.call("economy", "UnitAccount", &[(ua - bbase) as i32, out as i32]).is_err() {
                    break;
                }
                let sm = m.engine.mem();
                // energy: make 0, use 4, usePaid 8, stall 12, makePrev 16, usePrev 20; metal the same from 24
                let f = |a: u32| sm.r32(out + a);
                let vals = [f(24 + 16), f(24 + 20), f(16), f(20)];
                if self.verbose && t % 30 == 0 && vals.iter().any(|v| f32::from_bits(*v) != 0.0) {
                    eprintln!("btm-linux: tick {} unit {} account metal make/use {} {} energy make/use {} {}", t, id, f32::from_bits(vals[0]), f32::from_bits(vals[1]), f32::from_bits(vals[2]), f32::from_bits(vals[3]));
                }
                for (k, v) in vals.iter().enumerate() {
                    mem[o + 64 + 4 * k..o + 68 + 4 * k].copy_from_slice(&v.to_le_bytes());
                }
            }
        }
        if self.verbose && (t == 1 || t % 60 == 0) {
            let mut sm = m.engine.mem();
            let ua = |o: u32| sm.r32(ga + o);
            let _ = ua(0);
            let units = sm.r32(ga + sim::layout::game::UNITS as u32);
            let p0 = ga + sim::layout::game::PLAYERS as u32;
            {
                use sim::layout::game as gg;
                eprintln!("btm-linux: game fields: base {} {} map {} {} width {} {} w2 {} {} sea {}", sm.r32(ga + gg::BASE_X as u32), sm.r32(ga + gg::BASE_Y as u32), sm.r32(ga + gg::MAP_WIDTH as u32), sm.r32(ga + gg::MAP_HEIGHT as u32), sm.r32(ga + gg::WIDTH as u32), sm.r32(ga + gg::HEIGHT as u32), sm.r32(ga + gg::WIDTH_142A3 as u32), sm.r32(ga + gg::HEIGHT_142A7 as u32), sm.r8(ga + gg::SEA_LEVEL as u32));
            }
            eprintln!(
                "btm-linux: view tick {}: game.units {:#x}, p0 active {} first/last {}/{} begin/end {:#x}/{:#x} metal {} cap {}; slot1 def {} player {} flags {:#x} pos {} {}",
                t,
                units,
                sm.r32(p0),
                sm.r16(p0 + 111),
                sm.r16(p0 + 113),
                sm.r32(p0 + 103),
                sm.r32(p0 + 107),
                f32::from_bits(sm.r32(p0 + 152)),
                f32::from_bits(sm.r32(p0 + 168)),
                sm.r16(bb + units + 280 + 166),
                sm.r8(bb + units + 280 + 255),
                sm.r32(bb + units + 280 + 272),
                sm.ri32(bb + units + 280 + 106) as f64 / 65536.0,
                sm.ri32(bb + units + 280 + 114) as f64 / 65536.0
            );
        }
        if self.verbose && t % 300 == 0 {
            let r32 = |o: usize| u32::from_le_bytes(mem[crate::view::VIEW_ADDR + o..crate::view::VIEW_ADDR + o + 4].try_into().unwrap());
            for i in 0..r32(52).min(60) as usize {
                let o = 1144 + i * 84;
                let r16 = |q: usize| u16::from_le_bytes(mem[crate::view::VIEW_ADDR + q..crate::view::VIEW_ADDR + q + 2].try_into().unwrap());
                eprintln!("btm-linux: tick {} unit row {}: id {} def {} owner {} xyz {} {} {} hp {} build_left {}", t, i, r16(o), r16(o + 2), mem[crate::view::VIEW_ADDR + o + 4], r32(o + 20) as i32 >> 16, r32(o + 24) as i32 >> 16, r32(o + 28) as i32 >> 16, r16(o + 36), f32::from_bits(r32(o + 40)));
            }
        }
        if self.verbose && t % 10 == 0 {
            let (ga2, gl) = (m.engine.game_addr(), m.engine.globals_addr());
            let mut sm = m.engine.mem();
            let deb = sm.r32(ga2 + 84251);
            let ex = (0..100u32).filter(|i| sm.r32(gl + 140 + i * 4) != 0).count();
            let pc = sm.r32(ga2 + 82419);
            let fc = sm.r32(ga2 + 82515);
            eprintln!("btm-linux: tick {} sim: projectileCount {} debris {} exploded {} featureTypeCount {}", t, pc, deb, ex, fc);
        }
        if self.verbose && (t == 1 || t % 60 == 0) {
            let sm_e = {
                let mut sm = m.engine.mem();
                let p0 = ga + sim::layout::game::PLAYERS as u32;
                (sm.r32(p0 + 144), sm.r32(p0 + 148), sm.r32(p0 + 248))
            };
            let r32 = |o: usize| u32::from_le_bytes(mem[crate::view::VIEW_ADDR + o..crate::view::VIEW_ADDR + o + 4].try_into().unwrap());
            let r16 = |o: usize| u16::from_le_bytes(mem[crate::view::VIEW_ADDR + o..crate::view::VIEW_ADDR + o + 2].try_into().unwrap());
            eprintln!(
                "btm-linux: econ: sim energy income {} usage {} timer {} | view income {} timer {} pieces {}",
                f32::from_bits(sm_e.0), f32::from_bits(sm_e.1), sm_e.2,
                f32::from_bits(r32(104 + 48)), r32(104 + 64), r32(56)
            );
            eprintln!(
                "btm-linux: view out: units {} map {}x{} grid {}x{} p0 first {} slots {} metal {} | row0 id {} def {} owner {} rel {} flags {:#x} xyz {} {} {} hp {}",
                r32(52), r32(20), r32(24), r32(28), r32(32), r16(104 + 22), r32(104 + 68), f32::from_bits(r32(104 + 24)),
                r16(1144), r16(1146), mem[crate::view::VIEW_ADDR + 1148], mem[crate::view::VIEW_ADDR + 1149], r32(1152),
                r32(1164) as i32 >> 16, r32(1168) as i32 >> 16, r32(1172) as i32 >> 16, r16(1180)
            );
        }
        if self.verbose {
            let r32 = |o: usize| u32::from_le_bytes(mem[crate::view::VIEW_ADDR + o..crate::view::VIEW_ADDR + o + 4].try_into().unwrap());
            let (np, nf, nd, ne) = (r32(72), r32(68), r32(76), r32(80));
            if np > 0 || nd > 0 || ne > 0 {
                let w = r32(6792700) as u16;
                eprintln!("btm-linux: tick {} view: projectiles {} (row0 weapon {} xyz {} {} {}) debris {} exploded {} features {} units {} (shard verts {} faces {} textures {})", t, np, w, r32(6792700 + 4) as i32 >> 16, r32(6792700 + 8) as i32 >> 16, r32(6792700 + 12) as i32 >> 16, nd, ne, nf, r32(52), r32(84), r32(88), r32(96));
            }
        }
        if r.is_err() {
            self.fail("view", "panic while reading the block".into());
        }
        (t, false)
    }

    #[cfg(feature = "simevents")]
    fn events(&mut self) -> Vec<[u8; 32]> {
        match self.m.as_mut() {
            Some(m) if !self.failed => m.take_sim_events().into_iter().filter(|r| r.len() >= 32 && !matches!(u16::from_le_bytes([r[0], r[1]]), 34 | 35)).map(|r| r[..32].try_into().unwrap()).collect(),
            _ => Vec::new(),
        }
    }
}
