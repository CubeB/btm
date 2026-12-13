//! The windowed smoke check of `specs/host-window.md`, section 7.1.
//!
//!     smoke --kit DIR --made DIR [--retail DIR] [--fbdir DIR] [--out DIR] [--parts A,B,B2,C,C2,D,E,F,G] [--main-thread] [--child lost|plain]
//!
//! It runs under a virtual X server with a software adapter (see `smoke.sh`), opens the window through the slots of
//! `interfaces/host.h`, and writes `smoke X: pass` (or `smoke X: fail <first difference>`) for each part it ran.

use std::collections::HashSet;
use std::ffi::CString;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use host_window::hooks;
use host_window::input::*;
use host_window::listplayer::ListPlayer;
use host_window::slots::*;

const MADE_LISTS: [&str; 5] = [
    "wrap-polygon",
    "dither-wide",
    "polygon-side-turns-back",
    "shard-flat",
    "model-noz-unit",
];
const RETAIL_SCENARIOS: [&str; 3] = ["ui-debug-keys", "ui-scroll-groups", "load-input"];

struct Ctx {
    kit: PathBuf,
    made: PathBuf,
    retail: Option<PathBuf>,
    fbdir: Option<PathBuf>,
    out: Option<PathBuf>,
    tmp: PathBuf,
}

type Res = Result<(), String>;

// ---- helpers

fn read_xz(path: &Path) -> Result<Vec<u8>, String> {
    let f = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out = Vec::new();
    lzma_rs::xz_decompress(&mut Cursor::new(f), &mut out)
        .map_err(|e| format!("{}: {e:?}", path.display()))?;
    Ok(out)
}

fn palette_rgba(palette: &[u8], pixels: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(pixels.len() * 4);
    for &i in pixels {
        let e = &palette[i as usize * 4..i as usize * 4 + 3];
        v.extend_from_slice(&[e[0], e[1], e[2], 255]);
    }
    v
}

/// The first pixel where two RGBA images of width `w` differ.
fn first_diff(a: &[u8], b: &[u8], w: usize) -> Option<String> {
    if a.len() != b.len() {
        return Some(format!("sizes differ: {} and {} bytes", a.len(), b.len()));
    }
    (0..a.len() / 4)
        .find(|&i| a[i * 4..i * 4 + 4] != b[i * 4..i * 4 + 4])
        .map(|i| {
            format!(
                "pixel ({}, {}): got {:?}, want {:?}",
                i % w,
                i / w,
                &a[i * 4..i * 4 + 4],
                &b[i * 4..i * 4 + 4]
            )
        })
}

fn pump_for(ms: u64) {
    pump_every(ms, 2);
}

/// Call `host_pump_events(0)` every `every` ms for `ms` ms.
fn pump_every(ms: u64, every: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        host_pump_events(0);
        std::thread::sleep(Duration::from_millis(every));
    }
}

fn drain() -> Vec<HostEvent> {
    let mut v = Vec::new();
    let mut e = HostEvent::default();
    while unsafe { host_event_next(&mut e) } == 1 {
        v.push(e);
    }
    v
}

/// Pump until no event has come for `quiet` ms (at most `max` ms) and take every event that came.
fn settle(quiet: u64, max: u64) -> Vec<HostEvent> {
    let mut all: Vec<HostEvent> = std::mem::take(&mut *PENDING.lock().unwrap());
    let start = Instant::now();
    let mut last = Instant::now();
    while start.elapsed() < Duration::from_millis(max)
        && last.elapsed() < Duration::from_millis(quiet)
    {
        host_pump_events(0);
        let got = drain();
        if !got.is_empty() {
            last = Instant::now();
            all.extend(got);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    all
}

fn wait_until(ms: u64, mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        host_pump_events(0);
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

/// Run xdotool while the host goes on pumping, as a player's session would: the keymap that a typed character is made
/// from (xdotool binds a spare key for a character the layout lacks) lasts only a few milliseconds.
fn xdotool(args: &[&str]) -> Res {
    let mut child = Command::new("xdotool")
        .args(args)
        .spawn()
        .map_err(|e| format!("xdotool: {e}"))?;
    let events = &PENDING;
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) if s.success() => return Ok(()),
            Some(s) => return Err(format!("xdotool {args:?} failed: {s}")),
            None => {
                host_pump_events(0);
                let got = drain();
                if !got.is_empty() {
                    events.lock().unwrap().extend(got);
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

/// Events that came while a command ran: the next `settle` hands them over first.
static PENDING: std::sync::Mutex<Vec<HostEvent>> = std::sync::Mutex::new(Vec::new());

fn type_name(t: u32) -> &'static str {
    match t {
        EVENT_DESTROY => "DESTROY",
        EVENT_FOCUS => "FOCUS",
        EVENT_CLOSE => "CLOSE",
        EVENT_KEY_DOWN => "KEY_DOWN",
        EVENT_KEY_UP => "KEY_UP",
        EVENT_CHAR => "CHAR",
        EVENT_SYS_KEY_DOWN => "SYS_KEY_DOWN",
        EVENT_SYS_KEY_UP => "SYS_KEY_UP",
        EVENT_MOUSE_MOVE => "MOUSE_MOVE",
        EVENT_LBUTTON_DOWN => "LBUTTON_DOWN",
        EVENT_LBUTTON_UP => "LBUTTON_UP",
        EVENT_RBUTTON_DOWN => "RBUTTON_DOWN",
        EVENT_RBUTTON_UP => "RBUTTON_UP",
        EVENT_MEDIA_NOTIFY => "MEDIA_NOTIFY",
        _ => "OTHER",
    }
}

fn line(e: &HostEvent) -> String {
    format!(
        "{} {} {} {} {} {} {}",
        type_name(e.kind),
        e.a,
        e.b,
        e.x,
        e.y,
        e.buttons,
        e.time_ms
    )
}

// ---- part A: the frames

/// The first frame line of each wanted tick is compared; the list is played in order from blank targets.
fn play_and_compare(
    name: &str,
    game: &Path,
    list: &Path,
    ticks: &[i32],
    expected: &dyn Fn(i32) -> Result<(Vec<u8>, Vec<u8>), String>,
) -> Res {
    let mut p = ListPlayer::new(game, list)
        .ok_or_else(|| format!("{name}: the game directory has no palette"))?;
    let mut seen: HashSet<i32> = HashSet::new();
    let last = ticks.iter().copied().max().unwrap_or(0);
    while let Some(played) = p.play_next() {
        if ticks.contains(&played.tick) && seen.insert(played.tick) {
            let tex = hooks::read_frame_texture().ok_or("no window")?;
            let (pal, pix) = expected(played.tick)?;
            if let Some(d) = first_diff(&tex, &palette_rgba(&pal, &pix), 640) {
                return Err(format!("{name} tick {}: {d}", played.tick));
            }
            // The frame the host keeps for `host_frame_read` is the one made.
            let mut px = vec![0u8; 640 * 480];
            let mut pa = vec![0u8; 1024];
            if unsafe { host_frame_read(px.as_mut_ptr(), 640, pa.as_mut_ptr()) } != 1
                || px != played.pixels
                || pa != played.palette
            {
                return Err(format!(
                    "{name} tick {}: host_frame_read differs from the frame presented",
                    played.tick
                ));
            }
        }
        if played.tick >= last && ticks.iter().all(|t| seen.contains(t)) {
            break;
        }
    }
    match ticks.iter().find(|t| !seen.contains(t)) {
        Some(t) => Err(format!("{name}: the list has no frame of tick {t}")),
        None => Ok(()),
    }
}

/// The frame file of `docs/frame-dump.md`: its palette and pixels.
fn split_frame_file(b: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
    if b.len() != 16 + 1024 + 640 * 480 || &b[0..4] != b"BTFR" {
        return Err("not a frame file".into());
    }
    Ok((b[16..1040].to_vec(), b[1040..].to_vec()))
}

fn part_a(c: &Ctx) -> Res {
    for name in MADE_LISTS {
        let list = c
            .kit
            .join("reference/core/raster-made")
            .join(format!("{name}.txt"));
        let stored = c
            .kit
            .join("reference/rastermade/frames")
            .join(name)
            .join("20.bin.xz");
        let expected = |_tick: i32| -> Result<(Vec<u8>, Vec<u8>), String> {
            split_frame_file(&read_xz(&stored)?)
        };
        play_and_compare(name, &c.made, &list, &[20], &expected)?;
        // The frame dump of the gate host's own code, from blank targets, must say the same.
        gate_frame(&c.made, &list, 20).and_then(|g| {
            let s = split_frame_file(&read_xz(&stored)?)?;
            if g == s {
                Ok(())
            } else {
                Err(format!(
                    "{name}: the gate host's rasteriser differs from the stored frame"
                ))
            }
        })?;
    }
    if let Some(retail) = &c.retail {
        for sc in RETAIL_SCENARIOS {
            let text = std::fs::read_to_string(
                c.kit.join("reference/scenarios").join(format!("{sc}.txt")),
            )
            .map_err(|e| e.to_string())?;
            let ticks: Vec<i32> = text
                .lines()
                .find(|l| l.starts_with("frames "))
                .map(|l| {
                    l.split_whitespace()
                        .skip(1)
                        .filter_map(|t| t.parse().ok())
                        .collect()
                })
                .unwrap_or_default();
            let list = c.tmp.join(format!("{sc}.txt"));
            std::fs::write(
                &list,
                read_xz(
                    &c.kit
                        .join("reference/displaylists")
                        .join(format!("{sc}.txt.xz")),
                )?,
            )
            .map_err(|e| e.to_string())?;
            // The expected frames are the stored ones of the kit (`reference/frames/<scenario>/<tick>.bin`).
            let frames = c.kit.join("reference/frames").join(sc);
            let expected = |t: i32| {
                let f = std::fs::read(frames.join(format!("{t}.bin")))
                    .map_err(|e| format!("{sc}: frame of tick {t}: {e}"))?;
                split_frame_file(&f)
            };
            play_and_compare(sc, retail, &list, &ticks, &expected)?;
        }
    }
    Ok(())
}

/// The palette and pixels of the gate host's `frame-dump` of a list at a tick, from the rasteriser's own code.
fn gate_frame(game: &Path, list: &Path, tick: i32) -> Result<(Vec<u8>, Vec<u8>), String> {
    use btm_raster::run::{advance, make_renderer, Run};
    let r = make_renderer(game.to_str().unwrap()).ok_or("no palette in the game directory")?;
    let text: String = std::fs::read(list)
        .map_err(|e| e.to_string())?
        .iter()
        .map(|&c| c as char)
        .collect();
    let lines: Vec<&str> = text.lines().collect();
    let mut run = Run {
        r,
        pos: 0,
        done: Default::default(),
        trace: -1,
    };
    advance(&mut run, &lines, tick);
    Ok((run.r.tab.pal.to_vec(), run.r.targets["screen"].pix.clone()))
}

// ---- part B: the conversion and the scaling

fn part_b() -> Res {
    // A frame that holds every index, through a palette whose entries are all different and whose fourth byte is not 255.
    let pixels: Vec<u8> = (0..640 * 480)
        .map(|i| ((i % 640) + (i / 640) * 7) as u8)
        .collect();
    let palette: Vec<u8> = (0..256u32)
        .flat_map(|i| {
            [
                (i * 37 + 11) as u8,
                (i * 91 + 5) as u8,
                (i * 13 + 200) as u8,
                (i * 3) as u8,
            ]
        })
        .collect();
    host_window::listplayer::present(&pixels, &palette, Vec::new());
    let tex = hooks::read_frame_texture().ok_or("no window")?;
    if let Some(d) = first_diff(&tex, &palette_rgba(&palette, &pixels), 640) {
        return Err(format!("conversion: {d}"));
    }
    for f in [1usize, 3] {
        let scaled = hooks::scaled_frame(f as u32).ok_or("no window")?;
        let w = 640 * f;
        if scaled.len() != w * 480 * f * 4 {
            return Err(format!(
                "factor {f}: the target holds {} bytes",
                scaled.len()
            ));
        }
        for y in 0..480 * f {
            for x in 0..w {
                let s = (y * w + x) * 4;
                let t = ((y / f) * 640 + x / f) * 4;
                if scaled[s..s + 4] != tex[t..t + 4] {
                    return Err(format!("factor {f}: pixel ({x}, {y}) is {:?}, the texture's pixel ({}, {}) is {:?}", &scaled[s..s + 4], x / f, y / f, &tex[t..t + 4]));
                }
            }
        }
    }
    Ok(())
}

// ---- part B2: the window's surface

/// The XWD file that `Xvfb -fbdir` keeps: width, height and the pixel at each place as `0xRRGGBB`.
struct Screen {
    w: usize,
    h: usize,
    pix: Vec<u32>,
}

fn read_screen(fbdir: &Path) -> Result<Screen, String> {
    let b = std::fs::read(fbdir.join("Xvfb_screen0"))
        .map_err(|e| format!("the framebuffer file: {e}"))?;
    let word = |i: usize| -> Result<u32, String> {
        b.get(i * 4..i * 4 + 4)
            .map(|x| u32::from_be_bytes(x.try_into().unwrap()))
            .ok_or_else(|| "short XWD header".to_string())
    };
    let header = word(0)? as usize;
    let (w, h) = (word(4)? as usize, word(5)? as usize);
    let byte_order = word(7)?;
    let bpp = word(11)? as usize;
    let bpl = word(12)? as usize;
    let (rm, gm, bm) = (word(14)?, word(15)?, word(16)?);
    let ncolors = word(19)? as usize;
    let data = header + ncolors * 12;
    if bpp != 32 {
        return Err(format!("the screen has {bpp} bits a pixel, 32 are read"));
    }
    let shift = |m: u32| m.trailing_zeros();
    let mut pix = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let o = data + y * bpl + x * 4;
            let q: [u8; 4] = b.get(o..o + 4).ok_or("short XWD data")?.try_into().unwrap();
            let v = if byte_order == 0 {
                u32::from_le_bytes(q)
            } else {
                u32::from_be_bytes(q)
            };
            let (r, g, bl) = (
                (v & rm) >> shift(rm),
                (v & gm) >> shift(gm),
                (v & bm) >> shift(bm),
            );
            pix.push(r << 16 | g << 8 | bl);
        }
    }
    Ok(Screen { w, h, pix })
}

fn window_id() -> Result<String, String> {
    hooks::native_window_id()
        .map(|i| i.to_string())
        .ok_or_else(|| "the window has no X id".to_string())
}

/// Put the window at the origin with the inner size `w` by `h` and wait until the host has seen the size.
fn place_window(id: &str, w: u32, h: u32) -> Res {
    xdotool(&[
        "windowmove",
        id,
        "0",
        "0",
        "windowsize",
        id,
        &w.to_string(),
        &h.to_string(),
    ])?;
    if wait_until(5000, || hooks_inner() == Some((w, h))) {
        Ok(())
    } else {
        Err(format!(
            "the window did not take the inner size {w} by {h} (it has {:?})",
            hooks_inner()
        ))
    }
}

fn hooks_inner() -> Option<(u32, u32)> {
    host_window::winsys::inner_size()
}

fn part_b2(c: &Ctx) -> Res {
    let fbdir = c
        .fbdir
        .as_ref()
        .ok_or("no --fbdir: start the X server with -fbdir")?;
    let id = window_id()?;
    place_window(&id, 1500, 1000)?;
    let list = c.kit.join("reference/core/raster-made/wrap-polygon.txt");
    let mut p = ListPlayer::new(&c.made, &list).ok_or("no palette in the made game directory")?;
    let played = p.play_next().ok_or("the list has no frame")?;
    let want = palette_rgba(&played.palette, &played.pixels);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut last_err;
    loop {
        pump_for(100);
        last_err = check_screen(&read_screen(fbdir)?, &want).err();
        if last_err.is_none() || Instant::now() > deadline {
            break;
        }
    }
    match last_err {
        None => Ok(()),
        Some(e) => Err(e),
    }
}

fn check_screen(s: &Screen, frame_rgba: &[u8]) -> Res {
    if s.w < 1500 || s.h < 1000 {
        return Err(format!(
            "the screen is {} by {}, 2000 by 1500 is needed",
            s.w, s.h
        ));
    }
    let (f, ox, oy) = (2usize, 110usize, 20usize);
    let mut border: Option<u32> = None;
    for y in 0..1000 {
        for x in 0..1500 {
            let got = s.pix[y * s.w + x];
            let inside = x >= ox && x < ox + 640 * f && y >= oy && y < oy + 480 * f;
            if inside {
                let i = (((y - oy) / f) * 640 + (x - ox) / f) * 4;
                let want = (frame_rgba[i] as u32) << 16
                    | (frame_rgba[i + 1] as u32) << 8
                    | frame_rgba[i + 2] as u32;
                if got != want {
                    return Err(format!(
                        "screen pixel ({x}, {y}) is {got:06x}, the frame's colour is {want:06x}"
                    ));
                }
            } else {
                match border {
                    None => border = Some(got),
                    Some(b) if b != got => {
                        return Err(format!(
                            "border pixel ({x}, {y}) is {got:06x}, the border is {b:06x}"
                        ))
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

// ---- part C: the input

fn vk_of_key(name: &str) -> Option<u32> {
    if let Some(h) = name.strip_prefix("0x") {
        return u32::from_str_radix(h, 16).ok();
    }
    if let Ok(n) = name.parse::<u32>() {
        // A digit is the key of that digit, as in a scenario; a longer number is a code.
        return Some(if name.len() == 1 { 48 + n } else { n });
    }
    match name {
        "shift" => return Some(16),
        "ctrl" => return Some(17),
        "alt" => return Some(18),
        "esc" => return Some(27),
        _ => {}
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        if (1..=12).contains(&n) {
            return Some(111 + n);
        }
    }
    let mut cs = name.chars();
    match (cs.next(), cs.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() => Some(c.to_ascii_uppercase() as u32),
        _ => None,
    }
}

fn keysym(vk: u32) -> Option<String> {
    Some(match vk {
        8 => "BackSpace".into(),
        9 => "Tab".into(),
        13 => "Return".into(),
        16 => "Shift_L".into(),
        17 => "Control_L".into(),
        18 => "Alt_L".into(),
        19 => "Pause".into(),
        20 => "Caps_Lock".into(),
        27 => "Escape".into(),
        32 => "space".into(),
        33 => "Prior".into(),
        34 => "Next".into(),
        35 => "End".into(),
        36 => "Home".into(),
        37 => "Left".into(),
        38 => "Up".into(),
        39 => "Right".into(),
        40 => "Down".into(),
        45 => "Insert".into(),
        46 => "Delete".into(),
        48..=57 => ((vk as u8) as char).to_string(),
        65..=90 => ((vk as u8 + 32) as char).to_string(),
        96..=105 => format!("KP_{}", vk - 96),
        112..=123 => format!("F{}", vk - 111),
        _ => return None,
    })
}

#[derive(Debug, Clone)]
enum Step {
    Key {
        down: bool,
        vk: u32,
    },
    Char(u8),
    Move(i32, i32),
    Button {
        right: bool,
        down: bool,
        x: i32,
        y: i32,
    },
}

fn parse_input(text: &str) -> Result<Vec<Step>, String> {
    let mut lines: Vec<(u32, u32, usize, Step)> = Vec::new();
    for (n, l) in text.lines().enumerate() {
        let Some(rest) = l.strip_prefix("input ") else {
            continue;
        };
        let mut t = rest.split_whitespace();
        let when = t.next().ok_or("input line without a tick")?;
        let (tick, frame) = match when.split_once('.') {
            Some((a, b)) => (
                a.parse::<u32>().map_err(|e| e.to_string())?,
                b.parse::<u32>().map_err(|e| e.to_string())?,
            ),
            None => (when.parse::<u32>().map_err(|e| e.to_string())?, 0),
        };
        let rest: Vec<&str> = t.collect();
        let num = |s: &str| s.parse::<i32>().map_err(|e| format!("{l}: {e}"));
        let step = match rest.as_slice() {
            ["key", d @ ("down" | "up"), k] => Step::Key {
                down: *d == "down",
                vk: vk_of_key(k).ok_or(format!("{l}: unknown key"))?,
            },
            ["char", c] => {
                let code = if let Some(h) = c.strip_prefix("0x") {
                    u32::from_str_radix(h, 16).map_err(|e| e.to_string())?
                } else if c.chars().count() == 1 {
                    c.chars().next().unwrap() as u32
                } else {
                    c.parse::<u32>().map_err(|e| e.to_string())?
                };
                Step::Char(code as u8)
            }
            ["mouse", "move", x, y] => Step::Move(num(x)?, num(y)?),
            ["mouse", b @ ("left" | "right"), d @ ("down" | "up"), x, y] => Step::Button {
                right: *b == "right",
                down: *d == "down",
                x: num(x)?,
                y: num(y)?,
            },
            other => return Err(format!("{l}: not an input event ({other:?})")),
        };
        lines.push((tick, frame, n, step));
    }
    lines.sort_by_key(|(t, f, n, _)| (*t, *f, *n));
    Ok(lines.into_iter().map(|l| l.3).collect())
}

/// The window position that the frame position `(x, y)` is sent as (`f` 2, offset (110, 20)).
fn window_pos(x: i32, y: i32) -> (i32, i32) {
    (110 + 2 * x + 1, 20 + 2 * y + 1)
}

fn send(step: &Step) -> Res {
    match step {
        Step::Key { down, vk } => {
            let sym = keysym(*vk).ok_or(format!("no key sends the code {vk}"))?;
            xdotool(&[if *down { "keydown" } else { "keyup" }, &sym])
        }
        Step::Char(c) => xdotool(&["type", "--delay", "0", "--", &(*c as char).to_string()]),
        Step::Move(x, y) => {
            let (px, py) = window_pos(*x, *y);
            xdotool(&["mousemove", &px.to_string(), &py.to_string()])
        }
        Step::Button { right, down, x, y } => {
            let (px, py) = window_pos(*x, *y);
            xdotool(&[
                "mousemove",
                &px.to_string(),
                &py.to_string(),
                if *down { "mousedown" } else { "mouseup" },
                if *right { "3" } else { "1" },
            ])
        }
    }
}

/// What the script says the events are, in the three groups: mouse, named keys, characters.
struct Expected {
    mouse: Vec<(u32, i32, i32, u32)>,
    keys: Vec<(u32, u32)>,
    chars: Vec<u32>,
    named: HashSet<u32>,
}

fn expected_events(steps: &[Step]) -> Expected {
    let named: HashSet<u32> = steps
        .iter()
        .filter_map(|s| {
            if let Step::Key { vk, .. } = s {
                Some(*vk)
            } else {
                None
            }
        })
        .collect();
    let mut e = Expected {
        mouse: Vec::new(),
        keys: Vec::new(),
        chars: Vec::new(),
        named,
    };
    let (mut shift, mut ctrl, mut alt) = (false, false, false);
    let (mut left, mut right) = (false, false);
    let mods = |shift: bool, ctrl: bool| {
        (if shift { BUTTON_SHIFT } else { 0 }) | (if ctrl { BUTTON_CONTROL } else { 0 })
    };
    let mut pointer: Option<(i32, i32)> = None;
    for s in steps {
        match s {
            Step::Key { down, vk } => {
                let before = alt;
                match vk {
                    16 => shift = *down,
                    17 => ctrl = *down,
                    18 => alt = *down,
                    _ => {}
                }
                let sys = if *down {
                    alt || *vk == 121
                } else {
                    before || *vk == 121
                };
                let kind = match (down, sys) {
                    (true, false) => EVENT_KEY_DOWN,
                    (true, true) => EVENT_SYS_KEY_DOWN,
                    (false, false) => EVENT_KEY_UP,
                    (false, true) => EVENT_SYS_KEY_UP,
                };
                e.keys.push((kind, *vk));
            }
            Step::Char(c) => e.chars.push(*c as u32),
            Step::Move(x, y) => {
                // A move to the place the pointer is at makes no event on the X server.
                if pointer != Some((*x, *y)) {
                    let b =
                        (left as u32) | (if right { BUTTON_RIGHT } else { 0 }) | mods(shift, ctrl);
                    e.mouse.push((EVENT_MOUSE_MOVE, *x, *y, b));
                }
                pointer = Some((*x, *y));
            }
            Step::Button {
                right: r,
                down,
                x,
                y,
            } => {
                if pointer != Some((*x, *y)) {
                    let b =
                        (left as u32) | (if right { BUTTON_RIGHT } else { 0 }) | mods(shift, ctrl);
                    e.mouse.push((EVENT_MOUSE_MOVE, *x, *y, b));
                }
                pointer = Some((*x, *y));
                if *r {
                    right = *down;
                } else {
                    left = *down;
                }
                let kind = match (r, down) {
                    (false, true) => EVENT_LBUTTON_DOWN,
                    (false, false) => EVENT_LBUTTON_UP,
                    (true, true) => EVENT_RBUTTON_DOWN,
                    (true, false) => EVENT_RBUTTON_UP,
                };
                let b = (left as u32) | (if right { BUTTON_RIGHT } else { 0 }) | mods(shift, ctrl);
                e.mouse.push((kind, *x, *y, b));
            }
        }
    }
    e.mouse = collapse_moves(e.mouse);
    e
}

/// A run of `MOUSE_MOVE` events is collapsed to its last.
fn collapse_moves(v: Vec<(u32, i32, i32, u32)>) -> Vec<(u32, i32, i32, u32)> {
    let mut out: Vec<(u32, i32, i32, u32)> = Vec::new();
    for e in v {
        if e.0 == EVENT_MOUSE_MOVE && out.last().map(|l| l.0 == EVENT_MOUSE_MOVE).unwrap_or(false) {
            *out.last_mut().unwrap() = e;
        } else {
            out.push(e);
        }
    }
    out
}

/// The same three groups taken from the events the host gave.
fn actual_events(events: &[HostEvent], named: &HashSet<u32>) -> Expected {
    let mut a = Expected {
        mouse: Vec::new(),
        keys: Vec::new(),
        chars: Vec::new(),
        named: named.clone(),
    };
    let mut down: HashSet<u32> = HashSet::new();
    for e in events {
        match e.kind {
            EVENT_MOUSE_MOVE | EVENT_LBUTTON_DOWN | EVENT_LBUTTON_UP | EVENT_RBUTTON_DOWN
            | EVENT_RBUTTON_UP => {
                a.mouse.push((e.kind, e.x, e.y, e.buttons));
            }
            EVENT_KEY_DOWN | EVENT_SYS_KEY_DOWN if named.contains(&e.a) => {
                // A key that repeats a key already down, with no up between, is dropped.
                if down.insert(e.a) {
                    a.keys.push((e.kind, e.a));
                }
            }
            EVENT_KEY_UP | EVENT_SYS_KEY_UP if named.contains(&e.a) => {
                down.remove(&e.a);
                a.keys.push((e.kind, e.a));
            }
            EVENT_CHAR if down.is_empty() => {
                a.chars.push(e.a);
            }
            _ => {}
        }
    }
    a.mouse = collapse_moves(a.mouse);
    a
}

fn compare_groups(want: &Expected, got: &Expected) -> Res {
    if want.mouse != got.mouse {
        let n = (0..want.mouse.len().max(got.mouse.len()))
            .find(|&i| want.mouse.get(i) != got.mouse.get(i))
            .unwrap();
        return Err(format!(
            "mouse event {n}: got {:?}, the script says {:?}",
            got.mouse.get(n),
            want.mouse.get(n)
        ));
    }
    if want.keys != got.keys {
        let n = (0..want.keys.len().max(got.keys.len()))
            .find(|&i| want.keys.get(i) != got.keys.get(i))
            .unwrap();
        return Err(format!(
            "key event {n}: got {:?}, the script says {:?}",
            got.keys.get(n),
            want.keys.get(n)
        ));
    }
    if want.chars != got.chars {
        let n = (0..want.chars.len().max(got.chars.len()))
            .find(|&i| want.chars.get(i) != got.chars.get(i))
            .unwrap();
        return Err(format!(
            "character {n}: got {:?}, the script says {:?}",
            got.chars.get(n),
            want.chars.get(n)
        ));
    }
    Ok(())
}

fn part_c(c: &Ctx) -> Res {
    let id = window_id()?;
    place_window(&id, 1500, 1000)?;
    xdotool(&["windowfocus", &id])?;
    if !wait_until(3000, || host_window_has_focus() == 1) {
        return Err("the window did not get the keyboard focus".into());
    }
    let mut log = String::new();
    for sc in RETAIL_SCENARIOS {
        let text =
            std::fs::read_to_string(c.kit.join("reference/scenarios").join(format!("{sc}.txt")))
                .map_err(|e| e.to_string())?;
        let steps = parse_input(&text)?;
        let _ = settle(30, 300);
        let mut events = Vec::new();
        for s in &steps {
            send(s)?;
            events.extend(settle(15, 400));
        }
        events.extend(settle(40, 400));
        for e in &events {
            log.push_str(&format!("{sc} {}\n", line(e)));
        }
        let want = expected_events(&steps);
        let got = actual_events(&events, &want.named);
        compare_groups(&want, &got).map_err(|e| format!("{sc}: {e}"))?;
        // A button the script left down would carry into the next script.
        xdotool(&["mouseup", "1"])?;
        xdotool(&["mouseup", "3"])?;
        for k in ["Shift_L", "Control_L", "Alt_L"] {
            xdotool(&["keyup", k])?;
        }
    }
    if let Some(out) = &c.out {
        let _ = std::fs::write(out.join("events-C.txt"), log);
    }
    Ok(())
}

// ---- part C2: other sizes and keys

type Size = (u32, u32);
type Point4 = (i32, i32, i32, i32);

fn part_c2(c: &Ctx) -> Res {
    let id = window_id()?;
    xdotool(&["windowfocus", &id])?;
    let sizes: [(Size, [Point4; 3]); 4] = [
        (
            (640, 480),
            [(0, 0, 0, 0), (639, 479, 639, 479), (320, 240, 320, 240)],
        ),
        (
            (1000, 1000),
            [(100, 100, 0, 0), (500, 500, 320, 240), (999, 999, 639, 479)],
        ),
        (
            (1501, 1001),
            [(109, 19, 0, 0), (111, 21, 0, 0), (1500, 1000, 639, 479)],
        ),
        (
            (1921, 1441),
            [(0, 0, 0, 0), (1000, 700, 333, 233), (1920, 1440, 639, 479)],
        ),
    ];
    let mut log = String::new();
    for (n, ((w, h), points)) in sizes.iter().enumerate() {
        place_window(&id, *w, *h)?;
        let _ = settle(30, 300);
        if n == 0 {
            c2_keys(&mut log)?;
        }
        for &(px, py, ex, ey) in points {
            let _ = settle(15, 200);
            xdotool(&["mousemove", &px.to_string(), &py.to_string()])?;
            let mut events = settle(25, 500);
            if !events.iter().any(|e| e.kind == EVENT_MOUSE_MOVE) {
                // A slow machine: the move has not come yet.
                events.extend(settle(25, 2000));
            }
            for e in &events {
                log.push_str(&format!("{w}x{h} {}\n", line(e)));
            }
            let moves: Vec<&HostEvent> = events
                .iter()
                .filter(|e| e.kind == EVENT_MOUSE_MOVE)
                .collect();
            match moves.last() {
                Some(m) if (m.x, m.y) == (ex, ey) => {}
                other => return Err(format!("size {w} by {h}, pointer ({px}, {py}): got {:?}, want a MOUSE_MOVE at ({ex}, {ey})", other.map(|m| (m.x, m.y)))),
            }
        }
    }
    if let Some(out) = &c.out {
        let _ = std::fs::write(out.join("events-C2.txt"), log);
    }
    Ok(())
}

fn c2_keys(log: &mut String) -> Res {
    let _ = settle(30, 300);
    let mut events = Vec::new();
    for k in ["Escape", "space", "Return", "bracketleft", "F10"] {
        xdotool(&["key", k])?;
        events.extend(settle(15, 300));
    }
    let named: HashSet<u32> = [27, 32, 13, 219, 121].into_iter().collect();
    let got = actual_events(&events, &named);
    let want: Vec<(u32, u32)> = vec![
        (EVENT_KEY_DOWN, 27),
        (EVENT_KEY_UP, 27),
        (EVENT_KEY_DOWN, 32),
        (EVENT_KEY_UP, 32),
        (EVENT_KEY_DOWN, 13),
        (EVENT_KEY_UP, 13),
        (EVENT_KEY_DOWN, 219),
        (EVENT_KEY_UP, 219),
        (EVENT_SYS_KEY_DOWN, 121),
        (EVENT_SYS_KEY_UP, 121),
    ];
    for e in &events {
        log.push_str(&format!("keys {}\n", line(e)));
    }
    if got.keys != want {
        return Err(format!("keys: got {:?}, want {:?}", got.keys, want));
    }
    // The text of a key that makes the character é: a CHAR 233 and no key event.
    xdotool(&["type", "--", "é"])?;
    let typed = settle(30, 500);
    for e in &typed {
        log.push_str(&format!("type {}\n", line(e)));
    }
    if let Some(e) = typed.iter().find(|e| {
        matches!(
            e.kind,
            EVENT_KEY_DOWN | EVENT_KEY_UP | EVENT_SYS_KEY_DOWN | EVENT_SYS_KEY_UP
        )
    }) {
        return Err(format!("a key event for é: {}", line(e)));
    }
    let chars: Vec<u32> = typed
        .iter()
        .filter(|e| e.kind == EVENT_CHAR)
        .map(|e| e.a)
        .collect();
    if chars != vec![0xE9] {
        return Err(format!(
            "é made the characters {chars:?}, want [233]; events: {:?}",
            typed.iter().map(line).collect::<Vec<_>>()
        ));
    }
    Ok(())
}

// ---- an extra part, `--parts cursor`: the cursor line is drawn over the picture shown only

fn part_cursor(c: &Ctx) -> Res {
    let fbdir = c.fbdir.as_ref().ok_or("no --fbdir")?;
    let id = window_id()?;
    place_window(&id, 1500, 1000)?;
    let list = c.tmp.join("cursor.txt");
    std::fs::write(&list, "bt-display 1.2\nframe 1 20 20 0\nclear screen 0 0 640 480 3\ncursor textures/madetex.gaf:madeanim 100 80\n").map_err(|e| e.to_string())?;
    let mut p = ListPlayer::new(&c.made, &list).ok_or("no palette in the made game directory")?;
    let played = p.play_next().ok_or("no frame")?;
    pump_for(300);
    // The texture, `host_frame_read` and the frame have no cursor in them.
    let tex = hooks::read_frame_texture().ok_or("no window")?;
    if let Some(d) = first_diff(&tex, &palette_rgba(&played.palette, &played.pixels), 640) {
        return Err(format!("the frame texture has the cursor in it: {d}"));
    }
    // The cursor is one frame of the entry, drawn as a sprite with its origin at the line's position.
    let mut r = btm_raster::run::make_renderer(c.made.to_str().unwrap()).ok_or("no palette")?;
    let mut counts = host_window::cursor::FrameCounts::default();
    let candidates: Vec<Vec<(i32, i32, u8)>> = (0..3)
        .map(|k| {
            host_window::cursor::cursor_pixels(
                &mut r,
                &mut counts,
                "textures/madetex.gaf:madeanim",
                100,
                80,
                k * 33,
            )
        })
        .collect();
    if candidates.iter().any(|v| v.is_empty()) {
        return Err("a frame of the cursor entry drew nothing".into());
    }
    let screen = read_screen(fbdir)?;
    let mut shown = [false; 3];
    for (k, cand) in candidates.iter().enumerate() {
        let mut want = palette_rgba(&played.palette, &played.pixels);
        for &(x, y, i) in cand {
            let e = &played.palette[i as usize * 4..i as usize * 4 + 3];
            want[(y as usize * 640 + x as usize) * 4..][..3].copy_from_slice(e);
        }
        shown[k] = (0..480usize).all(|y| {
            (0..640usize).all(|x| {
                let w = &want[(y * 640 + x) * 4..][..3];
                let g = screen.pix[(20 + 2 * y) * screen.w + 110 + 2 * x];
                let g1 = screen.pix[(20 + 2 * y + 1) * screen.w + 110 + 2 * x + 1];
                let v = (w[0] as u32) << 16 | (w[1] as u32) << 8 | w[2] as u32;
                g == v && g1 == v
            })
        });
    }
    if shown.iter().any(|&b| b) {
        Ok(())
    } else {
        Err("the screen shows none of the three frames of the cursor over the frame".into())
    }
}

// ---- an extra part, `--parts window` (it closes the window, so it goes last): the window slots

fn xdotool_output(args: &[&str]) -> Result<String, String> {
    let o = Command::new("xdotool")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn pointer_location() -> Result<(i32, i32), String> {
    let out = xdotool_output(&["getmouselocation"])?;
    let get = |key: &str| {
        out.split_whitespace()
            .find_map(|w| w.strip_prefix(key))
            .and_then(|v| v.parse::<i32>().ok())
    };
    get("x:")
        .zip(get("y:"))
        .ok_or_else(|| format!("no pointer location in {out:?}"))
}

fn part_window(c: &Ctx) -> Res {
    let id = window_id()?;
    place_window(&id, 1500, 1000)?;
    xdotool(&["windowfocus", &id])?;
    if !wait_until(3000, || host_window_has_focus() == 1) {
        return Err("no keyboard focus".into());
    }
    let _ = settle(30, 300);
    // A second open while the window is open returns the same value and changes nothing.
    let title = CString::new("again").unwrap();
    let again = unsafe { host_window_open(title.as_ptr(), 640, 480, 0) };
    if again.is_null() || hooks::native_window_id().map(|i| i.to_string()).as_deref() != Some(&id) {
        return Err("a second host_window_open changed the window".into());
    }
    // The pointer is confined to the window while it has the focus.
    xdotool(&["mousemove", "1900", "1400"])?;
    let (px, py) = pointer_location()?;
    if px >= 1500 || py >= 1000 {
        return Err(format!("the pointer left the window: ({px}, {py})"));
    }
    if host_window::log_lines()
        .iter()
        .any(|l| l.contains("cannot be confined"))
    {
        return Err("the confinement was refused".into());
    }
    // host_cursor_set moves the pointer to the centre of the pixel and reports no move.
    let _ = settle(30, 300);
    host_cursor_set(100, 50);
    let events = settle(60, 500);
    if events.iter().any(|e| e.kind == EVENT_MOUSE_MOVE) {
        return Err("host_cursor_set queued a MOUSE_MOVE".into());
    }
    let (mut x, mut y) = (0, 0);
    unsafe { host_cursor_get(&mut x, &mut y) };
    if (x, y) != (100, 50) {
        return Err(format!(
            "host_cursor_get gives ({x}, {y}) after host_cursor_set(100, 50)"
        ));
    }
    let (px, py) = pointer_location()?;
    if (px, py) != (311, 121) {
        return Err(format!(
            "the pointer is at ({px}, {py}), the centre of frame pixel (100, 50) is (311, 121)"
        ));
    }
    // A wait ends when another thread queues an event.
    let t0 = Instant::now();
    let poster = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(150));
        host_window_post(0x4321);
    });
    let r = host_pump_events(1);
    let waited = t0.elapsed();
    poster.join().unwrap();
    let got = drain();
    if r != 1
        || !got.iter().any(|e| e.kind == 0x4321)
        || waited < Duration::from_millis(100)
        || waited > Duration::from_secs(2)
    {
        return Err(format!(
            "host_pump_events(1) returned {r} after {waited:?} with events {:?}",
            got.iter().map(line).collect::<Vec<_>>()
        ));
    }
    // host_post_quit makes the next pump return 0, and only that one.
    host_post_quit();
    if host_pump_events(1) != 0 || host_pump_events(0) != 1 {
        return Err("host_post_quit".into());
    }
    // A wait with an event already queued does not wait: twenty such pumps take far less than the 5 ms a wait would cost each.
    let t0 = Instant::now();
    for _ in 0..20 {
        host_window_post(0x4322);
        if host_pump_events(1) != 1 {
            return Err("host_pump_events with a queued event".into());
        }
    }
    let spent = t0.elapsed();
    let _ = drain();
    if spent > Duration::from_millis(60) {
        return Err(format!("twenty pumps with a queued event took {spent:?}"));
    }
    // SIGTERM is the player's close request: CLOSE is queued and the window stays open.
    unsafe { libc_kill_self() };
    let ev = settle(30, 500);
    if !ev.iter().any(|e| e.kind == EVENT_CLOSE) || !host_window::winsys::has_window() {
        return Err("SIGTERM did not queue CLOSE, or closed the window".into());
    }
    // The palette and the frame redraw without a new frame: a palette change shows within 100 ms.
    let list = c.kit.join("reference/core/raster-made/wrap-polygon.txt");
    let mut p = ListPlayer::new(&c.made, &list).ok_or("no palette")?;
    let played = p.play_next().ok_or("no frame")?;
    let mut pal = played.palette.clone();
    for e in pal.chunks_mut(4) {
        e.swap(0, 2);
    }
    unsafe { host_palette_create(pal.as_ptr()) };
    pump_for(150);
    let tex = hooks::read_frame_texture().ok_or("no window")?;
    if let Some(d) = first_diff(&tex, &palette_rgba(&pal, &played.pixels), 640) {
        return Err(format!("the palette change was not shown: {d}"));
    }
    // host_window_close queues DESTROY; the slots go on working with no window, and a new window can be opened.
    host_window_close();
    let ev = drain();
    if !ev.iter().any(|e| e.kind == EVENT_DESTROY) || host_window::winsys::has_window() {
        return Err("host_window_close".into());
    }
    if host_pump_events(1) != 1 || unsafe { host_palette_create(pal.as_ptr()) } != 1 {
        return Err("a pump or a palette with no window".into());
    }
    // The focus and the held keys do not outlast the window (section 4.6, "Focus").
    if host_window_has_focus() != 0 {
        return Err("the focus is still set after the window was closed".into());
    }
    let _ = drain();
    let again = unsafe { host_window_open(title.as_ptr(), 640, 480, 0) };
    if again.is_null() || !host_window::winsys::has_window() {
        return Err("a window did not open after a close".into());
    }
    pump_for(200);
    host_window::listplayer::present(&played.pixels, &played.palette, Vec::new());
    let tex = hooks::read_frame_texture().ok_or("no window")?;
    match first_diff(&tex, &palette_rgba(&played.palette, &played.pixels), 640) {
        Some(d) => Err(format!("the new window shows another frame: {d}")),
        None => Ok(()),
    }
}

unsafe fn libc_kill_self() {
    extern "C" {
        fn getpid() -> i32;
        fn kill(pid: i32, sig: i32) -> i32;
    }
    kill(getpid(), 15);
}

// ---- part D: the music

/// A failure of a part D step: a bound in milliseconds (the step is repeated once) or anything else.
struct Fail {
    bound: bool,
    msg: String,
}

fn hard(msg: impl Into<String>) -> Fail {
    Fail {
        bound: false,
        msg: msg.into(),
    }
}

fn bound(msg: impl Into<String>) -> Fail {
    Fail {
        bound: true,
        msg: msg.into(),
    }
}

/// Call a slot and fail (with a bound, which a step repeats once) when it took 50 ms or more.
fn timed<T>(what: &str, f: impl FnOnce() -> T) -> Result<T, Fail> {
    let t = Instant::now();
    let v = f();
    if t.elapsed() >= Duration::from_millis(50) {
        return Err(bound(format!("{what} took {:?}", t.elapsed())));
    }
    Ok(v)
}

/// `n` silent MPEG frames: 417 bytes each, the header `FF FB 90 00` and zeros (MPEG 1 layer III, 44100 Hz, 128 kbit/s, stereo).
fn silent_frames(n: usize) -> Vec<u8> {
    let mut f = vec![0xFF, 0xFB, 0x90, 0x00];
    f.resize(417, 0);
    f.iter().cycle().take(417 * n).copied().collect()
}

/// The reads after a notice, each a slot call of at most 50 ms: `host_music_playing`, `host_music_current_track`, `host_music_position`.
fn reads3() -> Result<(i32, i32, i32), Fail> {
    let playing = timed("host_music_playing", || host_music_playing())?;
    let trk = timed("host_music_current_track", || host_music_current_track())?;
    let pos = timed("host_music_position", || host_music_position())?;
    Ok((playing, trk, pos))
}

/// The notice of a play arrives once: no other `HOST_EVENT_MEDIA_NOTIFY` is queued after it was taken, at once or while the
/// check looks again 300 ms later (a duplicate that the host queues a little after the first is seen as well).
fn no_second_notice() -> Result<(), Fail> {
    for look in 0..2 {
        if look == 1 {
            std::thread::sleep(Duration::from_millis(300));
        }
        if drain().iter().any(|e| e.kind == EVENT_MEDIA_NOTIFY) {
            return Err(hard("the notice came a second time"));
        }
    }
    Ok(())
}

/// The rounds of a play, until its notice is taken: each reads `host_music_playing`, `host_music_position` and
/// `host_music_current_track` (in the first round, after them, a mixer call that must not wait), calls `check` with the three,
/// and takes the events. The notice must be taken between `min_ms` and `max_ms` after `call`; its time is returned.
fn play_rounds(
    call: Instant,
    min_ms: i64,
    max_ms: i64,
    mut check: impl FnMut(i32, i32, i32) -> Result<(), Fail>,
) -> Result<i64, Fail> {
    let mut zero_since: Option<Instant> = None;
    let mut round = 0;
    loop {
        let playing = timed("host_music_playing", || host_music_playing())?;
        let pos = timed("host_music_position", || host_music_position())?;
        let trk = timed("host_music_current_track", || host_music_current_track())?;
        if round == 0 {
            timed("host_mixer_set", || {
                host_mixer_set(MIXER_CD, 0, 0xFFFF_FFFF)
            })?;
            if playing != 1 {
                return Err(hard(format!(
                    "host_music_playing reads {playing} in the first round"
                )));
            }
        }
        if playing != 0 && playing != 1 {
            return Err(hard(format!("host_music_playing reads {playing}")));
        }
        check(playing, pos, trk)?;
        let notices: Vec<HostEvent> = drain()
            .into_iter()
            .filter(|e| e.kind == EVENT_MEDIA_NOTIFY)
            .collect();
        let at = call.elapsed().as_millis() as i64;
        if notices.len() > 1 {
            return Err(hard("the notice came twice"));
        }
        if let Some(n) = notices.first() {
            if (n.a, n.b) != (1, 0) {
                return Err(hard(format!("the notice has a {} and b {}", n.a, n.b)));
            }
            if at < min_ms || at > max_ms {
                return Err(bound(format!("the notice was taken {at} ms after the call, the bound is {min_ms} to {max_ms}")));
            }
            return Ok(at);
        }
        if playing == 0 {
            match zero_since {
                None => zero_since = Some(Instant::now()),
                Some(t) if t.elapsed() > Duration::from_millis(50) => {
                    return Err(bound("no notice was taken within 50 ms of the first read of 0 of host_music_playing"));
                }
                _ => {}
            }
        } else if zero_since.is_some() {
            return Err(hard("host_music_playing reads 1 after it read 0"));
        }
        if at > max_ms + 500 {
            return Err(bound(format!(
                "no notice {at} ms after the call, the bound is {max_ms}"
            )));
        }
        std::thread::sleep(Duration::from_millis(5));
        round += 1;
    }
}

fn music_step2(start2: i32, end: i32) -> Result<(), Fail> {
    let call = Instant::now();
    if timed("host_music_play_tracks", || host_music_play_tracks(1, 0))? != 1 {
        return Err(hard("host_music_play_tracks(1, 0) did not return 1"));
    }
    let (mut last_trk, mut last_pos) = (1, i32::MIN);
    play_rounds(call, 700, 1500, |_, pos, trk| {
        if trk != 1 && trk != 2 {
            return Err(hard(format!("the track reads {trk}")));
        }
        if trk < last_trk {
            return Err(hard(format!(
                "the track went back from {last_trk} to {trk}"
            )));
        }
        if pos < last_pos {
            return Err(hard(format!(
                "the position went back from {last_pos} to {pos}"
            )));
        }
        if trk == 2 && pos < start2 - 150 {
            return Err(bound(format!("track 2 with the position {pos}")));
        }
        if trk == 1 && pos > start2 + 150 {
            return Err(bound(format!("track 1 with the position {pos}")));
        }
        (last_trk, last_pos) = (trk, pos);
        Ok(())
    })?;
    let (playing, trk, pos) = reads3()?;
    if playing != 0 || trk != 2 || (pos - end).abs() > 1 {
        return Err(hard(format!(
            "after the notice: playing {playing}, track {trk}, position {pos}, the end is {end}"
        )));
    }
    no_second_notice()
}

fn music_step3(end: i32) -> Result<(), Fail> {
    let one = |what: &str, v: i32| {
        if v == 1 {
            Ok(())
        } else {
            Err(hard(format!("{what} returned {v}")))
        }
    };
    one(
        "host_music_play_range(100, 400)",
        timed("host_music_play_range", || host_music_play_range(100, 400))?,
    )?;
    std::thread::sleep(Duration::from_millis(100));
    one(
        "host_music_pause",
        timed("host_music_pause", || host_music_pause())?,
    )?;
    let (playing, trk, p) = reads3()?;
    if playing == 0 && !(100..=399).contains(&p) {
        return Err(bound(format!("the pause left the position {p}")));
    }
    if playing != 0 || trk != 1 {
        return Err(hard(format!(
            "after the pause: playing {playing}, track {trk}"
        )));
    }
    std::thread::sleep(Duration::from_millis(100));
    let (playing2, _, p2) = reads3()?;
    if (p2, playing2) != (p, 0) {
        return Err(hard(format!(
            "100 ms after the pause: position {p2} (it was {p}), playing {playing2}"
        )));
    }
    let call = Instant::now();
    one(
        "host_music_play_range(p, 400)",
        timed("host_music_play_range", || host_music_play_range(p, 400))?,
    )?;
    let (mut first, mut last_pos) = (true, p);
    play_rounds(
        call,
        (400 - p - 100) as i64,
        (400 - p + 500) as i64,
        |_, pos, _| {
            if pos < last_pos {
                return Err(hard(format!("the position {pos} is below {last_pos}")));
            }
            if first && pos > p + 100 {
                return Err(bound(format!(
                    "the first position {pos} is more than 100 ms from {p}"
                )));
            }
            (first, last_pos) = (false, pos);
            Ok(())
        },
    )?;
    let (_, trk, pos) = reads3()?;
    if trk != 1 || (pos - 400).abs() > 1 {
        return Err(hard(format!(
            "after the notice of the range to 400: track {trk}, position {pos}"
        )));
    }
    no_second_notice()?;
    let call = Instant::now();
    one(
        "host_music_play_range(600, -1)",
        timed("host_music_play_range", || host_music_play_range(600, -1))?,
    )?;
    let (_, trk, pos) = reads3()?;
    if trk != 2 || !(600..=700).contains(&pos) {
        return Err(bound(format!(
            "at once after the play from 600: track {trk}, position {pos}"
        )));
    }
    let mut last_pos = pos;
    play_rounds(call, 83, 1000, |_, pos, _| {
        if pos < last_pos {
            return Err(hard(format!("the position {pos} is below {last_pos}")));
        }
        last_pos = pos;
        Ok(())
    })?;
    let (_, _, pos) = reads3()?;
    if (pos - end).abs() > 1 {
        return Err(hard(format!(
            "the play from 600 ended at {pos}, the end is {end}"
        )));
    }
    no_second_notice()
}

/// A step whose only failure is a bound is run once more after the queued events are taken.
fn repeated(step: impl Fn() -> Result<(), Fail>, name: &str) -> Res {
    match step() {
        Err(f) if f.bound => {
            let _ = host_music_stop();
            let _ = drain();
            step().map_err(|f| format!("{name}: {}", f.msg))
        }
        Err(f) => Err(format!("{name}: {}", f.msg)),
        Ok(()) => Ok(()),
    }
}

fn part_d(c: &Ctx) -> Res {
    let dir = c.tmp.join("music-game");
    std::fs::create_dir_all(dir.join("music")).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("music/0.mp3"), silent_frames(20)).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("music/1.mp3"), silent_frames(10)).map_err(|e| e.to_string())?;
    host_window::requests::set_game_dir(&dir);
    let r = part_d_steps();
    host_music_close();
    host_window::requests::set_game_dir(&c.made);
    r
}

fn part_d_steps() -> Res {
    let _ = drain();
    let slot = |f: Fail| format!("1: {}", f.msg);
    // 1.
    let n = timed("host_music_track_count", || host_music_track_count()).map_err(slot)?;
    if n != -1 {
        return Err(format!("1: host_music_track_count before open is {n}"));
    }
    if timed("host_music_open", || host_music_open()).map_err(slot)? != 1 {
        return Err("1: host_music_open did not return 1".into());
    }
    let n = timed("host_music_track_count", || host_music_track_count()).map_err(slot)?;
    let (l1, l2) = (
        timed("host_music_track_length", || host_music_track_length(1)).map_err(slot)?,
        timed("host_music_track_length", || host_music_track_length(2)).map_err(slot)?,
    );
    let (s1, s2, s3) = (
        timed("host_music_track_start", || host_music_track_start(1)).map_err(slot)?,
        timed("host_music_track_start", || host_music_track_start(2)).map_err(slot)?,
        timed("host_music_track_start", || host_music_track_start(3)).map_err(slot)?,
    );
    if n != 2
        || ![522, 523].contains(&l1)
        || ![261, 262].contains(&l2)
        || (s1, s2, s3) != (0, l1, l1 + l2)
    {
        return Err(format!(
            "1: count {n}, lengths {l1} and {l2}, starts {s1}, {s2} and {s3}"
        ));
    }
    let (a1, a2) = (
        timed("host_music_track_is_audio", || host_music_track_is_audio(1)).map_err(slot)?,
        timed("host_music_track_is_audio", || host_music_track_is_audio(2)).map_err(slot)?,
    );
    if a1 != 1 || a2 != 1 {
        return Err("1: host_music_track_is_audio".into());
    }
    let end = s3;
    repeated(|| music_step2(s2, end), "2")?;
    repeated(|| music_step3(end), "3")?;
    let tail = |f: Fail| format!("3: {}", f.msg);
    if timed("host_music_stop", || host_music_stop()).map_err(tail)? != 1 {
        return Err("3: host_music_stop did not return 1".into());
    }
    let (trk, pos) = (
        timed("host_music_current_track", || host_music_current_track()).map_err(tail)?,
        timed("host_music_position", || host_music_position()).map_err(tail)?,
    );
    if trk != -1 || pos != -1 {
        return Err("3: after host_music_stop the track and the position are not -1".into());
    }
    timed("host_music_close", || host_music_close()).map_err(tail)?;
    if timed("host_music_playing", || host_music_playing()).map_err(tail)? != -1 {
        return Err("3: host_music_playing after host_music_close is not -1".into());
    }
    Ok(())
}

// ---- part E: the pump from a second thread

const EVENT_PALETTE_QUERY: u32 = 0x30f;

/// Run `xdotool` with no pump of the host's (the thread that opened the window pumps nothing in part E).
fn xdotool_quiet(args: &[&str]) -> Res {
    match Command::new("xdotool").args(args).status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("xdotool {args:?} failed: {s}")),
        Err(e) => Err(format!("xdotool: {e}")),
    }
}

/// The processor time of the calling thread, in milliseconds.
fn thread_cpu_ms() -> f64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    ts.tv_sec as f64 * 1000.0 + ts.tv_nsec as f64 / 1e6
}

/// What a call of `host_pump_events(1)` on a thread of its own did: its value, its processor time, when it returned.
type Waited = std::thread::JoinHandle<(i32, f64, Instant)>;

fn spawn_waiter() -> Waited {
    std::thread::spawn(|| {
        let c0 = thread_cpu_ms();
        let r = host_pump_events(1);
        (r, thread_cpu_ms() - c0, Instant::now())
    })
}

/// Join the waiter, which must return within 250 ms of `acted`, with a value of `want`, and not by much processor time.
fn finish_wait(case: &str, t: Waited, acted: Instant, want: i32) -> Res {
    let end = acted + Duration::from_secs(2);
    while !t.is_finished() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(2));
    }
    if !t.is_finished() {
        host_post_quit();
        return Err(format!(
            "case {case}: the call of the second thread did not return within 2 s of the action"
        ));
    }
    let (r, cpu, back) = t
        .join()
        .map_err(|_| "the waiting thread panicked".to_string())?;
    let late = back.saturating_duration_since(acted);
    if r != want {
        return Err(format!("case {case}: the call returned {r}, not {want}"));
    }
    if late > Duration::from_millis(250) {
        return Err(format!(
            "case {case}: the call returned {late:?} after the action, the bound is 250 ms"
        ));
    }
    if cpu >= 60.0 {
        return Err(format!("case {case}: the waiting thread used {cpu:.1} ms of processor time, the bound is 60 ms"));
    }
    Ok(())
}

/// Start the wait, let 300 ms pass (the thread that opened the window does `during` at 100 ms), and check the wait is still on.
fn start_wait(case: &str, during: impl FnOnce() -> Res) -> Result<Waited, String> {
    let start = Instant::now();
    let t = spawn_waiter();
    std::thread::sleep(Duration::from_millis(100));
    if let Err(e) = during() {
        // Do not leave the waiter blocked in the host while the next parts run.
        host_post_quit();
        let _ = t.join();
        return Err(e);
    }
    let until = start + Duration::from_millis(300);
    let now = Instant::now();
    if until > now {
        std::thread::sleep(until - now);
    }
    if t.is_finished() {
        return Err(format!(
            "case {case}: the call of the second thread returned before the action"
        ));
    }
    Ok(t)
}

fn part_e() -> Res {
    let id = window_id()?;
    place_window(&id, 1500, 1000)?;
    xdotool(&["windowfocus", &id])?;
    let _ = settle(100, 1000);
    let _ = drain();

    // 1. An event posted from the thread that opened the window ends the wait; a pointer move does not.
    let t = start_wait("1", || {
        xdotool_quiet(&["mousemove", "50", "50"])?;
        xdotool_quiet(&["mousemove", "700", "500"])
    })?;
    let acted = Instant::now();
    host_window_post(EVENT_PALETTE_QUERY);
    finish_wait("1", t, acted, 1)?;
    let got: Vec<u32> = drain()
        .iter()
        .map(|e| e.kind)
        .filter(|&k| k != EVENT_FOCUS)
        .collect();
    if got != [EVENT_PALETTE_QUERY] {
        return Err(format!(
            "case 1: the events taken are {got:x?}, not the posted one alone"
        ));
    }

    // 2. host_post_quit makes the call of the second thread return 0.
    let t = start_wait("2", || Ok(()))?;
    let acted = Instant::now();
    host_post_quit();
    finish_wait("2", t, acted, 0)?;

    // 3. With an event queued a wait does not wait, on either thread.
    host_window_post(EVENT_PALETTE_QUERY);
    let t = std::thread::spawn(|| {
        let t0 = Instant::now();
        (host_pump_events(1), t0.elapsed())
    });
    let (r, took) = t.join().map_err(|_| "the thread panicked".to_string())?;
    if r != 1 || took >= Duration::from_millis(50) {
        return Err(format!("case 3: the call of the second thread with an event queued returned {r} after {took:?}"));
    }
    let t0 = Instant::now();
    for _ in 0..100 {
        if host_pump_events(1) != 1 {
            return Err("case 3: a call with an event queued did not return 1".into());
        }
    }
    let spent = t0.elapsed();
    if spent >= Duration::from_millis(500) {
        return Err(format!(
            "case 3: 100 calls with an event queued took {spent:?}, the bound is 500 ms"
        ));
    }
    let _ = settle(100, 1000);

    // 4. SIGTERM is one request: the call of the second thread returns, and one CLOSE is queued.
    let t = start_wait("4", || Ok(()))?;
    let acted = Instant::now();
    unsafe { libc_kill_self() };
    finish_wait("4", t, acted, 1)?;
    host_pump_events(0);
    let first = drain();
    let closed = first.iter().any(|e| e.kind == EVENT_CLOSE);
    let _ = settle(100, 1000);
    if !closed {
        return Err(
            "case 4: after one call of host_pump_events(0) the events taken have no CLOSE".into(),
        );
    }
    Ok(())
}

// ---- part F: a palette change with no pump

/// Present the first frame of a made list through the slots, as part B2 does, and wait until the screen shows it.
fn present_and_show(c: &Ctx, name: &str) -> Result<(Vec<u8>, Vec<u8>), String> {
    let fbdir = c
        .fbdir
        .as_ref()
        .ok_or("no --fbdir: start the X server with -fbdir")?;
    let list = c
        .kit
        .join("reference/core/raster-made")
        .join(format!("{name}.txt"));
    let mut p = ListPlayer::new(&c.made, &list).ok_or("no palette in the made game directory")?;
    let played = p.play_next().ok_or("the list has no frame")?;
    wait_screen(fbdir, &played.palette, &played.pixels, name)?;
    Ok((played.palette, played.pixels))
}

fn wait_screen(fbdir: &Path, palette: &[u8], pixels: &[u8], what: &str) -> Res {
    let want = palette_rgba(palette, pixels);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        pump_for(100);
        match check_screen(&read_screen(fbdir)?, &want) {
            Ok(()) => return Ok(()),
            Err(e) if Instant::now() > deadline => return Err(format!("{what}: {e}")),
            Err(_) => {}
        }
    }
}

fn part_f(c: &Ctx) -> Res {
    let fbdir = c
        .fbdir
        .as_ref()
        .ok_or("no --fbdir: start the X server with -fbdir")?;
    let id = window_id()?;
    place_window(&id, 1500, 1000)?;
    let (_palette, pixels) = present_and_show(c, "wrap-polygon")?;
    let mut now = [0u8; 1024];
    if unsafe { host_palette_get(now.as_mut_ptr()) } != 1 {
        return Err("host_palette_get".into());
    }
    let mut changed = now;
    for e in changed.chunks_mut(4) {
        for b in &mut e[..3] {
            *b = 255 - *b;
        }
    }
    if changed == now {
        return Err("the changed palette is the old one".into());
    }
    if unsafe { host_palette_set(0, 256, changed.as_ptr()) } != 1 {
        return Err("host_palette_set did not return 1".into());
    }
    host_sleep_ms(250);
    check_screen(&read_screen(fbdir)?, &palette_rgba(&changed, &pixels))
        .map_err(|e| format!("250 ms after the palette change: {e}"))
}

// ---- part G: a lost surface and a lost adapter

fn part_g(c: &Ctx) -> Res {
    use host_window::gpu::Outcome;
    let fbdir = c
        .fbdir
        .as_ref()
        .ok_or("no --fbdir: start the X server with -fbdir")?;
    let id = window_id()?;
    place_window(&id, 1500, 1000)?;
    for (name, outcome) in [
        ("lost", Outcome::Lost),
        ("outdated", Outcome::Outdated),
        ("timed out", Outcome::TimedOut),
    ] {
        present_and_show(c, "shard-flat").map_err(|e| format!("{name}: {e}"))?;
        // The frame of the second list, made but not presented.
        let list = c.kit.join("reference/core/raster-made/wrap-polygon.txt");
        let mut p =
            ListPlayer::new(&c.made, &list).ok_or("no palette in the made game directory")?;
        let (played, overlay) = p.render_next().ok_or("the list has no frame")?;
        let _ = drain();
        hooks::arm_surface_outcome(outcome);
        let t0 = Instant::now();
        host_window::listplayer::present(&played.pixels, &played.palette, overlay);
        let want = palette_rgba(&played.palette, &played.pixels);
        let mut shown = Err(String::new());
        // A read counts when it starts within 1 s of the present (the file's reading and the sleep after it are not the host's).
        let mut last_read = Duration::ZERO;
        while last_read <= Duration::from_secs(1) && shown.is_err() {
            host_pump_events(0);
            last_read = t0.elapsed();
            if last_read > Duration::from_secs(1) {
                break;
            }
            shown = check_screen(&read_screen(fbdir)?, &want);
            if shown.is_err() {
                std::thread::sleep(Duration::from_millis(20));
                last_read = t0.elapsed();
            }
        }
        shown.map_err(|e| {
            format!("{name}: the frame is not shown within 1 s of the present: {e}")
        })?;
        let events: Vec<u32> = drain()
            .iter()
            .map(|e| e.kind)
            .filter(|&k| k != EVENT_FOCUS)
            .collect();
        if !events.is_empty() {
            return Err(format!("{name}: the retry queued the events {events:x?}"));
        }
        let (mut px, mut pa) = (vec![0u8; 640 * 480], vec![0u8; 1024]);
        if unsafe { host_frame_read(px.as_mut_ptr(), 640, pa.as_mut_ptr()) } != 1
            || px != played.pixels
            || pa != played.palette
        {
            return Err(format!(
                "{name}: host_frame_read does not give the frame of wrap-polygon"
            ));
        }
    }
    // The adapter that is lost for good: a child of this program, with and without the setting.
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    type Run = (
        Result<Duration, &'static str>,
        Option<i32>,
        std::thread::JoinHandle<String>,
    );
    let run = |lost: bool| -> Result<Run, String> {
        let mut child = Command::new(&exe)
            .args(["--child", if lost { "lost" } else { "plain" }, "--kit"])
            .arg(&c.kit)
            .arg("--made")
            .arg(&c.made)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("the child: {e}"))?;
        let out = child.stdout.take().unwrap();
        let mut err = child.stderr.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for l in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if l.trim() == "presenting" {
                    let _ = tx.send(Instant::now());
                }
            }
        });
        let errs = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = std::io::Read::read_to_string(&mut err, &mut s);
            s
        });
        let said = rx.recv_timeout(Duration::from_secs(60)).ok();
        let deadline = Instant::now() + Duration::from_secs(if lost { 10 } else { 20 });
        let (mut ended, mut status) = (None, None);
        while Instant::now() < deadline {
            if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
                ended = Some(Instant::now());
                status = s.code();
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if ended.is_none() {
            let _ = child.kill();
            let _ = child.wait();
        }
        // The waits of the parent are 60 s for the line and then 10 s (20 s without the setting) for the end; only the 2 s after the
        // line is the spec's bound, and the report says which wait ran out.
        let after = match (said, ended) {
            (Some(a), Some(b)) => Ok(b.saturating_duration_since(a)),
            (None, Some(_)) => Err("ended before it wrote the line `presenting`"),
            (None, None) => Err("wrote no line `presenting` within 60 s and did not end"),
            (Some(_), None) => Err("wrote the line `presenting` and did not end within 10 s of it"),
        };
        Ok((after, status, errs))
    };
    let (after, status, lost_errs) = run(true)?;
    let (_, plain_status, plain_errs) = run(false)?;
    // Both standard errors are read after the two children have ended.
    let (lost_err, plain_err) = (
        lost_errs.join().unwrap_or_default(),
        plain_errs.join().unwrap_or_default(),
    );
    if plain_status != Some(0) {
        return Err(format!(
            "the child without the setting ended with {plain_status:?}: {plain_err:?}"
        ));
    }
    let after = after
        .map_err(|why| format!("the child that is made to lose its adapter {why}: {lost_err:?}"))?;
    if status != Some(1) || after > Duration::from_secs(2) {
        return Err(format!("the child with a lost adapter ended with {status:?} {after:?} after its line, the bound is status 1 within 2 s: {lost_err:?}"));
    }
    let norm = |s: &str| -> Vec<String> {
        s.lines()
            .map(|l| {
                l.chars()
                    .filter(|c| !c.is_ascii_digit())
                    .collect::<String>()
                    .trim()
                    .to_string()
            })
            .filter(|l| !l.is_empty())
            .collect()
    };
    let base = norm(&plain_err);
    if !norm(&lost_err).iter().any(|l| !base.contains(l)) {
        return Err(format!("the child with a lost adapter wrote no line to its standard error that the other does not: {lost_err:?}"));
    }
    Ok(())
}

/// The child of part G: it opens its window as part B2 does, writes `presenting`, presents a frame (the adapter reports that
/// it is lost for good when `lost`), and pumps for 3 s.
fn child(c: &Ctx, lost: bool) -> ! {
    host_window::requests::set_game_dir(&c.made);
    let title = CString::new("btm smoke child").unwrap();
    if unsafe { host_window_open(title.as_ptr(), 640, 480, 0) }.is_null() {
        std::process::exit(1);
    }
    eprintln!(
        "smoke: adapter {}",
        hooks::adapter_name().unwrap_or_default()
    );
    pump_for(200);
    let _ = drain();
    if unsafe { host_display_mode_set(640, 480, 0, std::ptr::null()) } != 1 {
        std::process::exit(1);
    }
    let id = window_id().unwrap_or_default();
    if let Err(e) = place_window(&id, 1500, 1000) {
        eprintln!("smoke child: {e}");
        std::process::exit(3);
    }
    let list = c.kit.join("reference/core/raster-made/wrap-polygon.txt");
    let Some((played, overlay)) = ListPlayer::new(&c.made, &list).and_then(|mut p| p.render_next())
    else {
        std::process::exit(3)
    };
    println!("presenting");
    {
        use std::io::Write;
        let _ = std::io::stdout().flush();
    }
    if lost {
        hooks::arm_surface_outcome(host_window::gpu::Outcome::AdapterLost);
    }
    host_window::listplayer::present(&played.pixels, &played.palette, overlay);
    pump_every(3000, 20);
    host_window_close();
    std::process::exit(0)
}

// ---- the program

/// The check runs on a thread of its own, not the main one: the window is opened and pumped by whatever thread the game
/// uses (section 4.3, "Threads"). `--main-thread` runs it on the main thread.
fn main() {
    if std::env::args().any(|a| a == "--main-thread") {
        run();
    } else {
        let t = std::thread::Builder::new()
            .name("smoke".into())
            .spawn(run)
            .expect("smoke thread");
        if t.join().is_err() {
            eprintln!("smoke: the check panicked");
            std::process::exit(1);
        }
    }
}

fn run() {
    let mut kit = PathBuf::from("/data");
    let (mut made, mut retail, mut fbdir, mut out) = (None, None, None, None);
    let mut child_run: Option<bool> = None;
    let mut parts: Vec<String> = ["A", "B", "B2", "C", "C2", "D", "E", "F", "G"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut next = || args.next().unwrap_or_else(|| usage());
        match a.as_str() {
            "--kit" => kit = PathBuf::from(next()),
            "--made" => made = Some(PathBuf::from(next())),
            "--retail" => retail = Some(PathBuf::from(next())),
            "--fbdir" => fbdir = Some(PathBuf::from(next())),
            "--out" => out = Some(PathBuf::from(next())),
            "--main-thread" => {}
            "--child" => {
                child_run = Some(match next().as_str() {
                    "lost" => true,
                    "plain" => false,
                    _ => usage(),
                })
            }
            "--parts" => parts = next().split(',').map(|s| s.to_string()).collect(),
            _ => usage(),
        }
    }
    let Some(made) = made else { usage() };
    let tmp = std::env::temp_dir().join(format!("btm-smoke-{}", std::process::id()));
    if child_run.is_none() {
        std::fs::create_dir_all(&tmp).expect("temporary directory");
    }
    if let Some(o) = &out {
        std::fs::create_dir_all(o).expect("output directory");
    }
    let ctx = Ctx {
        kit,
        made: made.clone(),
        retail,
        fbdir,
        out,
        tmp: tmp.clone(),
    };
    // The sound table and the music come from the game directory the files layer is given.
    host_window::requests::set_game_dir(&made);
    if let Some(lost) = child_run {
        child(&ctx, lost);
    }

    let title = CString::new("btm smoke").unwrap();
    let handle = unsafe { host_window_open(title.as_ptr(), 640, 480, 0) };
    if handle.is_null() {
        eprintln!("smoke: the window did not open");
        std::process::exit(1);
    }
    eprintln!(
        "smoke: adapter {}",
        hooks::adapter_name().unwrap_or_default()
    );
    pump_for(200);
    let _ = drain();
    // The game sets up its display once, before it presents a frame.
    if unsafe { host_display_mode_set(640, 480, 0, std::ptr::null()) } != 1 {
        eprintln!("smoke: host_display_mode_set refused 640 by 480");
        std::process::exit(1);
    }

    let mut failed = false;
    for part in &parts {
        let r = match part.as_str() {
            "A" => part_a(&ctx),
            "B" => part_b(),
            "B2" => part_b2(&ctx),
            "C" => part_c(&ctx),
            "C2" => part_c2(&ctx),
            "D" => part_d(&ctx),
            "E" => part_e(),
            "F" => part_f(&ctx),
            "G" => part_g(&ctx),
            "cursor" => part_cursor(&ctx),
            "window" => part_window(&ctx),
            other => Err(format!("no such part {other}")),
        };
        match r {
            Ok(()) => println!("smoke {part}: pass"),
            Err(e) => {
                failed = true;
                println!("smoke {part}: fail {e}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    host_window_close();
    std::process::exit(if failed { 1 } else { 0 });
}

fn usage() -> ! {
    eprintln!("usage: smoke --kit DIR --made DIR [--retail DIR] [--fbdir DIR] [--out DIR] [--parts A,B,B2,C,C2,D,E,F,G] [--main-thread] [--child lost|plain]");
    std::process::exit(2);
}
