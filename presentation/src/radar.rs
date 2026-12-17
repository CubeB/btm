//! Chapter 4.E.9 to 4.E.14: the minimap (radar events, the three targets, the pictures and their items).

use crate::a::UI;
use crate::formats::Gaf;
use crate::mem::*;
use crate::view::*;
use crate::{display, frame, fs};

const N_PIC: &[u8] = b"RADAR PICTURE";
const N_MAP: &[u8] = b"RADAR MAPPED";
const N_FIN: &[u8] = b"RADAR FINAL";
const FX: &[u8] = b"anims/fx.gaf";

/// The state struct, at `R_E + 0x80000`.
#[repr(C)]
struct S {
    /// The region of the surfaces (from the permanent arena); 0 before `match_start`.
    base: usize,
    ready: i32,
    pos_x: i32,
    pos_y: i32,
    rw: i32,
    rh: i32,
    map_w: i32,
    map_h: i32,
    hot_n: i32,
    /// 1 when the load's frame made a radar event: `after_events` makes the three pictures.
    pending: i32,
    /// The number of the last frame (with a view) that held a radar event.
    last_frame: i32,
}

const SURF: usize = 126 * 126;
const O_PIC: usize = 0;
const O_MAP: usize = SURF;
const O_FIN: usize = 2 * SURF;
const O_NEW: usize = 3 * SURF;
const O_GRAY: usize = 4 * SURF;
const O_HOT: usize = O_GRAY + 256;
const HOT_MAX: usize = 5001;
const REGION: usize = O_HOT + HOT_MAX * 8;

#[inline(always)]
unsafe fn st() -> &'static mut S {
    &mut *((R_E + 0x80000) as *mut S)
}

/// The load's frame: the match is set up (the geometry and the surfaces are made at the first radar event).
pub unsafe fn match_start() {
    zero(R_E + 0x80000, core::mem::size_of::<S>());
    let s = st();
    s.base = alloc(REGION);
    s.last_frame = -1;
}

/// (posX, posY, rw, rh, MapW, MapH); zeros before the first radar event of the match.
pub unsafe fn geometry() -> (i32, i32, i32, i32, i32, i32) {
    let s = st();
    if s.ready == 0 {
        return (0, 0, 0, 0, 0, 0);
    }
    (s.pos_x, s.pos_y, s.rw, s.rh, crate::e::map_size().0, crate::e::map_size().1)
}

/// The number of hot spots of the last units event.
pub unsafe fn hot_count() -> usize {
    let s = st();
    if s.ready == 0 {
        0
    } else {
        s.hot_n as usize
    }
}

/// Hot spot `i`: (unit id, x, y) in window pixels.
pub unsafe fn hot_at(i: usize) -> (u32, i32, i32) {
    let a = st().base + O_HOT + i * 8;
    (r16(a), ri16(a + 2), ri16(a + 4))
}

/// `blink(t)` of 4.E.12.
pub unsafe fn blink(t: i32) -> i32 {
    let t0 = g().t0;
    if t <= t0 {
        return 0;
    }
    ((t - t0 - 1) / 8) & 1
}

// ---------------------------------------------------------------------------------------------------------------------
// The match's first radar event: geometry, targets, the picture, the gray table.

#[inline(never)]
unsafe fn setup(kind: u32, data: usize, size: usize) -> bool {
    let s = st();
    let view = g().view;
    let (mw, mh) = if view != 0 {
        (r32(view + V_MAP_WIDTH) as i32, r32(view + V_MAP_HEIGHT) as i32)
    } else if kind == 35 && size >= 12 {
        (r32(data) as i32, r32(data + 4) as i32)
    } else {
        return false;
    };
    let map_w = mw.wrapping_mul(16).wrapping_sub(32);
    let map_h = mh.wrapping_mul(16).wrapping_sub(128);
    if map_w <= 0 || map_h <= 0 {
        return false;
    }
    let (rw, rh, px, py);
    if map_w >= map_h {
        rw = 126;
        rh = map_h * 126 / map_w;
        px = 0;
        py = (126 - rh) / 2;
    } else {
        rh = 126;
        rw = map_w * 126 / map_h;
        px = (126 - rw) / 2;
        py = 0;
    }
    if rw < 1 || rh < 1 {
        return false;
    }
    crate::e::set_map_cells(mw, mh);
    s.rw = rw;
    s.rh = rh;
    s.pos_x = px;
    s.pos_y = py;
    s.ready = 1;
    display::TargetCreate(cs(N_PIC), rw, rh);
    display::TargetCreate(cs(N_MAP), rw, rh);
    display::TargetCreate(cs(N_FIN), rw, rh);
    make_picture();
    make_gray(s.base + O_GRAY);
    true
}

/// 4.E.10: the picture from the `.tnt` minimap block.
#[inline(never)]
unsafe fn make_picture() {
    let s = st();
    let (rw, rh) = (s.rw as usize, s.rh as usize);
    let m = tmp_mark();
    let mut path = Sb::new();
    path.s(b"maps/").lower(cstr_at(g().map_file.as_ptr() as usize)).s(b".tnt");
    let hd = tmp_alloc(64);
    zero(hd, 64);
    fs::read_range(path.bytes(), 0, hd, 64);
    let off = r32(hd + 40) as usize;
    let flag = r32(hd + 44);
    if off != 0 && flag == 1 {
        let bh = tmp_alloc(8);
        zero(bh, 8);
        fs::read_range(path.bytes(), off, bh, 8);
        let w = r32(bh) as usize;
        let h = r32(bh + 4) as usize;
        if w >= 2 * rw && w <= 4096 && h > 0 {
            let rows = (2 * rh).min(h);
            let blk = tmp_alloc(rows * w);
            zero(blk, rows * w);
            fs::read_range(path.bytes(), off + 8, blk, rows * w);
            let alp = tmp_alloc(65536);
            zero(alp, 65536);
            fs::read_range(b"palettes/palette.alp", 0, alp, 65536);
            let pic = s.base + O_PIC;
            for r in 0..rows / 2 {
                for c in 0..rw {
                    let a = blk + 2 * r * w + 2 * c;
                    let b = a + w;
                    let p1 = r8(alp + ((r8(a) << 8) | r8(a + 1)) as usize);
                    let p2 = r8(alp + ((r8(b) << 8) | r8(b + 1)) as usize);
                    w8(pic + r * rw + c, r8(alp + ((p1 << 8) | p2) as usize));
                }
            }
        }
    }
    tmp_release(m);
}

/// 4.E.11: the gray table.
#[inline(never)]
unsafe fn make_gray(gray: usize) {
    let m = tmp_mark();
    let pal = tmp_alloc(1024);
    zero(pal, 1024);
    fs::read_range(b"palettes/palette.pal", 0, pal, 1024);
    let sums = tmp_alloc(256 * 4);
    let ix = tmp_alloc(256 * 4);
    let pos = tmp_alloc(256 * 4);
    for k in 0..256 {
        let a = pal + k * 4;
        wi32(sums + k * 4, (r8(a) + r8(a + 1) + r8(a + 2)) as i32);
        wi32(ix + k * 4, k as i32);
    }
    for k in 0..256 {
        for j in k + 1..256 {
            let (sk, sj) = (ri32(sums + k * 4), ri32(sums + j * 4));
            if sk > sj {
                wi32(sums + k * 4, sj);
                wi32(sums + j * 4, sk);
                let (ik, ij) = (ri32(ix + k * 4), ri32(ix + j * 4));
                wi32(ix + k * 4, ij);
                wi32(ix + j * 4, ik);
            }
        }
    }
    for k in 0..256 {
        wi32(pos + ri32(ix + k * 4) as usize * 4, k as i32);
    }
    for i in 0..256 {
        let a = pal + i * 4;
        let si = (r8(a) + r8(a + 1) + r8(a + 2)) as i32;
        let mi = si / 3;
        let ss = 3 * mi;
        let mut best = (i32::MAX, i32::MAX, i32::MAX);
        let mut bk = i;
        for k in 0..256 {
            let b = pal + k * 4;
            let (rr, gg, bb) = (r8(b) as i32, r8(b + 1) as i32, r8(b + 2) as i32);
            let sk = rr + gg + bb;
            if sk < ss - 40 || sk > ss + 40 {
                continue;
            }
            let d = (rr - mi) * (rr - mi) + (gg - mi) * (gg - mi) + (bb - mi) * (bb - mi);
            let key = (d, sk, ri32(pos + k * 4));
            if key < best {
                best = key;
                bk = k;
            }
        }
        w8(gray + i, bk as u32);
    }
    tmp_release(m);
}

// ---------------------------------------------------------------------------------------------------------------------
// The events.

/// A radar event (`SIM_EVENT_RADAR_UNITS` 34, `SIM_EVENT_RADAR_MAPPED` 35) at `tick`; other kinds do nothing here.
#[inline(never)]
pub unsafe fn event(ev: usize, tick: i32) {
    let kind = frame::ev_kind(ev);
    if kind != frame::EV_RADAR_UNITS && kind != frame::EV_RADAR_MAPPED {
        return;
    }
    let s = st();
    if s.base == 0 {
        return;
    }
    let idx = frame::ev_arg(ev, 0) as usize;
    if idx >= frame::radar_count() {
        return;
    }
    let r = frame::radar_at(idx);
    let size = r32(r + 8) as usize;
    let data = r32(r + 12) as usize;
    if s.ready == 0 && !setup(kind, data, size) {
        return;
    }
    let gg = g();
    // the load's events (no view) and the saved tick's one (a tick up to the first tick's base) make no item
    let load = gg.view == 0 || tick <= gg.t0;
    if gg.view != 0 {
        s.last_frame = gg.frame;
    } else {
        s.pending = 1;
    }
    if kind == frame::EV_RADAR_MAPPED {
        mapped_event(data, size, load);
    } else {
        units_event(data, size, load, tick);
    }
}

#[inline(never)]
unsafe fn mapped_event(data: usize, size: usize, load: bool) {
    if size < 12 {
        return;
    }
    let s = st();
    let (rw, rh) = (s.rw, s.rh);
    let cw = (r32(data) / 2) as i32;
    let ch = (r32(data + 4) / 2) as i32;
    if cw <= 0 || ch <= 0 {
        return;
    }
    let avail = (r32(data + 8) as usize).min(size - 12);
    let (pic, map, new, gray) = (s.base + O_PIC, s.base + O_MAP, s.base + O_NEW, s.base + O_GRAY);
    let (mut x0, mut y0, mut x1, mut y1) = (rw, rh, 0, 0);
    for i in 0..rh {
        let row = (i * ch / rh) * cw;
        for j in 0..rw {
            let k = (row + j * cw / rw) as usize;
            let v = if k < avail { r8(data + 12 + k) } else { 0 };
            let at = (i * rw + j) as usize;
            let p = match v {
                1 => r8(pic + at),
                2 => r8(gray + r8(pic + at) as usize),
                _ => 0,
            };
            w8(new + at, p);
            if p != r8(map + at) {
                x0 = x0.min(j);
                x1 = x1.max(j + 1);
                y0 = y0.min(i);
                y1 = y1.max(i + 1);
            }
        }
    }
    let changed = x1 > x0;
    copy(map, new, (rw * rh) as usize);
    if changed && !load {
        display::Target(cs(N_MAP));
        rect_item(N_MAP, map, x0, y0, x1, y1);
    }
}

/// `Picture` and `Pixels` of the rectangle of a surface (the target is set by the caller).
#[inline(never)]
unsafe fn rect_item(name: &[u8], surf: usize, x0: i32, y0: i32, x1: i32, y1: i32) {
    let rw = st().rw;
    let (w, h) = (x1 - x0, y1 - y0);
    let m = tmp_mark();
    let buf = tmp_alloc((w * h) as usize);
    for y in 0..h {
        copy(buf + (y * w) as usize, surf + ((y0 + y) * rw + x0) as usize, w as usize);
    }
    display::Picture(cs(name), w, h, 0, 0, 0, buf as i32);
    display::Pixels(x0, y0, cs(name));
    tmp_release(m);
}

unsafe fn fx_name(entry: &[u8], frame_i: u32) -> Sb {
    let mut b = Sb::new();
    b.s(FX).c(b':').s(entry).c(b':').i(frame_i as i32);
    b
}

#[inline(never)]
unsafe fn units_event(data: usize, size: usize, load: bool, tick: i32) {
    if size < 8 {
        return;
    }
    let s = st();
    let mut n = r32(data) as usize;
    let mut pn = r32(data + 4) as usize;
    n = n.min((size - 8) / 48);
    pn = pn.min((size - 8 - n * 48) / 12);
    let units = data + 8;
    let projs = units + n * 48;
    let (rw, rh, mw, mh) = (s.rw, s.rh, crate::e::map_size().0, crate::e::map_size().1);
    // the hot spots
    s.hot_n = n.min(HOT_MAX) as i32;
    for i in 0..s.hot_n as usize {
        let u = units + i * 48;
        let a = s.base + O_HOT + i * 8;
        w16(a, r16(u + 2));
        w16(a + 2, (s.pos_x + ri16(u + 4) * rw / mw) as u32);
        w16(a + 4, (s.pos_y + ri32(u + 8).wrapping_mul(rh) / mh) as u32);
    }
    if load {
        units_surface(units, n, projs, pn);
        return;
    }
    display::Target(cs(N_FIN));
    display::Blit(cs(N_MAP), 0, 0);
    let hover = crate::hovered_unit();
    let bl = blink(tick);
    for i in 0..n {
        let u = units + i * 48;
        let (bx, by) = (ri16(u + 4) * rw / mw, ri32(u + 8).wrapping_mul(rh) / mh);
        let flags = r8(u + 13);
        let id = r16(u + 2);
        if flags & 1 == 0 || bl != 0 {
            display::Sprite(fx_name(b"radlogo", r8(u + 12)).ptr(), bx, by);
        }
        if hover.map_or(false, |h| h & 0xffff == id) {
            display::Sprite(fx_name(b"radlogohigh", 0).ptr(), bx, by);
        }
        if crate::sel_has(id) {
            rings(u, bx, by, bl);
        }
    }
    for i in 0..pn {
        let p = projs + i * 12;
        let (px, py) = (ri32(p).wrapping_mul(rw) / mw, ri32(p + 4).wrapping_mul(rh) / mh);
        match r8(p + 8) {
            1 => display::Pixel(px, py, UI[14] as i32),
            2 => display::Sprite(fx_name(b"nuclogo", r8(p + 9)).ptr(), px, py),
            _ => {}
        }
    }
}

/// 4.E.12: the range rings of a selected unit record `u`.
#[inline(never)]
unsafe fn rings(u: usize, bx: i32, by: i32, bl: i32) {
    let s = st();
    let (rw, mw) = (s.rw, crate::e::map_size().0);
    let flags = r8(u + 13);
    if flags & 2 != 0 {
        for k in 0..4 {
            let d = ri16(u + 14 + 2 * k);
            if d != 0 {
                let col = if k < 2 { UI[10] } else { UI[12] };
                display::Circle(bx, by, rw.wrapping_mul(d) / mw, col as i32);
            }
        }
    }
    if flags & 4 != 0 {
        for w in 0..3 {
            let a = u + 24 + 8 * w;
            if r8(a + 4) == 1 {
                let r = rw.wrapping_mul(ri32(a).wrapping_sub(512)) / mw;
                if r8(a + 5) == 1 {
                    display::CircleDashed(bx, by, r, UI[15] as i32, 32, bl);
                } else {
                    display::Circle(bx, by, r, UI[15] as i32);
                }
            }
        }
    }
}

/// The final surface of a load's units event: the mapped surface with the pictures of the undamaged units and the
/// projectiles over it.
#[inline(never)]
unsafe fn units_surface(units: usize, n: usize, projs: usize, pn: usize) {
    let s = st();
    let (rw, rh, mw, mh) = (s.rw, s.rh, crate::e::map_size().0, crate::e::map_size().1);
    let fin = s.base + O_FIN;
    copy(fin, s.base + O_MAP, (rw * rh) as usize);
    for i in 0..n {
        let u = units + i * 48;
        if r8(u + 13) & 1 == 0 {
            let (bx, by) = (ri16(u + 4) * rw / mw, ri32(u + 8).wrapping_mul(rh) / mh);
            gaf_draw(b"radlogo", r8(u + 12), bx, by);
        }
    }
    for i in 0..pn {
        let p = projs + i * 12;
        let (px, py) = (ri32(p).wrapping_mul(rw) / mw, ri32(p + 4).wrapping_mul(rh) / mh);
        match r8(p + 8) {
            1 => {
                if px >= 0 && py >= 0 && px < rw && py < rh {
                    w8(fin + (py * rw + px) as usize, UI[14] as u32);
                }
            }
            2 => gaf_draw(b"nuclogo", r8(p + 9), px, py),
            _ => {}
        }
    }
}

/// The pixels of frame `fi` of the entry of `fx.gaf`, origin at `(bx, by)`, over the final surface (the transparent index
/// left out, a pixel outside the surface dropped).
#[inline(never)]
unsafe fn gaf_draw(entry: &[u8], fi: u32, bx: i32, by: i32) {
    let s = st();
    let gaf = match Gaf::open(FX) {
        Some(g) => g,
        None => return,
    };
    let e = match gaf.entry(entry) {
        Some(e) => e,
        None => return,
    };
    if fi as usize >= e.frames {
        return;
    }
    let (w, h, ox, oy) = match e.frame(&gaf, fi as usize) {
        Some(f) => f,
        None => return,
    };
    let f = gaf.buf + r32(e.rec + 40 + fi as usize * 8) as usize;
    if r16(f + 10) != 0 || w <= 0 || h <= 0 {
        return;
    }
    let tr = r8(f + 8);
    let comp = r8(f + 9) != 0;
    let mut p = r32(f + 16) as usize;
    let end = gaf.len;
    let fin = s.base + O_FIN;
    for y in 0..h {
        let mut x = 0i32;
        if comp {
            if p + 2 > end {
                return;
            }
            let rowend = p + 2 + r16(gaf.buf + p) as usize;
            p += 2;
            if rowend == p {
                continue;
            }
            while x < w && p < end {
                let b = r8(gaf.buf + p) as i32;
                p += 1;
                if b & 1 != 0 {
                    x += b >> 1;
                    continue;
                }
                let cnt = (b >> 2) + 1;
                let rep = b & 2 != 0;
                let mut v = 0;
                if rep && p < end {
                    v = r8(gaf.buf + p);
                    p += 1;
                }
                for _ in 0..cnt {
                    if x >= w {
                        break;
                    }
                    if !rep {
                        if p >= end {
                            break;
                        }
                        v = r8(gaf.buf + p);
                        p += 1;
                    }
                    put(fin, bx - ox + x, by - oy + y, v, tr);
                    x += 1;
                }
            }
            if p < rowend {
                p = rowend;
            }
        } else {
            while x < w {
                if p >= end {
                    return;
                }
                put(fin, bx - ox + x, by - oy + y, r8(gaf.buf + p), tr);
                p += 1;
                x += 1;
            }
        }
    }
}

unsafe fn put(fin: usize, x: i32, y: i32, v: u32, tr: u32) {
    let s = st();
    if v != tr && x >= 0 && y >= 0 && x < s.rw && y < s.rh {
        w8(fin + (y * s.rw + x) as usize, v);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The panel and the load's pictures.

/// The items the panel pass makes on `screen` for the minimap (4.E.13), in a frame with a view that held a radar event.
#[inline(never)]
pub unsafe fn panel_items() {
    let s = st();
    let gg = g();
    if s.ready == 0 || gg.view == 0 || (s.last_frame != gg.frame && !crate::ui::minimap_again()) {
        return;
    }
    display::Blit(cs(N_FIN), s.pos_x, s.pos_y);
    let (mw, mh) = crate::e::map_size();
    let r0 = s.rw * crate::e::scroll_x() / mw + s.pos_x;
    let r1 = s.rh * crate::e::scroll_y() / mh + s.pos_y;
    let r2 = s.rw * (crate::screen::vw() / 16 * 16).min(mw) / mw + r0 - 1;
    let r3 = s.rh * (crate::screen::vh() / 16 * 16).min(mh) / mh + r1 - 1;
    display::Outline(r0, r1, r2, r3, UI[14] as i32);
}

/// Called at the end of the frame's events (the load's frame: the pictures of 4.E.14 are made after its last radar event).
#[inline(never)]
pub unsafe fn after_events() {
    let s = st();
    if s.pending == 0 || s.ready == 0 {
        return;
    }
    s.pending = 0;
    pictured(N_MAP, s.base + O_MAP);
    // the loading screen's backdrop comes between the first and the other minimap items (frontend spec 4.A.6.2)
    crate::fe::load_backdrop();
    // the order of the two pictures (frontend spec 4.A.6.2, "The order of items 3 and 4": a fit to the stored sessions, a kit gap): the
    // final surface first when the session opened the frontend's options panel before the match, else the map's picture first
    if crate::fe::panel_opened() {
        pictured(N_FIN, s.base + O_FIN);
        pictured(N_PIC, s.base + O_PIC);
    } else {
        pictured(N_PIC, s.base + O_PIC);
        pictured(N_FIN, s.base + O_FIN);
    }
}

/// The picture of a surface's bounding rectangle of non-zero pixels, when it has any.
#[inline(never)]
unsafe fn pictured(name: &[u8], surf: usize) {
    let s = st();
    let (rw, rh) = (s.rw, s.rh);
    let (mut x0, mut y0, mut x1, mut y1) = (rw, rh, 0, 0);
    for i in 0..rh {
        for j in 0..rw {
            if r8(surf + (i * rw + j) as usize) != 0 {
                x0 = x0.min(j);
                x1 = x1.max(j + 1);
                y0 = y0.min(i);
                y1 = y1.max(i + 1);
            }
        }
    }
    if x1 > x0 {
        display::Target(cs(name));
        rect_item(name, surf, x0, y0, x1, y1);
    }
}
