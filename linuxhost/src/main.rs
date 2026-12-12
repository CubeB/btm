//! btm-linux: a native Linux host for the presentation module.
//!
//! It loads `presentation/module.wasm`, gives it the five import groups (`host.rs`), draws what it asks for with
//! the rasteriser of `host/src` (specs/host-display.md) and shows the 640x480 frame in an SDL window, with the
//! mouse and the keys as the frame's input events and a small software mixer for the sounds.
//!
//! The game's data files are the player's own copy (`--game DIR`). No engine core plays a match yet, so the host
//! refuses `StartMatch`: the session stays at the menus.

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
mod host;
mod listing;
mod png;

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
}

fn usage() -> ! {
    eprintln!(
        "usage: btm-linux --game DIR [--module module.wasm] [--scale N] [--mute] [--seed N] [--verbose]\n\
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

struct Game {
    store: Store<Host>,
    inst: Instance,
    mem: Memory,
    frame: u32,
    refused_frames: u32,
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
        let mut game = Game { store, inst, mem, frame: 0, refused_frames: 0 };

        // PresentationLoad at the scratch base: a session that starts at the menus (an empty map name).
        {
            let data = game.mem.data_mut(&mut game.store);
            data[SCR..SCR + 400].fill(0);
            for (i, v) in [args.seed, W, H, 0, 0, 0, 0].iter().enumerate() {
                data[SCR + 4 * i..SCR + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        game.fuel()?;
        let load = game.inst.get_typed_func::<i32, i32>(&mut game.store, "Load")?;
        let r = load.call(&mut game.store, SCR as i32).context("Load trapped")?;
        if r != 0 {
            bail!("Load returned {}", r);
        }
        Ok(game)
    }

    fn fuel(&mut self) -> Result<()> {
        if let Ok(f) = self.inst.get_typed_func::<i64, ()>(&mut self.store, "__fuel_set") {
            f.call(&mut self.store, FUEL)?;
        }
        Ok(())
    }

    /// One `Frame` call with the given input events; true when the module says the session is over.
    fn step(&mut self, inputs: &[[i32; 3]]) -> Result<bool> {
        self.frame += 1;
        let n = inputs.len().min((SCRATCH - 64) / 12);
        {
            let data = self.mem.data_mut(&mut self.store);
            let in_a = SCR + 52;
            for (i, ev) in inputs.iter().take(n).enumerate() {
                for k in 0..3 {
                    let at = in_a + 12 * i + 4 * k;
                    data[at..at + 4].copy_from_slice(&ev[k].to_le_bytes());
                }
            }
            let at = in_a + 12 * n;
            // frame, tick, steps, inputCount, inputs, eventCount, events, view, matchEvent, radarCount, radar, poseCount, poses
            let w: [i32; 13] = [self.frame as i32, 0, 0, n as i32, in_a as i32, 0, at as i32, 0, 0, 0, at as i32, 0, at as i32];
            for (i, v) in w.iter().enumerate() {
                data[SCR + 4 * i..SCR + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        self.fuel()?;
        let frame = self.inst.get_typed_func::<i32, i32>(&mut self.store, "Frame")?;
        let r = frame.call(&mut self.store, SCR as i32).with_context(|| format!("frame {} trapped", self.frame))?;
        Ok(r == 1)
    }

    /// The module does not examine what `StartMatch` answers (specs/presentation-frontend.md, 4.A.6.1): after a
    /// refusal it shows the loading frames for a match that never loads. The host lets a second of them pass and
    /// then starts the session again at the menus.
    fn restart_after_refusal(&mut self, args: &Args) -> Result<()> {
        if !self.store.data().refused_match {
            return Ok(());
        }
        self.refused_frames += 1;
        if self.refused_frames < 30 {
            return Ok(());
        }
        eprintln!("btm-linux: back to the menus (a match cannot be played yet)");
        let mixer = self.store.data_mut().mixer.take();
        if let Some(m) = &mixer {
            m.lock().unwrap().voices.clear();
        }
        *self = Game::load(args)?;
        self.store.data_mut().mixer = mixer;
        Ok(())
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
        game.restart_after_refusal(args)?;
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
        game.restart_after_refusal(args)?;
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
