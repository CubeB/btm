//! The widget kit (interface spec 4.3): the layers built from `.GUI` files, their layout, their draws into their own targets, the
//! stack with its blits to the screen, and the update that the input passes run (see `gui_in.rs`).
//!
//! State: `W` at `R_UI + 0x2_0000`; the gadgets of each layer live in the permanent arena (`Layer.gads`).

use crate::display;
use crate::formats::{Gaf, GafEntry};
use crate::gaffont::{self, GFont};
use crate::mem::*;
use crate::tdf::{self, Tdf};

pub const MAX_LAYERS: usize = 8;
/// The panel, at most 200 gadgets after it and the two end buttons of each slider.
pub const MAX_GAD: usize = 232;

// The kinds of a gadget (`id`, 4.3.1).
pub const K_PANEL: i32 = 0;
pub const K_BUTTON: i32 = 1;
pub const K_LIST: i32 = 2;
pub const K_INPUT: i32 = 3;
pub const K_SLIDER: i32 = 4;
pub const K_LABEL: i32 = 5;
pub const K_HOT: i32 = 6;
/// A font gadget (`filename` of an FNT file, kept lower case without directory or extension in `text`): the layers whose labels draw
/// FNT text (frontend spec 4.B.6.1) hold some; a label's `fontnumber` names the one at that place among them.
pub const K_FONTG: i32 = 7;
pub const K_LINE: i32 = 10;
pub const K_SUBPANEL: i32 = 11;
pub const K_PICTURE: i32 = 12;
pub const K_PROGRESS: i32 = 13;

// The open modes (4.3.3).
pub const M_DIM: i32 = 1;
pub const M_NOSAVE: i32 = 2;
pub const M_NOBG: i32 = 4;
pub const M_CENTRED: i32 = 8;
pub const M_VIEWCENTRED: i32 = 16;
pub const M_MERGE: i32 = 32;
pub const M_DEFERRED: i32 = 64;

// The owners of a layer (who handles its selected gadgets).
pub const LK_MAIN: i32 = 1;
pub const LK_ORDERS: i32 = 2;
pub const LK_BUILD: i32 = 3;
pub const LK_OPT: i32 = 4;
pub const LK_PREFS: i32 = 5;
pub const LK_EXIT: i32 = 6;
pub const LK_YESNO: i32 = 7;
pub const LK_TAB: i32 = 8;
pub const LK_SHARE: i32 = 9;
pub const LK_TALK: i32 = 10;
pub const LK_MSGBOX: i32 = 11;
pub const LK_WATCH: i32 = 13;
/// The unit information dialog (uinfo.rs).
pub const LK_UINFO: i32 = 15;
/// A layer of the frontend (fe.rs): its gadgets are handled by `fe::selected`.
pub const LK_FE: i32 = 14;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Gadget {
    pub kind: i32,
    pub assoc: i32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub attribs: i32,
    pub colorf: i32,
    pub colorb: i32,
    pub fontnum: i32,
    pub active: i32,
    pub cattribs: i32,
    pub gaffile: i32,
    pub status: i32,
    /// The number of stages (0 for a plain button).
    pub stages: i32,
    /// The current stage index.
    pub stage: i32,
    pub grayed: i32,
    /// A button's quick key (a character code, 0 for none) and a label's hot key.
    pub quick: i32,
    pub flash: i32,
    pub itemh: i32,
    pub maxchars: i32,
    pub range: i32,
    pub knob: i32,
    pub knobsize: i32,
    /// A slider's value range top (set by the owner).
    pub top: i32,
    pub first_row: i32,
    pub sel: i32,
    pub mark: i32,
    pub nrows: i32,
    /// The byte stride of a list's rows (0: 32).
    pub rstride: i32,
    pub rows: u32,
    pub caret: i32,
    /// A slider's picture style (0 or 10).
    pub style: i32,
    pub locked: i32,
    /// A label whose file x is -1: its x is made from the width of its text at each draw (4.3.9).
    pub xauto: i32,
    pub laid: i32,
    pub hotspot_pic: i32,
    pub frame_base: i32,
    pub nframes: i32,
    /// 1: the frames' offsets are drawn as 0 (a generic entry).
    pub zero_off: i32,
    /// 0 no entry, 1 the panel archive, 2 the common archive, 3 the gadget's own archive.
    pub pic_src: i32,
    pub pic_gaf: Gaf,
    pub pic_ent: GafEntry,
    pub ent_name: [u8; 32],
    /// A hot spot's picture: `hotspot_pic` 1 is a GAF frame (the path of the file here, NUL ended; its entry is `ent_name`, its frame
    /// `frame_base`); 2 is a picture the module made, named here (`w` by `h` pixels).
    pub pic_path: [u8; 48],
    pub name: [u8; 20],
    pub link: [u8; 20],
    /// The `help` text (4.3.13, "Help text"), NUL ended.
    pub help: [u8; 64],
    pub tlen: i32,
    pub text: [u8; 128],
}

#[repr(C)]
pub struct Layer {
    /// The last 15 keys the layer's commands did not take (4.B.2.6, 4.C.3), upper case, 0 at the layer's open.
    pub keyrec: [u8; 16],
    pub name: [u8; 20],
    pub nlen: i32,
    pub owner: i32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub modes: i32,
    pub kbmode: i32,
    /// The current gadget (-1 none).
    pub cur: i32,
    pub enter_g: i32,
    pub esc_g: i32,
    pub ngad: i32,
    pub dirty: i32,
    pub has_save: i32,
    pub has_tgt: i32,
    pub bg_src: i32,
    pub bg_zero: i32,
    pub bg_gaf: Gaf,
    pub bg_ent: GafEntry,
    pub bg_name: [u8; 32],
    pub gads: u32,
    /// The panel archive's file name stem (the layer name without its extension), lower case.
    pub stem: [u8; 20],
    /// The exit question's intent (`LK_YESNO`): 0 to the main menu, 1 to the desktop; each question keeps its own.
    pub intent: i32,
    pub crdef: [u8; 20],
    pub escdef: [u8; 20],
    pub deffocus: [u8; 20],
    /// The backing picture (frontend spec 4.A.5.2): the name of its picture target, NUL ended; `has_bd` is 1 when it is set.
    pub backdrop: [u8; 48],
    pub has_bd: i32,
    /// 1 when the layer's draws name `screen` for its target (frontend spec 4.F.7, F-Q11).
    pub alias: i32,
}

#[repr(C)]
pub struct W {
    pub n: i32,
    /// The gadget tables of the layer slots, made once (from the permanent arena) and reused by every layer opened in the slot.
    pub pool: [u32; MAX_LAYERS],
    pub layers: [Layer; MAX_LAYERS],
    /// The colour table C (entries 0..255), made at a match load; 0 until then.
    pub ctab: [u8; 256],
    pub ctab_ok: i32,
    pub key_commands: i32,
    pub changed: i32,
    pub focus: i32,
    pub hot: i32,
    pub hover: i32,
    /// The first 16 characters of the hovered gadget's name (kept: the hover belongs to the layer it was set on).
    pub hover_name: [u8; 20],
    pub clock: i32,
    pub last_clock: i32,
    pub point_x: i32,
    pub point_y: i32,
    pub point_msg: i32,
    pub held: i32,
    // a drag of a slider knob
    pub drag: i32,
    pub drag_start: i32,
    pub drag_knob: i32,
    // a held slider end button
    pub hold_n: i32,
    pub hold_clock: i32,
    pub hold_valid: i32,
    pub press_state: i32,
    pub sel_btn: i32,
    pub selected: i32,
    /// The generic frame numbering of targets freed: the number of the layers' targets made in this frame (not used by the host's names).
    pub cursor_set: i32,
    /// 1 while the frontend runs an update (its hooks are called).
    pub fe: i32,
    /// 1 in a menus session before its first match: a full draw first drops the quick key of every button (frontend spec 4.A.1.2).
    pub drop_keys: i32,
    /// The key an update left (a key no command or quick key took), -1 when none.
    pub left_key: i32,
}

pub const W_ADDR: usize = R_UI + 0x2_0000;

#[inline(always)]
pub fn w() -> &'static mut W {
    unsafe { &mut *(W_ADDR as *mut W) }
}

#[inline(always)]
pub unsafe fn gad(l: &Layer, i: usize) -> &'static mut Gadget {
    &mut *((l.gads as usize + i * core::mem::size_of::<Gadget>()) as *mut Gadget)
}

/// The top layer.
#[inline(never)]
pub unsafe fn top() -> Option<&'static mut Layer> {
    let ww = w();
    if ww.n <= 0 {
        None
    } else {
        Some(&mut ww.layers[ww.n as usize - 1])
    }
}

pub unsafe fn layer(i: usize) -> &'static mut Layer {
    &mut w().layers[i.min(MAX_LAYERS - 1)]
}

impl Layer {
    pub fn name(&self) -> &'static [u8] {
        unsafe { bytes(self.name.as_ptr() as usize, self.nlen.max(0) as usize) }
    }
    pub fn is(&self, n: &[u8]) -> bool {
        eq_ci(self.name(), n)
    }
}

impl Gadget {
    /// The help text (empty without one).
    pub unsafe fn help_text(&self) -> &'static [u8] {
        cstr_at(self.help.as_ptr() as usize)
    }
    pub fn name(&self) -> &'static [u8] {
        let mut n = 0;
        while n < 16 && self.name[n] != 0 {
            n += 1;
        }
        unsafe { bytes(self.name.as_ptr() as usize, n) }
    }
    pub fn text(&self) -> &'static [u8] {
        unsafe { bytes(self.text.as_ptr() as usize, (self.tlen.max(0) as usize).min(127)) }
    }
    pub fn linkname(&self) -> &'static [u8] {
        let mut n = 0;
        while n < 16 && self.link[n] != 0 {
            n += 1;
        }
        unsafe { bytes(self.link.as_ptr() as usize, n) }
    }
    pub fn set_name(&mut self, s: &[u8]) {
        let n = s.len().min(16);
        self.name = [0; 20];
        self.name[..n].copy_from_slice(&s[..n]);
    }
    pub fn right(&self) -> i32 {
        self.x + self.w - 1
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h - 1
    }
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The colour table (4.3.2).

/// Makes C[0..255] from `palettes/guipal.pal` and `palettes/PALETTE.PAL` (1024 bytes of red, green, blue and 0 each).
#[inline(never)]
pub unsafe fn make_ctab() {
    let m = tmp_mark();
    // a palette that cannot be read leaves no table (not the one of an earlier call)
    w().ctab_ok = 0;
    if let Some((bp, bn)) = crate::fs::read_tmp(b"palettes/PALETTE.PAL") {
        if bn >= 1024 {
            make_ctab_with(bp);
        }
    }
    tmp_release(m);
}

/// Makes C[0..255] against the palette at `bp` (1024 bytes).
#[inline(never)]
pub unsafe fn make_ctab_with(bp: usize) {
    let ww = w();
    ww.ctab_ok = 0;
    let m = tmp_mark();
    if let Some((ap, an)) = crate::fs::read_tmp(b"palettes/guipal.pal") {
        if an >= 1024 {
            for i in 0..256usize {
                let (r, g, bl) = (r8(ap + i * 4) as i32, r8(ap + i * 4 + 1) as i32, r8(ap + i * 4 + 2) as i32);
                let mut best = i32::MAX;
                let mut bj = 0usize;
                for j in 0..256usize {
                    let d = (r - r8(bp + j * 4) as i32).abs() + (g - r8(bp + j * 4 + 1) as i32).abs() + (bl - r8(bp + j * 4 + 2) as i32).abs();
                    if d < best {
                        best = d;
                        bj = j;
                    }
                }
                ww.ctab[i] = bj as u8;
            }
            ww.ctab_ok = 1;
        }
    }
    tmp_release(m);
}

/// The table before it is first made: every colour 0 (frontend spec 4.A.1.5).
#[inline(never)]
pub unsafe fn ctab_zero() {
    let ww = w();
    ww.ctab = [0; 256];
    ww.ctab_ok = 1;
}

/// Colour `n` of the colour table (`C[n]`); the battle part's interface colours before the table is made.
#[inline(never)]
pub fn c(n: usize) -> i32 {
    let ww = w();
    if ww.ctab_ok != 0 {
        ww.ctab[n & 255] as i32
    } else if n < 16 {
        crate::a::UI[n] as i32
    } else {
        n as i32
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Pictures: the entries a gadget draws.

/// Looks `name` up in the GAF file `path`; the GAF and its entry.
unsafe fn find_entry(path: &[u8], name: &[u8]) -> Option<(Gaf, GafEntry)> {
    let g = Gaf::open(path)?;
    let e = g.entry(name)?;
    Some((g, e))
}

#[inline(never)]
unsafe fn panel_path(stem: &[u8]) -> Sb {
    let mut b = Sb::new();
    b.s(b"anims/").lower(stem).s(b".gaf");
    b
}

/// An entry by its name: the layer's panel archive first, then the common archive. (source 1 or 2, the file, the entry).
#[inline(never)]
pub unsafe fn lookup(stem: &[u8], name: &[u8]) -> Option<(i32, Gaf, GafEntry)> {
    if name.is_empty() {
        return None;
    }
    let p = panel_path(stem);
    if let Some((g, e)) = find_entry(p.bytes(), name) {
        return Some((1, g, e));
    }
    let (g, e) = find_entry(b"anims/commongui.gaf", name)?;
    Some((2, g, e))
}

/// The picture name of frame `f` of an entry: `anims/<file>.gaf:<entry>:<f>`, with `:0,0` when the offsets are drawn as 0 and the
/// file's differ (docs/display-log.md, "Names").
#[inline(never)]
pub unsafe fn pic_name(src: i32, stem: &[u8], gaf: &Gaf, ent: &GafEntry, f: usize, zero: bool) -> Sb {
    let mut b = Sb::new();
    match src {
        1 => {
            b.s(b"anims/").lower(stem).s(b".gaf");
        }
        2 => {
            b.s(b"anims/commongui.gaf");
        }
        _ => {
            // 4.3.1 `gaffile` bit 0: `anims/<name>_gadget.gaf`, entry `<name>` (`own` is unused: the file is named from the entry)
            b.s(b"anims/").lower(ent.name()).s(b"_gadget.gaf");
        }
    }
    b.c(b':').s(ent.name()).c(b':').i(f as i32);
    if zero {
        if let Some(fr) = ent.frame(gaf, f) {
            if fr.2 != 0 || fr.3 != 0 {
                b.s(b":0,0");
            }
        }
    }
    b
}

/// The size and offsets of frame `f` of a gadget's picture, the offsets as they are drawn.
#[inline(never)]
pub unsafe fn frame_of(g: &Gadget, f: usize) -> Option<(i32, i32, i32, i32)> {
    let fr = g.pic_ent.frame(&g.pic_gaf, f)?;
    if g.zero_off != 0 {
        Some((fr.0, fr.1, 0, 0))
    } else {
        Some(fr)
    }
}

/// Draws frame `f` of the gadget's entry as a `sprite` with the frame's top left corner at (x, y) (4.3.7: "whatever the frame's
/// offsets": the item's origin is (x + x offset, y + y offset)); `row` > 0 draws `sprite_lit`.
#[inline(never)]
pub unsafe fn draw_pic(l: &Layer, g: &Gadget, f: usize, x: i32, y: i32, row: i32) {
    if let Some((_, _, xo, yo)) = frame_of(g, f) {
        let nm = pic_name(g.pic_src, &l.stem[..stem_len(l)], &g.pic_gaf, &g.pic_ent, f, g.zero_off != 0);
        if row > 0 {
            display::SpriteLit(nm.ptr(), x + xo, y + yo, row);
        } else {
            display::Sprite(nm.ptr(), x + xo, y + yo);
        }
    }
}

#[inline(never)]
pub fn stem_len(l: &Layer) -> usize {
    let mut n = 0;
    while n < 16 && l.stem[n] != 0 {
        n += 1;
    }
    n
}

// ---------------------------------------------------------------------------------------------------------------------
// Fonts.

/// The current font: the large one, or the small one (4.3.2).
pub unsafe fn font(small: bool) -> Option<GFont> {
    gaffont::font(!small)
}

// ---------------------------------------------------------------------------------------------------------------------
// Reading a `.GUI` file (4.3.1).

unsafe fn key_int(t: &Tdf, sec: u32, k: &[u8]) -> i32 {
    t.int(sec, k)
}

fn s16(v: i32) -> i32 {
    v as i16 as i32
}

/// The text keys (`help`, `text`) go through the translation lookup (4.2): the stored runs have no language column, so the key itself.
#[inline(never)]
unsafe fn read_gadget(t: &Tdf, sec: u32, g: &mut Gadget) {
    *g = core::mem::zeroed();
    // the common keys are below `[COMMON]` (4.3.1); the kind's own keys are in the section itself
    let cm = t.sec(sec, b"common");
    let ck = |k: &[u8]| -> Option<&'static [u8]> {
        if cm != 0 {
            if let Some(v) = t.get(cm, k) {
                return Some(v);
            }
        }
        t.get(sec, k)
    };
    let ci = |k: &[u8]| -> i32 { ck(k).map(atoi).unwrap_or(0) };
    g.kind = ci(b"id");
    g.assoc = ci(b"assoc");
    if let Some(n) = ck(b"name") {
        g.set_name(n);
    }
    g.x = s16(ci(b"xpos"));
    g.xauto = (g.x == -1 && g.kind == K_LABEL) as i32;
    g.y = s16(ci(b"ypos"));
    g.w = s16(ci(b"width"));
    g.h = s16(ci(b"height"));
    g.attribs = ci(b"attribs");
    g.colorf = ci(b"colorf") & 0xffff;
    g.colorb = ci(b"colorb") & 0xffff;
    g.fontnum = ci(b"fontnumber");
    g.active = ci(b"active") & 0xff; // an integer cut to 8 bits (4.3.1)
    g.cattribs = ci(b"commonattribs");
    g.gaffile = ci(b"gaffile");
    // a hot spot is clickable when bit 0 of `hotornot` says so (4.3.1)
    if g.kind == K_HOT {
        g.attribs = (g.attribs & !1) | (key_int(t, sec, b"hotornot") & 1);
    }
    g.status = key_int(t, sec, b"status");
    g.stages = key_int(t, sec, b"stages");
    g.grayed = key_int(t, sec, b"grayedout") & 1;
    g.itemh = key_int(t, sec, b"itemheight");
    g.maxchars = key_int(t, sec, b"maxchars");
    g.range = key_int(t, sec, b"range");
    g.knob = 0;
    g.knobsize = key_int(t, sec, b"knobsize");
    g.sel = 0;
    g.mark = 0;
    g.stage = 0;
    g.quick = match t.get(sec, b"quickkey") {
        Some(v) if !v.is_empty() => {
            if v[0].is_ascii_alphabetic() {
                v[0] as i32
            } else {
                atoi(v)
            }
        }
        _ => 0,
    };
    if let Some(l) = t.get(sec, b"link") {
        let n = l.len().min(16);
        g.link[..n].copy_from_slice(&l[..n]);
    }
    if let Some(h) = ck(b"help") {
        let n = h.len().min(63);
        g.help[..n].copy_from_slice(&h[..n]);
    }
    if let Some(tx) = t.get(sec, b"text") {
        let n = tx.len().min(127);
        g.text[..n].copy_from_slice(&tx[..n]);
        g.tlen = n as i32;
    }
    if g.kind == K_FONTG {
        if let Some(f) = t.get(sec, b"filename") {
            let mut a = 0;
            let mut e = f.len();
            for (i, &ch) in f.iter().enumerate() {
                if ch == b'/' || ch == b'\\' {
                    a = i + 1;
                    e = f.len();
                } else if ch == b'.' {
                    e = i;
                }
            }
            let mut n = 0;
            for &ch in &f[a..e.max(a)] {
                if n < 15 {
                    g.text[n] = lc(ch);
                    n += 1;
                }
            }
            g.tlen = n as i32;
        }
    }
}

/// The `guis/<name>.GUI` file (the extension forced to GUI).
#[inline(never)]
unsafe fn gui_path(file: &[u8]) -> Sb {
    let mut b = Sb::new();
    b.s(b"guis/");
    let mut end = file.len();
    for (i, &c) in file.iter().enumerate() {
        if c == b'.' {
            end = i;
        }
    }
    // a directory part is dropped
    let mut start = 0;
    for (i, &c) in file.iter().enumerate() {
        if c == b'/' || c == b'\\' {
            start = i + 1;
        }
    }
    b.s(&file[start..end.max(start)]).s(b".GUI");
    b
}

/// Whether `guis/<file>` exists.
pub unsafe fn gui_exists(file: &[u8]) -> bool {
    let p = gui_path(file);
    crate::fs::exists(p.bytes())
}

/// Reads the gadgets of a file into the layer from index `at` (the panel first when `at` is 0); the count read, 0 when missing.
#[inline(never)]
unsafe fn read_file(l: &mut Layer, file: &[u8], at: usize) -> Option<usize> {
    let p = gui_path(file);
    let m = tmp_mark();
    let t = match tdf::load_tmp(p.bytes()) {
        Some(t) => t,
        None => {
            tmp_release(m);
            return None;
        }
    };
    let mut n = at;
    let mut c = t.first(0);
    while c != 0 {
        if t.is_sec(c) {
            if n >= MAX_GAD || (n > at + 200) {
                break;
            }
            let g = gad(l, n);
            read_gadget(&t, c, g);
            n += 1;
        }
        c = t.next(c);
    }
    tmp_release(m);
    Some(n - at)
}

// ---------------------------------------------------------------------------------------------------------------------
// Names and targets.

/// The name the layer's draws give for its target.
#[inline(never)]
pub unsafe fn tname(l: &Layer) -> i32 {
    if l.alias != 0 {
        cs(b"screen")
    } else {
        cs(l.name())
    }
}

unsafe fn target_of(l: &Layer) {
    display::Target(tname(l));
}

pub unsafe fn target_screen() {
    display::Target(cs(b"screen"));
    let (w, h) = crate::screen::host_size();
    display::Clip(0, 0, w, h);
}

// ---------------------------------------------------------------------------------------------------------------------
// Opening (4.3.3).

#[inline(never)]
pub unsafe fn load() {
    zero(W_ADDR, core::mem::size_of::<W>());
    let ww = w();
    ww.focus = -1;
    ww.hot = -1;
    ww.hover = -1;
}

/// A match is set up: the stack is empty, the colour table is made.
#[inline(never)]
pub unsafe fn match_start() {
    let ww = w();
    // a unit info dialog open at the change is closed with the stack: its picture is freed (4.3.4)
    for i in 0..count() {
        if layer(i).owner == LK_UINFO {
            crate::uinfo::on_close(i);
        }
    }
    ww.n = 0;
    ww.pool = [0; MAX_LAYERS];
    ww.key_commands = 0;
    ww.changed = 0;
    ww.focus = -1;
    ww.hot = -1;
    ww.hover = -1;
    ww.hover_name = [0; 20];
    ww.clock = 0;
    ww.last_clock = 0;
    ww.point_x = 0;
    ww.point_y = 0;
    ww.point_msg = 0;
    ww.held = 0;
    ww.drag = 0;
    ww.hold_n = 0;
    ww.hold_valid = 0;
    ww.drop_keys = 0;
    make_ctab();
}

#[inline(never)]
unsafe fn alloc_gads(idx: usize) -> u32 {
    let ww = w();
    let size = MAX_GAD * core::mem::size_of::<Gadget>();
    if ww.pool[idx] == 0 {
        ww.pool[idx] = alloc(size) as u32;
    } else {
        zero(ww.pool[idx] as usize, size);
    }
    ww.pool[idx]
}

#[inline(never)]
unsafe fn set_names(l: &mut Layer, file: &[u8]) {
    let mut start = 0;
    for (i, &c) in file.iter().enumerate() {
        if c == b'/' || c == b'\\' {
            start = i + 1;
        }
    }
    let f = &file[start..];
    let n = f.len().min(16);
    l.name = [0; 20];
    l.name[..n].copy_from_slice(&f[..n]);
    l.nlen = n as i32;
    let mut e = n;
    for i in 0..n {
        if f[i] == b'.' {
            e = i;
        }
    }
    l.stem = [0; 20];
    for i in 0..e {
        l.stem[i] = lc(f[i]);
    }
}

/// A unit information dialog opened over another one of the same name names its target `<name>#<n>` itself (the host takes a name that
/// ends in `#n` as given: a plain name means the newest live surface of it, and each dialog's own draws and final blit need their own).
#[inline(never)]
unsafe fn nest_name(idx: usize) {
    let ww = w();
    let n = ww.layers[idx].nlen as usize;
    let mut live = 0;
    for i in 0..idx {
        let o = &ww.layers[i];
        if o.owner == LK_UINFO && o.name().len() >= n && o.name()[..n] == ww.layers[idx].name()[..n] {
            live += 1;
        }
    }
    if live > 0 && n + 2 < ww.layers[idx].name.len() {
        let l = &mut ww.layers[idx];
        l.name[n] = b'#';
        l.name[n + 1] = b'1' + live as u8;
        l.nlen += 2;
    }
}

/// The panel's position (4.3.3, "Position").
#[inline(never)]
unsafe fn place_panel(l: &mut Layer, xpos: i32, ypos: i32) {
    let (sw, sh) = (crate::screen::w(), crate::screen::h());
    let (pw, ph) = (l.w, l.h);
    let mut x = xpos;
    let mut y = ypos;
    if xpos == -1 || l.modes & M_CENTRED != 0 {
        x = (sw - pw) / 2;
        y = (sh - ph) / 2;
    } else if xpos == -2 || l.modes & M_VIEWCENTRED != 0 {
        x = (sw - 128 - pw) / 2 + 128;
        y = (sh - ph) / 2;
    }
    if x + pw > sw {
        x = (sw - pw) / 2;
    }
    if y + ph > sh {
        y = (sh - ph) / 2;
    }
    if y < 0 {
        // a negative `ypos` adds the real height of the screen at every size (4.3.3, "Position")
        y += sh;
    }
    l.x = x;
    l.y = y;
}

/// Opens a layer from `guis/<file>` (4.3.3) with the open modes and the owner that handles its gadgets; false when the file is
/// missing or the stack is full. The layer is laid out and given its first full draw unless deferred.
#[inline(never)]
pub unsafe fn open(file: &[u8], modes: i32, owner: i32) -> bool {
    let ww = w();
    if modes & M_MERGE != 0 {
        return merge(file, modes);
    }
    if ww.n as usize >= MAX_LAYERS {
        return false;
    }
    if !gui_exists(file) {
        return false;
    }
    // 1. dim
    if modes & M_DIM != 0 {
        if let Some(t) = top() {
            if t.has_tgt != 0 {
                target_of(t);
                display::Fade(0, 0, t.w, t.h, -24);
            }
            t.dirty = 1;
        } else {
            target_screen();
            display::Fade(0, 0, crate::screen::w(), crate::screen::h(), -24);
        }
    }
    // 2. the layer goes on top
    let idx = ww.n as usize;
    let l = &mut ww.layers[idx];
    *l = core::mem::zeroed();
    l.gads = alloc_gads(idx);
    l.cur = -1;
    l.enter_g = -1;
    l.esc_g = -1;
    l.owner = owner;
    l.modes = modes;
    l.kbmode = 0;
    l.dirty = 1;
    set_names(l, file);
    if owner == LK_UINFO {
        nest_name(idx);
    }
    ww.n += 1;
    ww.focus = -1;
    let n = read_file(l, file, 0).unwrap_or(0);
    if n == 0 {
        ww.n -= 1;
        return false;
    }
    l.ngad = n as i32;
    read_panel_keys(l, file);
    let p = gad(l, 0);
    l.w = p.w;
    l.h = p.h;
    place_panel(l, p.x, p.y);
    if modes & M_NOSAVE == 0 {
        l.has_save = 1;
    }
    if modes & M_DEFERRED != 0 {
        return true;
    }
    // 4. the full draw, with the panel as the current gadget
    l.cur = 0;
    full_draw(l);
    after_open(l);
    true
}

/// The side's main layout (4.4.2): laid out with its target made and nothing drawn (the loading frames draw it; they belong to the
/// frontend part), dirty so that the first frame blits it.
#[inline(never)]
pub unsafe fn open_main(file: &[u8]) -> bool {
    let ww = w();
    if ww.n as usize >= MAX_LAYERS || !gui_exists(file) {
        return false;
    }
    let idx = ww.n as usize;
    let l = &mut ww.layers[idx];
    *l = core::mem::zeroed();
    l.gads = alloc_gads(idx);
    l.cur = -1;
    l.enter_g = -1;
    l.esc_g = -1;
    l.owner = LK_MAIN;
    // 4.4.2: opened with the no-save-under mode only, so its changed-flag redraws draw the background
    l.modes = M_NOSAVE;
    l.dirty = 1;
    set_names(l, file);
    ww.n += 1;
    let n = read_file(l, file, 0).unwrap_or(0);
    if n == 0 {
        ww.n -= 1;
        return false;
    }
    l.ngad = n as i32;
    read_panel_keys(l, file);
    let p = gad(l, 0);
    l.w = p.w;
    l.h = p.h;
    place_panel(l, p.x, p.y);
    layout(l);
    display::TargetCreate(cs(l.name()), l.w, l.h);
    l.has_tgt = 1;
    true
}

/// Steps 5 to 7 of the opening.
#[inline(never)]
pub unsafe fn after_open(l: &mut Layer) {
    // 5. the Enter and the Escape gadgets
    l.enter_g = find_default(l, true);
    l.esc_g = find_default(l, false);
    // 6. the current gadget
    let ww = w();
    l.cur = -1;
    let df = cstr_at(l.deffocus.as_ptr() as usize);
    if !df.is_empty() {
        for i in 1..l.ngad as usize {
            if gad(l, i).name() == df {
                l.cur = i as i32;
                break;
            }
        }
    } else {
        l.cur = nav_next(l, 0, false);
    }
    ww.hot = -1;
    // 7. a file whose only gadget is a text input
    if l.ngad == 2 && gad(l, 1).kind == K_INPUT {
        l.cur = 1;
        ww.focus = 1;
        let g = gad(l, 1);
        g.caret = g.tlen;
        crate::ui::keys_clear();
    }
}

#[inline(never)]
unsafe fn find_default(l: &Layer, enter: bool) -> i32 {
    let key = if enter { cstr_at(l.crdef.as_ptr() as usize) } else { cstr_at(l.escdef.as_ptr() as usize) };
    if !key.is_empty() {
        for i in 1..l.ngad as usize {
            if gad(l, i).name() == key {
                return i as i32;
            }
        }
        return -1;
    }
    let (p1, p2): (&[u8], &[u8]) = if enter { (b"ok", b"next") } else { (b"prev", b"cancel") };
    for i in 1..l.ngad as usize {
        let g = gad(l, i);
        if g.kind == K_BUTTON && (starts_ci(g.name(), p1) || starts_ci(g.name(), p2)) {
            return i as i32;
        }
    }
    -1
}

/// The panel's own keys that are names (`crdefault`, `escdefault`, `defaultfocus`) and its background entry.
#[inline(never)]
unsafe fn read_panel_keys(l: &mut Layer, file: &[u8]) {
    let p = gui_path(file);
    let m = tmp_mark();
    if let Some(t) = tdf::load_tmp(p.bytes()) {
        let c = t.first(0);
        if c != 0 && t.is_sec(c) {
            let cp = |dst: &mut [u8; 20], k: &[u8]| {
                if let Some(v) = t.get(c, k) {
                    let n = v.len().min(16);
                    dst[..n].copy_from_slice(&v[..n]);
                }
            };
            cp(&mut l.crdef, b"crdefault");
            cp(&mut l.escdef, b"escdefault");
            cp(&mut l.deffocus, b"defaultfocus");
            if let Some(v) = t.get(c, b"panel") {
                let n = v.len().min(31);
                l.bg_name[..n].copy_from_slice(&v[..n]);
            }
        }
    }
    tmp_release(m);
}

// ---------------------------------------------------------------------------------------------------------------------
// Layout (4.3.3).

#[inline(never)]
unsafe fn lookup_bg(l: &mut Layer) {
    let stem = l.stem;
    let sl = stem_len(l);
    let nm = cstr_at(l.bg_name.as_ptr() as usize);
    l.bg_src = 0;
    l.bg_zero = 0;
    if let Some((src, g, e)) = lookup(&stem[..sl], nm) {
        l.bg_src = src;
        l.bg_gaf = g;
        l.bg_ent = e;
        return;
    }
    if let Some((g, e)) = find_entry(b"anims/commongui.gaf", b"BackTile") {
        l.bg_src = 2;
        l.bg_zero = 1;
        l.bg_gaf = g;
        l.bg_ent = e;
    }
}

/// The key a gadget's quick key or hot key could take: the first character of its text, spaces skipped, that no button's quick key
/// and no label's hot key of the layer equals (4.3.11).
#[inline(never)]
unsafe fn choose_key(l: &Layer, i: usize) -> i32 {
    let g = gad(l, i);
    let t = g.text();
    // a stage button's text is cut at '|': only its first string counts for the key (stages have none anyway)
    for &c in t {
        if c == b' ' {
            continue;
        }
        let mut taken = false;
        for j in 1..l.ngad as usize {
            if j == i {
                continue;
            }
            let o = gad(l, j);
            if (o.kind == K_BUTTON || o.kind == K_LABEL) && o.quick != 0 && lc(o.quick as u8) == lc(c) {
                taken = true;
                break;
            }
        }
        if !taken {
            return c as i32;
        }
    }
    0
}

/// Chooses the quick key of button `i` or the hot key of label `i` (4.3.11); the gadget's own key is cleared first.
#[inline(never)]
pub unsafe fn choose_quick(l: &Layer, i: usize) {
    let g = gad(l, i);
    if g.kind == K_BUTTON {
        if g.attribs & 0x10000 != 0 {
            return;
        }
        if g.stages > 0 {
            g.quick = 0;
            return;
        }
        if g.tlen == 0 {
            return;
        }
    } else if g.kind == K_LABEL {
        if g.link[0] == 0 || g.tlen == 0 {
            g.quick = 0;
            return;
        }
    } else {
        return;
    }
    g.quick = 0;
    g.quick = choose_key(l, i);
}

unsafe fn entry_frame_size(g: &Gadget, f: usize) -> Option<(i32, i32)> {
    let fr = g.pic_ent.frame(&g.pic_gaf, f)?;
    Some((fr.0, fr.1))
}

#[inline(never)]
unsafe fn layout_button(l: &mut Layer, i: usize) {
    let sl = stem_len(l);
    let stem = l.stem;
    let g = gad(l, i);
    if g.attribs & (0x800 | 0x1000) != 0 {
        return;
    }
    if g.gaffile & 1 != 0 {
        // the gadget's own archive: anims/<name>_gadget.gaf, entry <name>
        let mut nb = Sb::new();
        nb.s(b"anims/").lower(g.name()).s(b"_gadget.gaf");
        if let Some((gf, e)) = find_entry(nb.bytes(), g.name()) {
            g.pic_src = 3;
            g.pic_gaf = gf;
            g.pic_ent = e;
            g.nframes = e.frames as i32;
            g.frame_base = 0;
            g.zero_off = 0;
            let en = e.name();
            g.ent_name[..en.len().min(31)].copy_from_slice(&en[..en.len().min(31)]);
        } else {
            // 4.4.5 step 2: no such entry, no picture
            g.pic_src = 0;
            g.nframes = 0;
        }
        return;
    }
    choose_quick(l, i);
    let g = gad(l, i);
    // the entry: its name in the panel archive, then the common archive
    let nm = g.name();
    let mut found = lookup(&stem[..sl], nm);
    let mut generic = false;
    if found.is_none() {
        // a generic entry of the common archive
        // 4.3.3: a check box; with stages `stagebuttn<min(stages, 4)>`, except that a button whose text is exactly `Off|On`, or whose
        // stages is 1, or that has attribs 0x4000, takes `stagebuttn1` and gets 2 stages and attribs 0x4000; otherwise `BUTTONS0`
        let t = g.text();
        let name: &[u8] = if g.attribs & 0x80 != 0 {
            b"CHECKBOX"
        } else if t == b"Off|On" || g.stages == 1 || g.attribs & 0x4000 != 0 {
            g.stages = 2;
            g.attribs |= 0x4000;
            b"stagebuttn1"
        } else if g.stages > 0 {
            match g.stages.min(4) {
                2 => b"stagebuttn2",
                3 => b"stagebuttn3",
                _ => b"stagebuttn4",
            }
        } else {
            b"BUTTONS0"
        };
        if let Some((gf, e)) = find_entry(b"anims/commongui.gaf", name) {
            found = Some((2, gf, e));
            generic = true;
        }
    }
    if let Some((src, gf, e)) = found {
        g.pic_src = src;
        g.pic_gaf = gf;
        g.pic_ent = e;
        g.nframes = e.frames as i32;
        let en = e.name();
        g.ent_name[..en.len().min(31)].copy_from_slice(&en[..en.len().min(31)]);
        g.zero_off = generic as i32;
        g.frame_base = 0;
        if generic {
            let mut best = i32::MAX;
            let mut f = 0usize;
            let mut base = 0usize;
            while f < e.frames {
                if let Some((fw, fh)) = entry_frame_size(g, f) {
                    let d = (g.h - fh).abs() + (g.w - fw).abs();
                    if d < best {
                        best = d;
                        base = f;
                    }
                }
                f += 4;
            }
            g.frame_base = base as i32;
            if let Some((fw, fh)) = entry_frame_size(g, base) {
                g.w = fw;
                g.h = fh;
            }
        } else if let Some((fw, fh)) = entry_frame_size(g, 0) {
            // the button takes the size of its picture
            g.w = fw;
            g.h = fh;
        }
    }
    if g.stages > 0 {
        let keep = g.attribs & 0x10000 != 0;
        g.attribs = 1 | (g.attribs & 0x4000);
        // a stage button ends with no quick key (the frontend spec's 4.A.1.2), whichever rule made it one
        if !keep {
            g.quick = 0;
        }
    }
}

/// Locks (or unlocks) a slider by its layer: the bar is covered by `gray` and `fade` and so are its two end buttons, which are
/// buttons of the slider's group made with it (`ui-options-sound-pages`, frame 25: the bar's cover, then each end's after its sprite).
#[inline(never)]
pub unsafe fn set_locked(l: &Layer, i: usize, on: i32) {
    let g = gad(l, i);
    g.locked = on;
    let assoc = g.assoc;
    for j in (i + 1)..l.ngad as usize {
        let b = gad(l, j);
        if b.kind == K_BUTTON && b.assoc == assoc && b.attribs & 0x1800 != 0 && b.attribs & 0x400 != 0 {
            b.grayed = on;
        }
    }
}

#[inline(never)]
unsafe fn layout_slider(l: &mut Layer, i: usize) {
    let sl = stem_len(l);
    let stem = l.stem;
    let n = l.ngad as usize;
    let g = gad(l, i);
    let found = lookup(&stem[..sl], b"SLIDERS");
    if let Some((src, gf, e)) = found {
        g.pic_src = src;
        g.pic_gaf = gf;
        g.pic_ent = e;
        g.nframes = e.frames as i32;
        let en = e.name();
        g.ent_name[..en.len().min(31)].copy_from_slice(&en[..en.len().min(31)]);
        if src == 2 {
            g.zero_off = 1;
            g.style = if g.w > g.h { 10 } else { 0 };
            let s = g.style as usize;
            if let Some((fw, fh)) = entry_frame_size(g, s) {
                if g.w < g.h {
                    g.w = fw;
                } else {
                    g.h = fh;
                }
            }
        }
    }
    if found.is_none() {
        g.range = g.w.max(g.h) - 6;
        return;
    }
    if n + 2 > MAX_GAD {
        return;
    }
    let s = g.style as usize;
    let (sx, sy, sw, sh) = (g.x, g.y, g.w, g.h);
    let (gf, ent, src, zero, assoc, active) = (g.pic_gaf, g.pic_ent, g.pic_src, g.zero_off, g.assoc, g.active);
    let f6 = ent.frame(&gf, s + 6).map(|f| (f.0, f.1)).unwrap_or((0, 0));
    let f8 = ent.frame(&gf, s + 8).map(|f| (f.0, f.1)).unwrap_or((0, 0));
    let (w6, h6) = f6;
    let mk = |at: i32, bx: i32, by: i32, frame: usize, attr: i32, size: (i32, i32)| {
        let b = gad(l, at as usize);
        *b = core::mem::zeroed();
        b.kind = K_BUTTON;
        b.assoc = assoc;
        b.x = bx;
        b.y = by;
        b.w = size.0;
        b.h = size.1;
        b.attribs = attr | 0x400 | 0x2000;
        b.active = active;
        b.pic_src = src;
        b.pic_gaf = gf;
        b.pic_ent = ent;
        b.nframes = ent.frames as i32;
        b.frame_base = frame as i32;
        b.zero_off = zero;
        b.laid = 1;
        let en = ent.name();
        b.ent_name[..en.len().min(31)].copy_from_slice(&en[..en.len().min(31)]);
        b.set_name(b"");
    };
    let more_xy;
    let g = gad(l, i);
    if sw > sh {
        more_xy = (sx - (w6 - sw), sy);
        g.x = sx + w6;
        g.w = sw - 2 * w6;
        g.knobsize = ent.frame(&gf, s + 5).map(|f| f.0).unwrap_or(g.knobsize);
        g.range = g.w - g.knobsize - 4;
    } else {
        more_xy = (sx, sy - (h6 - sh));
        g.y = sy + h6;
        g.h = sh - 2 * h6;
    }
    mk(l.ngad, sx, sy, s + 6, 0x1000, f6);
    mk(l.ngad + 1, more_xy.0, more_xy.1, s + 8, 0x800, f8);
    l.ngad += 2;
}

/// Lays out every gadget not laid out yet, in index order (4.3.3).
#[inline(never)]
pub unsafe fn layout(l: &mut Layer) {
    lookup_bg(l);
    let font = font(false);
    let lh = font.map(|f| f.lh()).unwrap_or(14);
    let mut i = 0usize;
    // the largest row step of the lists of each group
    while i < l.ngad as usize {
        let g = gad(l, i);
        if g.laid == 0 {
            g.laid = 1;
            match g.kind {
                K_BUTTON => layout_button(l, i),
                K_SLIDER => layout_slider(l, i),
                K_INPUT => {
                    g.maxchars = g.maxchars.min(127);
                    g.tlen = 0;
                    g.text = [0; 128];
                    g.caret = 0;
                }
                K_LIST => {
                    let mut step = g.itemh;
                    if step == 0 {
                        step = lh + 1;
                    }
                    if g.attribs & 0x10 != 0 && step < lh + 1 {
                        step = lh + 1;
                    }
                    g.itemh = step;
                }
                K_LABEL => {
                    // 4.3.3: layout makes a label's flash level 0 whatever the file gives
                    g.colorf = 0;
                    if g.link[0] == 0 {
                        g.attribs |= 0x10;
                    } else {
                        choose_quick(l, i);
                    }
                }
                K_PICTURE => {
                    let sl = stem_len(l);
                    let stem = l.stem;
                    let g = gad(l, i);
                    if let Some((src, gf, e)) = lookup(&stem[..sl], g.name()) {
                        g.pic_src = src;
                        g.pic_gaf = gf;
                        g.pic_ent = e;
                        g.nframes = e.frames as i32;
                        g.zero_off = 0;
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    // all list boxes of one group take the largest row step among them
    for i in 0..l.ngad as usize {
        let a = gad(l, i);
        if a.kind != K_LIST {
            continue;
        }
        let mut best = a.itemh;
        for j in 0..l.ngad as usize {
            let b = gad(l, j);
            if b.kind == K_LIST && b.assoc == a.assoc && b.itemh > best {
                best = b.itemh;
            }
        }
        a.itemh = best;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Keyboard navigation (4.3.10).

#[inline(never)]
unsafe fn eligible(l: &Layer, i: usize) -> bool {
    let g = gad(l, i);
    if g.active == 0 || g.attribs & 0x400 != 0 {
        return false;
    }
    match g.kind {
        K_BUTTON => g.grayed == 0,
        K_LIST => g.grayed == 0 && g.attribs & 0x100 == 0,
        K_INPUT | K_HOT => true,
        K_SLIDER => g.locked == 0 && g.attribs & 0x10 == 0 && g.w >= g.h,
        _ => false,
    }
}

/// The gadget a navigation key reaches from `cur` (-1 none): dir 0 next (row-major, above), 1 previous, 2 down (column-major), 3 up.
#[inline(never)]
pub unsafe fn nav(l: &Layer, cur: usize, dir: i32) -> i32 {
    let n = l.ngad as usize;
    let m = tmp_mark();
    let cols = tmp_alloc(n * 4) as *mut i32;
    for i in 0..n {
        let g = gad(l, i);
        let x = if i == 0 { l.x } else { g.x };
        let mut col = x;
        let mut j = 0;
        while j < i {
            if *cols.add(j) == 0 {
                break;
            }
            if (*cols.add(j) - x).abs() < 9 {
                col = *cols.add(j);
                break;
            }
            j += 1;
        }
        *cols.add(i) = col;
    }
    let key = |i: usize, colmajor: bool| -> i64 {
        let g = gad(l, i);
        let (x, y) = if i == 0 { (l.x, l.y) } else { (g.x, g.y) };
        if colmajor {
            let col = if i == 0 { 0 } else { *cols.add(i) };
            y as i64 + 5000 * col as i64
        } else {
            x as i64 + 5000 * y as i64
        }
    };
    let colmajor = dir >= 2;
    let fwd = dir == 0 || dir == 2;
    let ck = key(cur, colmajor);
    let mut best: i64 = 0;
    let mut bi: i32 = -1;
    for i in 0..n {
        if i == cur || !eligible(l, i) {
            continue;
        }
        let mut k = key(i, colmajor);
        if fwd {
            if k <= ck {
                k += 25_000_000;
            }
            if bi < 0 || k < best {
                best = k;
                bi = i as i32;
            }
        } else {
            if k >= ck {
                k -= 25_000_000;
            }
            if bi < 0 || k > best {
                best = k;
                bi = i as i32;
            }
        }
    }
    tmp_release(m);
    bi
}

pub unsafe fn nav_next(l: &Layer, cur: usize, _prev: bool) -> i32 {
    nav(l, cur, 0)
}

// ---------------------------------------------------------------------------------------------------------------------
// Drawing (4.3.5 to 4.3.12). Every function draws on the layer's target, which the caller has made current.

unsafe fn sprite_at(l: &Layer, g: &Gadget, f: usize, px: i32, py: i32) {
    let sl = stem_len(l);
    let nm = pic_name(g.pic_src, &l.stem[..sl], &g.pic_gaf, &g.pic_ent, f, g.zero_off != 0);
    display::Sprite(nm.ptr(), px, py);
}

unsafe fn fw(g: &Gadget, f: usize) -> i32 {
    g.pic_ent.frame(&g.pic_gaf, f).map(|x| x.0).unwrap_or(0)
}
unsafe fn fh(g: &Gadget, f: usize) -> i32 {
    g.pic_ent.frame(&g.pic_gaf, f).map(|x| x.1).unwrap_or(0)
}

/// The nine-part tiling of 4.3.6 of the entry `ent` over the rectangle with corner (cx, cy) and size (rw, rh).
#[inline(never)]
unsafe fn tile(l: &Layer, src: i32, gaf: &Gaf, ent: &GafEntry, zero: bool, cx: i32, cy: i32, rw: i32, rh: i32) {
    let (tw, th) = match ent.frame(gaf, 0) {
        Some(f) => (f.0, f.1),
        None => return,
    };
    if tw <= 0 || th <= 0 {
        return;
    }
    let sl = stem_len(l);
    let mut yoff = 0;
    while yoff < rh {
        let base = if yoff == 0 {
            0
        } else if yoff <= rh - th {
            3
        } else {
            6
        };
        let ry = if yoff + th > rh { rh - th } else { yoff };
        let mut x = 0;
        while x < rw {
            let (cx2, off) = if x + tw >= rw { (rw - tw, 2) } else if x == 0 { (0, 0) } else { (x, 1) };
            let f = base + off;
            let nm = pic_name(src, &l.stem[..sl], gaf, ent, f as usize, zero);
            display::Sprite(nm.ptr(), cx + cx2, cy + ry);
            x += tw;
        }
        yoff += th;
    }
}

/// The background of the panel (the layer's rectangle) or of a sub-panel (4.3.6).
#[inline(never)]
pub unsafe fn draw_background(l: &Layer, sub: Option<usize>) {
    if l.bg_src == 0 {
        // no entry: the common archive's `Listbox` over the rectangle grown by 3 (Unrecorded)
        if let Some((g, e)) = find_entry(b"anims/commongui.gaf", b"Listbox") {
            let (cx, cy, rw, rh) = match sub {
                Some(i) => {
                    let s = gad(l, i);
                    (s.x - 3, s.y - 3, s.w + 6, s.h + 6)
                }
                None => (-3, -3, l.w + 6, l.h + 6),
            };
            if e.frames > 1 {
                tile(l, 2, &g, &e, true, cx, cy, rw, rh);
            } else if let Some(_) = e.frame(&g, 0) {
                let nm = pic_name(2, &l.stem[..stem_len(l)], &g, &e, 0, true);
                display::Sprite(nm.ptr(), 0, 0);
            }
        }
        return;
    }
    let (cx, cy, rw, rh) = match sub {
        Some(i) => {
            let s = gad(l, i);
            (s.x, s.y, s.w, s.h)
        }
        None => (0, 0, l.w, l.h),
    };
    if l.bg_ent.frames > 1 {
        tile(l, l.bg_src, &l.bg_gaf, &l.bg_ent, l.bg_zero != 0, cx, cy, rw, rh);
    } else if l.bg_ent.frame(&l.bg_gaf, 0).is_some() {
        // QW1: a one-frame entry is drawn at the layer's (0, 0), for a sub-panel too
        let nm = pic_name(l.bg_src, &l.stem[..stem_len(l)], &l.bg_gaf, &l.bg_ent, 0, l.bg_zero != 0);
        display::Sprite(nm.ptr(), 0, 0);
    }
}

/// Eight `line` items of a bevel border (4.3.12).
#[inline(never)]
unsafe fn bevel(left: i32, top: i32, right: i32, bottom: i32, light: i32, dark: i32, dark_first: bool) {
    let (a, b) = if dark_first { (dark, light) } else { (light, dark) };
    display::Line(left, top, right, top, a);
    display::Line(left, top + 1, right - 1, top + 1, a);
    display::Line(left, top, left, bottom, a);
    display::Line(left + 1, top, left + 1, bottom - 1, a);
    display::Line(right, top + 1, right, bottom, b);
    display::Line(right - 1, top + 2, right - 1, bottom, b);
    display::Line(left + 1, bottom, right, bottom, b);
    display::Line(left + 2, bottom - 1, right, bottom - 1, b);
}

#[inline(never)]
fn nth_stage(t: &[u8], k: usize) -> &[u8] {
    let mut i = 0;
    let mut from = 0;
    for p in 0..=t.len() {
        if p == t.len() || t[p] == b'|' {
            if i == k {
                return &t[from..p];
            }
            i += 1;
            from = p + 1;
        }
    }
    b""
}

/// The text of a button (4.3.7, "The text").
#[inline(never)]
unsafe fn button_text(g: &Gadget) {
    let a = g.attribs;
    if a & (1 | 2 | 4 | 0x20) == 0 {
        return;
    }
    let font = match font(a & 0x8000 != 0) {
        Some(f) => f,
        None => return,
    };
    let lh = font.lh();
    let full = g.text();
    let s0 = nth_stage(full, 0);
    // the text without as few last characters as make W <= w - 6
    let mut k = 0usize;
    while k < s0.len() && font.width(&s0[..s0.len() - k]) > g.w - 6 {
        k += 1;
    }
    let wd = font.width(&s0[..s0.len() - k]);
    // a stage past the last string shows the last one (a text of one string on a two-stage button: `ui-share-chat`, frames 40 and 41)
    let nstr = full.iter().filter(|&&c| c == b'|').count() + 1;
    let cur = if g.stages > 0 { nth_stage(full, (g.stage.max(0) as usize).min(nstr - 1)) } else { full };
    let shown = &cur[..cur.len().saturating_sub(k)];
    let pressed = g.status != 0;
    let (t, f) = if pressed { (1, 1) } else { (0, 0) };
    let (left, top, right, bottom) = (g.x, g.y, g.right(), g.bottom());
    let mut y = (bottom - lh - top) / 2 + f + top;
    let x;
    if a & 0x20 != 0 {
        x = (right - wd - left) / 2 + t + left + 1;
        y = bottom - 4 - lh + f;
    } else if a & 1 != 0 {
        x = left + 3 + t;
    } else if a & 4 != 0 {
        x = left.max(right - wd - 3);
    } else {
        x = (right - wd - left) / 2 + t + left + 1;
    }
    let q = g.quick;
    if a & 2 != 0 && a & 0x20 == 0 && q != 0 && g.grayed == 0 {
        if let Some(p) = shown.iter().position(|&c| c as i32 == q) {
            let x1 = font.draw(x, y, &shown[..p], Some(g.w), 0);
            let kw = font.glyph_width(shown[p]);
            let x2 = font.draw(x1, y, &shown[p..p + 1], Some(g.w), 0);
            let col = if pressed { c(0) } else { c(2) };
            display::Line(x1, y + lh - 1, x1 + kw - 1, y + lh - 1, col);
            font.draw(x2, y, &shown[p + 1..], Some(g.w), 0);
            return;
        }
    }
    font.draw(x, y, shown, Some(g.w), 0);
}

/// Draws a button: its picture, its text and the gray border (4.3.7).
#[inline(never)]
pub unsafe fn draw_button(l: &mut Layer, i: usize) {
    let g = &*gad(l, i);
    if l.has_tgt == 0 {
        return;
    }
    target_of(l);
    l.dirty = 1;
    let (n, b, s, k, nn) = (g.nframes, g.frame_base, g.status, g.stage, g.stages);
    if g.pic_src != 0 && n > 0 {
        let end = g.attribs & (0x800 | 0x1000) != 0;
        let (f, border) = if g.grayed != 0 {
            if g.attribs & 0x100 != 0 {
                (n - 1, false)
            } else if nn > 0 {
                (k, true)
            } else if end {
                (b, true)
            } else {
                (b + (n - 1).min(s + 2), g.attribs & 0x80 == 0)
            }
        } else if s != 0 && n > nn {
            (if nn > 0 { n - 2 } else { b + s }, false)
        } else {
            (if nn > 0 { k } else { b }, false)
        };
        let f = f.max(0).min(n - 1) as usize;
        draw_pic(l, &g, f, g.x, g.y, if g.flash > 0 { g.flash } else { 0 });
        button_text(&g);
        if border {
            display::Gray(g.x, g.y, g.x + g.w, g.y + g.h);
            display::Fade(g.x, g.y, g.x + g.w, g.y + g.h, -20);
        }
    } else {
        // a button without a picture: a filled box and a bevel border (Unrecorded)
        let (fill, light, dark, df) = if g.grayed != 0 { (19, 0, 19, false) } else if s != 0 { (20, 0, 17, false) } else { (20, 0, 17, true) };
        display::Fill(g.x, g.y, g.x + g.w, g.y + g.h, c(fill));
        bevel(g.x, g.y, g.right(), g.bottom(), c(light), c(dark), df);
        button_text(&g);
        if g.grayed != 0 {
            display::Gray(g.x, g.y, g.x + g.w, g.y + g.h);
            display::Fade(g.x, g.y, g.x + g.w, g.y + g.h, -20);
        }
    }
}

/// The wrapped text of a label or a tall list row: breaks at spaces and carriage returns, lines LH + 2 apart.
#[inline(never)]
pub unsafe fn draw_wrapped(font: &GFont, x: i32, y: i32, wd: i32, ht: i32, text: &[u8], row: i32) {
    // interface spec 4.3.2, "Wrapped text": a break byte is a space or a carriage return (the end of the string is one too); the width
    // tried at a break byte leaves that byte out
    let lh = font.lh();
    let mut line_y = y;
    let mut left = ht;
    let mut pos = 0usize;
    let mut first = true;
    while pos < text.len() && (first || left > 0) {
        first = false;
        let mut last: Option<usize> = None;
        let mut e = pos;
        let end;
        let next;
        loop {
            while e < text.len() && text[e] != b' ' && text[e] != b'\r' {
                e += 1;
            }
            let mut width = 0;
            for k in pos..e {
                width += font.glyph_width(text[k]);
            }
            if width > wd {
                match last {
                    Some(b) => {
                        end = b;
                        next = b + 1;
                    }
                    None => {
                        end = pos;
                        next = pos + 1;
                    }
                }
                break;
            }
            if e >= text.len() || text[e] == b'\r' {
                end = e;
                next = e + 1;
                break;
            }
            last = Some(e);
            e += 1;
        }
        font.draw(x, line_y, &text[pos..end], Some(wd), row);
        pos = next;
        line_y += lh + 2;
        left -= lh + 2;
    }
}

/// The FNT font of a label (frontend spec 4.B.6.1): the `fontnumber`-th of the layer's font gadgets, when the layer has some.
unsafe fn fnt_of(l: &Layer, num: i32) -> Option<&'static [u8]> {
    let mut k = 0;
    for j in 1..l.ngad as usize {
        let f = gad(l, j);
        if f.kind == K_FONTG {
            if k == num {
                return Some(f.text());
            }
            k += 1;
        }
    }
    None
}

#[inline(never)]
unsafe fn draw_label(l: &mut Layer, i: usize) {
    if let Some(fnt) = fnt_of(l, gad(l, i).fontnum) {
        // a label with an FNT font is one `text` item at the label's place: centred or right aligned by the width of its string in the
        // small GAF font whatever the font it is drawn in (4.B.7.2), the palette index in `colorf` drawn directly
        let g = &*gad(l, i);
        if g.tlen > 0 {
            let wd = font(true).map(|f| f.width(g.text())).unwrap_or(0);
            let x = if g.attribs & 4 != 0 {
                g.x + g.w - wd
            } else if g.attribs & 2 != 0 {
                g.x + g.w / 2 - wd / 2
            } else {
                g.x
            };
            display::Text(cs(fnt), g.colorf, 254, 254, x, g.y, cs(g.text()));
        }
        return;
    }
    let g = gad(l, i);
    let font = match font(true) {
        Some(f) => f,
        None => return,
    };
    let lh = font.lh();
    let t = g.text();
    let wd = font.width(t);
    // 4.3.9: x -1 becomes floor((panel w - W) / 2); the stored runs show it made again from the text each time it is set
    // (`ui-dialogs`, frame 108: `Title` at 188, then the question at 76, both floor((400 - W) / 2))
    if g.xauto != 0 {
        g.x = (l.w - wd) / 2;
    }
    let g = &*gad(l, i);
    if g.colorb != 0 {
        display::Fill(g.x, g.y, g.x + g.w, g.y + g.h, c(g.colorb as usize));
    }
    let x = if g.attribs & 4 != 0 {
        g.x + g.w - wd
    } else if g.attribs & 2 != 0 {
        g.x + g.w / 2 - wd / 2
    } else {
        g.x
    };
    let y = g.y;
    if g.h - 1 > 2 * lh {
        draw_wrapped(&font, x, y, g.w, g.h, t, g.colorf);
    } else {
        font.draw(x, y, t, Some(g.w), g.colorf);
    }
    if g.grayed != 0 {
        display::Gray(g.x, g.y, g.x + g.w, g.y + g.h);
        display::Fade(g.x, g.y, g.x + g.w, g.y + g.h, -20);
    } else if g.quick != 0 && !g.linkname().is_empty() {
        if let Some(p) = t.iter().position(|&ch| ch as i32 == g.quick) {
            let a = font.width(&t[..p]);
            let kw = font.glyph_width(t[p]);
            display::Line(g.x + a, g.y + lh - 1, g.x + a + kw - 1, g.y + lh - 1, c(2));
        }
    }
    // 4.3.5: a label makes no layer dirty
}

#[inline(never)]
unsafe fn draw_picture_gadget(l: &mut Layer, i: usize) {
    let g = &*gad(l, i);
    if g.pic_src == 0 || g.nframes == 0 {
        return;
    }
    draw_pic(l, &g, 0, g.x, g.y, g.flash.max(0));
    if g.grayed != 0 {
        display::Fade(g.x, g.y, g.x + g.w, g.y + g.h, -28);
    }
    l.dirty = 1;
}

#[inline(never)]
unsafe fn draw_hotspot(l: &mut Layer, i: usize) {
    let g = &*gad(l, i);
    if g.hotspot_pic == 2 {
        let a = tmp_alloc(64);
        let (pw, ph) = (g.nframes, g.itemh);
        let cv = [g.x, g.y, g.right(), g.y, g.right(), g.bottom(), g.x, g.bottom()];
        let sv = [1, 1, pw - 1, 1, pw - 1, ph - 1, 1, ph - 1];
        for k in 0..8 {
            wi32(a + k * 4, cv[k]);
            wi32(a + 32 + k * 4, sv[k]);
        }
        display::Quad(cs(cstr_at(g.pic_path.as_ptr() as usize)), a as i32, (a + 32) as i32);
        return;
    }
    if g.hotspot_pic != 0 {
        if let Some(gf) = Gaf::open(cstr_at(g.pic_path.as_ptr() as usize)) {
            if let Some(e) = gf.entry(cstr_at(g.ent_name.as_ptr() as usize)) {
                let f = g.frame_base.max(0) as usize;
                if let Some((pw, ph, xo, yo)) = e.frame(&gf, f) {
                    let mut nb = Sb::new();
                    nb.s(cstr_at(g.pic_path.as_ptr() as usize)).c(b':').s(e.name()).c(b':').i(f as i32);
                    // C-Q5: frame 0 of a picture whose offsets the screen zeroed is drawn with its corner as its origin
                    let zero = g.zero_off == 2 || (g.zero_off != 0 && f == 0);
                    if zero && (xo != 0 || yo != 0) {
                        nb.s(b":0,0");
                    }
                    let (xo, yo) = if zero { (0, 0) } else { (xo, yo) };
                    if e.compressed(&gf, f) {
                        display::Sprite(nb.ptr(), g.x + xo, g.y + yo);
                    } else {
                        let a = tmp_alloc(64);
                        let cv = [g.x, g.y, g.right(), g.y, g.right(), g.bottom(), g.x, g.bottom()];
                        let sv = [1, 1, pw - 1, 1, pw - 1, ph - 1, 1, ph - 1];
                        for k in 0..8 {
                            wi32(a + k * 4, cv[k]);
                            wi32(a + 32 + k * 4, sv[k]);
                        }
                        display::Quad(nb.ptr(), a as i32, (a + 32) as i32);
                    }
                    return;
                }
            }
        }
    }
    display::Fill(g.x, g.y, g.x + g.w, g.y + g.h, c(7));
    // no dirty
}

/// A progress bar (frontend spec 4.F.7): the value is `knob`, the total `top`, `sel` says that the value is shown as text.
#[inline(never)]
pub unsafe fn draw_progress(l: &mut Layer, i: usize) {
    // F-Q11: the first bar's draw makes the layer's draws name `screen`
    if l.alias == 0 && l.owner == LK_FE {
        l.alias = 1;
        display::Target(cs(b"screen"));
    }
    let g = &*gad(l, i);
    display::Fill(g.x, g.y, g.x + g.w + 1, g.y + g.h + 1, c(20));
    bevel(g.x, g.y, g.x + g.w, g.y + g.h, c(0), c(17), false);
    display::Fill(g.x + 2, g.y + 2, g.x + g.w - 1, g.y + g.h - 1, c(g.colorb as usize));
    let tot = g.top.max(1) as f64;
    let wbar = (g.knob as f64 / tot * (g.w - 4) as f64) as i32;
    display::Fill(g.x + 2, g.y + 2, g.x + 3 + wbar, g.y + g.h - 1, c(g.colorf as usize));
    if g.sel != 0 {
        if let Some(f) = font(true) {
            let mut sb = Sb::new();
            sb.i(g.knob);
            let t = sb.bytes();
            let wd = f.width(t);
            f.draw(g.x + g.w / 2 - wd / 2, g.y + g.h / 2 - 6, t, None, 0);
        }
    }
}

#[inline(never)]
unsafe fn draw_line(l: &mut Layer, i: usize) {
    let g = &*gad(l, i);
    let col = c(g.colorf as usize);
    if g.attribs & 1 != 0 {
        display::Line(g.x, g.y, g.right(), g.y, col);
    } else if g.attribs & 2 != 0 {
        display::Line(g.x, g.y, g.x, g.bottom(), col);
    } else if g.attribs & 4 != 0 {
        display::Line(g.x, g.y, g.right(), g.bottom(), col);
    }
}

#[inline(never)]
unsafe fn draw_input(l: &mut Layer, i: usize) {
    let g = &*gad(l, i);
    let font = match font(false) {
        Some(f) => f,
        None => return,
    };
    let lh = font.lh();
    if g.attribs & 1 != 0 {
        display::Fill(g.x, g.y, g.x + g.w, g.y + g.h, c(0));
    } else if l.has_bd != 0 {
        display::Copy(cs(cstr_at(l.backdrop.as_ptr() as usize)), g.x, g.y, g.x + g.w - 1, g.y + g.h - 1, g.x, g.y);
    } else if let Some((ge, e)) = find_entry(b"anims/commongui.gaf", b"LISTBOX") {
        tile(l, 2, &ge, &e, true, g.x - 3, g.y - 3, g.w + 6, g.h + 6);
    }
    let t = g.text();
    font.draw(g.x, g.y + 3, t, Some(g.w - 1), g.flash.max(0));
    if w().focus == i as i32 {
        let cx = g.x + font.width(&t[..(g.caret.max(0) as usize).min(t.len())]);
        display::Line(cx, g.y + 3, cx, g.y + 3 + lh, c(9));
    }
    l.dirty = 1;
}

/// The bar of a list's group is sized from the list (4.3.8, "Knob size from the list"): for V = floor((list h - 2) / max(row step, LH + 1))
/// visible rows of `rows`, the knob is trunc(V / rows * (h - 3)), at least 10, and the range h - knob - 3; with no row the knob is 10,
/// and a list that has rows and no more than fit has its bar and its two end buttons inactive.
#[inline(never)]
unsafe fn size_bar(l: &mut Layer, li: usize, lh: i32) {
    let (assoc, lh_list, step, rows) = {
        let t = &*gad(l, li);
        (t.assoc, t.h, t.itemh, t.nrows)
    };
    let vis = (lh_list - 2) / step.max(lh + 1).max(1);
    let n = l.ngad as usize;
    let mut bar: Option<usize> = None;
    for j in 0..n {
        let b = &*gad(l, j);
        if b.kind == K_SLIDER && b.assoc == assoc && b.w < b.h {
            bar = Some(j);
        }
    }
    let j = match bar {
        Some(j) => j,
        None => return,
    };
    let on;
    {
        let b = gad(l, j);
        if rows <= 0 {
            // the in-game lists size an empty list's bar to 10; the frontend's keep the file's knob (frontend spec 4.C.5: 175 at 0)
            if l.owner != LK_FE {
                b.knobsize = 10;
            }
            on = None;
        } else if rows <= vis {
            b.range = 0;
            on = Some(false);
        } else {
            let k = ((vis as f64) / (rows as f64) * ((b.h - 3) as f64)) as i32;
            b.knobsize = k.max(10);
            b.range = b.h - b.knobsize - 3;
            on = Some(true);
        }
    }
    if let Some(a) = on {
        let av = a as i32;
        gad(l, j).active = av;
        for e in 0..n {
            let b = gad(l, e);
            if b.kind == K_BUTTON && b.assoc == assoc && b.attribs & 0x2000 != 0 && b.attribs & 0x400 != 0 {
                b.active = av;
            }
        }
    }
}

/// A list was given its rows: its bar is sized from them and drawn alone (`ui-held-timers`, frame 179: the bar with the knob of the 9 rows
/// between the full draw with the list empty and the redraw), unless the rows all fit and the bar is inactive.
#[inline(never)]
pub unsafe fn bar_from_list(l: &mut Layer, li: usize) {
    let lh = font(false).map(|f| f.lh()).unwrap_or(14);
    size_bar(l, li, lh);
    let assoc = gad(l, li).assoc;
    for j in 0..l.ngad as usize {
        let b = &*gad(l, j);
        if b.kind == K_SLIDER && b.assoc == assoc && b.w < b.h && b.active != 0 && l.has_tgt != 0 {
            target_of(l);
            draw_slider(l, j);
        }
    }
}

#[inline(never)]
unsafe fn draw_list(l: &mut Layer, i: usize) {
    let g = &*gad(l, i);
    let font = match font(false) {
        Some(f) => f,
        None => return,
    };
    let lh = font.lh();
    size_bar(l, i, lh);
    if l.has_bd != 0 {
        // 4.C.5: the list's rectangle is copied from the backing picture
        display::Copy(cs(cstr_at(l.backdrop.as_ptr() as usize)), g.x, g.y, g.x + g.w - 1, g.y + g.h - 1, g.x, g.y);
    } else if l.modes & M_NOBG == 0 {
        if let Some((ge, e)) = find_entry(b"anims/commongui.gaf", b"LISTBOX") {
            tile(l, 2, &ge, &e, true, g.x - 3, g.y - 3, g.w + 6, g.h + 6);
        }
    }
    let step = g.itemh.max(1);
    let mut n = 0i32;
    loop {
        let row = g.first_row + n;
        if row >= g.nrows || g.h - 2 - n * step < lh {
            break;
        }
        let txt = row_text(&g, row as usize);
        let top = g.y + 2 + n * step;
        let (mut s, gray) = (txt, txt.len() >= 2 && txt[0] == b'&' && txt[1] == b'G');
        if gray {
            s = &txt[2..];
        }
        let wd = font.width(s);
        let x = if g.attribs & 4 != 0 {
            g.x + g.w - wd
        } else if g.attribs & 2 != 0 {
            g.x.max((g.x + g.x + g.w - wd) / 2)
        } else {
            g.x + 2
        };
        let x = if g.attribs & 7 == 0 { g.x + 2 } else { x };
        if step > lh + 6 {
            draw_wrapped(&font, x, top, g.w, step, s, 0);
        } else {
            font.draw(x, top, s, Some(g.w), 0);
        }
        if gray {
            let (l0, t0, r0, b0) = (g.x + 2, top, g.x + g.w + 1, top + step + 1);
            for lv in [-19, -20, -21, -22] {
                display::Fade(l0, t0, r0, b0, lv);
            }
        }
        if g.sel == row && g.grayed == 0 {
            display::Fade(g.x + 2, top, g.x + g.w + 1, top + step + 1, 30);
        }
        n += 1;
    }
    l.dirty = 1;
}

/// The text of row `r` of a list: 32 bytes each.
#[inline(never)]
pub unsafe fn row_text(g: &Gadget, r: usize) -> &'static [u8] {
    if g.rows == 0 || r >= g.nrows as usize {
        return b"";
    }
    // a row is 32 bytes; the campaign screens' lists (`rstride` 64, set by their owner) hold rows of 64: their mission names with the number and
    // the mark are longer than 31 bytes (`4: CORE Contamination Spreads...`, frontend spec 4.F.7, "Recorded")
    let st = if g.rstride > 0 { g.rstride as usize } else { 32 };
    let p = g.rows as usize + r * st;
    let mut n = 0;
    while n < st - 1 && r8(p + n) != 0 {
        n += 1;
    }
    bytes(p, n)
}

#[inline(never)]
unsafe fn draw_slider(l: &mut Layer, i: usize) {
    let g = &*gad(l, i);
    if g.pic_src == 0 {
        return;
    }
    let s = g.style.max(0) as usize;
    if g.w > g.h {
        let limit = g.x + g.w - 1;
        sprite_at(l, &g, s, g.x, g.y);
        let mut tx = g.x + fw(&g, s);
        let w1 = fw(&g, s + 1).max(1);
        while tx + w1 - 1 <= limit {
            sprite_at(l, &g, s + 1, tx, g.y);
            tx += w1;
        }
        sprite_at(l, &g, s + 2, limit - fw(&g, s + 2) + 1, g.y);
        let kx = (g.knob + g.x + 3).min(limit - fw(&g, s + 3) - 2);
        let ky = g.y + fh(&g, s + 2) / 2 - fh(&g, s + 3) / 2;
        sprite_at(l, &g, s + 3, kx, ky);
    } else {
        let limit = g.y + g.h - 1;
        sprite_at(l, &g, s, g.x, g.y);
        let mut ty = g.y + fh(&g, s);
        let h1 = fh(&g, s + 1).max(1);
        while ty + h1 - 1 <= limit {
            sprite_at(l, &g, s + 1, g.x, ty);
            ty += h1;
        }
        sprite_at(l, &g, s + 2, g.x, limit - fh(&g, s + 2) + 1);
        let nlen = (g.h - 6).min(g.knobsize);
        let y0 = (g.knob + g.y + 3).min(limit - nlen - 2);
        let kx = g.x + 3;
        sprite_at(l, &g, s + 3, kx, y0);
        let h4 = fh(&g, s + 4).max(1);
        let mut yy = y0 + 1;
        while yy + h4 <= y0 + nlen - 1 {
            sprite_at(l, &g, s + 4, kx, yy);
            yy += 3;
        }
        sprite_at(l, &g, s + 4, kx, y0 + nlen - 4);
        sprite_at(l, &g, s + 5, kx, y0 + nlen - 1);
    }
    if g.attribs & 0x10 != 0 || g.locked != 0 {
        display::Gray(g.x, g.y, g.x + g.w, g.y + g.h);
        display::Fade(g.x, g.y, g.x + g.w, g.y + g.h, -20);
    }
    l.dirty = 1;
}

/// Draws one gadget of the layer as its kind's rule says; `full` is a full draw (lines are drawn only then).
#[inline(never)]
pub unsafe fn draw_gadget(l: &mut Layer, i: usize, full: bool) {
    let g = gad(l, i);
    if g.active == 0 || l.has_tgt == 0 {
        return;
    }
    target_of(l);
    match g.kind {
        K_SUBPANEL => draw_background(l, Some(i)),
        K_PICTURE => draw_picture_gadget(l, i),
        K_BUTTON => draw_button(l, i),
        K_LIST => draw_list(l, i),
        K_INPUT => draw_input(l, i),
        K_SLIDER => draw_slider(l, i),
        K_LABEL => draw_label(l, i),
        K_HOT => draw_hotspot(l, i),
        K_PROGRESS => draw_progress(l, i),
        K_LINE => {
            if full {
                draw_line(l, i)
            }
        }
        _ => {}
    }
}

/// The selection box (4.3.10): six `outline_lit` rectangles around the current gadget.
#[inline(never)]
unsafe fn selection_box(l: &mut Layer) {
    let ww = w();
    if l.cur < 0 || ww.key_commands == 0 {
        return;
    }
    for i in 0..l.ngad as usize {
        let g = gad(l, i);
        if g.kind == K_INPUT {
            g.flash = 0;
        }
    }
    let cur = l.cur as usize;
    let g = gad(l, cur);
    if g.kind == K_INPUT {
        g.flash = 30;
        ww.changed = 1;
        return;
    }
    if g.kind == K_LABEL || g.kind == K_LIST {
        ww.changed = 1;
        return;
    }
    let (left, top, right, bottom) = if cur == 0 { (0, 0, l.w - 1, l.h - 1) } else { (g.x, g.y, g.right(), g.bottom()) };
    let rows = [31, 28, 24, 19, 13, 6];
    for (k, row) in rows.iter().enumerate() {
        let d = k as i32 + 1;
        display::OutlineLit(left - d, top - d, right + d, bottom + d, *row);
    }
    l.dirty = 1;
    ww.changed = 1;
}

/// A redraw on the existing target (4.3.5): the background (when `bg`), every active gadget, the selection box.
#[inline(never)]
pub unsafe fn redraw(l: &mut Layer, bg: bool, full: bool) {
    if l.has_tgt == 0 {
        return;
    }
    target_of(l);
    if l.has_bd != 0 {
        // 4.A.5.2: a layer with a backing picture starts every redraw with its blit, whatever the open mode
        display::Blit(cs(cstr_at(l.backdrop.as_ptr() as usize)), 0, 0);
    } else if bg {
        draw_background(l, None);
    }
    for i in 1..l.ngad as usize {
        draw_gadget(l, i, full);
    }
    selection_box(l);
}

/// The full draw of a layer on opening (4.3.5): the targets, then a redraw.
#[inline(never)]
pub unsafe fn full_draw(l: &mut Layer) {
    crate::ui::keys_clear();
    if w().drop_keys != 0 {
        for i in 1..l.ngad as usize {
            let g = gad(l, i);
            if g.kind == K_BUTTON && g.laid == 0 {
                g.quick = 0;
            }
        }
    }
    layout(l);
    let clock = w().clock;
    for i in 0..l.ngad as usize {
        let g = gad(l, i);
        if g.kind == K_LIST {
            let lh = font(false).map(|f| f.lh()).unwrap_or(14);
            g.first_row = 0;
            g.sel = 0;
            g.mark = clock;
            // only an active list has its height cut (4.3.5, "A redraw", step 2: the full draw's rules are those of the active gadgets): the
            // lists of the new game screen and of the end mission screen are inactive in their files and keep their heights (62, 73)
            if g.active != 0 {
                let st = lh + 2;
                g.h -= g.h % st;
            }
        } else if g.kind == K_PROGRESS && g.active != 0 {
            // 4.F.7: a forced full draw sets the next time of each active bar to the clock plus its interval
            g.mark = clock + 1;
        } else if g.kind == K_SLIDER {
            g.knob = 0;
        } else if g.kind == K_INPUT {
            g.flash = g.colorf;
        }
    }
    make_targets(l);
    redraw(l, l.modes & M_NOBG == 0, true);
}

/// 3. and 4.: the layer's target with the screen's pixels under it, then the save-under copy.
#[inline(never)]
pub unsafe fn make_targets(l: &mut Layer) {
    display::TargetCreate(cs(l.name()), l.w, l.h);
    display::Target(cs(l.name()));
    display::Blit(cs(b"screen"), -l.x, -l.y);
    l.has_tgt = 1;
    if l.has_save != 0 {
        display::TargetCreate(cs(b"SAVE UNDER"), l.w, l.h);
        display::Target(cs(b"SAVE UNDER"));
        display::Blit(cs(l.name()), 0, 0);
    }
    l.dirty = 1;
}

/// A layer loses its targets (4.8.3, "The speed page"): the screen under it is put back from the save-under, then the save-under
/// and the layer's target are freed.
#[inline(never)]
pub unsafe fn lose_targets(l: &mut Layer) {
    if l.has_tgt != 0 {
        if l.has_save != 0 {
            target_screen();
            display::Blit(cs(b"SAVE UNDER"), l.x, l.y);
            display::TargetFree(cs(b"SAVE UNDER"));
        }
        display::TargetFree(cs(l.name()));
        l.has_tgt = 0;
    }
}

/// A full draw again with new targets (a gadget was renamed: 4.4.5, step 2).
pub unsafe fn relayout_full_draw(l: &mut Layer) {
    lose_targets(l);
    full_draw(l);
}

// ---------------------------------------------------------------------------------------------------------------------
// Merging, closing, the stack's blits.

#[inline(never)]
unsafe fn merge(file: &[u8], modes: i32) -> bool {
    let ww = w();
    if ww.n == 0 || !gui_exists(file) {
        return false;
    }
    let l = &mut ww.layers[ww.n as usize - 1];
    let at = l.ngad as usize;
    let cnt = match read_file(l, file, at) {
        Some(c) if c >= 1 => c,
        _ => return false,
    };
    let np = *gad(l, at);
    // the file's panel is dropped
    for k in at..at + cnt - 1 {
        *gad(l, k) = *gad(l, k + 1);
    }
    let added = cnt - 1;
    let mut pi = None;
    for i in 1..at {
        let g = gad(l, i);
        if g.name() == b"PANEL" {
            pi = Some(i);
            break;
        }
    }
    let (dx, dy) = match pi {
        Some(i) => {
            let pg = gad(l, i);
            let d = ((pg.w - np.w) / 2 + pg.x, (pg.h - np.h) / 2 + pg.y);
            pg.active = 0;
            l.has_save = 0;
            d
        }
        None => (np.x, np.y),
    };
    for k in at..at + added {
        let g = gad(l, k);
        g.x += dx;
        g.y += dy;
    }
    l.ngad = (at + added) as i32;
    // the frontend opens its music and sound pages by `MUSIC` and `SOUNDS`: the layer's name has no `.GUI` (frontend spec 4.D.3, "A page's opening")
    if l.owner == LK_FE && (eq_ci(file, crate::text!("MUSIC.GUI")) || eq_ci(file, crate::text!("SOUNDS.GUI"))) {
        set_names(l, &file[..file.len() - 4]);
    } else {
        set_names(l, file);
    }
    // the layer keeps only the dim mode of the merging call; a no-background mode of the call (the music page's: `ui-options-music-page`,
    // frame 14) leaves the background out of this full draw alone
    l.modes = modes & (M_DIM | M_NOBG);
    if modes & M_DEFERRED != 0 {
        l.modes &= !M_NOBG;
        return true;
    }
    // the whole layer is laid out again in index order (4.3.3, "Merging"): the keys of the earlier gadgets are chosen anew while
    // the file keys of the new gadgets, not yet laid out, still count (4.3.11)
    for i in 1..at {
        let k = gad(l, i).kind;
        if (k == K_BUTTON || k == K_LABEL) && gad(l, i).gaffile & 1 == 0 {
            choose_quick(l, i);
        }
    }
    full_draw(l);
    l.modes &= !M_NOBG;
    after_merge(l);
    true
}

unsafe fn after_merge(_l: &mut Layer) {}

/// Closes the top layer (4.3.4); the owner's close rule runs first.
#[inline(never)]
pub unsafe fn close_top() {
    let ww = w();
    if ww.n <= 0 {
        return;
    }
    ww.hot = -1;
    ww.focus = -1;
    ww.hover = -1;
    ww.hover_name = [0; 20];
    let idx = ww.n as usize - 1;
    crate::ui::on_close(idx);
    let l = &mut ww.layers[idx];
    if l.has_tgt != 0 {
        if l.has_save != 0 {
            target_screen();
            display::Blit(cs(b"SAVE UNDER"), l.x, l.y);
            display::TargetFree(cs(b"SAVE UNDER"));
        }
        display::TargetFree(cs(l.name()));
        l.has_tgt = 0;
    }
    let was_dim = l.modes & M_DIM != 0;
    ww.n -= 1;
    if let Some(t) = top() {
        t.dirty = 1;
        if was_dim {
            redraw(t, true, false);
        }
    }
}

/// "Popping to the main layout" (4.3.4): closes layers from the top until the top layer is the side's main layout or the stack is empty.
#[inline(never)]
pub unsafe fn pop_to_main() {
    loop {
        match top() {
            Some(t) if t.owner != LK_MAIN => close_top(),
            _ => break,
        }
    }
}

/// Stage 25 of the battle frame: each layer from the bottom that is dirty or overlaps the battle view is blitted to the screen.
#[inline(never)]
pub unsafe fn blit_layers() {
    let ww = w();
    let mut any = false;
    for i in 0..ww.n as usize {
        let l = &mut ww.layers[i];
        if l.has_tgt == 0 {
            continue;
        }
        let overlaps = l.x < crate::screen::w() && l.x + l.w - 1 >= 128 && l.y < crate::screen::h() - 32 && l.y + l.h - 1 >= 32;
        if l.dirty != 0 || overlaps {
            if !any {
                target_screen();
                any = true;
            }
            display::Blit(tname(l), l.x, l.y);
            l.dirty = 0;
        }
    }
}

/// The frontend's blit of the layers (interface spec 4.3.5): each layer from the bottom that is dirty.
#[inline(never)]
pub unsafe fn blit_layers_dirty() {
    let ww = w();
    let mut any = false;
    for i in 0..ww.n as usize {
        let l = &mut ww.layers[i];
        if l.has_tgt == 0 || l.dirty == 0 {
            continue;
        }
        if !any {
            target_screen();
            any = true;
        }
        display::Blit(tname(l), l.x, l.y);
        l.dirty = 0;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// What the owners use.

/// The first gadget of the layer, in index order, whose name contains `s` (case-sensitive), as an index.
#[inline(never)]
pub unsafe fn find(l: &Layer, s: &[u8]) -> Option<usize> {
    for i in 1..l.ngad as usize {
        let n = gad(l, i).name();
        if contains(n, s) {
            return Some(i);
        }
    }
    None
}

/// The first gadget whose name is exactly `s`.
#[inline(never)]
pub unsafe fn find_exact(l: &Layer, s: &[u8]) -> Option<usize> {
    for i in 1..l.ngad as usize {
        if gad(l, i).name() == s {
            return Some(i);
        }
    }
    None
}

#[inline(never)]
pub fn contains(h: &[u8], n: &[u8]) -> bool {
    if n.is_empty() {
        return true;
    }
    if h.len() < n.len() {
        return false;
    }
    (0..=h.len() - n.len()).any(|i| &h[i..i + n.len()] == n)
}

/// Sets a gadget's text (127 characters at most). `pick` runs the choice of a quick key or hot key (4.3.11).
#[inline(never)]
pub unsafe fn set_text(l: &Layer, i: usize, t: &[u8], pick: bool) {
    let g = gad(l, i);
    let n = t.len().min(127);
    g.text = [0; 128];
    g.text[..n].copy_from_slice(&t[..n]);
    g.tlen = n as i32;
    if pick {
        choose_quick(l, i);
    }
}

/// Sets a button's status; the other pressed buttons of its group are released (without a draw).
#[inline(never)]
pub unsafe fn set_status(l: &Layer, i: usize, v: i32) {
    let g = gad(l, i);
    g.status = v;
    // group 0 is no group (4.3.1, 4.4.3): nothing is released
    if g.assoc != 0 {
        let grp = g.assoc;
        for j in 1..l.ngad as usize {
            if j != i {
                let o = gad(l, j);
                if o.kind == K_BUTTON && o.assoc == grp && o.status != 0 && v != 0 {
                    o.status = 0;
                }
            }
        }
    }
}

pub unsafe fn gray(l: &Layer, i: usize) {
    gad(l, i).grayed = 1;
}

pub unsafe fn set_active(l: &Layer, i: usize, a: bool) {
    gad(l, i).active = a as i32;
}

/// Index of the layer named `n` (case-insensitively), from the top.
#[inline(never)]
pub unsafe fn find_layer(n: &[u8]) -> Option<usize> {
    let ww = w();
    for i in (0..ww.n as usize).rev() {
        if ww.layers[i].is(n) {
            return Some(i);
        }
    }
    None
}

/// True when the top layer is named `n`.
#[inline(never)]
pub unsafe fn top_is(n: &[u8]) -> bool {
    match top() {
        Some(t) => t.is(n),
        None => false,
    }
}

pub unsafe fn count() -> usize {
    w().n.max(0) as usize
}

/// Whether the file has a build button (bit 2 of `commonattribs`) of this name.
#[cfg(feature = "mods")]
#[inline(never)]
pub unsafe fn has_build_button(file: &[u8], name: &[u8]) -> bool {
    let p = gui_path(file);
    let m = tmp_mark();
    let mut found = false;
    if let Some(t) = tdf::load_tmp(p.bytes()) {
        let mut c = t.first(0);
        while c != 0 && !found {
            if t.is_sec(c) {
                let common = t.sec(c, b"common");
                let from = if common != 0 { common } else { c };
                found = t.int(from, b"commonattribs") & 4 != 0 && t.get(from, b"name").is_some_and(|n| eq_ci(n, name));
            }
            c = t.next(c);
        }
    }
    tmp_release(m);
    found
}
