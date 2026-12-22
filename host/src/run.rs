//! The display-list replay shared by the gate host and the window host.

use std::collections::HashMap;
use std::rc::Rc;

use crate::raster::{self, Renderer};
use crate::{formats, tables, util, vfs};

pub struct Run {
    pub r: Renderer,
    pub pos: usize,
    /// ticks whose first frame has been drawn: tick -> (palette sha, pixels sha)
    pub done: HashMap<i32, (String, String)>,
    #[cfg_attr(not(feature = "testhooks"), allow(dead_code))]
    pub trace: i32,
}

/// Run one item; a panic inside it loses that item only.
fn guarded<F: FnOnce(&mut Renderer)>(r: &mut Renderer, target: &str, f: F) {
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(r)));
    if res.is_err() && !r.targets.contains_key(target) {
        r.targets.insert(target.to_string(), raster::Target::new(640, 480));
    }
}

pub fn make_renderer(game: &str) -> Option<Renderer> {
    let mut vfs = vfs::Vfs::mount(std::path::Path::new(game));
    #[cfg(feature = "testhooks")]
    let pal = if let Ok(p) = std::env::var("RASTER_PAL") {
        let d = std::fs::read(p).ok()?;
        d.get(16..1040)?.to_vec()
    } else {
        vfs.read("palettes/PALETTE.PAL")?
    };
    #[cfg(not(feature = "testhooks"))]
    let pal = vfs.read("palettes/PALETTE.PAL")?;
    if pal.len() < 1024 {
        return None;
    }
    let tab = tables::Tables::new(pal[..1024].to_vec());
    Some(Renderer::new(vfs, tab))
}

/// Draw the lines from `run.pos` through the end of the first frame of `tick`.
/// Returns false when the list ends first.
pub fn advance(run: &mut Run, lines: &[&str], tick: i32) -> bool {
    advance_inner(run, lines, Some(tick)).is_some()
}

/// Draw the next frame line of the list through its `cursor` line and return that line's fields.
/// The windowed host presents every frame of a list, so it stops at each `cursor` line.
pub fn next_frame<'a>(run: &mut Run, lines: &[&'a str]) -> Option<(i32, Vec<&'a str>)> {
    advance_inner(run, lines, None)
}

fn advance_inner<'a>(run: &mut Run, lines: &[&'a str], tick: Option<i32>) -> Option<(i32, Vec<&'a str>)> {
    let mut in_target = false;
    let mut i = run.pos;
    let mut frame_tick = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        let tk: Vec<&str> = line.split(' ').collect();
        match tk[0] {
            "frame" => {
                let t = raster::pnum(tk.get(2).copied().unwrap_or("0"));
                let steps = raster::pnum(tk.get(3).copied().unwrap_or("0"));
                frame_tick = t;
                run.r.clock += steps.max(0) as u64;
                run.r.tick = t;
                run.r.scroll = (0, 0);
                run.r.cur_map = None;
                in_target = match tick {
                    Some(want) => t == want && !run.done.contains_key(&t),
                    None => true,
                };
            }
            "picture" => {
                if tk.len() >= 6 {
                    let w_h = picture_dims(tk[1]);
                    let mut pix = util::unhex(tk[5].as_bytes());
                    let (mut w, mut h) = w_h.unwrap_or((0, 0));
                    if w < 0 || h < 0 || (w as i64) * (h as i64) > (1 << 26) {
                        w = 0;
                        h = 0;
                    }
                    pix.resize((w * h) as usize, 0);
                    let p = formats::Picture {
                        w,
                        h,
                        xo: raster::pnum(tk[2]),
                        yo: raster::pnum(tk[3]),
                        transparent: raster::pnum(tk[4]) as u8,
                        compressed: 0,
                        blend: 0,
                        pix,
                        mask: Vec::new(),
                        layers: Vec::new(),
                    };
                    run.r.pics.insert(tk[1].to_string(), Rc::new(p));
                }
            }
            "cursor" => {
                if in_target {
                    run.pos = i;
                    return Some((frame_tick, tk));
                }
            }
            "cargo" => {}
            "model" => {
                let mut cargos: Vec<Vec<&str>> = Vec::new();
                let mut k = i;
                while k < lines.len() && !lines[k].starts_with("model ") {
                    if lines[k].starts_with("cargo ") {
                        cargos.push(lines[k].split(' ').collect());
                    }
                    k += 1;
                }
                guarded(&mut run.r, tk.get(1).copied().unwrap_or(""), |r| r.item_with_cargo(&tk, frame_tick, &cargos));
            }
            "bt-display" => {}
            _ => guarded(&mut run.r, tk.get(1).copied().unwrap_or(""), |r| r.item(&tk)),
        }
        #[cfg(feature = "testhooks")]
        if in_target {
            if let Ok(v) = std::env::var("RASTER_TRACE") {
                let c: Vec<usize> = v.split(',').filter_map(|s| s.parse().ok()).collect();
                if let Some(t) = run.r.targets.get("screen") {
                    let cur = if c.len() >= 2 && c[1] < t.h as usize && c[0] < t.w as usize { t.pix[c[1] * t.w as usize + c[0]] } else { 0 };
                    if run.trace != cur as i32 {
                        eprintln!("{} {} -> {} : {}", i, run.trace, cur, line.chars().take(100).collect::<String>());
                        run.trace = cur as i32;
                    }
                }
            }
        }
    }
    run.pos = i;
    None
}

/// The `<width>x<height>` of a made picture name (`@name:WxH:hash` or `?WxH:hash`).
fn picture_dims(name: &str) -> Option<(i32, i32)> {
    for part in name.rsplit(':') {
        let part = part.trim_start_matches('?');
        if let Some((a, b)) = part.split_once('x') {
            if let (Ok(w), Ok(h)) = (a.parse::<i32>(), b.parse::<i32>()) {
                return Some((w, h));
            }
        }
    }
    None
}

pub fn pixels_of(r: &Renderer) -> Vec<u8> {
    r.targets["screen"].pix.clone()
}

pub fn frame_file(r: &Renderer, tick: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + 1024 + 307200);
    out.extend_from_slice(b"BTFR");
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&640u16.to_le_bytes());
    out.extend_from_slice(&480u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(tick as u32).to_le_bytes());
    out.extend_from_slice(&r.tab.pal);
    out.extend_from_slice(&pixels_of(r));
    out
}

