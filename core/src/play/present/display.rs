//! The display recorder: what the module's `display` calls become, as the lines of the display list (docs/display-log.md), the layers of
//! their items and the digest of each frame. Nothing is rasterised. Whatever depends on the game's files (a GAF picture's size, a font's
//! widths) is read through `host.files`; a file that is missing makes the item that needs it empty, which the list leaves out.
use std::collections::HashMap;
use std::rc::Rc;

/// `HB(data)`: the 64-bit hash of docs/trace-format.md, section 3, applied once to the bytes.
pub fn hb(data: &[u8]) -> u64 {
    const PRIME: u64 = 0x100000001B3;
    let mut h: u64 = 0xCBF29CE484222325;
    let mut i = 0;
    while data.len() - i >= 8 {
        let w = u64::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3], data[i + 4], data[i + 5], data[i + 6], data[i + 7]]);
        h = (h ^ w).wrapping_mul(PRIME);
        i += 8;
    }
    while i < data.len() {
        h = (h ^ data[i] as u64).wrapping_mul(PRIME);
        i += 1;
    }
    h
}

/// The 64-bit FNV-1a, one byte at a time (the `sh` of scopes.txt).
pub fn fnv1a(data: &[u8]) -> u64 {
    let mut h: u64 = 0xCBF29CE484222325;
    for b in data {
        h = (h ^ *b as u64).wrapping_mul(0x100000001B3);
    }
    h
}

/// A name as the log spells it for a field that may be empty: `-` for the empty name, `%2D` for the name `-`.
pub fn name_field(s: &[u8]) -> String {
    if s.is_empty() {
        return "-".to_string();
    }
    if s == b"-" {
        return "%2D".to_string();
    }
    s.iter().map(|b| *b as char).collect()
}

/// `name_field` appended to `out`.
pub fn push_name_field(out: &mut String, s: &[u8]) {
    match s {
        [] => out.push('-'),
        b"-" => out.push_str("%2D"),
        _ => out.extend(s.iter().map(|b| *b as char)),
    }
}

/// `v` in decimal appended to `out`, as `write!` of a `{}` does. A frame has thousands of these, and the general formatter costs more than
/// the rest of the call.
pub fn push_int(out: &mut String, v: i32) {
    let mut digits = [0u8; 11];
    let (mut at, mut left) = (digits.len(), v.unsigned_abs());
    loop {
        at -= 1;
        digits[at] = b'0' + (left % 10) as u8;
        left /= 10;
        if left == 0 {
            break;
        }
    }
    if v < 0 {
        at -= 1;
        digits[at] = b'-';
    }
    out.push_str(std::str::from_utf8(&digits[at..]).unwrap_or_default());
}

/// Each of `vs` appended to `out` after a space.
pub fn push_ints(out: &mut String, vs: &[i32]) {
    for v in vs {
        out.push(' ');
        push_int(out, *v);
    }
}

/// The bytes of a spelled name: every `%XX` decoded.
pub fn unspell(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    let hex = |c: Option<&u8>| -> Option<u8> { c.and_then(|c| (*c as char).to_digit(16)).map(|d| d as u8) };
    while i < s.len() {
        if s[i] == b'%' {
            if let (Some(a), Some(b)) = (hex(s.get(i + 1)), hex(s.get(i + 2))) {
                out.push(a * 16 + b);
                i += 3;
                continue;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    out
}

pub type Rect = [i32; 4];

pub fn inter(a: Rect, b: Rect) -> Rect {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}
pub fn nonempty(a: Rect) -> bool {
    a[0] < a[2] && a[1] < a[3]
}

/// One item of a frame.
#[derive(Clone)]
pub struct Item {
    pub line: String,
    pub target: String,
    pub area: Rect,
    pub reads: Option<String>,
    /// 0 battle, 1 interface, 2 frontend
    pub scope: u8,
    pub layer: i32,
}

/// A made picture: size and origin.
#[derive(Clone, Copy)]
pub struct Pic {
    pub w: i32,
    pub h: i32,
    pub xo: i32,
    pub yo: i32,
    /// `HB` of the picture's pixels (the name of a `pixels` item that the module gave by its target's name)
    pub hash: u64,
}

#[derive(Clone)]
pub struct Surface {
    pub base: Vec<u8>,
    pub log: String,
    pub w: i32,
    pub h: i32,
    pub live: bool,
    pub used: bool,
}

#[derive(Default, Clone)]
pub struct Frame {
    pub number: i32,
    pub tick: i32,
    pub steps: i32,
    pub items: Vec<Item>,
    pub cursor: String,
    pub open: bool,
    pub has_view: bool,
}

thread_local! {
    /// Diagnostic: a frame of the stored display list of the scenario to compare with (its number and its lines).
    pub static REF_FRAME: std::cell::Cell<Option<(u32, &'static str)>> = std::cell::Cell::new(None);
}

thread_local! {
    /// Diagnostic: what the last view's debris rows hold (shadow animation tables and the first rows with a shadow).
    pub static DEBRIS_DIAG: std::cell::RefCell<String> = Default::default();
}

thread_local! {
    /// Diagnostic: the camera's follow fields of the last view.
    pub static FOLLOW_DIAG: std::cell::RefCell<String> = Default::default();
}

thread_local! {
    /// Diagnostic: the pictures of frame 2 (the load frame) by name and hash.
    pub static FRAME2: std::cell::RefCell<String> = Default::default();
}

/// What a frame's digest gives: the digest line and the scopes line fields.
pub struct Closed {
    pub digest: String,
    /// per scope (battle, interface, frontend): count, ordered, set
    pub scopes: [(u32, u64, u64); 3],
    pub frame_line: String,
    pub lines: Vec<String>,
}

/// What a live host draws, in the order the module asked for it.
#[derive(Clone)]
pub enum LiveOp {
    Line(String),
    Picture { keys: Vec<String>, w: i32, h: i32, xo: i32, yo: i32, transparent: i32, pix: Vec<u8> },
    FromTarget { keys: Vec<String>, target: String, rect: Rect },
    Palette(Vec<u8>),
    /// The screen takes this size.
    Screen(i32, i32),
    /// The surface a scaled battle view is drawn on takes this size.
    View(String, i32, i32),
    /// That surface's battle rect is shown in the rect of the screen.
    ShowView { view: String, from: Rect, to: Rect },
}

/// The names the list may give a made picture.
pub fn picture_keys(name: &[u8], p: &Pic) -> Vec<String> {
    let n = name_field(name);
    let long = format!("@{n}:{}x{}:{:016x}", p.w, p.h, p.hash);
    vec![n, long]
}

#[derive(Default, Clone)]
pub struct Display {
    /// Set by a live host, which takes the operations after each frame.
    pub live: Option<Vec<LiveOp>>,
    pub frame: Frame,
    pub palette: u64,
    pub palette_set: bool,
    pub surfaces: Vec<Surface>,
    pub taken: Vec<String>,
    pub cur: usize,
    pub clip: Rect,
    pub pictures: HashMap<Vec<u8>, Pic>,
    gafs: HashMap<String, Option<Rc<files::gaf::GafMetadata>>>,
    /// `gaf_rect`'s answers, by picture name
    gaf_rects: HashMap<Vec<u8>, Option<Rect>>,
    /// A buffer the sprite imports build their fields in, kept between calls
    pub fields: String,
    fonts: HashMap<String, Option<Rc<files::fnt::Fnt>>>,
    /// the full list of every frame (CORE_DISPLAYLIST), when asked for
    pub list: Option<String>,
    /// the frames closed since the last `take_closed`
    pub closed_frames: u32,
}

impl Display {
    pub fn ensure(&mut self) {
        if self.surfaces.is_empty() {
            self.surfaces.push(Surface { base: b"screen".to_vec(), log: "screen".to_string(), w: 640, h: 480, live: true, used: false });
            self.cur = 0;
            self.clip = [0, 0, 640, 480];
        }
    }

    pub fn begin(&mut self, number: i32, tick: i32, steps: i32, has_view: bool) {
        self.surfaces.retain(|s| s.live);
        if self.surfaces.iter().all(|s| s.base.as_slice() != b"screen") {
            self.surfaces.insert(0, Surface { base: b"screen".to_vec(), log: "screen".to_string(), w: 640, h: 480, live: true, used: false });
        }
        for s in self.surfaces.iter_mut() {
            s.used = false;
        }
        self.taken.clear();
        self.cur = self.surfaces.iter().position(|s| s.base.as_slice() == b"screen").unwrap_or(0);
        let s = &self.surfaces[self.cur];
        self.clip = [0, 0, s.w, s.h];
        self.frame = Frame { number, tick, steps, items: Vec::new(), cursor: String::new(), open: true, has_view };
    }

    fn taken_name(&self, name: &str) -> bool {
        self.taken.iter().any(|t| t == name) || self.surfaces.iter().any(|s| s.live && s.log == name)
    }

    pub fn target_create(&mut self, name: &[u8], w: i32, h: i32) {
        if name == b"screen" {
            let s = &mut self.surfaces[0];
            if let Some(l) = self.live.as_mut() {
                (s.w, s.h) = (w, h);
                l.push(LiveOp::Screen(w, h));
                if self.cur == 0 {
                    self.clip = [0, 0, w, h];
                }
                return;
            }
            s.w = s.w.max(w);
            s.h = s.h.max(h);
            return;
        }
        let nm: String = name.iter().map(|b| *b as char).collect();
        let suffixed = match nm.rfind('#') {
            Some(p) => p + 1 < nm.len() && nm[p + 1..].bytes().all(|b| b.is_ascii_digit()),
            None => false,
        };
        let log = if suffixed || !self.taken_name(&nm) {
            nm
        } else {
            let mut n = 2;
            loop {
                let c = format!("{nm}#{n}");
                if !self.taken_name(&c) {
                    break c;
                }
                n += 1;
            }
        };
        self.surfaces.push(Surface { base: name.to_vec(), log, w, h, live: true, used: false });
    }

    /// The surface of a scaled battle view, as the target.
    pub fn view_create(&mut self, name: &str, w: i32, h: i32) {
        if self.find(name.as_bytes()).is_none() {
            self.target_create(name.as_bytes(), w, h);
        }
        if let Some(i) = self.find(name.as_bytes()) {
            (self.surfaces[i].w, self.surfaces[i].h) = (w, h);
            let log = self.surfaces[i].log.clone();
            if let Some(l) = self.live.as_mut() {
                l.push(LiveOp::View(log, w, h));
            }
        }
        self.target(name.as_bytes());
    }

    /// The screen shows the view of the surface that is the target, and is the target from here on, clipped to it.
    pub fn view_show(&mut self) {
        let rect = |s: &Surface| [128, 32, s.w, s.h - 32];
        let (view, from) = (self.cur_name(), rect(&self.surfaces[self.cur]));
        self.target(b"screen");
        let to = rect(&self.surfaces[self.cur]);
        if let Some(l) = self.live.as_mut().filter(|_| view != "screen") {
            l.push(LiveOp::ShowView { view, from, to });
        }
        self.set_clip(to[0], to[1], to[2], to[3]);
    }

    /// The newest live surface of that name.
    pub fn find(&self, name: &[u8]) -> Option<usize> {
        self.surfaces.iter().rposition(|s| s.live && s.base.as_slice() == name)
    }

    pub fn target_free(&mut self, name: &[u8]) -> bool {
        match self.find(name) {
            Some(i) => {
                let s = &mut self.surfaces[i];
                s.live = false;
                if s.used {
                    let l = s.log.clone();
                    self.taken.push(l);
                }
                true
            }
            None => false,
        }
    }

    pub fn target(&mut self, name: &[u8]) -> bool {
        match self.find(name) {
            Some(i) => {
                self.cur = i;
                let s = &self.surfaces[i];
                self.clip = [0, 0, s.w, s.h];
                true
            }
            None => false,
        }
    }

    pub fn set_clip(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let s = &self.surfaces[self.cur];
        self.clip = [x0.max(0), y0.max(0), x1.min(s.w), y1.min(s.h)];
    }

    pub fn cur_name(&self) -> String {
        self.surfaces[self.cur].log.clone()
    }

    /// Adds an item whose area is `area` (cut to the clip by the caller where the kind says so); an empty area is left out.
    pub fn add(&mut self, kind: &str, area: Rect, fields: &str, reads: Option<String>) {
        if !nonempty(area) {
            return;
        }
        let surf = &mut self.surfaces[self.cur];
        surf.used = true;
        let mut line = String::with_capacity(kind.len() + surf.log.len() + fields.len() + 48);
        line.push_str(kind);
        line.push(' ');
        line.push_str(&surf.log);
        push_ints(&mut line, &area);
        if !fields.is_empty() {
            line.push(' ');
            line.push_str(fields);
        }
        if let Some(l) = self.live.as_mut() {
            // a live host draws the line and keeps no log of the frame (see `end`)
            l.push(LiveOp::Line(line));
            return;
        }
        let battle = [128, 32, surf.w, surf.h - 32];
        let scope = if !self.frame.has_view {
            2
        } else if surf.base.as_slice() == b"screen" && self.clip[0] >= battle[0] && self.clip[1] >= battle[1] && self.clip[2] <= battle[2] && self.clip[3] <= battle[3] {
            0
        } else {
            1
        };
        let target = surf.log.clone();
        self.frame.items.push(Item { line, target, area, reads, scope, layer: 0 });
    }

    pub fn mark_read(&mut self, idx: usize) {
        self.surfaces[idx].used = true;
    }

    // ---- pictures

    /// `picture_rect` with the name the log gives the picture written to `out`, which for a picture of a GAF file (nearly every
    /// sprite) takes no string of its own.
    pub fn picture_rect_into(&mut self, files: Option<&files::vfs::GameFiles>, name: &[u8], out: &mut String) -> (Option<Rect>, Option<String>) {
        if name.starts_with(b"target:") || name.first() == Some(&b'@') || name.first() == Some(&b'?') {
            let (r, shown, reads) = self.picture_rect(files, name);
            out.push_str(&shown);
            return (r, reads);
        }
        push_name_field(out, name);
        (self.gaf_rect(files, name), None)
    }

    /// The rectangle of a picture relative to its origin (left, top, right, bottom), and the name the log gives it.
    pub fn picture_rect(&mut self, files: Option<&files::vfs::GameFiles>, name: &[u8]) -> (Option<Rect>, String, Option<String>) {
        if let Some(rest) = name.strip_prefix(b"target:") {
            if let Some(i) = self.find(rest) {
                self.mark_read(i);
                let s = &self.surfaces[i];
                return (Some([0, 0, s.w, s.h]), format!("target:{}", s.log), Some(s.log.clone()));
            }
            return (None, name_field(name), None);
        }
        let shown = name_field(name);
        if name.first() == Some(&b'@') || name.first() == Some(&b'?') {
            if let Some(p) = self.pictures.get(name) {
                return (Some([-p.xo, -p.yo, p.w - p.xo, p.h - p.yo]), shown, None);
            }
            // a name that no `Picture` made: its size is in the name
            let s: String = name.iter().map(|b| *b as char).collect();
            let parts: Vec<&str> = s.trim_start_matches('?').split(':').collect();
            if parts.len() >= 2 {
                let sz = parts[parts.len() - 2];
                if let Some((a, b)) = sz.split_once('x') {
                    if let (Ok(w), Ok(h)) = (a.parse::<i32>(), b.parse::<i32>()) {
                        return (Some([0, 0, w, h]), shown, None);
                    }
                }
            }
            return (None, shown, None);
        }
        (self.gaf_rect(files, name), shown, None)
    }

    /// The rectangle of a picture of a GAF file, by its name. It is the same for a name all session long (the game's files and the
    /// cache of `gafs` do not change), and a frame asks for hundreds, so it is kept once found.
    fn gaf_rect(&mut self, files: Option<&files::vfs::GameFiles>, name: &[u8]) -> Option<Rect> {
        if let Some(r) = self.gaf_rects.get(name) {
            return *r;
        }
        let r = self.gaf_rect_uncached(files, name);
        self.gaf_rects.insert(name.to_vec(), r);
        r
    }

    fn gaf_rect_uncached(&mut self, files: Option<&files::vfs::GameFiles>, name: &[u8]) -> Option<Rect> {
        let dec = unspell(name);
        let s = dec.as_slice();
        // split from the right
        let mut end = s.len();
        let mut offs: Option<(i32, i32)> = None;
        let last_colon = s.iter().rposition(|b| *b == b':')?;
        if s[last_colon + 1..end].contains(&b',') {
            let t = std::str::from_utf8(&s[last_colon + 1..end]).ok()?;
            let (a, b) = t.split_once(',')?;
            offs = Some((a.parse().ok()?, b.parse().ok()?));
            end = last_colon;
        }
        let c2 = s[..end].iter().rposition(|b| *b == b':')?;
        let frame: usize = std::str::from_utf8(&s[c2 + 1..end]).ok()?.parse().ok()?;
        let c1 = s[..c2].iter().rposition(|b| *b == b':')?;
        let entry = &s[c1 + 1..c2];
        let file: Vec<u8> = s[..c1].iter().map(|b| if *b == b'/' { b'\\' } else { *b }).collect();
        let key: String = file.iter().map(|b| *b as char).collect();
        if !self.gafs.contains_key(&key) {
            let g = files.and_then(|f| match f.load(&file) {
                files::vfs::LoadOutcome::Data(d) => files::gaf::GafMetadata::parse(&d).ok().map(Rc::new),
                _ => None,
            });
            self.gafs.insert(key.clone(), g);
        }
        let g = self.gafs.get(&key)?.as_ref()?;
        let e = g.entries.iter().find(|e| e.name.eq_ignore_ascii_case(entry))?;
        let f = &e.frames.get(frame)?.frame;
        if f.subframe_count != 0 && !f.subframes.is_empty() {
            let mut r: Option<Rect> = None;
            for sf in &f.subframes {
                let (xo, yo) = (sf.x_offset as i32, sf.y_offset as i32);
                let q = [-xo, -yo, sf.width as i32 - xo, sf.height as i32 - yo];
                r = Some(match r {
                    None => q,
                    Some(p) => [p[0].min(q[0]), p[1].min(q[1]), p[2].max(q[2]), p[3].max(q[3])],
                });
            }
            return r;
        }
        let (xo, yo) = offs.unwrap_or((f.x_offset as i32, f.y_offset as i32));
        Some([-xo, -yo, f.width as i32 - xo, f.height as i32 - yo])
    }

    /// The glyph widths of a font (name lower case, without extension), the font's height.
    pub fn font(&mut self, files: Option<&files::vfs::GameFiles>, name: &[u8]) -> Option<Rc<files::fnt::Fnt>> {
        let key: String = unspell(name).iter().map(|b| (*b as char).to_ascii_lowercase()).collect();
        if !self.fonts.contains_key(&key) {
            let path = format!("fonts\\{key}.fnt");
            let f = files.and_then(|f| match f.load(path.as_bytes()) {
                files::vfs::LoadOutcome::Data(d) => files::fnt::Fnt::parse(&d).ok().map(Rc::new),
                _ => None,
            });
            self.fonts.insert(key.clone(), f);
        }
        self.fonts.get(&key)?.clone()
    }

    /// A `text` item, with a spelled font name and text: left out when it isn't wholly inside the clip, or the font isn't there.
    pub fn text(&mut self, files: Option<&files::vfs::GameFiles>, font: &[u8], [fore, back, key]: [i32; 3], x: i32, y: i32, text: &[u8]) {
        let Some(fnt) = self.font(files, font) else { return };
        let raw = unspell(text);
        let mut width: i32 = 0;
        for b in raw.iter() {
            if *b == 0 || *b == 10 {
                break;
            }
            if let Some(g) = fnt.glyph(*b) {
                width += g.width as i32;
            }
        }
        let hh = fnt.height as i32;
        let cl = self.clip;
        let (cr, cb) = (cl[2] - 1, cl[3] - 1);
        let (x1, y1) = (x.wrapping_add(width), y.wrapping_add(hh));
        let inside = x >= cl[0] && x <= cr && x1 >= cl[0] && x1 <= cr && y >= cl[1] && y <= cb && y1 >= cl[1] && y1 <= cb;
        if !inside {
            return;
        }
        let f = format!("{} {fore} {back} {key} {x} {y} {}", name_field(font), name_field(text));
        self.add("text", [x, y, x1, y1], &f, None);
    }

    // ---- the frame's end

    /// Layers, digests; the frame is closed.
    pub fn end(&mut self) -> Closed {
        if self.live.is_some() {
            // A live host has drawn the operations as they came and writes no display log: the layers and the digests of the
            // log, which cost more than the frame's drawing orders themselves, are not made.
            self.frame.open = false;
            self.taken.clear();
            self.closed_frames += 1;
            return Closed { digest: String::new(), scopes: [(0, 0, 0); 3], frame_line: String::new(), lines: Vec::new() };
        }
        assign_layers(&mut self.frame.items);
        let f = &self.frame;
        let pal = if self.palette_set { self.palette } else { hb(&[0u8; 1024]) };
        let frame_line = format!("frame {} {} {} {:016x}", f.number, f.tick, f.steps, pal);
        let cursor = if f.cursor.is_empty() { "cursor - - -".to_string() } else { f.cursor.clone() };
        let mut ordered = Vec::with_capacity(f.items.len() * 64 + 256);
        let mut lines = Vec::new();
        ordered.extend_from_slice(frame_line.as_bytes());
        ordered.push(b'\n');
        // each item's `layer line`, once: the set digest and the scopes' read the same sorted list
        let mut keys: Vec<(String, u8)> = Vec::with_capacity(f.items.len());
        for it in &f.items {
            ordered.extend_from_slice(it.line.as_bytes());
            ordered.push(b'\n');
            keys.push((format!("{} {}", it.layer, it.line), it.scope));
        }
        ordered.extend_from_slice(cursor.as_bytes());
        ordered.push(b'\n');
        keys.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let mut set = Vec::with_capacity(ordered.len() + 64);
        set.extend_from_slice(frame_line.as_bytes());
        set.push(b'\n');
        for (l, _) in &keys {
            set.extend_from_slice(l.as_bytes());
            set.push(b'\n');
        }
        set.extend_from_slice(cursor.as_bytes());
        set.push(b'\n');
        let digest = format!("{} {} {} {:016x} {:016x}", f.number, f.tick, f.items.len(), hb(&ordered), hb(&set));
        // the scopes
        let owner = if f.has_view { 1 } else { 2 };
        let mut scopes = [(0u32, 0u64, 0u64); 3];
        for s in 0..3u8 {
            let mut o = Vec::new();
            if s == owner {
                o.extend_from_slice(frame_line.as_bytes());
                o.push(b'\n');
            }
            let mut n = 0;
            for it in f.items.iter().filter(|i| i.scope == s) {
                n += 1;
                o.extend_from_slice(it.line.as_bytes());
                o.push(b'\n');
            }
            let mut st = Vec::new();
            if s == owner {
                st.extend_from_slice(frame_line.as_bytes());
                st.push(b'\n');
            }
            for (l, sc) in &keys {
                if *sc == s {
                    st.extend_from_slice(l.as_bytes());
                    st.push(b'\n');
                }
            }
            if s == owner {
                o.extend_from_slice(cursor.as_bytes());
                o.push(b'\n');
                st.extend_from_slice(cursor.as_bytes());
                st.push(b'\n');
            }
            scopes[s as usize] = (n, hb(&o), hb(&st));
        }
        if let Some(list) = self.list.as_mut() {
            list.push_str(&frame_line);
            list.push('\n');
            for it in &f.items {
                list.push_str(&it.line);
                list.push('\n');
            }
            list.push_str(&cursor);
            list.push('\n');
        }
        if let Some((n, text)) = REF_FRAME.with(|r| r.get()) {
            if self.frame.number == n as i32 {
                let mine: Vec<String> = self.frame.items.iter().map(|i| i.line.clone()).collect();
                let theirs: Vec<&str> = text.lines().skip(1).filter(|l| !l.starts_with("cursor") && !l.starts_with("picture ")).collect();
                let mut only_mine: Vec<&String> = mine.iter().collect();
                let mut only_ref: Vec<&str> = Vec::new();
                for t in &theirs {
                    if let Some(p) = only_mine.iter().position(|m| m.as_str() == *t) {
                        only_mine.remove(p);
                    } else {
                        only_ref.push(t);
                    }
                }
                let first_diff = match (only_mine.first(), only_ref.first()) {
                    (Some(a), Some(b)) => {
                        let (a, b): (Vec<&str>, Vec<&str>) = (a.split(' ').collect(), b.split(' ').collect());
                        let k = (0..a.len().min(b.len())).find(|&k| a[k] != b[k]).unwrap_or(0);
                        let more: Vec<String> = (k..a.len().min(b.len())).filter(|&j| a[j] != b[j]).take(4).map(|j| format!("{}:{}/{}", j, a[j], b[j])).collect();
                        format!(" @{}", more.join(" "))
                    }
                    _ => String::new(),
                };
                let hdr = {
                    let rc = text.lines().find(|l| l.starts_with("cursor")).unwrap_or("");
                    let rf = text.lines().next().unwrap_or("");
                    format!("{}{}", if rf != frame_line { format!(" FRAME {} / {}", frame_line, rf) } else { String::new() }, if rc != cursor { format!(" CUR {} / {}", cursor, rc) } else { String::new() })
                };
                let order = match (0..mine.len().min(theirs.len())).find(|&k| mine[k] != theirs[k]) {
                    Some(k) if only_mine.is_empty() && only_ref.is_empty() => format!(" ORDER@{} {} / {}", k, mine[k].chars().take(60).collect::<String>(), theirs[k].chars().take(60).collect::<String>()),
                    _ => String::new(),
                };
                let brief = |v: &[&String]| -> String { v.iter().take(14).map(|l| { let p: Vec<&str> = l.split(' ').collect(); format!("{}:{}", p[0], p.get(6).map(|x| x.chars().rev().take(9).collect::<String>().chars().rev().collect::<String>()).unwrap_or_default()) }).collect::<Vec<_>>().join(",") };
                let brief_ref = |v: &[&str]| -> String { v.iter().take(14).map(|l| { let p: Vec<&str> = l.split(' ').collect(); format!("{}:{}", p[0], p.get(6).map(|x| x.chars().rev().take(9).collect::<String>().chars().rev().collect::<String>()).unwrap_or_default()) }).collect::<Vec<_>>().join(",") };
                let lists = if only_mine.len() + only_ref.len() > 2 { format!(" M[{}] R[{}]", brief(&only_mine), brief_ref(&only_ref)) } else { String::new() };
                let cut = |s: &str| -> String { s.chars().take(40).collect() };
                let t = if !lists.is_empty() { format!("REF{} items {} vs {} m{} r{}{}", n, mine.len(), theirs.len(), only_mine.len(), only_ref.len(), lists) } else { format!(
                    "REF{}{} items {} vs {} | mine-only {} {} | ref-only {} {}",
                    n,
                    first_diff,
                    mine.len(),
                    theirs.len(),
                    only_mine.len(),
                    only_mine.first().map(|s| cut(s)).unwrap_or_default(),
                    only_ref.len(),
                    only_ref.first().map(|s| cut(s)).unwrap_or_default()
                ) + &hdr + &order + &FOLLOW_DIAG.with(|d| d.borrow().clone()) + &DEBRIS_DIAG.with(|d| d.borrow().clone()) };
                FRAME2.with(|d| *d.borrow_mut() = t);
            }
        }
        if self.frame.number == 2 && REF_FRAME.with(|r| r.get()).is_none() {
            let mut t = format!("pal {}", frame_line.rsplit(' ').next().unwrap_or(""));
            for it in &self.frame.items {
                let tok = it.line.rsplit(' ').next().unwrap_or("");
                let kind = it.line.split(' ').next().unwrap_or("");
                t.push_str(&format!(" {}:{}", &kind[..kind.len().min(2)], &tok[tok.len().saturating_sub(36)..]));
            }
            FRAME2.with(|d| *d.borrow_mut() = t);
        }
        lines.push(frame_line.clone());
        self.frame.open = false;
        self.taken.clear();
        self.closed_frames += 1;
        Closed { digest, scopes, frame_line, lines }
    }
}

// ---- the layers (docs/display-log.md, "Which orders count"; the algorithm of tools/displaylog.py)

const CELL_SHIFT: i32 = 6;
const MAX_CELLS: i32 = 64;

fn overlaps(a: Rect, b: Rect) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

#[derive(Default)]
struct Surf {
    cells: HashMap<(i32, i32), Vec<Vec<Rect>>>,
    big: Vec<Vec<Rect>>,
    everything: Vec<Vec<Rect>>,
    max_draw: i32,
    max_read: i32,
}

fn put(by_layer: &mut Vec<Vec<Rect>>, layer: i32, area: Rect) {
    while by_layer.len() as i32 <= layer {
        by_layer.push(Vec::new());
    }
    by_layer[layer as usize].push(area);
}

fn scan(by_layer: &[Vec<Rect>], area: Rect, best: i32) -> i32 {
    let mut layer = by_layer.len() as i32 - 1;
    while layer > best {
        for o in &by_layer[layer as usize] {
            if overlaps(area, *o) {
                return layer;
            }
        }
        layer -= 1;
    }
    best
}

fn span(a: Rect) -> (i32, i32, i32, i32) {
    (a[0] >> CELL_SHIFT, a[1] >> CELL_SHIFT, (a[2] - 1) >> CELL_SHIFT, (a[3] - 1) >> CELL_SHIFT)
}

impl Surf {
    fn new() -> Surf {
        Surf { max_draw: -1, max_read: -1, ..Default::default() }
    }
    fn add(&mut self, area: Rect, layer: i32) {
        put(&mut self.everything, layer, area);
        self.max_draw = self.max_draw.max(layer);
        let (cx0, cy0, cx1, cy1) = span(area);
        if (cx1 - cx0 + 1) * (cy1 - cy0 + 1) > MAX_CELLS {
            put(&mut self.big, layer, area);
            return;
        }
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                put(self.cells.entry((cx, cy)).or_default(), layer, area);
            }
        }
    }
    fn query(&self, area: Rect) -> i32 {
        let (cx0, cy0, cx1, cy1) = span(area);
        if (cx1 - cx0 + 1) * (cy1 - cy0 + 1) > MAX_CELLS {
            return scan(&self.everything, area, -1);
        }
        let mut best = scan(&self.big, area, -1);
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                if let Some(c) = self.cells.get(&(cx, cy)) {
                    best = scan(c, area, best);
                }
            }
        }
        best
    }
}

pub fn assign_layers(items: &mut [Item]) {
    let mut surfaces: HashMap<String, Surf> = HashMap::new();
    for it in items.iter_mut() {
        let mine = surfaces.entry(it.target.clone()).or_insert_with(Surf::new);
        let mut depends = mine.query(it.area).max(mine.max_read);
        if let Some(r) = &it.reads {
            let src = surfaces.entry(r.clone()).or_insert_with(Surf::new);
            depends = depends.max(src.max_draw);
        }
        it.layer = depends + 1;
        let mine = surfaces.get_mut(&it.target).unwrap();
        mine.add(it.area, it.layer);
        if let Some(r) = &it.reads {
            let src = surfaces.get_mut(r).unwrap();
            src.max_read = src.max_read.max(it.layer);
        }
    }
}

#[cfg(test)]
mod int_tests {
    use super::*;

    #[test]
    fn an_integer_is_written_as_the_formatter_writes_it() {
        let mut v = vec![0, 1, -1, 9, 10, -10, 99, 100, 12345, i32::MAX, i32::MIN, i32::MIN + 1];
        for k in 0..32 {
            v.extend([1i32.wrapping_shl(k), (-1i32).wrapping_shl(k), 1i32.wrapping_shl(k).wrapping_sub(1), 0x9e3779b9u32.wrapping_mul(k + 1) as i32]);
        }
        let mut out = String::new();
        push_ints(&mut out, &v);
        assert_eq!(out, v.iter().map(|v| format!(" {v}")).collect::<String>());
    }
}
