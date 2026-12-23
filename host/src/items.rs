//! The 2D items of a display list.

use crate::formats::Picture;
use crate::raster::*;
use crate::stamps::Stamp;
use crate::tables::Tables;
use std::rc::Rc;

fn pair(s: &str) -> (i32, i32) {
    let mut it = s.splitn(2, ',');
    let x = it.next().map(pnum).unwrap_or(0);
    let y = it.next().map(pnum).unwrap_or(0);
    (x, y)
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum SK {
    Sprite,
    Opaque,
    Blend,
    Gray,
    Shadow,
    Lit(i32),
    Erase(i32),
}

impl SK {
    /// The kind of a sprite item, whose fourth field is `row`.
    fn of(kind: &str, row: i32) -> Option<SK> {
        Some(match kind {
            "sprite" => SK::Sprite,
            "sprite_opaque" => SK::Opaque,
            "sprite_blend" => SK::Blend,
            "sprite_gray" => SK::Gray,
            "sprite_shadow" => SK::Shadow,
            "sprite_lit" => SK::Lit(row),
            "sprite_erase" => SK::Erase(row),
            _ => return None,
        })
    }
}

impl Renderer {
    /// A picture for a name, the target pictures included (read as the item is drawn).
    pub fn picture_or_target(&mut self, raw: &str) -> Option<Rc<Picture>> {
        if let Some(tn) = raw.strip_prefix("target:") {
            let name = name_str(&decode_name(tn));
            let raw_name = tn.to_string();
            let t = self.targets.get(&raw_name).or_else(|| self.targets.get(&name))?;
            let (w, h) = t.ext?;
            if w <= 0 || h <= 0 || (w as i64) * (h as i64) > (1 << 24) {
                return None;
            }
            let mut pix = Vec::with_capacity((w * h) as usize);
            for y in 0..h {
                for x in 0..w {
                    pix.push(t.get(x, y));
                }
            }
            return Some(Rc::new(Picture { w, h, xo: 0, yo: 0, transparent: 255, pix, ..Default::default() }));
        }
        self.picture(raw)
    }

    pub fn item_with_cargo(&mut self, tk: &[&str], frame_tick: i32, cargos: &[Vec<&str>]) {
        if tk.len() < 6 {
            return;
        }
        let (x0, y0, x1, y1) = (pnum(tk[2]), pnum(tk[3]), pnum(tk[4]), pnum(tk[5]));
        let clip = Clip { l: x0, t: y0, r: x1.wrapping_sub(1), b: y1.wrapping_sub(1) };
        self.model_item(tk[1], &clip, &tk[6..], frame_tick, cargos);
    }

    pub fn item(&mut self, tk: &[&str]) {
        if self.pose.is_some() && self.posed_item(tk) {
            return;
        }
        if self.detail == 1 {
            return self.item_once(tk);
        }
        if self.gathered(tk) {
            return;
        }
        if !matches!(tk[0], "projectile" | "debris" | "shard") {
            self.settle();
        }
        if tk.get(1) != Some(&"screen") {
            return self.item_once(tk);
        }
        match tk[0] {
            // the whole view is drawn anew, on one plane until a model comes
            "terrain" | "clear" => {
                self.split &= tk[0] == "terrain" && !self.covers(tk);
                self.on_planes(|r| r.item_once(tk));
            }
            "projectile" | "debris" | "shard" => self.item_once(tk),
            _ => self.on_planes(|r| r.item_once(tk)),
        }
    }

    /// Gathers a sprite, when it can be.
    fn gathered(&mut self, tk: &[&str]) -> bool {
        // on one plane until a model comes
        if !self.gathers || tk.len() < 7 || tk[1] != "screen" || !(self.split || !self.stamps.is_empty()) || tk[6].starts_with("target:") {
            return false;
        }
        let n = |i: usize| tk.get(i).map_or(0, |s| pnum(s));
        let Some(sk) = SK::of(tk[0], n(9)) else { return false };
        let Some(p) = self.picture(tk[6]) else { return false };
        let clip = Clip { l: n(2), t: n(3), r: n(4).wrapping_sub(1), b: n(5).wrapping_sub(1) };
        self.stamp(Stamp::Sprite { clip, p, at: (n(7), n(8)), sk });
        true
    }

    /// Whether a `terrain` item draws over everything that was drawn at the full detail: that is always inside the view.
    fn covers(&mut self, tk: &[&str]) -> bool {
        let n = |i: usize| tk.get(i).map_or(0, |s| pnum(s));
        self.view.is_none_or(|v| n(2) <= v.l && n(3) <= v.t && n(4) > v.r && n(5) > v.b)
    }

    fn item_once(&mut self, tk: &[&str]) {
        let kind = tk[0];
        if tk.len() < 6 {
            return;
        }
        let tname = tk[1];
        let (x0, y0, x1, y1) = (pnum(tk[2]), pnum(tk[3]), pnum(tk[4]), pnum(tk[5]));
        let clip = Clip { l: x0, t: y0, r: x1.wrapping_sub(1), b: y1.wrapping_sub(1) };
        let (tw, th) = self.targets.get(tname).map(|t| (t.w, t.h)).unwrap_or((640, 480));
        let pclip = Clip { l: clip.l.max(0), t: clip.t.max(0), r: clip.r.min(tw - 1), b: clip.b.min(th - 1) };
        let f = &tk[6..];
        let arg = |i: usize| -> i32 { f.get(i).map(|s| pnum(s)).unwrap_or(0) };
        match kind {
            "clear" => {
                let c = arg(0) as u8;
                let t = self.target_mut(tname);
                for p in t.pix.iter_mut() {
                    *p = c;
                }
            }
            "fill" => {
                let c = arg(0) as u8;
                let t = self.target_mut(tname);
                let (xa, xb) = (x0.max(0), x1.min(t.w));
                for y in y0.max(0)..y1.min(t.h) {
                    if xa < xb {
                        t.pix[(y * t.w + xa) as usize..(y * t.w + xb) as usize].fill(c);
                    }
                }
            }
            "pixel" => {
                let (x, y, c) = (arg(0), arg(1), arg(2) as u8);
                if x >= x0 && x < x1 && y >= y0 && y < y1 {
                    self.target_mut(tname).set(x, y, c);
                }
            }
            "gray" => {
                let tab = self.tab.clone();
                let g = &tab.gray;
                let t = self.target_mut(tname);
                let (xa, xb) = (x0.max(0), x1.min(t.w));
                for y in y0.max(0)..y1.min(t.h) {
                    if xa < xb {
                        for p in &mut t.pix[(y * t.w + xa) as usize..(y * t.w + xb) as usize] {
                            *p = g[*p as usize];
                        }
                    }
                }
            }
            "fade" => {
                let level = arg(0);
                let tab = self.tab.clone();
                let (table, row) = if level < 0 { (&tab.shade[..], level.max(-32) + 32) } else { (&tab.light[..], level.min(31)) };
                let t = self.target_mut(tname);
                for y in y0.max(0)..y1.min(t.h) {
                    for x in x0.max(0)..x1.min(t.w) {
                        let i = (y * t.w + x) as usize;
                        let c = t.pix[i] as i32;
                        let idx = if c >= 128 { row * 256 + c - 256 } else { row * 256 + c };
                        if idx >= 0 && (idx as usize) < table.len() {
                            t.pix[i] = table[idx as usize];
                        }
                    }
                }
            }
            "dither" => {
                let phase = arg(0);
                let r = x1.wrapping_sub(1);
                let last = match r & 3 {
                    1 => r.wrapping_add(2),
                    2 => r.wrapping_add(1),
                    _ => r,
                };
                let t = self.target_mut(tname);
                let (tw, th) = (t.w, t.h);
                // an area reaching past the right edge shows only the columns up to the edge (no wrap)
                let last = if x1 > tw { last.min(tw - 1) } else { last };
                for y in y0.max(0)..y1.min(th) {
                    let room = (tw as i64 * th as i64 - y as i64 * tw as i64 - 1).min(last as i64);
                    for x in x0.max(0) as i64..=room {
                        let x = x as i32;
                        // a pixel X >= W of row y is the pixel X - W of row y + 1 (Q1.4); dropped on the last row
                        let i = y as i64 * tw as i64 + x as i64;
                        if (x.wrapping_add(y).wrapping_add(phase)) & 1 == 0 && i < tw as i64 * th as i64 {
                            t.pix[i as usize] = 0;
                        }
                    }
                }
            }
            "outline" | "outline_lit" => {
                let (rx0, ry0, rx1, ry1) = (arg(0), arg(1), arg(2), arg(3));
                let a4 = arg(4);
                let tabr = self.tab.clone();
                let light = &tabr.light;
                let t = self.target_mut(tname);
                let lines = [(rx0, ry0, rx1, ry0), (rx1, ry0, rx1, ry1), (rx0, ry1, rx1, ry1), (rx0, ry0, rx0, ry1)];
                for &(ax, ay, bx, by) in &lines {
                    if kind == "outline" {
                        draw_line(t, &clip, ax, ay, bx, by, |t, x, y| t.set(x, y, a4 as u8));
                    } else {
                        let row = (a4 as usize) & 31;
                        draw_line(t, &clip, ax, ay, bx, by, |t, x, y| {
                            if x >= 0 && y >= 0 && x < t.w && y < t.h {
                                let i = (y * t.w + x) as usize;
                                t.pix[i] = light[row * 256 + t.pix[i] as usize];
                            }
                        });
                    }
                }
            }
            "line" => {
                let (ax, ay, bx, by, c) = (arg(0), arg(1), arg(2), arg(3), arg(4) as u8);
                let t = self.target_mut(tname);
                draw_line(t, &clip, ax, ay, bx, by, |t, x, y| t.set(x, y, c));
            }
            "circle" => {
                let (cx, cy, rad, c) = (arg(0), arg(1), arg(2), arg(3) as u8);
                let st = self.sin_t.clone();
                let t = self.target_mut(tname);
                let (mut px, mut py) = (cx.wrapping_add(rad), cy);
                for k in 1..=32 {
                    let ang = k * 2048;
                    let nx = circ_cos(&st, ang, rad).wrapping_add(cx);
                    let ny = circ_sin(&st, ang, rad).wrapping_add(cy);
                    draw_line(t, &clip, px, py, nx, ny, |t, x, y| t.set(x, y, c));
                    px = nx;
                    py = ny;
                }
            }
            "circle_dashed" => {
                let (cx, cy, rad, c, dashes, start) = (arg(0), arg(1), arg(2), arg(3) as u8, arg(4), arg(5));
                if dashes < 1 {
                    return;
                }
                let st = self.sin_t.clone();
                let t = self.target_mut(tname);
                let step = 65536 / dashes;
                let mut ang = step;
                let mut i = start;
                let (mut px, mut py) = (cx.wrapping_add(rad), cy);
                while ang <= 65536 {
                    let nx = circ_cos(&st, ang, rad).wrapping_add(cx);
                    let ny = circ_sin(&st, ang, rad).wrapping_add(cy);
                    if i & 1 != 0 {
                        draw_line(t, &clip, px, py, nx, ny, |t, x, y| t.set(x, y, c));
                    }
                    px = nx;
                    py = ny;
                    i = i.wrapping_add(1);
                    ang += step;
                    if step <= 0 {
                        break;
                    }
                }
            }
            "polygon" => {
                let c = arg(0) as u8;
                let v: Vec<EV> = f[1.min(f.len())..]
                    .iter()
                    .map(|s| {
                        let (x, y) = pair(s);
                        EV { x, y, a: [0; 4] }
                    })
                    .collect();
                // spec "polygon" step 2: the extent test is against the item's own area, before any clamp to the plane
                let (mut pxmin, mut pxmax) = (i32::MAX, i32::MIN);
                let (mut pymin, mut pymax) = (i32::MAX, i32::MIN);
                for p in &v {
                    pxmin = pxmin.min(p.x);
                    pxmax = pxmax.max(p.x);
                    pymin = pymin.min(p.y);
                    pymax = pymax.max(p.y);
                }
                if v.len() < 2 || pxmax < clip.l || pxmin > clip.r || pymax < clip.t || pymin > clip.b {
                    return;
                }
                let t = self.target_mut(tname);
                // the walk is clamped to the plane (columns past it are not in the frame); only bounds the work
                let aclip = Clip { l: clip.l.max(0), t: clip.t.max(0), r: clip.r.min(tw), b: clip.b.min(th) };
                // the rows are cut by the item's area (the records of a turning side are counted from there)
                let rows = clip.b.wrapping_sub(clip.t);
                let rc = if (0..=1 << 16).contains(&rows) { &clip } else { &aclip };
                fill_spans_x(&v, rc, aclip.l, aclip.r, |x, y, _| t.set(x, y, c));
            }
            "blit" => {
                let src = f.get(0).copied().unwrap_or("");
                let (bx, by) = (arg(1), arg(2));
                self.with_target(tname, |this, mut t| {
                if src == tname {
                    let spix = t.pix.clone();
                    let (sw, sh) = (t.w, t.h);
                    blit_copy(&mut t, (x0, y0, x1, y1), &spix, sw, sh, bx, by);
                } else if let Some(s) = this.targets.get(src) {
                    blit_copy(&mut t, (x0, y0, x1, y1), &s.pix, s.w, s.h, bx, by);
                } else {
                    let z = vec![0u8; 640 * 480];
                    blit_copy(&mut t, (x0, y0, x1, y1), &z, 640, 480, bx, by);
                }
                });
            }
            "copy" => {
                let src = f.get(0).copied().unwrap_or("");
                let (sx0, sy0, sx1, sy1, dx, dy) = (arg(1), arg(2), arg(3), arg(4), arg(5), arg(6));
                let (sw, sh, spix): (i32, i32, Vec<u8>) = match self.targets.get(src) {
                    Some(s) => (s.w, s.h, s.pix.clone()),
                    None => (640, 480, vec![0u8; 640 * 480]),
                };
                let t = self.target_mut(tname);
                let (sx1, sy1) = (sx1 as i64, sy1 as i64);
                let (sx0, sy0, dx, dy) = (sx0 as i64, sy0 as i64, dx as i64, dy as i64);
                let (ilo, ihi) = ((x0 as i64 - dx).max(0).max(-dx), (sx1 - sx0).min(x1 as i64 - 1 - dx).min(t.w as i64 - 1 - dx));
                let (jlo, jhi) = ((y0 as i64 - dy).max(0).max(-dy), (sy1 - sy0).min(y1 as i64 - 1 - dy).min(t.h as i64 - 1 - dy));
                for j in jlo..=jhi {
                    for i in ilo..=ihi {
                        let (sx, sy) = (sx0 + i, sy0 + j);
                        let v = if sx >= 0 && sy >= 0 && sx < sw as i64 && sy < sh as i64 { spix[(sy * sw as i64 + sx) as usize] } else { 0 };
                        t.set((dx + i) as i32, (dy + j) as i32, v);
                    }
                }
            }
            "pixels" => {
                let name = f.get(0).copied().unwrap_or("");
                let w = x1.wrapping_sub(x0);
                let h = y1.wrapping_sub(y0);
                let pic = self.pics.get(name).cloned();
                if let Some(p) = pic {
                    let t = self.target_mut(tname);
                    let (tw, th) = (t.w as i64, t.h as i64);
                    let (w, h) = (w as i64, h as i64);
                    let (ilo, jlo) = ((-(x0 as i64)).max(0), (-(y0 as i64)).max(0));
                    for j in jlo..h.min(th - y0 as i64) {
                        for i in ilo..w.min(tw - x0 as i64) {
                            if let Some(&v) = p.pix.get((j * w + i) as usize) {
                                t.set((x0 as i64 + i) as i32, (y0 as i64 + j) as i32, v);
                            }
                        }
                    }
                    if x0 == 0 && y0 == 0 {
                        t.ext = Some((w as i32, h as i32));
                    }
                }
            }
            "sprite" | "sprite_opaque" | "sprite_blend" | "sprite_gray" | "sprite_shadow" | "sprite_lit" | "sprite_erase" => {
                let pname = f.get(0).copied().unwrap_or("");
                let (x, y) = (arg(1), arg(2));
                let Some(sk) = SK::of(kind, arg(3)) else { return };
                match self.picture_or_target(pname) {
                    Some(p) => self.draw_sprite(tname, &clip, &p, x, y, sk),
                    None => {
                        if self.fake.is_some() {
                            self.fake_fill(tname, x0, y0, x1, y1);
                        }
                    }
                }
            }
            "quad" => self.quad(tname, &pclip, f, (x0, y0, x1, y1)),
            "text" => self.text(tname, f, (x0, y0, x1, y1)),
            "terrain" => self.terrain(tname, (x0, y0, x1, y1), f),
            "projectile" | "debris" | "shard" => self.fly_item(kind, tname, &clip, f),
            _ => {}
        }
    }

    fn draw_sprite(&mut self, tname: &str, clip: &Clip, p: &Picture, x: i32, y: i32, sk: SK) {
        let tab = self.tab.clone();
        sprite_on(self.target_mut(tname), &tab, clip, p, x, y, sk);
    }

    fn quad(&mut self, tname: &str, clip: &Clip, f: &[&str], area: (i32, i32, i32, i32)) {
        if f.len() < 6 {
            return;
        }
        let pic = match self.picture_or_target(f[0]) {
            Some(p) => p,
            None => {
                self.fake_fill(tname, area.0, area.1, area.2, area.3);
                return;
            }
        };
        let d: Vec<(i32, i32)> = (1..5).map(|i| pair(f[i])).collect();
        let w = pic.w;
        let s: Vec<(i32, i32)> = if f[5] == "-" {
            vec![(0, 0), (w - 1, 0), (w - 1, pic.h - 1), (0, pic.h - 1)]
        } else {
            let n: Vec<i32> = f[5].split(',').map(pnum).collect();
            if n.len() < 8 {
                return;
            }
            (0..4).map(|i| (n[2 * i], n[2 * i + 1])).collect()
        };
        let v: Vec<EV> = (0..4).map(|i| EV { x: d[i].0, y: d[i].1, a: [s[i].0, s[i].1, 0, 0] }).collect();
        let t = self.target_mut(tname);
        fill_spans(&v, clip, |x, y, a| {
            let off = quad_offset(w, a[0], a[1]);
            if off >= 0 {
                if let Some(&b) = pic.pix.get(off as usize) {
                    t.set(x, y, b);
                }
            }
        });
    }

    fn text(&mut self, tname: &str, f: &[&str], area: (i32, i32, i32, i32)) {
        if f.len() < 7 {
            return;
        }
        let fname = name_str(&decode_name(f[0]));
        let (fore, back, key) = (pnum(f[1]) as u8, pnum(f[2]) as u8, pnum(f[3]) as u8);
        let (x, y) = (pnum(f[4]), pnum(f[5]));
        let raw = if f[6] == "-" { Vec::new() } else { decode_name(f[6]) };
        let font = match self.font(&fname) {
            Some(fo) => fo,
            None => {
                self.fake_fill(tname, area.0, area.1, area.2, area.3);
                return;
            }
        };
        let end = raw.iter().position(|&c| c == 0 || c == 10).unwrap_or(raw.len());
        let s = &raw[..end];
        let h = font.height;
        let t = self.target_mut(tname);
        let mut pen = x;
        for &c in s {
            if let Some((w, base)) = font.glyph(c) {
                for row in 0..h {
                    let ty = y - font.rise + row;
                    if ty < 0 {
                        continue;
                    }
                    for col in 0..w {
                        let bit = font.bit(base, (row * w + col) as usize);
                        let colr = if bit { fore } else { back };
                        if colr != key {
                            t.set(pen + col, ty, colr);
                        }
                    }
                }
                pen += w;
            }
        }
    }

    fn terrain(&mut self, tname: &str, area: (i32, i32, i32, i32), f: &[&str]) {
        if f.len() < 3 {
            return;
        }
        let name = name_str(&decode_name(f[0]));
        let (sx, sy) = (pnum(f[1]), pnum(f[2]));
        self.cur_map = Some(name.clone());
        self.scroll = (sx, sy);
        if tname == "screen" {
            self.view = Some(Clip { l: area.0, t: area.1, r: area.2.wrapping_sub(1), b: area.3.wrapping_sub(1) });
        }
        let map = match self.map(&name) {
            Some(m) => m,
            None => {
                self.fake_fill(tname, area.0, area.1, area.2, area.3);
                return;
            }
        };
        let (vx, vy) = (128, 32);
        let t = self.target_mut(tname);
        let (xa, xb) = (area.0.max(0), area.2.min(t.w));
        // the map's columns of a row's pixels take no wrap: a run of a tile's row is one copy
        let unwrapped = (sx as i64 + xa as i64 - vx as i64) >= i32::MIN as i64 && (sx as i64 + xb as i64 - 1 - vx as i64) <= i32::MAX as i64;
        for y in area.1.max(0)..area.3.min(t.h) {
            let my = sy.wrapping_add(y).wrapping_sub(vy);
            if my < 0 || xa >= xb {
                continue;
            }
            let (from, to) = ((y * t.w + xa) as usize, (y * t.w + xb) as usize);
            if !unwrapped || to > t.pix.len() {
                terrain_cells(&map, t, y, xa, xb, sx.wrapping_sub(vx), my);
                continue;
            }
            let row = &mut t.pix[from..to];
            let (trow, r) = (my / 32, (my % 32) as usize);
            // the first column on the map
            let mut x = (vx as i64 - sx as i64).max(xa as i64).min(xb as i64) as i32;
            while x < xb {
                let mx = sx.wrapping_add(x).wrapping_sub(vx);
                let c = (mx % 32) as usize;
                let n = (32 - c).min((xb - x) as usize);
                let at = (x - xa) as usize;
                map.tile_row(map.tile_at(mx / 32, trow), r, c, &mut row[at..at + n]);
                x += n as i32;
            }
        }
    }
}

/// A row of `terrain` a pixel at a time (`sx` with the view's left edge taken off).
fn terrain_cells(map: &crate::formats::Tnt, t: &mut Target, y: i32, xa: i32, xb: i32, sx: i32, my: i32) {
    for x in xa..xb {
        let mx = sx.wrapping_add(x);
        if mx < 0 {
            continue;
        }
        let tile = map.tile_at(mx / 32, my / 32);
        t.pix[(y * t.w + x) as usize] = map.tile_pixel(tile, (my % 32) as usize, (mx % 32) as usize);
    }
}

pub fn quad_offset(w: i32, u: i32, v: i32) -> i64 {
    match w {
        128 | 64 | 32 | 16 => {
            let (ur, vr) = (u as u32, v as u32);
            let m = 65536 / w as u32;
            (((w as u32).wrapping_mul((vr / 65536) % m).wrapping_add(ur / 65536)) % 65536) as i64
        }
        8 => ((u >> 16).wrapping_add((v >> 13) & !7)) as i64,
        _ => ((u >> 16).wrapping_add((v >> 16).wrapping_mul(w))) as i64,
    }
}

fn blit_copy(t: &mut Target, a: (i32, i32, i32, i32), spix: &[u8], sw: i32, sh: i32, bx: i32, by: i32) {
    let (xa, xb) = (a.0.max(0), a.2.min(t.w));
    // a row at a time when the source columns take no wrap and the source holds all its pixels
    let plain = xa >= xb
        || ((xa as i64 - bx as i64) >= i32::MIN as i64 && (xb as i64 - 1 - bx as i64) <= i32::MAX as i64 && sw >= 0 && sh >= 0 && spix.len() as i64 >= sw as i64 * sh as i64);
    if plain && t.pix.len() as i64 >= t.w as i64 * t.h as i64 {
        for y in a.1.max(0)..a.3.min(t.h) {
            if xa >= xb {
                break;
            }
            let row = &mut t.pix[(y * t.w + xa) as usize..(y * t.w + xb) as usize];
            let sy = y.wrapping_sub(by);
            if sy < 0 || sy >= sh {
                row.fill(0);
                continue;
            }
            // the columns x - bx in 0..sw are copied, the others are 0
            let (sx0, sx1) = (xa as i64 - bx as i64, xb as i64 - bx as i64);
            let (c0, c1) = (sx0.max(0).min(sw as i64), sx1.max(0).min(sw as i64));
            let (lead, mid) = ((c0 - sx0).max(0) as usize, (c1 - c0).max(0) as usize);
            let len = row.len();
            row[..lead.min(len)].fill(0);
            if mid > 0 {
                let from = (sy as i64 * sw as i64 + c0) as usize;
                row[lead..lead + mid].copy_from_slice(&spix[from..from + mid]);
            }
            row[(lead + mid).min(len)..].fill(0);
        }
        return;
    }
    for y in a.1.max(0)..a.3.min(t.h) {
        for x in a.0.max(0)..a.2.min(t.w) {
            let (sx, sy) = (x - bx, y - by);
            let v = if sx >= 0 && sy >= 0 && sx < sw && sy < sh { spix[(sy * sw + sx) as usize] } else { 0 };
            t.pix[(y * t.w + x) as usize] = v;
        }
    }
}

/// Draws a picture on a target.
pub(crate) fn sprite_on(t: &mut Target, tab: &Tables, clip: &Clip, p: &Picture, x: i32, y: i32, sk: SK) {
    let (blend, gray, light) = (&tab.blend, &tab.gray, &tab.light);
    let layers: &[Picture] = if p.layers.is_empty() { std::slice::from_ref(p) } else { &p.layers };
    let layered = !p.layers.is_empty();
    match sk {
        SK::Sprite => {
            for l in layers {
                if layered && l.blend != 0 {
                    draw_cells(t, clip, l, x, y, |d, s| *d = blend[s as usize * 256 + *d as usize]);
                } else {
                    copy_cells(t, clip, l, x, y);
                }
            }
        }
        SK::Opaque => {
            if !layered && p.compressed == 0 {
                let ox = x.wrapping_sub(p.xo);
                let oy = y.wrapping_sub(p.yo);
                for ty in clip.t.max(oy).max(0)..(clip.b.wrapping_add(1)).min(oy.wrapping_add(p.h)).min(t.h) {
                    for tx in clip.l.max(ox).max(0)..(clip.r.wrapping_add(1)).min(ox.wrapping_add(p.w)).min(t.w) {
                        t.pix[(ty * t.w + tx) as usize] = p.pix[((ty - oy) * p.w + (tx - ox)) as usize];
                    }
                }
            } else {
                for l in layers {
                    if layered && l.blend != 0 {
                        draw_cells(t, clip, l, x, y, |d, s| *d = blend[s as usize * 256 + *d as usize]);
                    } else {
                        copy_cells(t, clip, l, x, y);
                    }
                }
            }
        }
        SK::Blend => {
            for l in layers {
                draw_cells(t, clip, l, x, y, |d, s| *d = blend[s as usize * 256 + *d as usize]);
            }
        }
        SK::Gray => {
            if p.compressed == 0 {
                for l in layers {
                    if layered && l.compressed != 0 {
                        continue;
                    }
                    draw_cells(t, clip, l, x, y, |d, _| *d = gray[*d as usize]);
                }
            }
        }
        SK::Shadow => {
            for l in layers {
                draw_cells(t, clip, l, x, y, |d, s| {
                    let row = s as i32 - 79;
                    if row >= 0 && row < 32 {
                        *d = light[row as usize * 256 + *d as usize];
                    }
                });
            }
        }
        SK::Lit(row) => {
            if layered {
                for l in layers {
                    draw_cells(t, clip, l, x, y, |d, s| *d = blend[s as usize * 256 + *d as usize]);
                }
            } else if p.compressed != 0 {
                let row = (row & 31) as usize;
                draw_cells(t, clip, p, x, y, |d, s| *d = light[row * 256 + s as usize]);
            } else {
                // uncompressed: the key is the row, the light table is read at 256*s + d
                let ox = x.wrapping_sub(p.xo);
                let oy = y.wrapping_sub(p.yo);
                for ty in clip.t.max(oy).max(0)..(clip.b.wrapping_add(1)).min(oy.wrapping_add(p.h)).min(t.h) {
                    for tx in clip.l.max(ox).max(0)..(clip.r.wrapping_add(1)).min(ox.wrapping_add(p.w)).min(t.w) {
                        let s = p.pix[((ty - oy) * p.w + (tx - ox)) as usize];
                        if s as i32 != row {
                            let di = (ty * t.w + tx) as usize;
                            let idx = s as usize * 256 + t.pix[di] as usize;
                            if idx < light.len() {
                                t.pix[di] = light[idx];
                            }
                        }
                    }
                }
            }
        }
        SK::Erase(parity) => {
            if p.compressed == 0 {
                for l in layers {
                    if layered && l.compressed != 0 {
                        continue;
                    }
                    let ox = x.wrapping_sub(l.xo);
                    let oy = y.wrapping_sub(l.yo);
                    let (cl, ct, cr, cb) = (clip.l, clip.t, clip.r, clip.b);
                    for ty in ct.max(oy).max(0)..(cb.wrapping_add(1)).min(oy.wrapping_add(l.h)).min(t.h) {
                        for tx in cl.max(ox).max(0)..(cr.wrapping_add(1)).min(ox.wrapping_add(l.w)).min(t.w) {
                            let i = ((ty - oy) * l.w + (tx - ox)) as usize;
                            if l.present(i) && ((tx + ty) & 1) == (parity & 1) {
                                t.pix[(ty * t.w + tx) as usize] = 0;
                            }
                        }
                    }
                }
            }
        }
    }
}
