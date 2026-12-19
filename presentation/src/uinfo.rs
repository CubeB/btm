//! The unit information dialog (interface spec 4.8.8): F1 opens `UNITINFOx.GUI` for a unit type; its labels and its picture are made by
//! this code. Every text is written with `text!` (the window is small).

use crate::gui::{self, gad, Layer, K_LABEL, LK_UINFO, M_VIEWCENTRED};
use crate::mem::*;
use crate::ui;
use crate::view::*;
use crate::{defs, display, side, text};

/// F1 (code 226, no Shift), 4.7: the unit type is the hovered button's, or else the hover unit's.
#[inline(never)]
pub unsafe fn key() {
    let ww = gui::w();
    // each F1 that finds a unit type opens one more dialog over the layers there are (4.8.8, "A second dialog over the first")
    let def = if ww.hover >= 0 {
        let hb = ui::hover_button();
        match side::find_type(hb) {
            Some(d) => d,
            None => return,
        }
    } else {
        let id = match ui::hover_unit() {
            Some(id) => id,
            None => return,
        };
        let ur = crate::ordercur::row(id);
        if ur == 0 {
            return;
        }
        r16(ur + U_UNIT_DEF_INDEX) as u32
    };
    if def != 0 {
        open(def);
    }
}

/// The opening (4.8.8): the layer, the picture, the sixteen labels, the name.
#[inline(never)]
unsafe fn open(def: u32) {
    let ud = match defs::unit(def) {
        Some(d) => d,
        None => return,
    };
    if !gui::open(text!("UNITINFOx.GUI"), M_VIEWCENTRED, LK_UINFO) {
        return;
    }
    let ww = gui::w();
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    make_picture(ud, gui::count() - 1);
    add_labels(l, ud);
    if let Some(i) = gui::find_exact(l, text!("NAME")) {
        gui::set_text(l, i, ud.key(b"name").unwrap_or(b""), false);
    }
    ww.changed = 1;
}

/// 1. The hot spot's picture: `unitpics/<UnitName>.PCX` decoded without the picture cache and without a `pixels` item, into the target
/// `unitpics\<UnitName>.PCX`. A missing file makes no picture.
#[inline(never)]
unsafe fn make_picture(ud: &defs::UnitDef, idx: usize) {
    let pic = &mut crate::dlg::d().uinfo_pic[idx];
    pic[0] = 0;
    let un = side::type_name(ud);
    let mut p = Sb::new();
    p.s(text!("unitpics/")).s(un).s(text!(".PCX"));
    let m = tmp_mark();
    let buf = tmp_alloc(crate::fe::PIX);
    let mut tn = Sb::new();
    tn.s(text!("unitpics\\")).s(un).s(text!(".PCX"));
    // a name that the dialog cannot keep would be a target that is never freed: no picture then
    if tn.n >= pic.len() {
        tmp_release(m);
        return;
    }
    if let Some((w, h)) = crate::fe::pcx_read(p.bytes(), buf, crate::fe::PIX, 0) {
        display::TargetCreate(tn.ptr(), w, h);
        display::Picture(tn.ptr(), w, h, 0, 0, 0, buf as i32);
        let n = tn.n;
        pic[..n].copy_from_slice(&tn.bytes()[..n]);
        pic[n] = 0;
    }
    tmp_release(m);
}

/// 2. Sixteen labels after `NAME`: the headings, then the values. They are not laid out, so they keep the light row 15.
#[inline(never)]
unsafe fn add_labels(l: &mut Layer, ud: &defs::UnitDef) {
    add_label(l, 130, 32, text!("Cost"));
    add_label(l, 140, 47, text!("Energy"));
    add_label(l, 140, 62, text!("Metal"));
    add_label(l, 140, 77, text!("Build Time"));
    add_label(l, 130, 92, text!("Statistics"));
    add_label(l, 140, 107, text!("Max Velocity"));
    add_label(l, 140, 122, text!("Acceleration"));
    add_label(l, 140, 137, text!("Turn Rate"));
    add_label(l, 240, 32, b"\n");
    let mut k = 1;
    while k < 8 {
        let mut sb = Sb::new();
        value(ud, k, &mut sb);
        add_label(l, 240, 32 + 15 * k, sb.bytes());
        k += 1;
    }
}

#[inline(never)]
unsafe fn add_label(l: &mut Layer, x: i32, y: i32, txt: &[u8]) {
    let i = match crate::fe::new_gadget(l) {
        Some(i) => i,
        None => return,
    };
    let g = gad(l, i);
    g.kind = K_LABEL;
    g.set_name(text!("TEXT"));
    g.x = x;
    g.y = y;
    g.w = 325 - x - 5;
    g.h = 15;
    g.attribs = 0x411;
    g.colorf = 15;
    let n = txt.len().min(127);
    g.text[..n].copy_from_slice(&txt[..n]);
    g.tlen = n as i32;
}

/// The value of row `k` (1 to 7; 0 is a line feed, and 4 too).
#[inline(never)]
unsafe fn value(ud: &defs::UnitDef, k: i32, sb: &mut Sb) {
    match k {
        1 => {
            sb.i(ud.int(b"buildcostenergy"));
        }
        2 => {
            sb.i(ud.int(b"buildcostmetal"));
        }
        3 => {
            sb.i(ud.int(b"buildtime"));
        }
        4 => {
            sb.c(b'\n');
        }
        5 | 6 => {
            if ud.int(b"bmcode") & 255 == 0 {
                sb.s(text!("N/A"));
                return;
            }
            let key: &[u8] = if k == 5 { b"maxvelocity" } else { b"acceleration" };
            let v = (crate::panels::parse_f64(ud.key(key).unwrap_or(b"")) * 65536.0) as i32;
            let s = v as f32 * 1.52587890625e-05f32;
            let a = 30.0f64 * s as f64 * 0.4f64;
            if k == 5 {
                fixed(a, 1, sb);
                sb.c(b' ').s(text!("m/s")).c(b' ');
            } else {
                fixed(a, 2, sb);
                sb.c(b' ').s(text!("m/s/s"));
            }
        }
        _ => {
            if ud.int(b"bmcode") & 255 == 0 {
                sb.s(text!("N/A"));
                return;
            }
            let t = (ud.int(b"turnrate") & 0xffff) as f64;
            fixed(30.0f64 * t * 0.0054931640625f64, 0, sb);
            sb.c(b' ').s(text!("deg/s"));
        }
    }
}

/// `%.<dec>f` of a double (4.8.8: the C library's): the sign, then the exact binary value, rounded half to even. The values are small
/// (below 2^20 before the scale), so only a tiny one needs the guard of the shift.
#[inline(never)]
unsafe fn fixed(v: f64, dec: u32, b: &mut Sb) {
    let bits = v.to_bits();
    if bits >> 63 != 0 {
        b.c(b'-');
    }
    let e = ((bits >> 52) & 0x7ff) as i32;
    let m = bits & ((1u64 << 52) - 1);
    let (mant, ex) = if e == 0 { (m, -1074) } else { (m | (1u64 << 52), e - 1075) };
    let mut scale = 1u128;
    for _ in 0..dec {
        scale *= 10;
    }
    let n = mant as u128 * scale;
    let q: u128 = if ex >= 0 {
        n << ex as u32
    } else {
        let sh = (-ex) as u32;
        if sh >= 120 {
            0
        } else {
            let mut q = n >> sh;
            let r = n & ((1u128 << sh) - 1);
            let half = 1u128 << (sh - 1);
            if r > half || (r == half && q & 1 == 1) {
                q += 1;
            }
            q
        }
    };
    let q = q as u64;
    b.i((q / scale as u64) as i32);
    if dec > 0 {
        b.c(b'.');
        let mut f = q % scale as u64;
        let mut d = scale as u64 / 10;
        while d > 0 {
            b.c(b'0' + (f / d) as u8);
            f %= d;
            d /= 10;
        }
    }
}

/// The picture of the hot spot (4.8.8, "The picture"): once at each update whose top layer is the dialog, unless the pass selected
/// `DONE` first.
pub unsafe fn draw_picture(l: &Layer, idx: usize) {
    let pic = &crate::dlg::d().uinfo_pic[idx];
    if pic[0] == 0 {
        return;
    }
    ui::target_layer(l);
    display::Blit(cs(crate::mem::cstr_at(pic.as_ptr() as usize)), 20, 32);
}

/// A selected gadget: `DONE` plays `smlbutton` and closes the layer; the others do nothing.
pub unsafe fn selected(name: &[u8]) -> bool {
    if name == text!("DONE") {
        crate::request_named(text!("smlbutton"), -585);
        return false;
    }
    gui::w().hot = -1;
    true
}

/// The close (4.3.4): the picture of the layer at stack index `idx` is freed.
pub unsafe fn on_close(idx: usize) {
    let pic = &mut crate::dlg::d().uinfo_pic[idx];
    if pic[0] != 0 {
        display::TargetFree(cs(crate::mem::cstr_at(pic.as_ptr() as usize)));
        pic[0] = 0;
    }
}
