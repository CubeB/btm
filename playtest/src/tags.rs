//! What each pixel of a frame is, for the effects pass (`host_window::fx::FxFrame::mask`): whether it is still the terrain's own,
//! whether it gives light, and how much of an effect it takes. Made while the frame's operations are drawn, and only for a frame
//! that has effects.
//!
//! The rasteriser writes no tags: what was drawn is found by comparing the picture before and after. So a pixel drawn in the very
//! colour that was there counts as not drawn. For a unit over water that is a stray pixel of water, which the pass leaves out when
//! most of its neighbours are the unit's; for a shot it is a pixel that adds no light; a unit over a shot in the shot's colour is
//! taken for the shot. The fog of war and the solid areas of the interface are tagged by where they are drawn, not by their colours:
//! gray ground stays gray under the fog.
//!
//! At a finer detail (`Renderer::set_detail`) the screen is several planes of the frame's size, one for each sub-pixel, and so are the tags:
//! `finish` puts them together.
use btm_raster::raster::{decode_name, draw_cells, draw_line, name_str, pnum, Clip, Renderer, Target};
use btm_raster::surface::Surface;
use engine_core::play::fx::{self, Fx, FxGround};
use host_window::fx::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::thread::JoinHandle;

/// Compared areas may hold this many times the view's pixels in a frame; an item past it gives no light.
const MOST: usize = 8;
/// How far from its place a flying piece is looked for at most: its item's area is the whole view.
const PIECE: i32 = 80;

const OF_BEAM: u8 = 2;
const OF_BLAST: u8 = 4;

/// The rows of `Light` that the lights of explosions add up to at a pixel: up to the first the ground shows, from the second it is white.
const FAINT: u8 = 24;
const WHITE: u8 = 60;

type Area = [usize; 4];

#[derive(PartialEq, Clone, Copy)]
enum Stage {
    World,
    /// What the scripts draw under the fog.
    Layer,
    Fog,
    Interface,
    /// The scripts' panels, which a moved view leaves where they are.
    Screen,
}

/// The planes, kept from frame to frame.
#[derive(Default)]
pub struct Tagger {
    /// The terrain, and later the world with its fog.
    kept: Vec<Vec<u8>>,
    /// The colour of a pixel that gives light, as it was drawn; `lit` holds 1 for it, and `OF_BEAM` too for a line's
    /// or `OF_BLAST` for a picture's.
    hue: Vec<Vec<u8>>,
    lit: Vec<Vec<u8>>,
    before: Vec<u8>,
    /// The rows of the lights of explosions, added up for each pixel of the frame.
    flash: Vec<u8>,
    /// `grain` for each pixel of the planes, with their size: worked out once.
    grain: ((usize, usize), Vec<Vec<u8>>),
    /// The masks of the last frame, with its view: all of them outside of that is 0.
    masks: (Vec<Target>, Area),
    ground: Option<(Arc<FxGround>, Arc<Ground>)>,
    /// How far from its place each piece of a model that has flown reaches on the screen, however it is turned.
    long: HashMap<String, i32>,
}

/// The mean colour of each block of the map that is shown (`Ground::art`).
fn art(r: &mut Renderer) -> Option<Vec<[u8; 3]>> {
    let map = r.map(&r.cur_map.clone()?)?;
    let (w, h) = (map.grid_w().max(0) as usize, map.grid_h().max(0) as usize);
    const N: usize = 32 / ART;
    let mut tiles: HashMap<i32, [[u8; 3]; N * N]> = HashMap::new();
    let mut out = vec![[0; 3]; w * N * h * N];
    let mut row = [0u8; 32];
    for i in 0..w * h {
        let tile = map.tile_at((i % w) as i32, (i / w) as i32);
        let means = tiles.entry(tile).or_insert_with(|| {
            let mut sum = [[0u32; 3]; N * N];
            for y in 0..32 {
                map.tile_row(tile, y, 0, &mut row);
                for (x, &p) in row.iter().enumerate() {
                    let c = r.tab.pal.get(p as usize * 4..p as usize * 4 + 3).unwrap_or(&[0; 3]);
                    (0..3).for_each(|k| sum[y / ART * N + x / ART][k] += c[k] as u32);
                }
            }
            sum.map(|s| s.map(|v| (v / (ART * ART) as u32) as u8))
        });
        for (k, c) in means.iter().enumerate() {
            out[(i / w * N + k / N) * w * N + i % w * N + k % N] = *c;
        }
    }
    Some(out)
}

impl Tagger {
    /// `spec` is the item's: a model and its piece.
    fn long(&mut self, spec: &str, r: &mut Renderer) -> i32 {
        if let Some(l) = self.long.get(spec) {
            return *l;
        }
        let of = |r: &mut Renderer| {
            let (model, piece) = spec.rsplit_once(':')?;
            let name = |s: &str| name_str(&decode_name(s));
            let m = r.model(&name(model).to_ascii_lowercase())?;
            let p = &m.pieces[m.find(&name(piece))?];
            // a row of the screen is as much as two of height
            let far = p.verts.iter().map(|v| v.iter().map(|c| (*c as f64 / 65536.0).powi(2)).sum::<f64>().sqrt()).fold(0.0, f64::max);
            Some((far * 1.1181) as i32 + 3)
        };
        let long = of(r).unwrap_or(PIECE).min(PIECE);
        self.long.insert(spec.to_string(), long);
        long
    }
}

pub struct Tags<'a> {
    of: &'a mut Tagger,
    fx: &'a Fx,
    size: (usize, usize),
    /// The picture's pixels to one of the frame's, each way; there are its square of each kind of plane.
    detail: usize,
    view: Area,
    stage: Stage,
    /// The place in `fx.emissive`.
    range: usize,
    /// The item is of a feature that blows up: it hides pieces as an explosion does, but is no light.
    burst: bool,
    spent: usize,
    has_ground: bool,
    has_light: bool,
    /// Where the lights of explosions are.
    flash: Option<Area>,
    /// The frame before the panels were drawn, of a view that is moved.
    under: Option<Vec<u8>>,
    /// In the pass's form; none while the view has no place on the frame.
    masks: Vec<Target>,
    /// The models' shapes under way, with the surface they are made of.
    shape: Option<JoinHandle<(Surface, Option<Shape>)>>,
}

fn rows(size: (usize, usize), a: Area) -> impl Iterator<Item = std::ops::Range<usize>> {
    (a[1]..a[3]).map(move |y| y * size.0 + a[0]..y * size.0 + a[2])
}

fn screen(r: &Renderer) -> &Target {
    &r.targets["screen"]
}

/// The planes of a screen as one picture.
fn together(planes: &[Target], (w, h): (usize, usize), k: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * k * k];
    if k == 2 {
        for (y, rows) in out.chunks_exact_mut(w * 4).enumerate() {
            for (row, of) in rows.chunks_exact_mut(w * 2).zip(planes.chunks_exact(2)) {
                let line = |i: usize| &of[i].pix[y * w..][..w];
                for ((o, a), b) in row.as_chunks_mut::<2>().0.iter_mut().zip(line(0)).zip(line(1)) {
                    *o = [*a, *b];
                }
            }
        }
        return out;
    }
    for (y, row) in out.chunks_exact_mut(w * k).enumerate() {
        for (i, p) in planes[y % k * k..][..k].iter().enumerate() {
            for (o, v) in row.iter_mut().skip(i).step_by(k).zip(&p.pix[y / k * w..][..w]) {
                *o = *v;
            }
        }
    }
    out
}

/// The screen at its full detail.
pub fn picture(r: &Renderer) -> Vec<u8> {
    if r.detail() > 1 { r.fine_frame().2 } else { screen(r).pix.clone() }
}

impl<'a> Tags<'a> {
    pub fn new(of: &'a mut Tagger, fx: &'a Fx) -> Tags<'a> {
        Tags { of, fx, size: (0, 0), detail: 1, view: [0; 4], stage: Stage::World, range: 0, burst: false, spent: 0, has_ground: false, has_light: false, flash: None, under: None, masks: Vec::new(), shape: None }
    }

    /// Whether operation `i` is one to look at: most of the world's are not.
    pub fn wants(&self, i: usize) -> bool {
        i >= self.fx.world_end || self.fx.bursts.binary_search(&i).is_ok() || self.fx.emissive.get(self.range).is_some_and(|e| e.start <= i)
    }

    /// Before operation `i` is drawn (or after the last one).
    pub fn reach(&mut self, i: usize, r: &Renderer) {
        if i == self.fx.terrain_end {
            self.start(r);
        }
        if i == self.fx.world_end {
            self.end_world(r);
        }
        if i == self.fx.fog_start && self.stage == Stage::Layer {
            self.settle(r);
            self.stage = Stage::Fog;
        }
    }

    /// When the world is drawn no model is to come: its shapes are made while what is over it is drawn, as they take as long. The
    /// renderer has its surface again after `finish`.
    pub fn shapes(&mut self, i: usize, r: &mut Renderer) {
        let fine = (self.size.0 * self.detail, self.size.1 * self.detail);
        if i != self.fx.world_end || self.stage == Stage::World || !r.surface.as_ref().is_some_and(|u| (u.w as usize, u.h as usize) == fine) {
            return;
        }
        let (view, k, camera, ground) = (self.view, self.detail, self.fx.camera, self.ground(r));
        self.shape = r.surface.take().map(|u| {
            std::thread::spawn(move || {
                let shape = Shape::of(view, k, camera, fine.0, &u.normals, &u.heights, &ground);
                (u, shape)
            })
        });
    }

    fn ground(&mut self, r: &mut Renderer) -> Arc<Ground> {
        let g = &self.fx.ground;
        match &self.of.ground {
            Some((of, ours)) if Arc::ptr_eq(of, g) => ours.clone(),
            _ => {
                let ours = Arc::new(Ground { width: g.width, depth: g.depth, sea: g.sea, heights: g.heights.clone(), art: art(r).unwrap_or_default() });
                self.of.ground = Some((g.clone(), ours.clone()));
                ours
            }
        }
    }

    fn start(&mut self, r: &Renderer) {
        let s = screen(r);
        let n = (s.w * s.h) as usize;
        self.size = (s.w as usize, s.h as usize);
        let v = self.fx.view;
        self.view = [v[0].clamp(0, s.w), v[1].clamp(0, s.h), v[2].clamp(0, s.w), v[3].clamp(0, s.h)].map(|v| v as usize);
        if self.view[0] >= self.view[2] || self.view[1] >= self.view[3] {
            return;
        }
        self.detail = r.detail().max(1) as usize;
        let planes = self.detail * self.detail;
        let (last, view) = std::mem::take(&mut self.of.masks);
        self.masks = if view == self.view && last.len() == planes && last.iter().all(|m| (m.w, m.h) == (s.w, s.h) && m.pix.len() == n) {
            // all of the view is written at the world's end
            last
        } else {
            (0..planes).map(|_| Target::new(s.w, s.h)).collect()
        };
        self.of.kept.resize_with(planes, Vec::new);
        self.of.kept.iter_mut().for_each(|k| k.resize(n, 0));
        self.keep(r);
        self.has_ground = true;
        if self.of.grain.0 != self.size || self.of.grain.1.len() != planes {
            let (w, k) = (self.size.0, self.detail);
            let plane = |i: usize| {
                let mut g = vec![0u8; n];
                for (y, row) in g.chunks_exact_mut(w).enumerate() {
                    row.iter_mut().enumerate().for_each(|(x, g)| *g = grain(x * k + i % k, y * k + i / k));
                }
                g
            };
            self.of.grain = (self.size, (0..planes).map(plane).collect());
        }
        if !self.fx.emissive.is_empty() || !self.fx.bursts.is_empty() {
            self.of.hue.resize_with(planes, Vec::new);
            self.of.hue.iter_mut().for_each(|h| h.resize(n, 0));
            self.of.lit.resize_with(planes, Vec::new);
            for l in &mut self.of.lit {
                l.clear();
                l.resize(n, 0);
            }
        }
    }

    fn keep(&mut self, r: &Renderer) {
        for (kept, s) in self.of.kept.iter_mut().zip(r.screen_planes()) {
            for row in rows(self.size, self.view) {
                kept[row.clone()].copy_from_slice(&s.pix[row]);
            }
        }
    }

    /// The part of an area in the view; none when it is empty.
    fn within(&self, [x0, y0, x1, y1]: [i32; 4]) -> Option<Area> {
        let v = self.view.map(|v| v as i32);
        let a = [x0.max(v[0]), y0.max(v[1]), x1.min(v[2]), y1.min(v[3])];
        (a[0] < a[2] && a[1] < a[3]).then(|| a.map(|v| v as usize))
    }

    /// Whether operation `i` gives light, and where it can draw. Its item is drawn between this and `lit`.
    pub fn light(&mut self, i: usize, tk: &[&str], r: &mut Renderer) -> Option<Area> {
        while self.fx.emissive.get(self.range).is_some_and(|e| e.end <= i) {
            self.range += 1;
        }
        self.burst = self.fx.bursts.binary_search(&i).is_ok();
        if self.burst && tk[0] == "sprite_shadow" {
            self.flash(tk, r);
            return None;
        }
        let within = self.burst || self.fx.emissive.get(self.range).is_some_and(|e| e.start <= i);
        if !within || !self.has_ground || self.stage != Stage::World || tk.len() < 6 || tk[1] != "screen" {
            return None;
        }
        let n = |i: usize| tk.get(i).map_or(0, |s| pnum(s));
        let mut a = [n(2), n(3), n(4), n(5)];
        let at = match tk[0] {
            "projectile" | "shard" => Some([n(7), n(8), n(9)]),
            "debris" => Some([n(8), n(9), n(10)]),
            _ => None,
        };
        if let Some([x, y, z]) = at {
            let (x, y) = ((x >> 16) + 128, (z >> 16) - (y >> 17) + 32);
            let far = if tk[0] == "shard" { PIECE } else { self.of.long(tk[6], r) };
            a = [a[0].max(x - far), a[1].max(y - far), a[2].min(x + far), a[3].min(y + far)];
        }
        let a = self.within(a)?;
        if tk[0] == "line" {
            return Some(a);
        }
        let n = (a[2] - a[0]) * (a[3] - a[1]);
        self.spent += n;
        if self.spent > MOST * (self.view[2] - self.view[0]) * (self.view[3] - self.view[1]) {
            return None;
        }
        self.of.before.clear();
        for s in r.screen_planes() {
            for row in rows(self.size, a) {
                self.of.before.extend_from_slice(&s.pix[row]);
            }
        }
        Some(a)
    }

    /// The light of an explosion, which the game draws after all that stands on the ground.
    fn flash(&mut self, tk: &[&str], r: &mut Renderer) {
        if !self.has_ground || self.stage != Stage::World || tk.len() < 9 || tk[1] != "screen" {
            return;
        }
        let Some(a) = self.within([pnum(tk[2]), pnum(tk[3]), pnum(tk[4]), pnum(tk[5])]) else { return };
        let Some(p) = r.picture(tk[6]) else { return };
        let (w, h) = self.size;
        let sum = &mut self.of.flash;
        if self.flash.is_none() {
            sum.clear();
            sum.resize(w * h, 0);
        }
        // it is one square without parts
        let (left, top) = (pnum(tk[7]) - p.xo, pnum(tk[8]) - p.yo);
        let a = [a[0].max(left.max(0) as usize), a[1].max(top.max(0) as usize), a[2].min((left + p.w).max(0) as usize), a[3].min((top + p.h).max(0) as usize)];
        if a[0] >= a[2] || a[1] >= a[3] || p.pix.len() != (p.w * p.h) as usize {
            return;
        }
        for y in a[1]..a[3] {
            let from = (y as i32 - top) as usize * p.w as usize + (a[0] as i32 - left) as usize;
            add_rows(&mut sum[y * w + a[0]..y * w + a[2]], &p.pix[from..]);
        }
        let f = self.flash.unwrap_or(a);
        self.flash = Some([f[0].min(a[0]), f[1].min(a[1]), f[2].max(a[2]), f[3].max(a[3])]);
    }

    pub fn lit(&mut self, a: Area, tk: &[&str], r: &Renderer) {
        self.has_light = true;
        if tk[0] == "line" && tk.len() > 10 {
            // a line's own pixels, as the area of a slanting one is large
            let clip = Clip { l: a[0] as i32, t: a[1] as i32, r: a[2] as i32 - 1, b: a[3] as i32 - 1 };
            let pix = &screen(r).pix;
            let mut t = Target { w: self.size.0 as i32, h: self.size.1 as i32, pix: Vec::new(), ext: None };
            // drawn with the item's own clip, as a line's steps start where it is cut
            let own = Clip { l: pnum(tk[2]), t: pnum(tk[3]), r: pnum(tk[4]) - 1, b: pnum(tk[5]) - 1 };
            let (lit, hue) = (&mut self.of.lit, &mut self.of.hue);
            draw_line(&mut t, &own, pnum(tk[6]), pnum(tk[7]), pnum(tk[8]), pnum(tk[9]), |t, x, y| {
                if x >= clip.l && x <= clip.r && y >= clip.t && y <= clip.b {
                    let i = (y * t.w + x) as usize;
                    // it is the same on all planes
                    lit.iter_mut().for_each(|l| l[i] = 1 | OF_BEAM);
                    hue.iter_mut().for_each(|h| h[i] = pix[i]);
                }
            });
            return;
        }
        // of what gives light the shots are models, the sparks fills, and only explosions, flames and shells pictures
        let of = match tk[0] {
            _ if self.burst => OF_BLAST,
            "sprite" | "sprite_blend" => 1 | OF_BLAST,
            _ => 1,
        };
        let w = a[2] - a[0];
        let planes = self.of.lit.iter_mut().zip(&mut self.of.hue).zip(r.screen_planes());
        for (((lit, hue), s), before) in planes.zip(self.of.before.chunks_exact(w * (a[3] - a[1]))) {
            for (row, before) in rows(self.size, a).zip(before.chunks_exact(w)) {
                note(&mut lit[row.clone()], &mut hue[row.clone()], before, &s.pix[row], of);
            }
        }
    }

    fn end_world(&mut self, r: &Renderer) {
        if !self.has_ground || self.stage != Stage::World {
            return;
        }
        for (i, ((mask, kept), s)) in self.masks.iter_mut().zip(&self.of.kept).zip(r.screen_planes()).enumerate() {
            for row in rows(self.size, self.view) {
                let (m, now) = (&mut mask.pix[row.clone()], &s.pix[row.clone()]);
                for ((m, k), s) in m.iter_mut().zip(&kept[row.clone()]).zip(now) {
                    *m = SEEN_FULL | ((k == s) as u8 * GROUND);
                }
                if self.has_light {
                    shine(m, &self.of.lit[i][row.clone()], &self.of.hue[i][row], now);
                }
            }
        }
        if let Some(a) = self.flash {
            for (mask, grain) in self.masks.iter_mut().zip(&self.of.grain.1) {
                for row in rows(self.size, a) {
                    whiten(&mut mask.pix[row.clone()], &self.of.flash[row.clone()], &grain[row]);
                }
            }
        }
        self.stage = Stage::Fog;
        if self.fx.fog_start > self.fx.world_end {
            self.stage = Stage::Layer;
            self.keep(r);
        }
    }

    fn cover(&mut self, area: [i32; 4], seen: u8) {
        let Some(a) = self.within(area) else { return };
        for mask in &mut self.masks {
            for row in rows(self.size, a) {
                mask.pix[row].iter_mut().for_each(|m| *m = least(*m, seen));
            }
        }
    }

    /// After an item over the world was drawn: the fog of war first, then the interface and the scripts' own drawings.
    pub fn over(&mut self, tk: &[&str], r: &mut Renderer) {
        if self.stage == Stage::World || tk.len() < 6 || tk[1] != "screen" {
            return;
        }
        let n = |i: usize| tk.get(i).map_or(0, |s| pnum(s));
        let area = [n(2), n(3), n(4), n(5)];
        if self.stage == Stage::Fog {
            self.fog(area, tk, r);
        } else {
            let whole = matches!(tk[0], "fill" | "pixels" | "sprite_opaque" | "blit" | "copy" | "fade" | "gray" | "dither");
            let half = (self.view[2] - self.view[0]) * (self.view[3] - self.view[1]) / 2;
            // a copy of more than half the view may put back what was there: only what it changes counts, as for other items
            if whole && self.within(area).is_some_and(|a| (a[2] - a[0]) * (a[3] - a[1]) <= half) {
                if self.stage == Stage::Screen { self.hold(area) } else { self.cover(area, SEEN_NONE) }
            }
        }
    }

    fn hold(&mut self, area: [i32; 4]) {
        let Some(a) = self.within(area) else { return };
        for mask in &mut self.masks {
            for row in rows(self.size, a) {
                mask.pix[row].iter_mut().for_each(|m| *m |= STILL);
            }
        }
    }

    /// The interface, or the scripts' drawings under the fog, cover what they changed.
    fn settle(&mut self, r: &Renderer) {
        if matches!(self.stage, Stage::Interface | Stage::Layer) {
            for ((mask, kept), s) in self.masks.iter_mut().zip(&self.of.kept).zip(r.screen_planes()) {
                for row in rows(self.size, self.view) {
                    for ((m, &k), &s) in mask.pix[row.clone()].iter_mut().zip(&kept[row.clone()]).zip(&s.pix[row]) {
                        *m = if k == s { *m } else { 0 };
                    }
                }
            }
        }
    }

    /// Before an item over the world is drawn: the first that isn't the fog's ends the fog.
    pub fn before(&mut self, i: usize, tk: &[&str], r: &Renderer) {
        if self.stage == Stage::Screen {
            return;
        }
        if i >= self.fx.screen_start && self.stage != Stage::World && self.fx.shake != Default::default() {
            self.settle(r);
            self.stage = Stage::Screen;
            self.under = Some(picture(r));
            return;
        }
        if self.stage == Stage::Fog && tk.get(1) == Some(&"screen") && !is_fog(tk) {
            self.stage = Stage::Interface;
            self.keep(r);
        }
    }

    fn fog(&mut self, area: [i32; 4], tk: &[&str], r: &mut Renderer) {
        match tk[0] {
            "gray" | "dither" => self.cover(area, SEEN_DIM),
            "fill" => self.cover(area, SEEN_NONE),
            _ => {
                let Some(p) = r.picture(tk[6]) else { return };
                let seen = if tk[0] == "sprite" { SEEN_NONE } else { SEEN_DIM };
                let Some(a) = self.within(area) else { return };
                let clip = Clip { l: a[0] as i32, t: a[1] as i32, r: a[2] as i32 - 1, b: a[3] as i32 - 1 };
                let layers = if p.layers.is_empty() { std::slice::from_ref(&*p) } else { &p.layers };
                for l in layers {
                    for mask in &mut self.masks {
                        draw_cells(mask, &clip, l, pnum(tk[7]), pnum(tk[8]), |m, _| *m = least(*m, seen));
                    }
                }
            }
        }
    }

    /// The frame's pixels, and the effects with their mask; none when the frame has no view.
    pub fn finish(mut self, r: &mut Renderer) -> (Vec<u8>, Option<FxFrame>) {
        let (pix, mut frame) = self.put_together(r);
        if let Some(t) = self.shape.take() {
            let (surface, shape) = t.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
            r.surface = Some(surface);
            if let Some(f) = &mut frame {
                f.shape = shape;
            }
        }
        (pix, frame)
    }

    /// All but the models' shapes.
    fn put_together(&mut self, r: &mut Renderer) -> (Vec<u8>, Option<FxFrame>) {
        let s = screen(r);
        if self.stage == Stage::World || self.size != (s.w as usize, s.h as usize) {
            return (picture(r), None);
        }
        self.settle(r);
        let k = self.detail;
        let still = self.under.take();
        let fine = (self.size.0 * k, self.size.1 * k);
        let fx = self.fx;
        let ground = self.ground(r);
        let pix = picture(r);
        let mut mask = if k == 1 { std::mem::take(&mut self.masks[0].pix) } else { together(&self.masks, self.size, k) };
        if let Some(under) = &still {
            for row in rows(fine, self.view.map(|v| v * k)) {
                for ((m, u), s) in mask[row.clone()].iter_mut().zip(&under[row.clone()]).zip(&pix[row]) {
                    *m |= (u != s) as u8 * STILL;
                }
            }
        }
        self.of.masks = (std::mem::take(&mut self.masks), self.view);
        let frame = FxFrame {
            view: fx.view,
            camera: fx.camera,
            ground,
            mask,
            detail: k as u32,
            lights: fx.lights.iter().map(|l| Light { at: [l.x, l.y], h: l.h, radius: l.radius, rgb: l.rgb }).collect(),
            rings: fx.rings.iter().map(|r| Ring { at: [r.x, r.y], radius: r.radius, width: r.width, strength: r.strength }).collect(),
            wakes: fx.wakes.iter().map(|w| Wake { a: w.a, b: w.b, half: w.half, height: w.height, foam: w.foam }).collect(),
            glow: fx.glow.map(|g| (g.strength, g.radius)),
            shake: Shake { x: fx.shake.x, y: fx.shake.y, angle: fx.shake.angle },
            puffs: fx.puffs.iter().map(|p| Puff { at: [p.x, p.y], h: p.h, radius: p.radius, alpha: p.alpha, rgb: p.rgb, seed: p.seed }).collect(),
            marks: fx.marks.iter().map(|m| Mark { kind: kind(m.kind), a: m.a, b: m.b, half: m.half, phase: m.phase, alpha: m.alpha }).collect(),
            flares: fx.flares.iter().map(|f| Flare { at: [f.x, f.y], size: f.size, strength: f.strength, rgb: f.rgb }).collect(),
            shards: fx.shards.iter().map(|s| Shard { at: [s.x, s.y], h: s.h, size: s.size, turn: s.turn, rgb: s.rgb, heat: s.heat }).collect(),
            cases: fx.cases.iter().map(|c| Case { at: [c.x, c.y], h: c.h, length: c.length, angle: c.angle, rgb: c.rgb, thick: c.thick, alpha: c.alpha }).collect(),
            crisp: fx.crisp,
            shadows: fx.shadows.map(|s| Shadows { strength: s.strength, softness: s.softness, lights: s.lights }),
            shape: None,
            under: still,
            water: fx.water.map(|w| Water { time: w.time, caustics: w.caustics, scale: w.scale, surf: w.surf, surf_reach: w.surf_reach, shallows: w.shallows }),
            time: fx.time,
            hazes: fx.hazes.iter().map(|h| Haze { at: [h.x, h.y], h: h.h, radius: h.radius, strength: h.strength }).collect(),
            trails: fx.trails.iter().map(|t| Trail { a: t.a, b: t.b, half: t.half, height: t.height, alpha: t.alpha, rgb: t.rgb }).collect(),
            wind: fx.wind.map(|w| Wind { time: w.time, strength: w.strength, heading: w.heading }),
            gusts: fx.gusts.iter().map(|g| Gust { at: [g.x, g.y], radius: g.radius, width: g.width, strength: g.strength }).collect(),
            // `holo` has these
            builds: Vec::new(),
            built: None,
            grade: fx.grade.map(|g| Grade { hue: g.hue, saturation: g.saturation, contrast: g.contrast, flash: g.flash }),
        };
        (pix, Some(frame))
    }
}

fn kind(k: fx::MarkKind) -> MarkKind {
    match k {
        fx::MarkKind::Tread => MarkKind::Tread,
        fx::MarkKind::Wheel => MarkKind::Wheel,
        fx::MarkKind::Foot => MarkKind::Foot,
        fx::MarkKind::Crater => MarkKind::Crater,
        fx::MarkKind::Scorch => MarkKind::Scorch,
        fx::MarkKind::Oil => MarkKind::Oil,
    }
}

// The loops over whole rows, over slices of one length so that the compiler makes them of vectors.

fn note(lit: &mut [u8], hue: &mut [u8], before: &[u8], now: &[u8], of: u8) {
    let n = lit.len().min(hue.len()).min(before.len()).min(now.len());
    let (lit, hue, before, now) = (&mut lit[..n], &mut hue[..n], &before[..n], &now[..n]);
    for i in 0..n {
        let drawn = ((before[i] != now[i]) as u8).wrapping_neg();
        lit[i] = lit[i] & !drawn | of & drawn;
        hue[i] = hue[i] & !drawn | now[i] & drawn;
    }
}

/// The sum of rows that a pixel's light must be above to hide: from `FAINT` to under `WHITE`, spread evenly over its neighbours and over
/// any few of them.
fn grain(x: usize, y: usize) -> u8 {
    // as `f32::fract` for what isn't below 0, without a call for each pixel
    let part = |v: f32| v - (v as i32) as f32;
    let g = part(52.982_92 * part(0.067_110_56 * x as i32 as f32 + 0.005_837_15 * y as i32 as f32));
    FAINT + (g * (WHITE - FAINT) as f32) as u8
}

/// The picture's index 79 is the row 0 of `Light`, and it has 32 of them.
fn add_rows(sum: &mut [u8], pix: &[u8]) {
    for (s, p) in sum.iter_mut().zip(pix) {
        let row = p.wrapping_sub(79);
        *s = s.saturating_add(if row < 32 { row } else { 0 });
    }
}

fn whiten(mask: &mut [u8], sum: &[u8], least: &[u8]) {
    for ((m, s), l) in mask.iter_mut().zip(sum).zip(least) {
        *m |= (s > l) as u8 * FLASH;
    }
}

fn shine(m: &mut [u8], lit: &[u8], hue: &[u8], now: &[u8]) {
    let n = m.len().min(lit.len()).min(hue.len()).min(now.len());
    let (m, lit, hue, now) = (&mut m[..n], &lit[..n], &hue[..n], &now[..n]);
    for i in 0..n {
        let shows = ((hue[i] == now[i]) as u8).wrapping_neg();
        let light = (lit[i] & 1).wrapping_neg() & shows;
        m[i] = m[i] & !light | (SEEN_FULL | EMISSIVE | ((lit[i] & OF_BEAM) * (BEAM / OF_BEAM))) & light | ((lit[i] & OF_BLAST) * (BLAST / OF_BLAST)) & shows;
    }
}

/// The pixel as it was, but seen no better than `seen`.
fn least(m: u8, seen: u8) -> u8 {
    if seen == SEEN_NONE {
        0
    } else {
        m & !SEEN | (m & SEEN).min(seen)
    }
}

/// The items of the fog of war (`specs/presentation-battle.md`, 4.B.6): black and gray squares of 32 by 32, and the pictures of
/// `anims/fog.gaf`.
fn is_fog(tk: &[&str]) -> bool {
    let n = |i: usize| tk.get(i).map_or(0, |s| pnum(s));
    let tile = n(4) - n(2) <= 32 && n(5) - n(3) <= 32;
    let of_fog = || tk.len() > 8 && tk[6].get(..14).is_some_and(|f| f.eq_ignore_ascii_case("anims/fog.gaf:"));
    match tk[0] {
        "gray" | "dither" => tile,
        "fill" => tile && tk.get(6) == Some(&"0"),
        "sprite" | "sprite_gray" | "sprite_erase" => of_fog(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{Tagger, Tags};
    use crate::draw::Drawer;
    use btm_raster::formats::Picture;
    use engine_core::play::fx::{Fx, FxGround};
    use engine_core::play::present::display::LiveOp;
    use engine_core::play::session::live::Packet;
    use host_window::fx::*;
    use std::sync::Arc;

    /// A drawer whose game directory holds nothing but a palette.
    fn drawer(name: &str) -> Drawer {
        let dir = std::env::temp_dir().join(format!("btm-playtest-tags-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("palettes")).unwrap();
        let pal: Vec<u8> = (0..=255u8).flat_map(|i| [i, i, i, 0]).collect();
        std::fs::write(dir.join("palettes/PALETTE.PAL"), pal).unwrap();
        let d = Drawer::new(dir.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        d
    }

    fn packet(lines: &[&str], fx: Option<Fx>) -> Packet {
        let ops = lines.iter().map(|l| LiveOp::Line(l.to_string())).collect();
        Packet { frame: 1, tick: 1, steps: 1, ops, cursor: "cursor - - -".into(), sounds: vec![], client_sounds: vec![], map: None, fx: fx.map(Box::new) }
    }

    const LIST: [&str; 12] = [
        "fill screen 128 32 640 448 40",
        // a ship, a shot on it, one that a second ship hides in part, and a slanting beam
        "fill screen 200 100 260 120 90",
        "fill screen 210 105 214 109 250",
        "fill screen 300 100 310 110 250",
        "line screen 128 32 640 448 400 100 420 110 251",
        "fill screen 305 100 320 110 91",
        // the fog: a gray tile, on ground that is gray as it is, and a black one
        "gray screen 400 200 432 232",
        "fill screen 432 200 464 232 0",
        // the interface: a panel in the colour of the sea, a text's pixel
        "fill screen 500 300 560 340 40",
        "pixel screen 128 32 640 448 150 50 7",
        "fill screen 0 0 128 480 3",
        "fill screen 128 32 640 448 40",
    ];

    fn fx() -> Fx {
        let lit = 2..5;
        Fx { view: [128, 32, 640, 448], camera: (3, 4), ground: Arc::new(FxGround::default()), terrain_end: 1, world_end: 6, emissive: vec![lit], ..Default::default() }
    }

    #[test]
    fn a_frames_pixels_are_what_drew_them() {
        let mut d = drawer("kinds");
        let (pix, fx) = d.draw(&mut packet(&LIST[..11], Some(fx())));
        let m = fx.unwrap().mask;
        let at = |x: usize, y: usize| m[y * 640 + x];
        assert_eq!(at(130, 40), SEEN_FULL | GROUND);
        assert_eq!(at(205, 110), SEEN_FULL);
        assert_eq!(at(211, 106), SEEN_FULL | EMISSIVE);
        assert_eq!(at(302, 105), SEEN_FULL | EMISSIVE);
        assert_eq!(at(307, 105), SEEN_FULL);
        assert_eq!(at(400, 100), SEEN_FULL | EMISSIVE | BEAM);
        assert_eq!(at(410, 100), SEEN_FULL | GROUND);
        assert_eq!(at(410, 210), SEEN_DIM | GROUND);
        assert_eq!(at(440, 210), 0);
        assert_eq!(at(510, 310), 0);
        assert_eq!(at(150, 50), 0);
        assert!((0..480).all(|y| at(5, y) == 0 && ((32..448).contains(&y) || at(300, y) == 0)));
        // the pixels are those of a frame without effects
        let (plain, none) = drawer("plain").draw(&mut packet(&LIST[..11], None));
        assert!(none.is_none());
        assert_eq!(pix, plain);
    }

    #[test]
    fn an_explosions_own_pixels_are_told_from_other_light() {
        let mut d = drawer("blast");
        // 20 by 20, and nothing in its western half
        let pix = (0..400).map(|i| if i % 20 < 10 { 9 } else { 230 }).collect();
        d.r.pics.insert("?blast".into(), std::rc::Rc::new(Picture { w: 20, h: 20, transparent: 9, pix, ..Default::default() }));
        let mut list = LIST[..11].to_vec();
        list[2] = "sprite screen 128 32 640 448 ?blast 210 105";
        // a shot before it and a ship after it
        list[3] = "fill screen 300 100 310 110 250";
        list[5] = "fill screen 226 105 240 110 91";
        let m = d.draw(&mut packet(&list, Some(fx()))).1.unwrap().mask;
        let at = |x: usize, y: usize| m[y * 640 + x];
        assert_eq!((at(215, 112), at(222, 107), at(222, 123)), (SEEN_FULL, SEEN_FULL | EMISSIVE | BLAST, SEEN_FULL | EMISSIVE | BLAST));
        assert_eq!((at(228, 107), at(228, 112), at(302, 105)), (SEEN_FULL, SEEN_FULL | EMISSIVE | BLAST, SEEN_FULL | EMISSIVE));
        // of a feature that blows up it is no light
        let m = d.draw(&mut packet(&list, Some(Fx { emissive: vec![], bursts: vec![2], ..fx() }))).1.unwrap().mask;
        let at = |x: usize, y: usize| m[y * 640 + x];
        assert_eq!((at(215, 112), at(222, 107), at(228, 107), at(302, 105)), (SEEN_FULL, SEEN_FULL | BLAST, SEEN_FULL, SEEN_FULL));
    }

    #[test]
    fn the_light_of_an_explosion_hides_the_more_the_whiter_it_is() {
        let mut d = drawer("flash");
        // four bands of 20 by 40: nothing, and rows 10, 21 and 31 of the light
        let pix = (0..3200).map(|i| [255, 89, 100, 110][i % 80 / 20]).collect();
        d.r.pics.insert("@ExplosionFrame:t".into(), std::rc::Rc::new(Picture { w: 80, h: 40, transparent: 255, pix, ..Default::default() }));
        let light = "sprite_shadow screen 128 32 640 448 @ExplosionFrame:t 200 200";
        let list = ["fill screen 128 32 640 448 40", light, light, "fill screen 128 32 640 448 40"];
        let fx = Fx { emissive: vec![], bursts: vec![1, 2], world_end: 3, ..fx() };
        let m = d.draw(&mut packet(&list[..3], Some(fx.clone()))).1.unwrap().mask;
        let share = |m: &[u8], band: usize| (0..800).filter(|i| m[(200 + i / 20) * 640 + 200 + band * 20 + i % 20] & FLASH != 0).count();
        // two of them: 20, 42 and 62
        assert_eq!((share(&m, 0), share(&m, 1), share(&m, 3)), (0, 0, 800));
        assert!((360..440).contains(&share(&m, 2)), "{}", share(&m, 2));
        assert_eq!(m.iter().filter(|m| **m & FLASH != 0).count(), share(&m, 2) + 800);
        // a frame after it has none left over
        let m = d.draw(&mut packet(&list[..2], Some(Fx { bursts: vec![1], world_end: 2, ..fx }))).1.unwrap().mask;
        assert_eq!((share(&m, 1), share(&m, 2)), (0, 0));
        assert!((120..190).contains(&share(&m, 3)), "{}", share(&m, 3));
    }

    #[test]
    fn a_finer_frame_has_the_same_tags_in_blocks() {
        let shake = engine_core::play::fx::Shake { x: 3.0, y: 0.0, angle: 0.0 };
        let mut list = LIST[..11].to_vec();
        list.push("fill screen 200 100 300 150 60");
        let fx = Fx { shake, screen_start: 11, ..fx() };
        let mut d = drawer("finer");
        let one = d.draw(&mut packet(&list, Some(fx.clone()))).1.unwrap();
        for k in [2usize, 3] {
            // the drawer goes finer for a match only, which this isn't
            d.r.set_detail(k as u32);
            let mut tagger = Tagger::default();
            let mut t = Tags::new(&mut tagger, &fx);
            for (i, l) in list.iter().enumerate() {
                t.reach(i, &d.r);
                d.tagged(&mut t, i, l, 1, &[]);
            }
            t.reach(list.len(), &d.r);
            let got = t.finish(&mut d.r).1.unwrap();
            assert_eq!((got.detail, got.mask.len()), (k as u32, 640 * 480 * k * k));
            let (under, first) = (got.under.unwrap(), one.under.as_ref().unwrap());
            for i in 0..got.mask.len() {
                let at = i / (640 * k) / k * 640 + i % (640 * k) / k;
                assert_eq!((got.mask[i], under[i]), (one.mask[at], first[at]), "{k}: {at}");
            }
        }
    }

    #[test]
    fn what_scripts_draw_under_the_fog_does_not_end_it() {
        let mut list = LIST[..11].to_vec();
        // on the world layer: a large square that the gray tile covers in part, and a black one as small as a tile of the fog
        list.splice(6..6, ["fill screen 380 180 420 220 77", "fill screen 600 60 610 70 0"]);
        let (_, got) = drawer("layer").draw(&mut packet(&list, Some(Fx { fog_start: 8, ..fx() })));
        let m = got.unwrap().mask;
        let at = |x: usize, y: usize| m[y * 640 + x];
        assert_eq!((at(390, 190), at(410, 210), at(605, 65)), (0, 0, 0));
        // the fog is still the fog, and what follows it the interface
        assert_eq!((at(425, 225), at(440, 210)), (SEEN_DIM | GROUND, 0));
        assert_eq!((at(510, 310), at(150, 50), at(130, 40)), (0, 0, SEEN_FULL | GROUND));
        // a list that ends with the layer
        assert!(drawer("ends").draw(&mut packet(&list[..8], Some(Fx { fog_start: 8, ..fx() }))).1.is_some());
    }

    #[test]
    fn a_whole_view_put_back_by_the_interface_covers_what_it_changes() {
        let (_, fx) = drawer("whole").draw(&mut packet(&LIST, Some(fx())));
        let m = fx.unwrap().mask;
        assert_eq!(m[40 * 640 + 130], SEEN_FULL | GROUND);
        assert_eq!(m[110 * 640 + 205], 0);
    }

    #[test]
    fn places_past_the_list_and_a_view_off_the_frame() {
        let mut d = drawer("past");
        let (_, got) = d.draw(&mut packet(&LIST[..6], Some(fx())));
        assert!(got.is_some());
        for bad in [Fx { world_end: 99, ..fx() }, Fx { terrain_end: 99, ..fx() }, Fx { view: [700, 32, 900, 448], ..fx() }, Fx { view: [600, 32, 100, 448], ..fx() }] {
            assert!(d.draw(&mut packet(&LIST, Some(bad))).1.is_none());
        }
        let odd = Fx { view: [-50, -50, 9000, 9000], emissive: vec![40..90, std::ops::Range { start: 3, end: 1 }], ..fx() };
        assert!(d.draw(&mut packet(&LIST, Some(odd))).1.is_some());
    }

    #[test]
    fn a_moved_view_leaves_the_scripts_panels() {
        let shake = engine_core::play::fx::Shake { x: 3.0, y: 0.0, angle: 0.0 };
        let mut list = LIST[..11].to_vec();
        // a panel, one line of it in the colour that is there
        list.extend(["fill screen 200 100 300 150 60", "fill screen 200 100 260 120 90"]);
        let mut d = drawer("panels");
        let (pix, got) = d.draw(&mut packet(&list, Some(Fx { shake, screen_start: 11, ..fx() })));
        let got = got.unwrap();
        let at = |x: usize, y: usize| got.mask[y * 640 + x];
        // under the panel the picture and its tags are those from before it
        assert_eq!((at(205, 110), at(290, 140)), (SEEN_FULL | STILL, SEEN_FULL | GROUND | STILL));
        assert_eq!((at(310, 140), at(510, 310)), (SEEN_FULL | GROUND, 0));
        let under = got.under.unwrap();
        assert_eq!((under[140 * 640 + 290], pix[140 * 640 + 290]), (40, 60));
        // with no shake a panel covers as the interface does
        let (_, got) = d.draw(&mut packet(&list, Some(Fx { screen_start: 11, ..fx() })));
        let got = got.unwrap();
        assert!(got.under.is_none() && got.mask[140 * 640 + 290] == 0);
    }

    /// `cargo test --release -- --ignored --nocapture tagging_time`
    #[test]
    #[ignore]
    fn tagging_time() {
        let mut lines = vec!["fill screen 128 32 1920 1048 40".to_string()];
        for i in 0..400 {
            let (x, y) = (140 + i * 37 % 1700, 40 + i * 91 % 950);
            lines.push(format!("fill screen {x} {y} {} {} 90", x + 40, y + 40));
        }
        let from = lines.len();
        for i in 0..1500 {
            let (x, y) = (140 + i * 53 % 1700, 40 + i * 71 % 950);
            lines.push(format!("fill screen {x} {y} {} {} 250", x + 2, y + 2));
        }
        for i in 0..60 {
            let (x, y) = (140 + i * 53 % 1600, 40 + i * 71 % 850);
            lines.push(format!("fill screen {x} {y} {} {} 240", x + 100, y + 100));
            lines.push(format!("line screen 128 32 1920 1048 {x} {y} {} {} 251", x + 90, y + 100));
        }
        let end = lines.len();
        for i in 0..900 {
            let (x, y) = (128 + i % 56 * 32, 32 + i / 56 * 32);
            lines.push(format!("gray screen {x} {y} {} {}", x + 32, y + 32));
        }
        lines.push("fill screen 0 0 128 1080 3".into());
        let list: Vec<&str> = lines.iter().map(String::as_str).collect();
        let lit = from..end;
        let fx = Fx { view: [128, 32, 1920, 1048], terrain_end: 1, world_end: end, emissive: vec![lit], ..fx() };
        let mut d = drawer("time");
        d.r.resize_screen(1920, 1080);
        let mut run = |fx: Option<&Fx>| {
            let mut all: Vec<f64> = (0..60).map(|_| {
                let mut p = packet(&list, fx.cloned());
                let t = std::time::Instant::now();
                std::hint::black_box(d.draw(&mut p));
                t.elapsed().as_secs_f64() * 1000.0
            }).collect();
            all.sort_by(f64::total_cmp);
            all[30]
        };
        let (none, tagged) = (run(None), run(Some(&fx)));
        println!("a frame of 1920x1080: {none:.2} ms, with tags {tagged:.2} ms: {:.2} more", tagged - none);
    }
}
