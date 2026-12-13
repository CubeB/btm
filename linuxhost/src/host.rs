//! The import groups of the presentation module (`display`, `sound`, `interface`, `commands`, `files`), as
//! `presentation/tools/harness2.js` hosts them, but drawing: each display call becomes an item of the display list
//! and goes straight to the rasteriser of `host/src` (specs/host-display.md).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::audio;
use crate::formats::Picture;
use crate::listing::{Entry, Listing};
use crate::matchsrc::{MatchSetup, PlayerSetup};
use crate::raster::{decode_name, name_str, Renderer, Target};

pub const W: i32 = 640;
pub const H: i32 = 480;

struct Tgt {
    raw: String,
    disp: String,
    clip: [i32; 4],
}

struct OpenFile {
    data: Rc<Vec<u8>>,
    pos: usize,
}

struct Find {
    list: Vec<Entry>,
    i: usize,
}

pub struct Host {
    pub r: Renderer,
    targets: Vec<Tgt>,
    cur: usize,
    in_frame: bool,
    pub palette: Vec<u8>,
    pub cursor: Option<(String, i32, i32)>,
    made: HashSet<String>,
    pending_model: Option<(String, Vec<String>)>,
    frame_tick: i32,
    // files
    listing: Listing,
    cache: HashMap<String, Option<Rc<Vec<u8>>>>,
    handles: HashMap<i32, OpenFile>,
    next_handle: i32,
    finds: HashMap<i32, Find>,
    next_find: i32,
    // sound
    pub mixer: Option<audio::Shared>,
    sound_table: Option<HashMap<String, String>>,
    sounds: HashMap<String, Option<Rc<audio::Sound>>>,
    // log
    pub verbose: bool,
    pub items: u64,
    /// The match the module asked for with `StartMatch`, not yet taken by the host's match loop.
    pub started: Option<MatchSetup>,
    /// The payloads of the `commands.Send` calls since the host last took them.
    pub sent: Vec<Vec<u8>>,
    /// The camera's scroll as the module last reported it (`interface.Scroll`).
    pub scroll: (i32, i32),
    warned: HashSet<String>,
    cursor_frames: HashMap<String, usize>,
    presented: u64,
}

fn i32at(m: &[u8], a: usize) -> i32 {
    match m.get(a..a + 4) {
        Some(s) => i32::from_le_bytes([s[0], s[1], s[2], s[3]]),
        None => 0,
    }
}

fn ints(m: &[u8], a: usize, n: usize) -> Vec<i32> {
    (0..n).map(|i| i32at(m, a + 4 * i)).collect()
}

fn cbytes(m: &[u8], p: i32) -> &[u8] {
    let p = p as u32 as usize;
    if p >= m.len() {
        return &[];
    }
    let end = m[p..].iter().position(|&c| c == 0).map(|n| p + n).unwrap_or(m.len());
    &m[p..end]
}

fn cstr(m: &[u8], p: i32) -> String {
    cbytes(m, p).iter().map(|&c| c as char).collect()
}

/// A name as a token of a display list line: the module spells its names already (`%XX`); the host only makes sure
/// that the token holds no space and is not empty.
fn esc(s: &str) -> String {
    if s.is_empty() {
        return "-".to_string();
    }
    if s == "-" {
        return "%2D".to_string();
    }
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        let v = c as u32;
        if v < 0x21 || v > 0x7e {
            o.push_str(&format!("%{:02X}", v & 255));
        } else {
            o.push(c);
        }
    }
    o
}

fn wild(pat: &str, s: &str) -> bool {
    let pat = if pat == "*.*" { "*" } else { pat };
    let p: Vec<u8> = pat.bytes().map(|c| c.to_ascii_lowercase()).collect();
    let s: Vec<u8> = s.bytes().map(|c| c.to_ascii_lowercase()).collect();
    fn m(p: &[u8], s: &[u8]) -> bool {
        match p.first() {
            None => s.is_empty(),
            Some(b'*') => (0..=s.len()).any(|i| m(&p[1..], &s[i..])),
            Some(b'?') => !s.is_empty() && m(&p[1..], &s[1..]),
            Some(&c) => s.first() == Some(&c) && m(&p[1..], &s[1..]),
        }
    }
    m(&p, &s)
}

/// The pixels of an 8-bit, one-plane PCX file: width, height, palette indices.
fn pcx(d: &[u8]) -> Option<(i32, i32, Vec<u8>)> {
    if d.len() < 128 || d[0] != 10 || d[3] != 8 || d[65] != 1 {
        return None;
    }
    let u = |a: usize| u16::from_le_bytes([d[a], d[a + 1]]) as i32;
    let (w, h) = (u(8) - u(4) + 1, u(10) - u(6) + 1);
    let bpl = u(66);
    if w <= 0 || h <= 0 || bpl < w || (bpl as i64) * (h as i64) > (1 << 26) {
        return None;
    }
    let mut row = Vec::with_capacity((bpl * h) as usize);
    let mut i = 128;
    while row.len() < (bpl * h) as usize && i < d.len() {
        let b = d[i];
        i += 1;
        if b & 0xC0 == 0xC0 {
            let v = *d.get(i)?;
            i += 1;
            for _ in 0..(b & 0x3F) {
                row.push(v);
            }
        } else {
            row.push(b);
        }
    }
    row.resize((bpl * h) as usize, 0);
    let mut pix = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        pix.extend_from_slice(&row[(y * bpl) as usize..(y * bpl + w) as usize]);
    }
    Some((w, h, pix))
}

/// The `PresentationMatch` record at `p` (interfaces/presentation.h).
fn parse_match(m: &[u8], p: i32) -> MatchSetup {
    let p = p as u32 as usize;
    let w = |o: usize| i32at(m, p + o);
    let n = w(36).clamp(0, 10) as usize;
    let players = (0..n)
        .map(|i| {
            let q = p + 44 + 24 * i;
            let side = cstr(m, i32at(m, q + 4));
            PlayerSetup { controller: i32at(m, q), side_name: side, side: -1, team: i32at(m, q + 8), color: i32at(m, q + 12), metal: i32at(m, q + 16), energy: i32at(m, q + 20) }
        })
        .collect();
    MatchSetup {
        game_type: w(0),
        map: cstr(m, w(8)),
        difficulty: w(12),
        commander_death: w(16),
        mapping: w(20),
        line_of_sight: w(24),
        los_type: w(28),
        start_positions: w(32),
        players,
        local_player: w(40).max(0) as usize,
    }
}

/// A log line for a `commands.Send` payload: the kind, the size and the fields of the commands the host knows.
fn describe_send(b: &[u8]) -> String {
    let w = |o: usize| i32at(b, o);
    let kind = w(0);
    let mut s = format!("Send {} ({} bytes)", kind, b.len());
    match kind {
        297 | 298 if b.len() >= 112 => {
            let sel: Vec<String> = (0..512).filter(|k| (w(48 + 4 * (k / 32)) as u32 >> (k % 32)) & 1 != 0).map(|k| k.to_string()).collect();
            s.push_str(&format!(
                " first ref {} mode {} type {} queue {} target ref {} pos {} ({}, {}, {}) p0 {} p1 {} selected slots [{}]",
                w(4),
                w(8),
                w(12),
                w(16),
                w(20),
                w(24),
                w(28) as f64 / 65536.0,
                w(32) as f64 / 65536.0,
                w(36) as f64 / 65536.0,
                w(40),
                w(44),
                sel.join(",")
            ));
        }
        _ => {
            let n: Vec<String> = (1..b.len().min(48) / 4).map(|i| w(4 * i).to_string()).collect();
            s.push_str(&format!(" words {}", n.join(" ")));
        }
    }
    s
}

const DRAW: &[u8] = b"smtzunhvr";

impl Host {
    pub fn new(r: Renderer, listing: Listing) -> Host {
        let palette = r.tab.pal.clone();
        Host {
            r,
            targets: vec![Tgt { raw: "screen".into(), disp: "screen".into(), clip: [0, 0, W, H] }],
            cur: 0,
            in_frame: false,
            palette,
            cursor: None,
            made: HashSet::new(),
            pending_model: None,
            frame_tick: 0,
            listing,
            cache: HashMap::new(),
            handles: HashMap::new(),
            next_handle: 1,
            finds: HashMap::new(),
            next_find: 1,
            mixer: None,
            sound_table: None,
            sounds: HashMap::new(),
            verbose: false,
            items: 0,
            started: None,
            sent: Vec::new(),
            scroll: (0, 0),
            warned: HashSet::new(),
            cursor_frames: HashMap::new(),
            presented: 0,
        }
    }

    fn warn_once(&mut self, msg: String) {
        if self.warned.insert(msg.clone()) {
            eprintln!("btm-linux: {}", msg);
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // targets

    fn dims(&self, disp: &str) -> (i32, i32) {
        self.r.targets.get(disp).map(|t| (t.w, t.h)).unwrap_or((W, H))
    }

    fn find_target(&self, raw: &str) -> Option<usize> {
        (0..self.targets.len()).rev().find(|&i| self.targets[i].raw == raw)
    }

    fn screen(&self) -> usize {
        self.targets.iter().position(|t| t.raw == "screen").unwrap_or(0)
    }

    fn cut(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> [i32; 4] {
        let t = &self.targets[self.cur];
        let (w, h) = self.dims(&t.disp);
        [x0.max(t.clip[0]).max(0), y0.max(t.clip[1]).max(0), x1.min(t.clip[2]).min(w), y1.min(t.clip[3]).min(h)]
    }

    fn whole(&self) -> [i32; 4] {
        self.cut(i32::MIN, i32::MIN, i32::MAX, i32::MAX)
    }

    // ------------------------------------------------------------------------------------------------------------
    // items

    fn run_line(&mut self, line: &str, cargos: Option<&[String]>) {
        let tk: Vec<&str> = line.split(' ').collect();
        let tname = tk.get(1).copied().unwrap_or("").to_string();
        let tick = self.frame_tick;
        let r = &mut self.r;
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match cargos {
            Some(c) => {
                let cv: Vec<Vec<&str>> = c.iter().map(|l| l.split(' ').collect()).collect();
                r.item_with_cargo(&tk, tick, &cv)
            }
            None => r.item(&tk),
        }));
        if res.is_err() && !self.r.targets.contains_key(&tname) {
            self.r.targets.insert(tname, Target::new(W, H));
        }
        self.items += 1;
    }

    fn flush_model(&mut self) {
        if let Some((line, cargos)) = self.pending_model.take() {
            self.run_line(&line, Some(&cargos));
        }
    }

    fn item(&mut self, kind: &str, area: [i32; 4], fields: &str) {
        if !self.in_frame {
            self.warn_once(format!("{} outside a frame", kind));
        }
        if area[0] >= area[2] || area[1] >= area[3] {
            return;
        }
        let line = format!(
            "{} {} {} {} {} {}{}{}",
            kind,
            self.targets[self.cur].disp,
            area[0],
            area[1],
            area[2],
            area[3],
            if fields.is_empty() { "" } else { " " },
            fields
        );
        if self.verbose {
            let mut s = line.clone();
            s.truncate(200);
            eprintln!("  {}", s);
        }
        match kind {
            "model" => {
                self.flush_model();
                self.pending_model = Some((line, Vec::new()));
            }
            "cargo" => {
                if let Some((_, c)) = self.pending_model.as_mut() {
                    c.push(line);
                }
            }
            _ => {
                self.flush_model();
                self.run_line(&line, None);
            }
        }
    }

    /// The name a picture goes by in the rasteriser: a picture the module gave is kept under an `@` name.
    fn pic_name(&self, name: &str) -> String {
        let e = esc(name);
        if self.made.contains(&e) {
            if e.starts_with('@') {
                e
            } else {
                format!("@{}", e)
            }
        } else {
            e
        }
    }

    fn sprite(&mut self, kind: &str, m: &[u8], a: &[i32]) {
        let name = cstr(m, a[0]);
        let pn = self.pic_name(&name);
        let extra = if a.len() > 3 { format!(" {}", a[3]) } else { String::new() };
        let area = self.whole();
        self.item(kind, area, &format!("{} {} {}{}", pn, a[1], a[2], extra));
    }

    fn bbox(&self, pts: &[(i32, i32)]) -> [i32; 4] {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for &(x, y) in pts {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        self.cut(x0, y0, x1.saturating_add(1), y1.saturating_add(1))
    }

    fn model_item(&mut self, kind: &str, m: &[u8], p: i32) {
        let p = p as u32 as usize;
        let u = |o: usize| i32at(m, p + o);
        let (ty, model) = (cstr(m, u(0)), cstr(m, u(4)));
        let n = u(80).clamp(0, 65536) as usize;
        let pieces = u(84) as u32 as usize;
        let mut parts = String::new();
        for i in 0..n {
            let q = pieces + 60 * i;
            let name: String = cbytes(m, q as i32).iter().take(32).map(|&c| c as char).collect();
            parts.push(' ');
            parts.push_str(&esc(&name));
            for v in ints(m, q + 32, 7) {
                parts.push_str(&format!(",{}", v));
            }
        }
        let key = format!("{}{}", if u(64) == 1 { "f" } else { "" }, u(68));
        let cache = match u(72) {
            1 => "n",
            2 => "k",
            _ => "-",
        };
        let d = u(76);
        let mut letters: String = (0..9).filter(|i| d >> i & 1 != 0).map(|i| DRAW[i] as char).collect();
        if letters.is_empty() {
            letters.push('-');
        }
        let text = format!(
            "{} {} {} {} {} {} {} {} {} {} {} {:08x} {} {:08x},{:08x},{:08x} {} {} {}{}",
            esc(&ty),
            esc(&model),
            u(8),
            u(12),
            u(16),
            u(20),
            u(24),
            u(28),
            u(32),
            u(36),
            u(40),
            u(44) as u32,
            u(48),
            u(52) as u32,
            u(56) as u32,
            u(60) as u32,
            key,
            cache,
            letters,
            parts
        );
        let area = self.whole();
        self.item(kind, area, &text);
    }

    // ------------------------------------------------------------------------------------------------------------
    // display

    fn display(&mut self, m: &mut [u8], name: &str, a: &[i32]) -> i32 {
        match name {
            "FrameBegin" => {
                if self.in_frame {
                    self.warn_once("FrameBegin inside a frame".into());
                }
                self.in_frame = true;
                let s = self.screen();
                self.targets[s].clip = [0, 0, W, H];
                self.cur = s;
                self.frame_tick = a[1];
                self.r.clock += a[2].max(0) as u64;
                self.r.tick = a[1];
                self.r.scroll = (0, 0);
                self.r.cur_map = None;
                if self.verbose {
                    eprintln!("frame {} {} {}", a[0], a[1], a[2]);
                }
            }
            "FrameEnd" => {
                self.flush_model();
                self.in_frame = false;
            }
            "Palette" => {
                let p = a[0] as u32 as usize;
                if let Some(s) = m.get(p..p + 1024) {
                    self.palette = s.to_vec();
                }
            }
            "TargetCreate" => {
                self.flush_model();
                let raw = cstr(m, a[0]);
                let base = esc(&raw);
                let mut disp = base.clone();
                let mut n = 1;
                while self.targets.iter().any(|t| t.disp == disp) {
                    n += 1;
                    disp = format!("{}#{}", base, n);
                }
                let (w, h) = (a[1].clamp(0, 8192), a[2].clamp(0, 8192));
                let mut t = Target::new(w, h);
                // a target named after a picture file is a backing picture that the host loads from the file
                // (presentation/src/fe.rs, `backing_target`: "the target only, no `Pixels`")
                if raw.to_ascii_lowercase().ends_with(".pcx") {
                    if let Some((pw, ph, pix)) = self.file(&raw).and_then(|d| pcx(&d)) {
                        for y in 0..ph.min(h) {
                            for x in 0..pw.min(w) {
                                t.pix[(y * w + x) as usize] = pix[(y * pw + x) as usize];
                            }
                        }
                    }
                }
                self.r.targets.insert(disp.clone(), t);
                self.targets.push(Tgt { raw, disp, clip: [0, 0, w, h] });
            }
            "TargetFree" => {
                self.flush_model();
                let raw = cstr(m, a[0]);
                match self.find_target(&raw) {
                    Some(i) if self.targets[i].raw != "screen" => {
                        let cur_disp = self.targets[self.cur].disp.clone();
                        let t = self.targets.remove(i);
                        self.r.targets.remove(&t.disp);
                        self.cur = self.targets.iter().position(|x| x.disp == cur_disp).unwrap_or_else(|| self.screen());
                    }
                    Some(_) => {}
                    None => self.warn_once(format!("TargetFree: no surface called \"{}\"", raw)),
                }
            }
            "Target" => {
                let raw = cstr(m, a[0]);
                match self.find_target(&raw) {
                    Some(i) => self.cur = i,
                    None => self.warn_once(format!("Target: no surface called \"{}\"", raw)),
                }
            }
            "Clip" => {
                let (w, h) = self.dims(&self.targets[self.cur].disp);
                self.targets[self.cur].clip = [a[0].max(0), a[1].max(0), a[2].min(w), a[3].min(h)];
            }
            "Picture" => {
                let name = cstr(m, a[0]);
                let e = esc(&name);
                let (w, h) = (a[1], a[2]);
                if w < 0 || h < 0 || (w as i64) * (h as i64) > (1 << 26) {
                    return 0;
                }
                let px = a[6] as u32 as usize;
                let mut pix = m.get(px..px + (w * h) as usize).map(|s| s.to_vec()).unwrap_or_default();
                pix.resize((w * h) as usize, 0);
                let p = Picture { w, h, xo: a[3], yo: a[4], transparent: a[5] as u8, pix, ..Default::default() };
                let key = if e.starts_with('@') { e.clone() } else { format!("@{}", e) };
                self.r.pics.insert(key, Rc::new(p));
                self.made.insert(e);
            }
            "PictureFromTarget" => {
                self.flush_model();
                let name = cstr(m, a[0]);
                let e = esc(&name);
                let src = cstr(m, a[1]);
                let (sx0, sy0, sx1, sy1) = (a[2], a[3], a[4], a[5]);
                let (w, h) = (sx1.saturating_sub(sx0).saturating_add(1), sy1.saturating_sub(sy0).saturating_add(1));
                if w <= 0 || h <= 0 || (w as i64) * (h as i64) > (1 << 24) {
                    return 0;
                }
                let Some(i) = self.find_target(&src) else {
                    self.warn_once(format!("PictureFromTarget: no surface called \"{}\"", src));
                    return 0;
                };
                let Some(t) = self.r.targets.get(&self.targets[i].disp) else { return 0 };
                let mut pix = Vec::with_capacity((w * h) as usize);
                for y in 0..h {
                    for x in 0..w {
                        pix.push(t.get(sx0 + x, sy0 + y));
                    }
                }
                let p = Picture { w, h, xo: 0, yo: 0, transparent: 255, pix, ..Default::default() };
                let key = if e.starts_with('@') { e.clone() } else { format!("@{}", e) };
                self.r.pics.insert(key, Rc::new(p));
                self.made.insert(e);
            }
            "Cursor" => {
                self.cursor = if a[0] != 0 { Some((self.pic_name(&cstr(m, a[0])), a[1], a[2])) } else { None };
                if self.verbose {
                    eprintln!("  cursor {:?}", self.cursor);
                }
            }
            "Sprite" => self.sprite("sprite", m, a),
            "SpriteOpaque" => self.sprite("sprite_opaque", m, a),
            "SpriteBlend" => self.sprite("sprite_blend", m, a),
            "SpriteGray" => self.sprite("sprite_gray", m, a),
            "SpriteShadow" => self.sprite("sprite_shadow", m, a),
            "SpriteLit" => self.sprite("sprite_lit", m, a),
            "SpriteErase" => self.sprite("sprite_erase", m, a),
            "Lens" => self.sprite("lens", m, a),
            "Quad" => {
                let q = ints(m, a[1] as u32 as usize, 8);
                let src = if a[2] != 0 {
                    ints(m, a[2] as u32 as usize, 8).iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
                } else {
                    "-".to_string()
                };
                let area = self.bbox(&[(q[0], q[1]), (q[2], q[3]), (q[4], q[5]), (q[6], q[7])]);
                let pn = self.pic_name(&cstr(m, a[0]));
                self.item("quad", area, &format!("{} {},{} {},{} {},{} {},{} {}", pn, q[0], q[1], q[2], q[3], q[4], q[5], q[6], q[7], src));
            }
            "Blit" => {
                let raw = cstr(m, a[0]);
                match self.find_target(&raw) {
                    Some(i) => {
                        let disp = self.targets[i].disp.clone();
                        let (sw, sh) = self.dims(&disp);
                        let area = self.cut(a[1], a[2], a[1].saturating_add(sw), a[2].saturating_add(sh));
                        self.item("blit", area, &format!("{} {} {}", disp, a[1], a[2]));
                    }
                    None => self.warn_once(format!("Blit: no surface called \"{}\"", raw)),
                }
            }
            "Copy" => {
                let raw = cstr(m, a[0]);
                match self.find_target(&raw) {
                    Some(i) => {
                        let disp = self.targets[i].disp.clone();
                        let (sx0, sy0, sx1, sy1, x, y) = (a[1], a[2], a[3], a[4], a[5], a[6]);
                        let area = self.cut(x, y, x.saturating_add(sx1.saturating_sub(sx0)).saturating_add(1), y.saturating_add(sy1.saturating_sub(sy0)).saturating_add(1));
                        self.item("copy", area, &format!("{} {} {} {} {} {} {}", disp, sx0, sy0, sx1, sy1, x, y));
                    }
                    None => self.warn_once(format!("Copy: no surface called \"{}\"", raw)),
                }
            }
            "Clear" => {
                let (w, h) = self.dims(&self.targets[self.cur].disp);
                self.item("clear", [0, 0, w, h], &format!("{}", a[0]));
            }
            "Fill" => {
                let area = self.cut(a[0], a[1], a[2], a[3]);
                self.item("fill", area, &format!("{}", a[4]));
            }
            "Fade" => {
                let area = self.cut(a[0], a[1], a[2], a[3]);
                self.item("fade", area, &format!("{}", a[4]));
            }
            "Gray" => {
                let area = self.cut(a[0], a[1], a[2], a[3]);
                self.item("gray", area, "");
            }
            "Dither" => {
                let area = self.cut(a[0], a[1], a[2], a[3]);
                self.item("dither", area, &format!("{}", a[4]));
            }
            "Outline" | "OutlineLit" => {
                let area = self.cut(a[0], a[1], a[2].saturating_add(1), a[3].saturating_add(1));
                let kind = if name == "Outline" { "outline" } else { "outline_lit" };
                self.item(kind, area, &format!("{} {} {} {} {}", a[0], a[1], a[2], a[3], a[4]));
            }
            "Line" => {
                let area = self.bbox(&[(a[0], a[1]), (a[2], a[3])]);
                self.item("line", area, &format!("{} {} {} {} {}", a[0], a[1], a[2], a[3], a[4]));
            }
            "Pixel" => {
                let area = self.cut(a[0], a[1], a[0].saturating_add(1), a[1].saturating_add(1));
                self.item("pixel", area, &format!("{} {} {}", a[0], a[1], a[2]));
            }
            "Circle" => {
                let (x, y, r) = (a[0], a[1], a[2]);
                let area = self.cut(x.saturating_sub(r), y.saturating_sub(r), x.saturating_add(r).saturating_add(1), y.saturating_add(r).saturating_add(1));
                self.item("circle", area, &format!("{} {} {} {}", x, y, r, a[3]));
            }
            "CircleDashed" => {
                let (x, y, r) = (a[0], a[1], a[2]);
                let area = self.cut(x.saturating_sub(r), y.saturating_sub(r), x.saturating_add(r).saturating_add(1), y.saturating_add(r).saturating_add(1));
                self.item("circle_dashed", area, &format!("{} {} {} {} {} {}", x, y, r, a[3], a[4], a[5]));
            }
            "Polygon" => {
                let n = a[2].clamp(0, 4096) as usize;
                let p = a[1] as u32 as usize;
                let pts: Vec<(i32, i32)> = (0..n).map(|i| (i32at(m, p + 8 * i), i32at(m, p + 8 * i + 4))).collect();
                if n > 0 {
                    let area = self.bbox(&pts);
                    let s = pts.iter().map(|(x, y)| format!("{},{}", x, y)).collect::<Vec<_>>().join(" ");
                    self.item("polygon", area, &format!("{} {}", a[0], s));
                }
            }
            "Text" => {
                let font = cstr(m, a[0]);
                let text = cstr(m, a[6]);
                let (x, y) = (a[4], a[5]);
                // the box of the string and the test against the clip rectangle (specs/host-display.md, "Width, box and area")
                let fname = name_str(&decode_name(&font));
                let Some(f) = self.r.font(&fname) else {
                    self.warn_once(format!("no font \"{}\"", fname));
                    return 0;
                };
                let bytes = decode_name(&text);
                let end = bytes.iter().position(|&c| c == 0 || c == 10).unwrap_or(bytes.len());
                let width: i32 = bytes[..end].iter().filter_map(|&c| f.glyph(c)).map(|(w, _)| w).sum();
                if width == 0 {
                    return 0;
                }
                let c = self.targets[self.cur].clip;
                let (cl, ct, cr, cb) = (c[0], c[1], c[2] - 1, c[3] - 1);
                let (xr, yb) = (x + width, y + f.height);
                if x < cl || x > cr || xr < cl || xr > cr || y < ct || y > cb || yb < ct || yb > cb {
                    return 0;
                }
                self.item("text", [x, y, xr, yb], &format!("{} {} {} {} {} {} {}", esc(&font), a[1], a[2], a[3], x, y, esc(&text)));
            }
            "Pixels" => {
                let name = cstr(m, a[2]);
                let key = self.pic_name(&name);
                match self.r.pics.get(&key).map(|p| (p.w, p.h)) {
                    Some((w, h)) => {
                        // the area carries the picture's size: it is not cut
                        self.item("pixels", [a[0], a[1], a[0].saturating_add(w), a[1].saturating_add(h)], &key);
                    }
                    None => self.warn_once(format!("Pixels: no picture \"{}\"", name)),
                }
            }
            "Terrain" => {
                let area = self.cut(a[3], a[4], a[5], a[6]);
                self.item("terrain", area, &format!("{} {} {}", esc(&cstr(m, a[0])), a[1], a[2]));
            }
            "Model" => self.model_item("model", m, a[0]),
            "Cargo" => self.model_item("cargo", m, a[0]),
            "Projectile" => {
                let area = self.whole();
                let ang = if a[4] != 0 { format!("{} {} {}", a[5], a[6], a[7]) } else { "- - -".to_string() };
                self.item("projectile", area, &format!("{} {} {} {} {}", esc(&cstr(m, a[0])), a[1], a[2], a[3], ang));
            }
            "Debris" => {
                let area = self.whole();
                self.item("debris", area, &format!("{} {} {} {} {} {} {} {}", esc(&cstr(m, a[0])), a[1], a[2], a[3], a[4], a[5], a[6], a[7]));
            }
            "Shard" => {
                let area = self.whole();
                let c = a[8] as u32 as usize;
                let v: Vec<String> = (0..8).map(|i| ints(m, c + 12 * i, 3).iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")).collect();
                let pic = if a[0] != 0 { self.pic_name(&cstr(m, a[0])) } else { format!("#{}", a[1]) };
                self.item("shard", area, &format!("{} {} {} {} {} {} {} {}", pic, a[2], a[3], a[4], a[5], a[6], a[7], v.join(" ")));
            }
            _ => self.warn_once(format!("display.{} is not hosted", name)),
        }
        0
    }

    /// The screen with the cursor on it, as RGB.
    pub fn present(&mut self) -> Vec<u8> {
        self.flush_model();
        let mut pix = self.r.targets.get("screen").map(|t| t.pix.clone()).unwrap_or_else(|| vec![0; (W * H) as usize]);
        if let Some((name, x, y)) = self.cursor.clone() {
            // a cursor is named by its file and entry; the host steps through the entry's frames (unjudged)
            let name = if name.matches(':').count() == 1 {
                let n = match self.cursor_frames.get(&name) {
                    Some(&n) => n,
                    None => {
                        let mut n = 0;
                        while n < 64 && self.r.picture(&format!("{}:{}", name, n)).is_some() {
                            n += 1;
                        }
                        self.cursor_frames.insert(name.clone(), n);
                        n
                    }
                };
                self.presented += 1;
                format!("{}:{}", name, if n > 0 { (self.presented / 3) % n as u64 } else { 0 })
            } else {
                name
            };
            let mut t = Target::new(W, H);
            t.pix.copy_from_slice(&pix[..(W * H) as usize]);
            self.r.targets.insert("%cursor".into(), t);
            self.run_line(&format!("sprite %cursor 0 0 {} {} {} {} {}", W, H, name, x, y), None);
            if let Some(t) = self.r.targets.remove("%cursor") {
                pix = t.pix;
            }
        }
        let pal = &self.palette;
        let mut rgb = Vec::with_capacity(pix.len() * 3);
        for &p in &pix {
            let i = p as usize * 4;
            rgb.extend_from_slice(&pal[i..i + 3]);
        }
        rgb
    }

    // ------------------------------------------------------------------------------------------------------------
    // files

    fn file(&mut self, name: &str) -> Option<Rc<Vec<u8>>> {
        let key = name.replace('\\', "/").to_ascii_lowercase();
        if let Some(v) = self.cache.get(&key) {
            return v.clone();
        }
        let v = self.r.vfs.read(&key).map(Rc::new);
        // debugging aid: BTM_DUMP="gamedata/sound.tdf,..." writes those files to linuxhost/shots/dump-<name>
        if let (Ok(d), Some(b)) = (std::env::var("BTM_DUMP"), v.as_ref()) {
            if d.split(',').any(|k| k == key) {
                let _ = std::fs::write(format!("/mnt/c/BTM/linuxhost/shots/dump-{}", key.replace('/', "_")), b.as_slice());
            }
        }
        if self.verbose {
            eprintln!("  [files] {} -> {}", key, v.as_ref().map(|d| d.len() as i64).unwrap_or(-1));
        }
        self.cache.insert(key, v.clone());
        v
    }

    fn list(&self, pat: &str) -> Vec<Entry> {
        let n = pat.replace('\\', "/");
        let (dir, pat) = match n.rfind('/') {
            Some(i) => (n[..i].trim_start_matches('/').to_ascii_lowercase(), n[i + 1..].to_string()),
            None => (String::new(), n.clone()),
        };
        match self.listing.get(&dir) {
            Some(l) => l.iter().filter(|e| wild(&pat, &e.name)).cloned().collect(),
            None => Vec::new(),
        }
    }

    fn set_find(m: &mut [u8], fd: usize, e: &Entry) {
        if let Some(s) = m.get_mut(fd..fd + 280) {
            s.fill(0);
            s[0..4].copy_from_slice(&(if e.dir { 0x11u32 } else { 0x01 }).to_le_bytes());
            s[16..20].copy_from_slice(&(if e.dir { 0 } else { e.size }).to_le_bytes());
            let b: Vec<u8> = e.name.chars().map(|c| if (c as u32) < 256 { c as u32 as u8 } else { b'?' }).take(259).collect();
            s[20..20 + b.len()].copy_from_slice(&b);
        }
    }

    fn files(&mut self, m: &mut [u8], name: &str, a: &[i32]) -> i32 {
        match name {
            "OpenRead" => match self.file(&cstr(m, a[0])) {
                Some(data) => {
                    let h = self.next_handle;
                    self.next_handle += 1;
                    self.handles.insert(h, OpenFile { data, pos: 0 });
                    h
                }
                None => 0,
            },
            "Close" => {
                self.handles.remove(&a[0]);
                0
            }
            "Seek" => match self.handles.get_mut(&a[0]) {
                Some(f) => {
                    f.pos = if a[1] == -1 { f.data.len() } else { (a[1].max(0) as usize).min(f.data.len()) };
                    0
                }
                None => -1,
            },
            "Tell" => self.handles.get(&a[0]).map(|f| f.pos as i32).unwrap_or(-1),
            "Read" => match self.handles.get_mut(&a[0]) {
                Some(f) => {
                    let n = (a[2].max(0) as usize).min(f.data.len() - f.pos);
                    let buf = a[1] as u32 as usize;
                    match m.get_mut(buf..buf + n) {
                        Some(d) => {
                            d.copy_from_slice(&f.data[f.pos..f.pos + n]);
                            f.pos += n;
                            n as i32
                        }
                        None => -1,
                    }
                }
                None => -1,
            },
            "Length" => self.handles.get(&a[0]).map(|f| f.data.len() as i32).unwrap_or(0),
            "LengthByName" => self.file(&cstr(m, a[0])).map(|d| d.len() as i32).unwrap_or(0),
            "ReadAt" => match self.file(&cstr(m, a[0])) {
                Some(d) => {
                    if a[2] < 0 || a[2] as usize > d.len() {
                        return 0;
                    }
                    let pos = a[2] as usize;
                    let n = (a[3].max(0) as usize).min(d.len() - pos);
                    let buf = a[1] as u32 as usize;
                    match m.get_mut(buf..buf + n) {
                        Some(dst) => {
                            dst.copy_from_slice(&d[pos..pos + n]);
                            a[1]
                        }
                        None => 0,
                    }
                }
                None => 0,
            },
            "MatchWildcard" => wild(&cstr(m, a[1]), &cstr(m, a[0])) as i32,
            "FindFirst" => {
                let (state, rec) = (a[2], a[3]);
                // as harness2.js: the whole listing is one source (state 0, or the disk with the archives asked for)
                if (state == -1 && rec & 255 == 0) || state >= 1 || a[1] == 0 {
                    return -1;
                }
                let l = self.list(&cstr(m, a[0]));
                if l.is_empty() {
                    return -1;
                }
                let h = self.next_find;
                self.next_find += 1;
                Self::set_find(m, a[1] as u32 as usize, &l[0]);
                self.finds.insert(h, Find { list: l, i: 0 });
                h
            }
            "FindNext" => match self.finds.get_mut(&a[0]) {
                Some(f) => {
                    f.i += 1;
                    if f.i >= f.list.len() {
                        return -1;
                    }
                    let e = f.list[f.i].clone();
                    Self::set_find(m, a[1] as u32 as usize, &e);
                    0
                }
                None => -1,
            },
            "FindClose" => {
                self.finds.remove(&a[0]);
                0
            }
            "CountDirectoryEntries" => self.list(&cstr(m, a[0])).iter().filter(|e| a[1] == 0 || e.dir).count() as i32,
            _ => {
                self.warn_once(format!("files.{} is not hosted", name));
                0
            }
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // sound

    fn sound(&mut self, name: &str, by_table: bool) -> Option<Rc<audio::Sound>> {
        let key = format!("{}{}", if by_table { "t:" } else { "f:" }, name.to_ascii_uppercase());
        if let Some(s) = self.sounds.get(&key) {
            return s.clone();
        }
        let mut file = name.to_string();
        if by_table {
            if self.sound_table.is_none() {
                let t = self.r.vfs.read("gamedata/allsound.tdf").map(|b| audio::sound_table(&b)).unwrap_or_default();
                self.sound_table = Some(t);
            }
            if let Some(f) = self.sound_table.as_ref().and_then(|t| t.get(&name.to_ascii_uppercase())) {
                file = f.clone();
            }
        }
        let path = if by_table || !file.contains(['/', '\\']) {
            let stem = match file.rfind('.') {
                Some(i) => &file[..i],
                None => &file[..],
            };
            format!("sounds/{}.wav", stem)
        } else {
            file.replace('\\', "/")
        };
        let s = self.r.vfs.read(&path).map(|b| Rc::new(audio::decode(&b)));
        if s.is_none() {
            self.warn_once(format!("no sound \"{}\" ({})", name, path));
        }
        self.sounds.insert(key, s.clone());
        s
    }

    fn play(&mut self, name: &str, by_table: bool, vol: i32, looping: bool, stream: bool) {
        if self.verbose {
            eprintln!("  [sound] {} {}", name, vol);
        }
        let Some(mixer) = self.mixer.clone() else { return };
        let Some(s) = self.sound(name, by_table) else { return };
        let mut mx = mixer.lock().unwrap();
        if stream {
            mx.voices.retain(|v| !v.stream);
        }
        if mx.voices.len() < 32 {
            mx.voices.push(audio::Voice { data: s.data.clone(), pos: 0.0, step: s.rate as f64 / audio::RATE as f64, gain: audio::gain(vol), looping, stream });
        }
    }

    fn sounds(&mut self, m: &[u8], name: &str, a: &[i32]) -> i32 {
        match name {
            "Play" => self.play(&cstr(m, a[0]), true, a[1], false, false),
            "Loop" => self.play(&cstr(m, a[0]), true, a[1], true, false),
            "PlayFile" => self.play(&cstr(m, a[0]), false, a[1], false, false),
            "Wav" => self.play(&cstr(m, a[0]), true, 0, false, true),
            "WavLoop" => self.play(&cstr(m, a[0]), true, 0, true, true),
            "WavFile" => self.play(&cstr(m, a[0]), false, 0, false, true),
            "StopAll" => {
                if let Some(mx) = &self.mixer {
                    mx.lock().unwrap().voices.clear();
                }
            }
            "StopStream" => {
                if let Some(mx) = &self.mixer {
                    mx.lock().unwrap().voices.retain(|v| !v.stream);
                }
            }
            _ => self.warn_once(format!("sound.{} is not hosted", name)),
        }
        0
    }

    // ------------------------------------------------------------------------------------------------------------

    pub fn call(&mut self, m: &mut [u8], group: &str, name: &str, a: &[i32]) -> i32 {
        match group {
            "display" => self.display(m, name, a),
            "files" => self.files(m, name, a),
            "sound" => self.sounds(m, name, a),
            "interface" => match name {
                // The record is the module's `PresentationMatch` (interfaces/presentation.h); the host plays the match with
                // a `MatchSource` (matchsrc.rs), so the answer is 0, the match is on.
                "StartMatch" => {
                    let setup = parse_match(m, a[0]);
                    if self.verbose {
                        eprintln!("  [interface] StartMatch {:?}", setup);
                    }
                    self.started = Some(setup);
                    0
                }
                _ => {
                    if name == "Scroll" {
                        self.scroll = (a[1], a[2]);
                    }
                    if self.verbose {
                        eprintln!("  [interface] {} {:?}", name, a);
                    }
                    0
                }
            },
            "commands" => {
                if name == "Send" {
                    let (p, n) = (a[0] as u32 as usize, a[1].max(0) as usize);
                    if let Some(b) = m.get(p..p + n) {
                        if self.verbose {
                            eprintln!("  {}", describe_send(b));
                        }
                        self.sent.push(b.to_vec());
                    }
                } else if self.verbose {
                    eprintln!("  [commands] {} {:?}", name, a);
                }
                0
            }
            _ => {
                self.warn_once(format!("{}.{} is not hosted", group, name));
                0
            }
        }
    }
}
