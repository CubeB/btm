//! btm-linux: a native Linux host for the presentation module.
//!
//! It loads `presentation/module.wasm`, gives it the five import groups (`host.rs`), draws what it asks for with
//! the rasteriser of `host/src` (specs/host-display.md) and shows the 640x480 frame in an SDL window, with the
//! mouse and the keys as the frame's input events and a small software mixer for the sounds.
//!
//! The game's data files are the player's own copy (`--game DIR`). No engine core plays a match yet: a match (the menus'
//! `StartMatch`, or `--match MAP`) is played against a `MatchSource` (matchsrc.rs), which for now is the stand-in
//! `fakesim::FakeSim`.

#[path = "../../host/src/formats.rs"]
#[allow(dead_code)]
mod formats;
#[path = "../../host/src/items.rs"]
#[allow(dead_code)]
mod items;
#[path = "../../host/src/model.rs"]
#[allow(dead_code)]
mod model;
#[path = "../../host/src/raster.rs"]
#[allow(dead_code)]
mod raster;
#[path = "../../host/src/tables.rs"]
#[allow(dead_code)]
mod tables;
#[path = "../../host/src/util.rs"]
#[allow(dead_code)]
mod util;
#[path = "../../host/src/vfs.rs"]
#[allow(dead_code)]
mod vfs;

mod audio;
mod fakesim;
mod host;
mod listing;
mod matchsrc;
mod png;
#[cfg(feature = "realsim")]
mod realsim;
mod view;
#[allow(dead_code)]
mod viewbuild;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use wasmtime::error::{bail, format_err as anyhow, Context, Result};
use wasmtime::{Engine, ExternType, Instance, Linker, Memory, MemoryType, Module, Ref, Store, Table, TableType, Val};

use host::{Host, H, W};

/// The memory map the module is built for (presentation/tools/README.md, "harness2.js").
const PAGES: u64 = 6426;
const TABLE: u64 = 560;
const SCR: usize = 720896;
const SCRATCH: usize = 327680;
/// The module's camera state (`presentation/src/mem.rs`, `R_E`): the target x and y, then whether a unit is followed.
const CAM: usize = 0x151a_0000 + 0x2a_0000;
/// Pixels a frame the edge and arrow scrolling moves the camera's target.
const SCROLL_STEP: i32 = 64;
/// The frame of the first view (for BTM_CAM).
static CAM_START: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
const FUEL: i64 = 2147483647;

/// The frame's input events (docs/ui-log.md kinds, as presentation/tools/synth_menus.py lists them).
const KEY_DOWN: i32 = 1;
const KEY_UP: i32 = 2;
const CHAR: i32 = 3;
const MOUSE_MOVE: i32 = 4;
const LEFT_DOWN: i32 = 5;
const LEFT_UP: i32 = 6;
const RIGHT_DOWN: i32 = 7;
const RIGHT_UP: i32 = 8;

struct Args {
    game: PathBuf,
    module: PathBuf,
    headless: bool,
    frames: u32,
    shots: Vec<(u32, PathBuf)>,
    script: HashMap<u32, Vec<[i32; 3]>>,
    scale: u32,
    verbose: bool,
    seed: i32,
    mute: bool,
    /// `--match MAP`: the session starts in a match on this map.
    match_map: Option<String>,
    /// `--side N`: the viewer's side (an index of gamedata/sidedata.tdf) for `--match`.
    side: i32,
    /// `--sim real|fake`: which `MatchSource` plays the match.
    real_sim: bool,
    /// `--modules DIR`: the simulation's wasm modules (default `modules` beside the presentation module).
    modules: Option<PathBuf>,
}

fn usage() -> ! {
    eprintln!(
        "usage: btm-linux --game DIR [--module module.wasm] [--scale N] [--mute] [--seed N] [--verbose]\n\
         \x20      btm-linux --game DIR --match MAP [--side N] [--sim real|fake (default real)] [--modules DIR] ...   (starts in a match on the map)\n\
         \x20      btm-linux --game DIR --headless --frames N [--shot FRAME:out.png]... [--script \"FRAME:kind,a,b;...\"]...\n\
         \n\
         DIR is a Total Annihilation 3.1 install (rev31.gp3, totala1.hpi, ...). Input kinds of --script:\n\
         1 key down, 2 key up, 3 character, 4 mouse move, 5 left down, 6 left up, 7 right down, 8 right up."
    );
    std::process::exit(2)
}

fn parse_args() -> Args {
    let mut a = Args {
        game: PathBuf::new(),
        module: PathBuf::from("presentation/module.wasm"),
        headless: false,
        frames: 0,
        shots: Vec::new(),
        script: HashMap::new(),
        scale: 2,
        verbose: false,
        seed: 3122,
        mute: false,
        match_map: None,
        side: 0,
        real_sim: cfg!(feature = "realsim"),
        modules: None,
    };
    let v: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    let next = |i: &mut usize| -> String {
        *i += 1;
        v.get(*i).cloned().unwrap_or_else(|| usage())
    };
    while i < v.len() {
        match v[i].as_str() {
            "--game" => a.game = PathBuf::from(next(&mut i)),
            "--module" => a.module = PathBuf::from(next(&mut i)),
            "--headless" => a.headless = true,
            "--frames" => a.frames = next(&mut i).parse().unwrap_or_else(|_| usage()),
            "--scale" => a.scale = next(&mut i).parse().unwrap_or_else(|_| usage()),
            "--seed" => a.seed = next(&mut i).parse().unwrap_or_else(|_| usage()),
            "--verbose" => a.verbose = true,
            "--mute" => a.mute = true,
            "--match" => a.match_map = Some(next(&mut i)),
            "--sim" => {
                a.real_sim = match next(&mut i).as_str() {
                    "real" => true,
                    "fake" => false,
                    _ => usage(),
                }
            }
            "--modules" => a.modules = Some(PathBuf::from(next(&mut i))),
            "--side" => a.side = next(&mut i).parse().unwrap_or_else(|_| usage()),
            "--shot" => {
                let s = next(&mut i);
                let (f, p) = s.split_once(':').unwrap_or_else(|| usage());
                a.shots.push((f.parse().unwrap_or_else(|_| usage()), PathBuf::from(p)));
            }
            "--script" => {
                let s = next(&mut i);
                let (f, evs) = s.split_once(':').unwrap_or_else(|| usage());
                let f: u32 = f.parse().unwrap_or_else(|_| usage());
                for e in evs.split(';') {
                    let n: Vec<i32> = e.split(',').map(|x| x.trim().parse().unwrap_or_else(|_| usage())).collect();
                    if n.len() != 3 {
                        usage();
                    }
                    a.script.entry(f).or_default().push([n[0], n[1], n[2]]);
                }
            }
            _ => usage(),
        }
        i += 1;
    }
    if a.game.as_os_str().is_empty() {
        usage();
    }
    a
}

/// A match in progress: the source of its view and where the frame sequence is.
struct Running {
    src: Box<dyn matchsrc::MatchSource>,
    viewer: u32,
    /// Frames without a view still to show (the loading frames).
    loading_left: u32,
    /// The tick of the last view frame (0 before the first).
    tick: u32,
}

/// `modules` beside the presentation module's folder (the repository's own layout), else inside that folder.
fn default_modules(module: &Path) -> PathBuf {
    let dir = module.parent().unwrap_or(Path::new("."));
    let up = dir.join("..").join("modules");
    if up.is_dir() {
        up
    } else {
        dir.join("modules")
    }
}

struct Game {
    store: Store<Host>,
    inst: Instance,
    mem: Memory,
    frame: u32,
    running: Option<Running>,
    verbose: bool,
    /// Arrow keys held (left, up, right, down) and the last mouse position: the host's edge and arrow scrolling.
    arrows: [bool; 4],
    mouse: (i32, i32),
    real_sim: bool,
    game_dir: PathBuf,
    modules: PathBuf,
}

impl Game {
    fn load(args: &Args) -> Result<Game> {
        let mut vfs = vfs::Vfs::mount(&args.game);
        let pal = vfs
            .read("palettes/PALETTE.PAL")
            .filter(|p| p.len() >= 1024)
            .ok_or_else(|| anyhow!("{}: no palettes/PALETTE.PAL in the game's files (is this a Total Annihilation install?)", args.game.display()))?;
        let renderer = raster::Renderer::new(vfs, tables::Tables::new(pal[..1024].to_vec()));
        let mut hst = Host::new(renderer, listing::build(&args.game));
        hst.verbose = args.verbose;

        let engine = Engine::default();
        let module = Module::from_file(&engine, &args.module).with_context(|| format!("loading {}", args.module.display()))?;
        let mut store = Store::new(&engine, hst);
        let mut linker: Linker<Host> = Linker::new(&engine);
        let mut memory = None;
        for imp in module.imports() {
            let (g, n) = (imp.module().to_string(), imp.name().to_string());
            match imp.ty() {
                ExternType::Memory(mt) => {
                    let pages = (mt.minimum() as u64).max(PAGES);
                    let mem = Memory::new(&mut store, MemoryType::new(pages as u32, mt.maximum().map(|m| (m as u64).max(pages) as u32))?)?;
                    linker.define(&store, &g, &n, mem)?;
                    memory = Some(mem);
                }
                ExternType::Table(tt) => {
                    let size = (tt.minimum() as u64).max(TABLE);
                    let t = Table::new(&mut store, TableType::new(tt.element().clone(), size as u32, None)?, Ref::Func(None))?;
                    linker.define(&store, &g, &n, t)?;
                }
                ExternType::Func(ft) => {
                    let (g2, n2) = (g.clone(), n.clone());
                    linker.func_new(&g, &n, ft, move |mut caller, params, results| {
                        let mut a = [0i32; 12];
                        for (i, p) in params.iter().enumerate().take(12) {
                            a[i] = p.i32().unwrap_or(0);
                        }
                        let mem = caller.get_export("memory").and_then(|e| e.into_memory());
                        let mem = match mem {
                            Some(m) => m,
                            None => MEMORY.with(|c| c.get()).ok_or_else(|| anyhow!("no memory"))?,
                        };
                        let (data, hst) = mem.data_and_store_mut(&mut caller);
                        let r = hst.call(data, &g2, &n2, &a[..params.len().min(12)]);
                        if let Some(slot) = results.get_mut(0) {
                            *slot = Val::I32(r);
                        }
                        Ok(())
                    })?;
                }
                _ => bail!("import {}.{} is of a kind this host does not give", g, n),
            }
        }
        let mem = memory.ok_or_else(|| anyhow!("the module imports no memory"))?;
        MEMORY.with(|c| c.set(Some(mem)));
        let inst = linker.instantiate(&mut store, &module)?;
        let mut game = Game { store, inst, mem, frame: 0, running: None,
            verbose: args.verbose,
            arrows: [false; 4],
            mouse: (320, 240),
            real_sim: args.real_sim,
            game_dir: args.game.clone(),
            modules: args.modules.clone().unwrap_or_else(|| default_modules(&args.module)),
        };

        // PresentationLoad at the scratch base: a session that starts at the menus (an empty map name).
        {
            let data = game.mem.data_mut(&mut game.store);
            data[SCR..SCR + 400].fill(0);
            for (i, v) in [args.seed, W, H, 0, 0, 0, 0].iter().enumerate() {
                data[SCR + 4 * i..SCR + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
            }
            // a session that starts in a match: the map's name (byte 28) and the viewer's side (word 75)
            if let Some(map) = &args.match_map {
                let b = map.as_bytes();
                data[SCR + 28..SCR + 28 + b.len().min(255)].copy_from_slice(&b[..b.len().min(255)]);
                data[SCR + 300..SCR + 304].copy_from_slice(&args.side.to_le_bytes());
            }
        }
        game.fuel()?;
        let load = game.inst.get_typed_func::<i32, i32>(&mut game.store, "Load")?;
        let r = load.call(&mut game.store, SCR as i32).context("Load trapped")?;
        if r != 0 {
            bail!("Load returned {}", r);
        }
        if let Some(map) = &args.match_map {
            // the session starts in a match: the blank, the load's frame and the light bars come before the first view
            let side = args.side;
            let mut players = Vec::new();
            for (i, s) in [side, if side == 0 { 1 } else { 0 }].iter().enumerate() {
                players.push(matchsrc::PlayerSetup { controller: if i == 0 { 2 } else { 1 }, side_name: String::new(), side: *s, team: i as i32, color: i as i32, metal: 1000, energy: 1000 });
            }
            let setup = matchsrc::MatchSetup {
                map: map.clone(),
                game_type: 2,
                difficulty: 0,
                commander_death: 1,
                players,
                local_player: 0,
                ..Default::default()
            };
            game.start_match(setup, 3)?;
        }
        Ok(game)
    }

    fn fuel(&mut self) -> Result<()> {
        if let Ok(f) = self.inst.get_typed_func::<i64, ()>(&mut self.store, "__fuel_set") {
            f.call(&mut self.store, FUEL)?;
        }
        Ok(())
    }

    /// The edge and arrow scrolling, which the game's host does and the module never does (specs/presentation-battle.md,
    /// "Edge and arrow scrolling"): while an arrow key is held or the mouse is on the window's edge the camera's target
    /// moves, which the module's camera step then approaches. It writes the module's camera target (`tx`, `ty`, then
    /// `follow_set`, at `R_E` = 0x15440000) beside the scroll the module last reported with `interface.Scroll`.
    fn scroll_camera(&mut self, inputs: &[[i32; 3]], has_view: bool) {
        for ev in inputs {
            match ev[0] {
                KEY_DOWN | KEY_UP if (37..=40).contains(&ev[1]) => self.arrows[(ev[1] - 37) as usize] = ev[0] == KEY_DOWN,
                MOUSE_MOVE | LEFT_DOWN | LEFT_UP | RIGHT_DOWN | RIGHT_UP => self.mouse = (ev[1], ev[2]),
                _ => {}
            }
        }
        if !has_view {
            return;
        }
        // debugging aid: BTM_CAM="x,z" holds the camera target at that map position (pixels) for the whole run (scroll keys then do nothing)
        if let Ok(c) = std::env::var("BTM_CAM") {
            let v: Vec<i32> = c.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            if v.len() == 2 && self.frame <= CAM_START.load(std::sync::atomic::Ordering::Relaxed) + 1_000_000 {
                let data = self.mem.data_mut(&mut self.store);
                for (o, x) in [(0usize, v[0]), (4, v[1]), (8, 0)] {
                    data[CAM + o..CAM + o + 4].copy_from_slice(&x.to_le_bytes());
                }
            }
        }
        let (mx, my) = self.mouse;
        let left = self.arrows[0] || mx == 0;
        let right = self.arrows[2] || mx == 639;
        let up = self.arrows[1] || my == 0;
        let down = self.arrows[3] || my == 479;
        // left before right, up before down
        let dx = if left { -SCROLL_STEP } else if right { SCROLL_STEP } else { 0 };
        let dy = if up { -SCROLL_STEP } else if down { SCROLL_STEP } else { 0 };
        if dx == 0 && dy == 0 {
            return;
        }
        let (sx, sy) = self.store.data().scroll;
        let data = self.mem.data_mut(&mut self.store);
        let rd = |d: &[u8], a: usize| u32::from_le_bytes(d[a..a + 4].try_into().unwrap()) as i32;
        // the playable size of the view bounds the camera: 512 by 416 pixels are shown
        let (pw, ph) = (rd(data, view::VIEW_ADDR + 17393788), rd(data, view::VIEW_ADDR + 17393792));
        let tx = (sx + dx).clamp(0, (pw - 512).max(0));
        let ty = (sy + dy).clamp(0, (ph - 416).max(0));
        for (o, v) in [(0usize, tx), (4, ty), (8, 0)] {
            data[CAM + o..CAM + o + 4].copy_from_slice(&v.to_le_bytes());
        }
    }

    /// Starts the match of the setup against the stand-in simulation; `loading_left` view-less frames come first.
    fn start_match(&mut self, setup: matchsrc::MatchSetup, loading_left: u32) -> Result<()> {
        let mut src: Box<dyn matchsrc::MatchSource> = if self.real_sim {
            #[cfg(feature = "realsim")]
            {
                Box::new(realsim::RealSim::new(self.modules.clone(), self.game_dir.clone(), self.verbose))
            }
            #[cfg(not(feature = "realsim"))]
            {
                let _ = (&self.modules, &self.game_dir);
                bail!("--sim real needs a build with the cargo feature `realsim` (the sim-match crate)");
            }
        } else {
            Box::new(fakesim::FakeSim::new())
        };
        {
            let mut files = matchsrc::GameFiles::new(&mut self.store.data_mut().r.vfs);
            src.start(&setup, &mut files).map_err(|e| anyhow!("cannot start the match on \"{}\": {}", setup.map, e))?;
        }
        if self.verbose {
            eprintln!("btm-linux: match on \"{}\" starts, viewer {}, {} slots", setup.map, setup.local_player, setup.players.len());
        }
        self.running = Some(Running { src, viewer: setup.local_player as u32, loading_left, tick: 0 });
        Ok(())
    }

    /// One `Frame` call with the given input events; true when the module says the session is over.
    ///
    /// The frame sequence of a match: the loading frames have no view (tick 0); then the first view frame (tick 1, one step,
    /// matchEvent 1); then a tick a frame, the steps being the ticks since the frame before.
    fn step(&mut self, inputs: &[[i32; 3]]) -> Result<bool> {
        self.frame += 1;
        let n = inputs.len().min((SCRATCH - 64) / 12);
        let (mut tick, mut steps, mut view, mut event) = (0u32, 0u32, 0u32, 0i32);
        // the frame's events as `PresentationEvent`s: the tick, then the record's kind, flags and arguments
        let mut evbytes: Vec<u8> = Vec::new();
        if let Some(r) = self.running.as_mut() {
            if r.loading_left > 0 {
                r.loading_left -= 1;
            } else {
                let cmds = std::mem::take(&mut self.store.data_mut().sent);
                let data = self.mem.data_mut(&mut self.store);
                let before = r.tick;
                r.src.step(1, &cmds, data);
                let (t, ended) = r.src.write_view(r.viewer, data);
                tick = t.max(before + 1);
                steps = tick - before;
                view = view::VIEW_ADDR as u32;
                if before == 0 {
                    event = 1;
                    CAM_START.store(self.frame, std::sync::atomic::Ordering::Relaxed);
                    if self.verbose {
                        eprintln!("btm-linux: frame {} is the first with a view (tick {}, steps {}, matchEvent 1)", self.frame, tick, steps);
                    }
                }
                if ended {
                    event = 2;
                }
                r.tick = tick;
                let evs = r.src.events();
                if self.verbose && !evs.is_empty() {
                    let kinds: Vec<String> = evs.iter().map(|e| format!("{}", u16::from_le_bytes([e[0], e[1]]))).collect();
                    eprintln!("btm-linux: tick {} events: kinds {}", tick, kinds.join(","));
                    for e in evs.iter().filter(|e| matches!(u16::from_le_bytes([e[0], e[1]]), 1 | 2 | 29 | 30 | 31 | 32)) {
                        let a: Vec<u32> = (0..6).map(|k| u32::from_le_bytes(e[8 + 4 * k..12 + 4 * k].try_into().unwrap())).collect();
                        eprintln!("btm-linux:   event kind {} flags {:#x} args {:?}", u16::from_le_bytes([e[0], e[1]]), u16::from_le_bytes([e[2], e[3]]), a);
                    }
                }
                for rec in evs.iter().take(2000) {
                    let ev_tick = u32::from_le_bytes(rec[4..8].try_into().unwrap());
                    evbytes.extend_from_slice(&ev_tick.to_le_bytes());
                    evbytes.extend_from_slice(&rec[0..4]);
                    evbytes.extend_from_slice(&rec[8..32]);
                }
            }
        }
        {
            let data = self.mem.data_mut(&mut self.store);
            let in_a = SCR + 52;
            for (i, ev) in inputs.iter().take(n).enumerate() {
                for k in 0..3 {
                    let at = in_a + 12 * i + 4 * k;
                    data[at..at + 4].copy_from_slice(&ev[k].to_le_bytes());
                }
            }
            let ev_a = in_a + 12 * n;
            data[ev_a..ev_a + evbytes.len()].copy_from_slice(&evbytes);
            let nev = evbytes.len() / 32;
            let at = ev_a + evbytes.len();
            // frame, tick, steps, inputCount, inputs, eventCount, events, view, matchEvent, radarCount, radar, poseCount, poses
            let w: [i32; 13] = [self.frame as i32, tick as i32, steps as i32, n as i32, in_a as i32, nev as i32, ev_a as i32, view as i32, event, 0, at as i32, 0, at as i32];
            for (i, v) in w.iter().enumerate() {
                data[SCR + 4 * i..SCR + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        self.scroll_camera(inputs, view != 0 && event == 0);
        self.fuel()?;
        let frame = self.inst.get_typed_func::<i32, i32>(&mut self.store, "Frame")?;
        let r = frame.call(&mut self.store, SCR as i32).with_context(|| format!("frame {} trapped", self.frame))?;
        // the menus' StartMatch: the load frame, the light bars, then the first view
        if let Some(setup) = self.store.data_mut().started.take() {
            self.start_match(setup, 2)?;
        }
        Ok(r == 1)
    }

    fn rgb(&mut self) -> Vec<u8> {
        self.store.data_mut().present()
    }
}

thread_local! {
    static MEMORY: std::cell::Cell<Option<Memory>> = const { std::cell::Cell::new(None) };
}

/// The Windows virtual-key number of a key, by its SDL name (specs/presentation-interface.md, "Key codes").
fn virtual_key(name: &str) -> Option<i32> {
    let b = name.as_bytes();
    if b.len() == 1 {
        let c = b[0].to_ascii_uppercase();
        return match c {
            b'A'..=b'Z' | b'0'..=b'9' => Some(c as i32),
            b';' => Some(186),
            b'=' => Some(187),
            b',' => Some(188),
            b'-' => Some(189),
            b'.' => Some(190),
            b'/' => Some(191),
            b'`' => Some(192),
            b'[' => Some(219),
            b'\\' => Some(220),
            b']' => Some(221),
            b'\'' => Some(222),
            _ => None,
        };
    }
    if let Some(n) = name.strip_prefix('F').and_then(|s| s.parse::<i32>().ok()) {
        if (1..=12).contains(&n) {
            return Some(111 + n);
        }
    }
    Some(match name {
        "Left Shift" | "Right Shift" => 16,
        "Left Ctrl" | "Right Ctrl" => 17,
        "Left Alt" | "Right Alt" => 18,
        "Space" => 32,
        "Return" | "Keypad Enter" => 13,
        "Escape" => 27,
        "Pause" => 19,
        "PageUp" => 33,
        "PageDown" => 34,
        "End" => 35,
        "Home" => 36,
        "Left" => 37,
        "Up" => 38,
        "Right" => 39,
        "Down" => 40,
        "Insert" => 45,
        "Delete" => 46,
        "Backspace" => 8,
        "Tab" => 9,
        _ => return None,
    })
}

struct Callback(audio::Shared);

impl sdl2::audio::AudioCallback for Callback {
    type Channel = i16;
    fn callback(&mut self, out: &mut [i16]) {
        match self.0.lock() {
            Ok(mut m) => m.mix(out),
            Err(_) => out.fill(0),
        }
    }
}

fn run_window(args: &Args, mut game: Game) -> Result<()> {
    let sdl = sdl2::init().map_err(|e| anyhow!("{}", e))?;
    let video = sdl.video().map_err(|e| anyhow!("{}", e))?;
    let scale = args.scale.clamp(1, 8);
    let window = video
        .window("btm", W as u32 * scale, H as u32 * scale)
        .position_centered()
        .resizable()
        .build()?;
    let mut canvas = window.into_canvas().build()?;
    canvas.set_logical_size(W as u32, H as u32)?;
    let creator = canvas.texture_creator();
    let mut texture = creator.create_texture_streaming(sdl2::pixels::PixelFormatEnum::RGB24, W as u32, H as u32)?;
    sdl.mouse().show_cursor(false);
    video.text_input().start();

    // the sound: no device is not an error (the game is silent then)
    let _device = if args.mute {
        None
    } else {
        let shared: audio::Shared = Default::default();
        let spec = sdl2::audio::AudioSpecDesired { freq: Some(audio::RATE), channels: Some(1), samples: Some(1024) };
        match sdl.audio().and_then(|a| a.open_playback(None, &spec, |_| Callback(shared.clone()))) {
            Ok(d) => {
                d.resume();
                game.store.data_mut().mixer = Some(shared);
                Some(d)
            }
            Err(e) => {
                eprintln!("btm-linux: no sound ({})", e);
                None
            }
        }
    };

    let mut pump = sdl.event_pump().map_err(|e| anyhow!("{}", e))?;
    let frame_time = Duration::from_millis(33);
    let mut next = Instant::now();
    loop {
        use sdl2::event::Event;
        use sdl2::mouse::MouseButton;
        let mut inputs: Vec<[i32; 3]> = Vec::new();
        for ev in pump.poll_iter() {
            match ev {
                Event::Quit { .. } => return Ok(()),
                Event::MouseMotion { x, y, .. } => inputs.push([MOUSE_MOVE, x, y]),
                Event::MouseButtonDown { mouse_btn, x, y, .. } => match mouse_btn {
                    MouseButton::Left => inputs.push([LEFT_DOWN, x, y]),
                    MouseButton::Right => inputs.push([RIGHT_DOWN, x, y]),
                    _ => {}
                },
                Event::MouseButtonUp { mouse_btn, x, y, .. } => match mouse_btn {
                    MouseButton::Left => inputs.push([LEFT_UP, x, y]),
                    MouseButton::Right => inputs.push([RIGHT_UP, x, y]),
                    _ => {}
                },
                Event::KeyDown { keycode: Some(k), repeat, .. } => {
                    let name = k.name();
                    if let Some(vk) = virtual_key(&name) {
                        if !repeat {
                            inputs.push([KEY_DOWN, vk, 0]);
                        }
                        // the keys that make a character without being text
                        if matches!(vk, 8 | 9 | 13 | 27) {
                            inputs.push([CHAR, vk, 0]);
                        }
                    }
                }
                Event::KeyUp { keycode: Some(k), .. } => {
                    if let Some(vk) = virtual_key(&k.name()) {
                        inputs.push([KEY_UP, vk, 0]);
                    }
                }
                Event::TextInput { text, .. } => {
                    for c in text.chars() {
                        if (c as u32) >= 32 && (c as u32) < 256 {
                            inputs.push([CHAR, c as i32, 0]);
                        }
                    }
                }
                _ => {}
            }
        }
        if game.step(&inputs)? {
            return Ok(());
        }
        let rgb = game.rgb();
        texture.update(None, &rgb, W as usize * 3)?;
        canvas.clear();
        canvas.copy(&texture, None, None).map_err(|e| anyhow!("{}", e))?;
        canvas.present();
        next += frame_time;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
    }
}

fn run_headless(args: &Args, mut game: Game) -> Result<()> {
    let t0 = Instant::now();
    for f in 1..=args.frames {
        let inputs = args.script.get(&f).cloned().unwrap_or_default();
        let done = game.step(&inputs)?;
        for (sf, path) in &args.shots {
            if *sf == f {
                let rgb = game.rgb();
                std::fs::write(path, png::encode(W as u32, H as u32, &rgb)).with_context(|| format!("writing {}", path.display()))?;
            }
        }
        if done {
            println!("the module ended the session at frame {}", f);
            break;
        }
    }
    println!("{} frames, {} items drawn, {} ms", game.frame, game.store.data().items, t0.elapsed().as_millis());
    Ok(())
}

fn main() {
    let args = parse_args();
    // a panic inside one item of the rasteriser loses that item only (host.rs); keep the terminal quiet about it
    if !args.verbose {
        std::panic::set_hook(Box::new(|_| {}));
    }
    if !Path::new(&args.module).is_file() {
        eprintln!("btm-linux: {} is not a file (build it with linuxhost/build-module.sh, or name it with --module)", args.module.display());
        std::process::exit(2);
    }
    let res = Game::load(&args).and_then(|game| if args.headless { run_headless(&args, game) } else { run_window(&args, game) });
    if let Err(e) = res {
        eprintln!("btm-linux: {:#}", e);
        std::process::exit(1);
    }
}
