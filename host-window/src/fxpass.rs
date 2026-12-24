//! The effects pass: what `fx::FxFrame` asks for, drawn over the converted frame before the scaling step (`fx.wgsl`).
//!
//! The steps, each only when the frame has something for it: the web of the caustics into a tile; the water's surface (the surf
//! and the wakes) as heights and foam; the terrain's water with them; the shape (normal and height) of what each pixel shows, and
//! the wreckage drawn into both; the
//! sun's shadows; the marks in the ground; the rings' bend; the lights on the shape; the smoke; the lens flares; the glow of the emissive
//! pixels, made smaller and larger again on `LEVELS` textures of floats; the step that puts them on the frame; and the view's shake. The
//! frame texture itself isn't changed: the scaling step is given `FxPass::shown` in its place.

use std::cell::OnceCell;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::ops::Range;
use std::sync::Arc;

use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{TextureFormat as F, TextureUsages as U};

use crate::fx::{half, mark_block, Case, Flare, FxFrame, Ground, Light, MarkKind, Puff, Relief, Shape, Shard, Shore, Tilt, Tones, Wake, BLOCK, CAST, SEEN, SUN};
use crate::gpu::{tex, view};

mod more;

const LEVELS: usize = 7;
const WEB: u32 = 768;
const NOISE: u32 = 256;
/// The sizes that the models which cast shadows are kept in.
const CASTS: u32 = 6;
const HDR: F = F::Rgba16Float;

/// How much work the pass does. Nothing of it changes the picture's own pixels: the water's waves and the steps to a
/// light get coarser. (The lights and the shadows keep the picture's size: to bring fewer pixels of theirs to it without light over an
/// outline costs more than it saves.)
#[derive(Clone, Copy, PartialEq, Debug)]
struct Quality {
    /// The frame's pixels to one of the waves', each way.
    waves: u32,
    /// How much longer the steps to a light are.
    step: f32,
    /// All of the water's detail.
    rich: bool,
    /// The side of the caustics' tile.
    web: u32,
    /// The lights that cast shadows, at most.
    casters: usize,
    /// How many times the view's area all lights together may cover: the weakest are left out past it.
    cover: f32,
}

/// The highest level: the least work.
pub const LOWEST: u32 = 3;

impl Quality {
    fn at(level: u32) -> Quality {
        let q = |waves, step, rich, web, casters, cover| Quality { waves, step, rich, web, casters, cover };
        match level {
            0 => q(1, 1.0, true, WEB, 4, 8.0),
            1 => q(2, 1.5, true, 512, 2, 5.0),
            2 => q(2, 2.2, false, 384, 1, 3.0),
            _ => q(3, 3.0, false, 256, 0, 1.5),
        }
    }
}

/// The time the graphics adapter takes for the pass, by its own clock.
struct Clock {
    marks: wgpu::QuerySet,
    made: wgpu::Buffer,
    read: wgpu::Buffer,
    /// Nanoseconds to a tick.
    period: f32,
    /// A measure that is under way.
    due: Option<Receiver<bool>>,
}

impl Clock {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Clock> {
        let buffer = |usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("fx clock"), size: 16, usage, mapped_at_creation: false });
        device.features().contains(wgpu::Features::TIMESTAMP_QUERY).then(|| Clock {
            marks: device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("fx clock"), ty: wgpu::QueryType::Timestamp, count: 2 }),
            made: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            period: queue.get_timestamp_period(),
            due: None,
        })
    }

    /// The milliseconds of the measure that was under way, when it is there.
    fn take(&mut self, device: &wgpu::Device) -> Option<f32> {
        let due = self.due.as_ref()?;
        let _ = device.poll(wgpu::PollType::Poll);
        let mapped = match due.try_recv() {
            Err(TryRecvError::Empty) => return None,
            r => r.unwrap_or(false),
        };
        self.due = None;
        if !mapped {
            return None;
        }
        let ticks = {
            let bytes = self.read.slice(..).get_mapped_range().ok()?;
            let at = |i: usize| u64::from_le_bytes(std::array::from_fn(|k| bytes[i * 8 + k]));
            at(1).checked_sub(at(0))
        };
        self.read.unmap();
        ticks.map(|t| t as f32 * self.period / 1e6)
    }

    fn start(&mut self) {
        let (tx, rx) = channel();
        self.read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r.is_ok());
        });
        self.due = Some(rx);
    }
}

/// Finds the level at which the pass takes no more of a frame than it should.
struct Pace {
    /// The most the pass may take, in milliseconds. More work is tried when it is under a third of that.
    most: f32,
    level: u32,
    mean: f32,
    seen: u32,
    /// How many times it went back to more work and had to give it up again: each time it waits longer.
    failed: u32,
}

/// The most the pass may take, in milliseconds.
const TOO_LONG: f32 = 9.0;
/// On an adapter of its own, which has nothing else to do in a frame of 33 ms. Such a one lowers its clock when it has little to do, until
/// the pass takes long again: with the smaller limit it would be given less and less work, and be no faster for it.
const TOO_LONG_ALONE: f32 = 20.0;

impl Default for Pace {
    fn default() -> Pace {
        Pace { most: TOO_LONG, level: 0, mean: 0.0, seen: 0, failed: 0 }
    }
}

impl Pace {
    /// Takes a measure in. True: the level is another one.
    fn note(&mut self, ms: f32) -> bool {
        self.mean = if self.seen == 0 { ms } else { self.mean * 0.8 + ms * 0.2 };
        self.seen += 1;
        let next = if self.seen >= 8 && self.mean > self.most && self.level < LOWEST {
            self.failed += 1;
            self.level + 1
        } else if self.seen >= 150 << self.failed.min(6) && self.mean < self.most / 3.0 && self.level > 0 {
            self.level - 1
        } else {
            return false;
        };
        (self.level, self.seen) = (next, 0);
        true
    }
}

/// The textures of one frame size.
struct Sized {
    /// The frame's size, the picture's pixels to one of its, and its to one of the waves'.
    size: (u32, u32),
    detail: u32,
    waves: u32,
    web_light: wgpu::Texture,
    wave: wgpu::Texture,
    mask: wgpu::Texture,
    surface: wgpu::Texture,
    scene: wgpu::Texture,
    bend: wgpu::Texture,
    /// With many rings: their sum, and what `calm` weighs them by. Made when they are first needed.
    many: OnceCell<[wgpu::Texture; 2]>,
    shape: wgpu::Texture,
    shade: wgpu::Texture,
    bed: wgpu::Texture,
    mark: wgpu::Texture,
    smoke: wgpu::Texture,
    flare: wgpu::Texture,
    light: wgpu::Texture,
    shine: wgpu::Texture,
    glow: Vec<wgpu::Texture>,
    shown: wgpu::Texture,
    moved: wgpu::Texture,
    /// The frame under what a moved view leaves in its place, in the palette's numbers and in colours.
    under_index: wgpu::Texture,
    under: wgpu::Texture,
}

/// What is worked out of a map's water, on a thread.
type Toned = (Shore, Option<Tones>);
/// The distances and the openness of a map's shores, the map's size in pixels, and its `Tones`.
type Coast = (wgpu::Texture, wgpu::Texture, [f32; 2], Option<[wgpu::Texture; 2]>);

enum Shores {
    Working(Receiver<(Option<Relief>, Option<Toned>)>),
    /// No coast for a map with no water.
    Ready(Option<wgpu::Texture>, Option<Coast>),
}

/// The models of a frame (`Shape`), of one size of the view.
struct Models {
    pixels: wgpu::Texture,
    cast: wgpu::Texture,
    reach: wgpu::Texture,
    /// The rows of the first two that aren't blank.
    rows: Range<usize>,
    cast_rows: Range<usize>,
}

pub struct FxPass {
    pipes: HashMap<&'static str, wgpu::RenderPipeline>,
    params: wgpu::Buffer,
    wrap: wgpu::Sampler,
    clamp: wgpu::Sampler,
    web: wgpu::Texture,
    noise: wgpu::Texture,
    blank: wgpu::Texture,
    no_model: wgpu::Texture,
    sized: Option<Sized>,
    /// How the view of the frame last drawn is moved.
    tilt: Option<Tilt>,
    shores: Option<(Arc<Ground>, Shores)>,
    models: Option<Models>,
    /// Haze, trails, stains, grass and holograms, made at the first frame that has one.
    more: Option<more::More>,
    clock: Option<Clock>,
    pace: Pace,
    /// Whether the level follows the measures; else it stays.
    adapts: bool,
    /// For the draws of a frame that is measured: whether its first is still to come.
    stamp: Cell<Option<bool>>,
}

/// Why the adapter can't run the pass, if it can't.
pub fn unfit(adapter: &wgpu::Adapter) -> Option<String> {
    let f = adapter.get_texture_format_features(HDR);
    let flags = wgpu::TextureFormatFeatureFlags::FILTERABLE | wgpu::TextureFormatFeatureFlags::BLENDABLE;
    if !f.allowed_usages.contains(U::RENDER_ATTACHMENT | U::TEXTURE_BINDING) || !f.flags.contains(flags) {
        return Some("the graphics adapter can't draw to textures of 16-bit floats".into());
    }
    None
}

fn vertices(size: u64, step: wgpu::VertexStepMode, attributes: &[wgpu::VertexAttribute]) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout { array_stride: size, step_mode: step, attributes }
}

/// A cross-section of a wake.
#[derive(Clone, Copy)]
struct Section {
    at: [f32; 2],
    half: f32,
    height: f32,
    foam: f32,
}

/// The pieces of the wakes as triangles: x, y; across, along, half width; height, foam. Pieces that join are one ribbon, with one
/// cross-section where they meet; `along` counts from its higher end, which is the boat's. A ribbon goes round its bends in a curve,
/// and is no wider on the inner side of one than there is room, so that it doesn't lie over itself.
fn ribbons(wakes: &[Wake]) -> Vec<f32> {
    let mut out = Vec::with_capacity(wakes.len() * 84);
    let less = |a: [f32; 2], b: [f32; 2]| [a[0] - b[0], a[1] - b[1]];
    let long = |v: [f32; 2]| (v[0] * v[0] + v[1] * v[1]).sqrt();
    let unit = |v: [f32; 2]| {
        let l = long(v);
        if l > 1e-3 { [v[0] / l, v[1] / l] } else { [0.0; 2] }
    };
    // how far a way turns into the next, in radians, above 0 to the right
    let turn = |p: [f32; 2], q: [f32; 2]| (p[0] * q[1] - p[1] * q[0]).atan2(p[0] * q[0] + p[1] * q[1]);
    let mut from = 0;
    while from < wakes.len() {
        let mut to = from + 1;
        while to < wakes.len() && wakes[to].a == wakes[to - 1].b {
            to += 1;
        }
        let run = &wakes[from..to];
        from = to;
        let section = |w: &Wake, k: usize| Section { at: [w.a, w.b][k], half: w.half[k], height: w.height[k], foam: w.foam[k] };
        let own: Vec<Section> = std::iter::once(section(&run[0], 0)).chain(run.iter().map(|w| section(w, 1))).collect();
        let ways: Vec<_> = own.windows(2).map(|w| unit(less(w[1].at, w[0].at))).collect();
        let bend = |i: usize| if i == 0 || i >= ways.len() { 0.0 } else { turn(ways[i - 1], ways[i]).abs() };
        let lean = |i: usize| {
            let (p, q) = (ways[i.saturating_sub(1)], ways[i.min(ways.len() - 1)]);
            let part = |i: usize| long(less(own[i + 1].at, own[i].at));
            let (a, b) = (part(i.saturating_sub(1)), part(i.min(ways.len() - 1)));
            let k = a / (a + b).max(1e-3);
            [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k]
        };
        let mut all = vec![own[0]];
        for (i, w) in own.windows(2).enumerate() {
            let steps = ((bend(i) + bend(i + 1)) / 0.16).ceil().clamp(1.0, 6.0) as usize;
            let far = long(less(w[1].at, w[0].at));
            // The curve's way at each end, as far as the piece is long: of the two pieces there the shorter says more, and neither
            // makes the curve go back or past the end.
            let (from, to) = (lean(i), lean(i + 1));
            for k in 1..=steps {
                let t = k as f32 / steps as f32;
                let curve = |k: usize| {
                    let (a, b, m, n) = (w[0].at[k], w[1].at[k], from[k] * far, to[k] * far);
                    a + t * (m + t * (3.0 * (b - a) - 2.0 * m - n + t * (2.0 * (a - b) + m + n)))
                };
                let mix = |a: f32, b: f32| a + (b - a) * t;
                let at = if k == steps { w[1].at } else { [curve(0), curve(1)] };
                all.push(Section { at, half: mix(w[0].half, w[1].half), height: mix(w[0].height, w[1].height), foam: mix(w[0].foam, w[1].foam) });
            }
        }
        let ways: Vec<_> = all.windows(2).map(|w| less(w[1].at, w[0].at)).collect();
        let n = all.len();
        // How far along each section is, and the way the ribbon goes there. It is taken over a stretch as long as half the ribbon is
        // wide, as places in whole pixels turn at every joint and a boat's newest piece is short.
        let mut far = vec![0.0; n];
        (1..n).for_each(|i| far[i] = far[i - 1] + long(ways[i - 1]));
        let place = |v: f32| {
            let i = far.partition_point(|&f| f < v).clamp(1, n - 1);
            let t = ((v - far[i - 1]) / (far[i] - far[i - 1]).max(1e-3)).clamp(0.0, 1.0);
            [0, 1].map(|k| all[i - 1].at[k] + ways[i - 1][k] * t)
        };
        let heads: Vec<_> = (0..n)
            .map(|i| {
                let reach = (all[i].half * 0.5).clamp(3.0, 24.0);
                let d = unit(less(place(far[i] + reach), place(far[i] - reach)));
                if d == [0.0; 2] { unit(ways[i.min(n - 2)]) } else { d }
            })
            .collect();
        // The room to the left and to the right of each section: as wide as the inner end still goes ahead to the next one.
        let mut room = vec![[f32::MAX; 2]; n];
        for i in 1..n {
            let (p, q) = (heads[i - 1], heads[i]);
            let a = turn(p, q);
            let ahead = unit([p[0] + q[0], p[1] + q[1]]);
            let on = (ways[i - 1][0] * ahead[0] + ways[i - 1][1] * ahead[1]).max(0.0);
            if a.abs() > 1e-4 {
                let k = (a > 0.0) as usize;
                let most = 0.4 * on / (a.abs() * 0.5).sin();
                [i - 1, i].iter().for_each(|&j| room[j][k] = room[j][k].min(most));
            }
        }
        for (i, j) in (1..n).map(|i| (i, i - 1)).chain((0..n - 1).rev().map(|i| (i, i + 1))) {
            let more = 0.5 * long(ways[i.min(j)]);
            (0..2).for_each(|k| room[i][k] = room[i][k].min(room[j][k] + more));
        }
        let ahead = all[0].height + all[0].foam < all[n - 1].height + all[n - 1].foam;
        let mut last = None;
        for (i, c) in all.iter().enumerate() {
            let (d, along) = (heads[i], if ahead { far[n - 1] - far[i] } else { far[i] });
            let ends = [-1.0f32, 1.0].map(|v| {
                let r = c.half.min(room[i][(v > 0.0) as usize]) * v;
                [c.at[0] - d[1] * r, c.at[1] + d[0] * r, v, along, c.half, c.height, c.foam]
            });
            if let Some(last) = last.replace(ends) {
                let corners: [[f32; 7]; 4] = [last[0], last[1], ends[0], ends[1]];
                [0, 1, 2, 2, 1, 3].iter().for_each(|&k: &usize| out.extend_from_slice(&corners[k]));
            }
        }
    }
    out
}

/// Four fields of smooth noise that repeat, a byte each, all with their mean near 0.5.
fn noise_tile() -> Vec<u8> {
    let n = NOISE as usize;
    let mut out = vec![0u8; n * n * 4];
    let hash = |x: usize, y: usize, s: u32| {
        let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ s.wrapping_mul(0xc2b2_ae35);
        h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
        (h ^ h >> 15) as f32 / u32::MAX as f32
    };
    for (c, first) in [4usize, 4, 5, 8].into_iter().enumerate() {
        let mut v = vec![0f32; n * n];
        for o in 0..4u32 {
            let cells = first << o;
            for y in 0..n {
                for x in 0..n {
                    let at = |i: usize| i as f32 * cells as f32 / n as f32;
                    let (fx, fy) = (at(x), at(y));
                    let (i, j) = (fx as usize, fy as usize);
                    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
                    let (u, w) = (ease(fx - i as f32), ease(fy - j as f32));
                    // each corner has a slope of its own, so that no line of the grid shows
                    let h = |i: usize, j: usize| {
                        let (s, k) = (hash(i % cells, j % cells, c as u32 * 8 + o + 1) * std::f32::consts::TAU).sin_cos();
                        k * (fx - i as f32) + s * (fy - j as f32)
                    };
                    let top = h(i, j) * (1.0 - u) + h(i + 1, j) * u;
                    let low = h(i, j + 1) * (1.0 - u) + h(i + 1, j + 1) * u;
                    v[y * n + x] += (top * (1.0 - w) + low * w) * 0.5f32.powi(o as i32);
                }
            }
        }
        let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
        for (i, v) in v.iter().enumerate() {
            out[i * 4 + c] = ((v - lo) / (hi - lo) * 255.0) as u8;
        }
    }
    out
}

/// How many things there are, those much weaker than others counting less: as many as there are when all are of one strength.
fn count_of(strengths: impl Iterator<Item = f32>) -> f32 {
    let (sum, squares) = strengths.fold((0.0, 0.0), |a, s| (a.0 + s.abs(), a.1 + s * s));
    if squares > 0.0 { sum * sum / squares } else { 0.0 }
}

/// 0 with up to `few` of them, 1 from `many` on, and smooth between, so that none is seen to jump.
fn crowded(strengths: impl Iterator<Item = f32>, few: f32, many: f32) -> f32 {
    let x = ((count_of(strengths) - few) / (many - few)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The lights to draw, for each: x, y, height, radius; its colour and 1 when it casts shadows. `area` is the view's.
fn lamps(lights: &[Light], area: f32, q: &Quality, cast: bool) -> Vec<f32> {
    let strong = |l: &Light| l.rgb.iter().fold(0.0, |a: f32, b| a.max(*b));
    let mut by: Vec<&Light> = lights.iter().filter(|l| l.radius > 0.0 && strong(l) > 0.0).collect();
    by.sort_by(|a, b| (strong(b) * b.radius).total_cmp(&(strong(a) * a.radius)));
    let mut left = area * q.cover;
    let mut out = Vec::with_capacity(by.len() * 8);
    for (i, l) in by.iter().enumerate() {
        let own = (l.radius * l.radius * 4.0).min(area);
        if own > left {
            continue;
        }
        left -= own;
        out.extend([l.at[0], l.at[1], l.h, l.radius, l.rgb[0], l.rgb[1], l.rgb[2], (cast && i < q.casters) as u8 as f32]);
    }
    out
}

/// The puffs in their order, each with the light that falls on it and the way it comes from: x, y, height, radius; colour, alpha;
/// light, seed; way.
fn puffs(puffs: &[Puff], lights: &[Light]) -> Vec<f32> {
    let strong = |l: &Light| l.rgb.iter().fold(0.0, |a: f32, b| a.max(*b)) * l.radius;
    let mut by: Vec<&Light> = lights.iter().collect();
    by.sort_by(|a, b| strong(b).total_cmp(&strong(a)));
    by.truncate(64);
    let mut out = Vec::with_capacity(puffs.len() * 14);
    for p in puffs {
        let (mut sum, mut way) = ([0f32; 3], [0f32; 2]);
        for l in &by {
            // a light within the smoke lights it from all around
            let d = [l.at[0] - p.at[0], l.at[1] - p.at[1], (l.h - p.h) * 0.5];
            let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let k = (1.0 - (far - p.radius * 0.5).max(0.0) / l.radius.max(1.0)).max(0.0).powi(2);
            if k > 0.0 {
                (0..3).for_each(|c| sum[c] += l.rgb[c] * k);
                let turn = k * strong(l) / l.radius.max(1.0) / (far + p.radius * 0.5).max(1.0);
                (way[0], way[1]) = (way[0] + d[0] * turn, way[1] + d[1] * turn);
            }
        }
        let l = (way[0] * way[0] + way[1] * way[1]).sqrt().max(1.0);
        out.extend([p.at[0], p.at[1], p.h, p.radius, p.rgb[0], p.rgb[1], p.rgb[2], p.alpha, sum[0], sum[1], sum[2], p.seed, way[0] / l, way[1] / l]);
    }
    out
}

/// The rows `rows` of a texture sent up, and those of `was` past them made blank.
fn send<const N: usize>(queue: &wgpu::Queue, t: &wgpu::Texture, data: &[u8], rows: &Range<usize>, was: &mut Range<usize>, blank: [u8; N]) {
    let w = t.width();
    for old in [was.start..was.end.min(rows.start), was.start.max(rows.end)..was.end] {
        if !old.is_empty() {
            upload_rows(queue, t, &blank.repeat(old.len() * w as usize), old.start as u32, (w, old.len() as u32), N as u32);
        }
    }
    if !rows.is_empty() {
        upload_rows(queue, t, data, rows.start as u32, (w, rows.len() as u32), N as u32);
    }
    *was = rows.clone();
}

/// The plates among what casts shadows: their instances, the rows of `Shape::cast` they may be in, and the blocks shadows may be in, the
/// models' too.
struct Wreck<'a> {
    plates: &'a wgpu::Buffer,
    count: u32,
    rows: Range<usize>,
    reach: Vec<u8>,
}

impl<'a> Wreck<'a> {
    fn of(plates: &'a wgpu::Buffer, fx: &FxFrame, area: [u32; 4], s: &Shape) -> Wreck<'a> {
        let mut reach = s.reach.clone();
        let mut rows = Range { start: usize::MAX, end: 0 };
        for p in &fx.shards {
            let (x, z) = (p.at[0] - area[0] as f32, p.at[1] - area[1] as f32 + p.h * 0.5);
            let row = |v: f32| (v.max(0.0) as usize) / CAST;
            rows = rows.start.min(row(z - p.size - 4.0))..rows.end.max(row(z + p.size + 4.0) + 1);
            let g = &fx.ground;
            let floor = if g.valid() { g.height((x + fx.camera.0 as f32) / 16.0, (z + fx.camera.1 as f32) / 16.0).max(g.sea as f32) } else { 0.0 };
            let fall = (p.h - floor).clamp(0.0, 600.0);
            // on its way down it may fall on something that stands there
            for k in 0..=(fall / 12.0) as i32 + 1 {
                let down = (k as f32 * 12.0).min(fall);
                let (sx, sy) = (x - SUN[0] * down, z - SUN[2] * down - (p.h - down) * 0.5);
                mark_block(&mut reach, s.reach_size, [sx, sy], (p.size / BLOCK as f32) as i32 + 1);
            }
            if g.valid() {
                if let Some(at) = g.sink([x - SUN[0] * fall, z - SUN[2] * fall], p.h.min(g.sea as f32), fx.camera) {
                    mark_block(&mut reach, s.reach_size, at, (p.size / BLOCK as f32) as i32 + 1);
                }
            }
        }
        Wreck { plates, count: fx.shards.len() as u32, rows: rows.start.min(rows.end)..rows.end, reach }
    }
}

/// The plates from the lowest up, for each: x, y, height, size; its turn, and what its torn edge is made of; colour, heat.
fn shards(shards: &[Shard]) -> Vec<f32> {
    let mut by: Vec<&Shard> = shards.iter().collect();
    by.sort_by(|a, b| a.h.total_cmp(&b.h));
    let one = |s: &&Shard| {
        let seed = (s.size * 0.731 + s.rgb[0] * 5.13 + s.rgb[1] * 9.71 + s.rgb[2] * 3.37).fract();
        [s.at[0], s.at[1], s.h, s.size.max(0.0), s.turn[0], s.turn[1], s.turn[2], seed, s.rgb[0], s.rgb[1], s.rgb[2], s.heat.clamp(0.0, 1.0)]
    };
    by.iter().flat_map(one).collect()
}

/// The cartridge cases from the lowest up, for each: x, y, height, length; colour, how much it hides; its turn, how thick it is.
fn cases(cases: &[Case]) -> Vec<f32> {
    let mut by: Vec<&Case> = cases.iter().collect();
    by.sort_by(|a, b| a.h.total_cmp(&b.h));
    by.iter().flat_map(|c| [c.at[0], c.at[1], c.h, c.length.max(0.0), c.rgb[0], c.rgb[1], c.rgb[2], c.alpha.clamp(0.0, 1.0), c.angle, c.thick.clamp(0.0, 1.0)]).collect()
}

/// The parts of the lens flares, for each: its middle, its half width and height; its colour, and which part it is: 0 the star, 1 the
/// streak, 2 a ghost, 3 the halo.
fn flares(fx: &FxFrame, area: [u32; 4], width: usize, detail: usize) -> Vec<f32> {
    let a = area.map(|v| v as f32);
    let (middle, side) = ([(a[0] + a[2]) / 2.0, (a[1] + a[3]) / 2.0], (a[2] - a[0]).min(a[3] - a[1]));
    // how much of a light the lens sees: less near the view's edge, and none behind the interface or in the dark
    let open = |f: &Flare| {
        let edge = (f.at[0] - a[0]).min(a[2] - f.at[0]).min(f.at[1] - a[1]).min(a[3] - f.at[1]);
        if edge.is_nan() || edge < 0.0 {
            return 0.0;
        }
        let seen = |k: &i32| {
            let (x, y) = (f.at[0] as i32 + (k % 3 - 1) * 3, f.at[1] as i32 + (k / 3 - 1) * 3);
            let inside = x >= area[0] as i32 && y >= area[1] as i32 && x < area[2] as i32 && y < area[3] as i32;
            inside && fx.mask[(y as usize * width * detail + x as usize) * detail] & SEEN != 0
        };
        (edge / (side * 0.12)).min(1.0) * (0..9).filter(seen).count() as f32 / 9.0
    };
    let lit = |f: &Flare| f.strength.clamp(0.0, 16.0) * open(f);
    let seen: Vec<(&Flare, f32)> = fx.flares.iter().map(|f| (f, lit(f))).filter(|f| f.1 > 0.002 && f.0.size > 0.0).collect();
    // With many at once each is fainter, what crosses the whole picture most of all: together they stay about as bright as a few.
    let all: f32 = seen.iter().map(|f| f.1).sum();
    // and a battle's many leave the picture its contrast
    let few = (6.0 / count_of(seen.iter().map(|f| f.1))).min(1.0);
    let (near, far) = (few.sqrt() / (1.0 + 0.02 * all), few / (1.0 + 0.16 * all));
    let mut out = Vec::with_capacity(seen.len() * 72);
    for (f, s) in seen {
        let size = f.size.min(320.0);
        let mut part = |at: [f32; 2], half: [f32; 2], light: f32, tint: [f32; 3], kind: f32| {
            out.extend([at[0], at[1], half[0], half[1], f.rgb[0] * tint[0] * light, f.rgb[1] * tint[1] * light, f.rgb[2] * tint[2] * light, kind]);
        };
        part(f.at, [size * 1.7; 2], s * near, [1.0; 3], 0.0);
        part(f.at, [size * 6.5, size * 0.42], s * far.sqrt() * 0.8, [0.55, 0.8, 1.35], 1.0);
        let to = [middle[0] - f.at[0], middle[1] - f.at[1]];
        let base = size.sqrt() * 7.0;
        let along = |k: f32| [f.at[0] + to[0] * k, f.at[1] + to[1] * k];
        for (k, wide, light, tint) in [
            (0.42, 0.30, 0.20, [1.0, 0.75, 0.45]),
            (0.68, 0.16, 0.30, [0.6, 1.0, 0.8]),
            (1.22, 0.42, 0.14, [0.7, 0.8, 1.4]),
            (1.45, 0.20, 0.28, [1.3, 0.6, 0.9]),
            (1.78, 0.66, 0.11, [0.6, 1.1, 1.2]),
            (2.15, 0.34, 0.18, [1.2, 0.9, 0.5]),
        ] {
            part(along(k), [base * wide * 1.4; 2], s * far * light, tint, 2.0);
        }
        part(along(1.6), [base * 2.4; 2], s * far * 0.22, [1.0; 3], 3.0);
    }
    out
}

impl Models {
    fn new(device: &wgpu::Device, s: &Shape) -> Models {
        let size = |s: (usize, usize)| (s.0 as u32, s.1 as u32);
        let ((w, h), (cw, ch), (rw, rh)) = (size(s.size), size(s.cast_size), size(s.reach_size));
        let read = U::TEXTURE_BINDING | U::COPY_DST;
        let cast = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fx cast"),
            size: wgpu::Extent3d { width: cw, height: ch, depth_or_array_layers: 1 },
            mip_level_count: CASTS.min(cw.min(ch).max(1).ilog2() + 1),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR,
            usage: read | U::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Models { pixels: tex(device, "fx models", w, h, F::R32Uint, read), cast, reach: tex(device, "fx reach", rw, rh, F::R8Unorm, read), rows: 0..s.size.1, cast_rows: 0..0 }
    }
}

fn web_tile(device: &wgpu::Device, side: u32) -> wgpu::Texture {
    tex(device, "fx web", side, side, HDR, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING)
}

fn level(t: &wgpu::Texture, level: u32) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor { base_mip_level: level, mip_level_count: Some(1), ..Default::default() })
}

fn upload(queue: &wgpu::Queue, t: &wgpu::Texture, data: &[u8], size: (u32, u32), pixel: u32) {
    upload_rows(queue, t, data, 0, size, pixel);
}

/// `h` rows from row `y` on.
fn upload_rows(queue: &wgpu::Queue, t: &wgpu::Texture, data: &[u8], y: u32, (w, h): (u32, u32), pixel: u32) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: 0, y, z: 0 }, ..t.as_image_copy() },
        data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * pixel), rows_per_image: Some(h) },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}

impl Sized {
    fn new(device: &wgpu::Device, size: (u32, u32), detail: u32, waves: u32) -> Sized {
        let ((fw, fh), (w, h)) = (size, (size.0 * detail, size.1 * detail));
        let (lw, lh) = (fw.div_ceil(waves), fh.div_ceil(waves));
        let (hw, hh) = (fw.div_ceil(2), fh.div_ceil(2));
        let drawn = U::RENDER_ATTACHMENT | U::TEXTURE_BINDING;
        Sized {
            size,
            detail,
            waves,
            web_light: tex(device, "fx web light", lw, lh, HDR, drawn),
            wave: tex(device, "fx wave", lw, lh, HDR, drawn),
            mask: tex(device, "fx mask", w, h, F::R8Uint, U::TEXTURE_BINDING | U::COPY_DST),
            surface: tex(device, "fx surface", fw, fh, HDR, drawn),
            scene: tex(device, "fx scene", w, h, HDR, drawn),
            bend: tex(device, "fx bend", fw, fh, HDR, drawn),
            many: OnceCell::new(),
            shape: tex(device, "fx shape", w, h, HDR, drawn),
            shade: tex(device, "fx shade", w, h, F::R8Unorm, drawn),
            bed: tex(device, "fx bed", fw, fh, F::R8Unorm, drawn),
            mark: tex(device, "fx mark", w, h, F::Rg8Unorm, drawn),
            smoke: tex(device, "fx smoke", hw, hh, HDR, drawn),
            flare: tex(device, "fx flare", hw, hh, HDR, drawn),
            light: tex(device, "fx light", w, h, HDR, drawn),
            shine: tex(device, "fx shine", w, h, HDR, drawn),
            glow: (0..LEVELS).map(|i| tex(device, "fx glow", (hw >> i).max(1), (hh >> i).max(1), HDR, drawn)).collect(),
            shown: tex(device, "fx shown", w, h, F::Rgba8Unorm, drawn | U::COPY_SRC | U::COPY_DST),
            moved: tex(device, "fx moved", w, h, F::Rgba8Unorm, drawn | U::COPY_SRC | U::COPY_DST),
            under_index: tex(device, "fx under", w, h, F::R8Uint, U::TEXTURE_BINDING | U::COPY_DST),
            under: tex(device, "fx under", w, h, F::Rgba8Unorm, drawn | U::COPY_SRC),
        }
    }
}

/// One draw: its pipeline, what it draws on, and what it reads.
struct Draw<'a> {
    pipe: &'static str,
    on: &'a wgpu::Texture,
    /// A second target.
    and: Option<&'a wgpu::Texture>,
    /// The target is cleared first, or else kept.
    clear: bool,
    /// x0, y0, x1, y1 on the target.
    scissor: [u32; 4],
    reads: &'a [(u32, &'a wgpu::Texture)],
    /// The vertex buffer, the vertices and the instances.
    of: Option<(&'a wgpu::Buffer, u32, u32)>,
}

impl FxPass {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> FxPass {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fx"),
            source: wgpu::ShaderSource::Wgsl(include_str!("fx.wgsl").into()),
        });
        use wgpu::VertexStepMode as S;
        let ring = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3];
        let light = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let shard = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let case = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x2];
        let puff = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x2];
        let wake = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3, 2 => Float32x2];
        // heights add up, and of the foam the most counts, so that no edge shows where wakes cross
        let one = |operation| wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation };
        let laid = Some(wgpu::BlendState { color: one(wgpu::BlendOperation::Add), alpha: one(wgpu::BlendOperation::Max) });
        let add = Some(wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
        });
        let most = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max };
        let most = Some(wgpu::BlendState { color: most, alpha: most });
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let mut pipes = HashMap::new();
        for (name, vs, format, blend, buffer) in [
            ("web", "vs", HDR, None, None),
            ("surf", "vs", HDR, None, None),
            ("wake_fs", "wake_vs", HDR, laid, Some(vertices(28, S::Vertex, &wake))),
            ("waves", "vs", HDR, None, None),
            ("water", "vs", HDR, None, None),
            ("ring_fs", "ring_vs", HDR, add, Some(vertices(20, S::Instance, &ring))),
            ("many_fs", "ring_vs", HDR, add, Some(vertices(20, S::Instance, &ring))),
            ("calm", "vs", HDR, None, None),
            ("shape", "vs", HDR, None, None),
            ("halve", "vs", HDR, None, None),
            ("shade", "vs", F::R8Unorm, None, None),
            ("bed", "vs", F::R8Unorm, None, None),
            ("mark_fs", "mark_vs", F::Rg8Unorm, most, Some(vertices(32, S::Instance, &light))),
            ("crater_fs", "mark_vs", HDR, add, Some(vertices(32, S::Instance, &light))),
            ("keep", "vs", HDR, None, None),
            ("shard_fs", "shard_vs", HDR, None, Some(vertices(48, S::Instance, &shard))),
            ("shard_hot", "shard_vs", HDR, add, Some(vertices(48, S::Instance, &shard))),
            ("case_fs", "case_vs", HDR, over, Some(vertices(40, S::Instance, &case))),
            ("case_shape", "case_vs", HDR, None, Some(vertices(40, S::Instance, &case))),
            ("plate_fs", "plate_vs", HDR, most, Some(vertices(48, S::Instance, &shard))),
            ("flare_fs", "flare_vs", HDR, add, Some(vertices(32, S::Instance, &light))),
            ("puff_fs", "puff_vs", HDR, over, Some(vertices(56, S::Instance, &puff))),
            ("light_fs", "light_vs", HDR, add, Some(vertices(32, S::Instance, &light))),
            ("bright", "vs", HDR, None, None),
            ("down", "vs", HDR, None, None),
            ("up", "vs", HDR, add, None),
            ("last", "vs", F::Rgba8Unorm, None, None),
            ("paint", "vs", F::Rgba8Unorm, None, None),
            ("move_view", "vs", F::Rgba8Unorm, None, None),
        ] {
            let strip = matches!(name, "ring_fs" | "many_fs" | "light_fs" | "mark_fs" | "crater_fs" | "puff_fs" | "flare_fs" | "case_fs" | "case_shape");
            let target = Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL });
            let targets = [target.clone(), target];
            let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: None,
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[buffer] },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    targets: &targets[..if matches!(name, "light_fs" | "many_fs" | "shard_fs" | "waves") { 2 } else { 1 }],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: if strip { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList },
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
            pipes.insert(name, pipe);
        }
        let sampler = |mode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("fx"),
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        let noise = tex(device, "fx noise", NOISE, NOISE, F::Rgba8Unorm, U::TEXTURE_BINDING | U::COPY_DST);
        upload(queue, &noise, &noise_tile(), (NOISE, NOISE), 4);
        FxPass {
            pipes,
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fx"),
                size: 256,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            wrap: sampler(wgpu::AddressMode::Repeat),
            clamp: sampler(wgpu::AddressMode::ClampToEdge),
            web: web_tile(device, WEB),
            noise,
            no_model: tex(device, "fx no model", 1, 1, F::R32Uint, U::TEXTURE_BINDING | U::COPY_DST),
            blank: tex(device, "fx blank", 1, 1, HDR, U::TEXTURE_BINDING | U::COPY_DST),
            sized: None,
            tilt: None,
            shores: None,
            models: None,
            more: None,
            clock: Clock::new(device, queue),
            pace: Pace::default(),
            adapts: false,
            stamp: Cell::new(None),
        }
    }

    /// The level of less work, 0 to `LOWEST`, to stay at; or None: it is to follow the time the adapter takes, where that has a clock.
    pub fn set_level(&mut self, level: Option<u32>) {
        self.adapts = level.is_none();
        self.pace = Pace { level: level.unwrap_or(0).min(LOWEST), most: self.pace.most, ..Default::default() };
    }

    /// The adapter does nothing but this window's work.
    pub fn set_alone(&mut self) {
        self.pace.most = TOO_LONG_ALONE;
    }

    pub fn level(&self) -> u32 {
        self.pace.level
    }

    /// Makes what is otherwise made at the first frame that needs it.
    pub fn make_all(&mut self, device: &wgpu::Device) {
        self.more.get_or_insert_with(|| more::More::new(device, &self.noise));
    }

    /// The frame with its effects, after `draw`.
    pub fn shown(&self) -> Option<&wgpu::Texture> {
        self.sized.as_ref().map(|s| if self.tilt.is_some() { &s.moved } else { &s.shown })
    }

    pub fn tilt(&self) -> Option<Tilt> {
        self.tilt
    }

    fn draw_on(&self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, d: Draw<'_>) {
        let [x0, y0, x1, y1] = d.scissor;
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let views: Vec<_> = d.reads.iter().map(|(b, t)| (*b, view(t))).collect();
        let (on, and) = (view(d.on), d.and.map(view));
        self.draw_views(device, enc, &d, &views, &on, and.as_ref());
    }

    fn draw_views(&self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, d: &Draw<'_>, views: &[(u32, wgpu::TextureView)], on: &wgpu::TextureView, and: Option<&wgpu::TextureView>) {
        let [x0, y0, x1, y1] = d.scissor;
        let pipe = &self.pipes[d.pipe];
        let mut entries: Vec<wgpu::BindGroupEntry<'_>> = views.iter().map(|(b, v)| wgpu::BindGroupEntry { binding: *b, resource: wgpu::BindingResource::TextureView(v) }).collect();
        // the bindings a pipeline has are those its shaders use
        let (uniform, wrap, clamp) = match d.pipe {
            "paint" | "keep" => (false, false, false),
            "web" | "ring_fs" | "many_fs" | "shard_fs" | "shard_hot" | "case_fs" | "case_shape" | "plate_fs" | "flare_fs" => (true, false, false),
            "shape" | "shade" | "bed" | "light_fs" => (true, false, true),
            "puff_fs" | "mark_fs" | "crater_fs" => (true, true, false),
            "surf" | "waves" | "water" => (true, true, true),
            "wake_fs" => (true, true, false),
            "bright" | "calm" => (true, false, false),
            "last" | "move_view" => (true, false, true),
            _ => (false, false, true),
        };
        if uniform {
            entries.push(wgpu::BindGroupEntry { binding: 0, resource: self.params.as_entire_binding() });
        }
        for (on, binding, s) in [(wrap, 1, &self.wrap), (clamp, 2, &self.clamp)] {
            if on {
                entries.push(wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(s) });
            }
        }
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(d.pipe), layout: &pipe.get_bind_group_layout(0), entries: &entries });
        let target = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: if d.clear { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store },
            })
        };
        let writes = self.clock.as_ref().zip(self.stamp.get()).and_then(|(c, first)| {
            let ends = d.pipe == "last";
            self.stamp.set(if ends { None } else { Some(false) });
            (first || ends).then(|| wgpu::RenderPassTimestampWrites { query_set: &c.marks, beginning_of_pass_write_index: first.then_some(0), end_of_pass_write_index: ends.then_some(1) })
        });
        let targets: Vec<_> = std::iter::once(on).chain(and).map(target).collect();
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(d.pipe),
            color_attachments: &targets,
            depth_stencil_attachment: None,
            timestamp_writes: writes,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &group, &[]);
        pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
        match d.of {
            Some((b, vertices, instances)) => {
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..vertices, 0..instances);
            }
            None => pass.draw(0..3, 0..1),
        }
    }

    /// The frame's models sent up, and the smaller sizes of what casts shadows made. False: they are too large for the device.
    fn follow_models(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, s: &Shape, wreck: Option<&Wreck<'_>>) -> bool {
        let limit = device.limits().max_texture_dimension_2d as usize;
        if [s.size, s.cast_size, s.reach_size].iter().any(|s| s.0.max(s.1) > limit) {
            return false;
        }
        let same = |m: &Models| (m.pixels.width() as usize, m.pixels.height() as usize) == s.size;
        if !self.models.as_ref().is_some_and(same) {
            self.models = Some(Models::new(device, s));
        }
        let Some(m) = &mut self.models else { return false };
        let size = |t: &wgpu::Texture| (t.width(), t.height());
        send(queue, &m.pixels, &s.pixels, &s.rows, &mut m.rows, [0x80, 0, 0, 0]);
        send(queue, &m.cast, &s.cast, &s.cast_rows, &mut m.cast_rows, [0; 8]);
        upload(queue, &m.reach, wreck.map_or(&s.reach, |p| &p.reach), size(&m.reach), 1);
        if let Some(p) = wreck {
            // they are drawn over the rows sent, and theirs are to be made blank again as those are
            let high = m.cast.height() as usize;
            let rows = p.rows.start.min(high)..p.rows.end.min(high);
            m.cast_rows = if m.cast_rows.is_empty() { rows } else { m.cast_rows.start.min(rows.start)..m.cast_rows.end.max(rows.end) };
        }
        let Some(m) = &self.models else { return false };
        if let Some(p) = wreck {
            let d = Draw { pipe: "plate_fs", on: &m.cast, and: None, clear: false, scissor: [0, 0, m.cast.width(), m.cast.height()], reads: &[], of: Some((p.plates, 36, p.count)) };
            self.draw_views(device, enc, &d, &[], &level(&m.cast, 0), None);
        }
        for i in 1..m.cast.mip_level_count() {
            let scissor = [0, 0, (m.cast.width() >> i).max(1), (m.cast.height() >> i).max(1)];
            let d = Draw { pipe: "halve", on: &m.cast, and: None, clear: true, scissor, reads: &[], of: None };
            self.draw_views(device, enc, &d, &[(13, level(&m.cast, i - 1))], &level(&m.cast, i), None);
        }
        true
    }

    /// The shores and the relief of the frame's map: worked out once for a map, on a thread of their own, as a large map takes some tenths of a
    /// second. Until they are there the water has no effects, unless `wait`.
    fn follow_map(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, ground: &Arc<Ground>, wait: bool) {
        if !self.shores.as_ref().is_some_and(|(g, _)| Arc::ptr_eq(g, ground)) {
            let (tx, rx) = channel();
            let g = ground.clone();
            let limit = device.limits().max_texture_dimension_2d as usize;
            let work = move || {
                let _ = tx.send((
                    Relief::of(&g, limit),
                    Shore::of(&g, limit).map(|s| {
                        let tones = Tones::of(&g, &s);
                        (s, tones)
                    }),
                ));
            };
            // with no thread to be had, the sender is dropped and the map has no shores
            let _ = std::thread::Builder::new().name("fx-shore".into()).spawn(work);
            self.shores = Some((ground.clone(), Shores::Working(rx)));
        }
        let Some((_, state)) = self.shores.as_mut() else { return };
        let Shores::Working(rx) = state else { return };
        let (relief, shore) = if wait { rx.recv().unwrap_or_default() } else {
            match rx.try_recv() {
                Ok(s) => s,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => (None, None),
            }
        };
        let relief = relief.map(|r| {
            let (w, h) = (r.size.0 as u32, r.size.1 as u32);
            let t = tex(device, "fx relief", w, h, HDR, U::TEXTURE_BINDING | U::COPY_DST);
            let bytes: Vec<u8> = r.cells.iter().flat_map(|v| v.to_le_bytes()).collect();
            upload(queue, &t, &bytes, (w, h), 8);
            t
        });
        *state = Shores::Ready(relief, shore.map(|(s, tones)| {
            let (w, h) = (s.size.0 as u32, s.size.1 as u32);
            let cells = tex(device, "fx shore", w, h, F::Rg16Float, U::TEXTURE_BINDING | U::COPY_DST);
            let bytes: Vec<u8> = s.cells.iter().flat_map(|c| [half(c[0]), half(c[1])]).flat_map(u16::to_le_bytes).collect();
            upload(queue, &cells, &bytes, (w, h), 4);
            let (w, h) = (s.open_size.0 as u32, s.open_size.1 as u32);
            let open = tex(device, "fx open", w, h, F::R8Unorm, U::TEXTURE_BINDING | U::COPY_DST);
            upload(queue, &open, &s.open, (w, h), 1);
            let tones = tones.map(|t| {
                let (w, h) = (t.size.0 as u32, t.size.1 as u32);
                [("fx beach", &t.beach), ("fx sea", &t.sea)].map(|(name, v)| {
                    let t = tex(device, name, w, h, F::Rgba8Unorm, U::TEXTURE_BINDING | U::COPY_DST);
                    upload(queue, &t, v.as_flattened(), (w, h), 4);
                    t
                })
            });
            (cells, open, s.map, tones)
        }));
    }

    /// Draws the effects of `fx` over `frame`, whose colours are those of `palette`, into `shown`. False: the frame isn't one it can draw on.
    pub fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &wgpu::Texture, palette: &wgpu::Texture, fx: &FxFrame, wait: bool) -> bool {
        let (w, h) = (frame.width(), frame.height());
        let k = fx.detail.max(1);
        if w % k != 0 || h % k != 0 {
            return false;
        }
        // the frame's own size, and the picture's
        let (size, fine) = ((w / k, h / k), (w, h));
        let (w, h) = size;
        let cut = |v: i32, top: u32| v.clamp(0, top as i32) as u32;
        let area = [cut(fx.view[0], w), cut(fx.view[1], h), cut(fx.view[2], w), cut(fx.view[3], h)];
        if area[0] >= area[2] || area[1] >= area[3] || fx.mask.len() != (fine.0 * fine.1) as usize {
            return false;
        }
        // what takes the shape of things: with none of these nothing is lit or shaded
        // the stains are not marks in the ground: `more` has them
        let marked = fx.marks.iter().any(|m| !m.kind.stains());
        let crowd = crowded(fx.rings.iter().map(|r| r.strength), 8.0, 24.0);
        let asks = more::Asks::of(fx);
        let shaped = asks.shape || !fx.lights.is_empty() || marked || !fx.puffs.is_empty() || fx.shadows.is_some() || !fx.shards.is_empty() || !fx.cases.is_empty();
        if fx.water.is_some() || !fx.wakes.is_empty() || shaped {
            self.follow_map(device, queue, &fx.ground, wait);
        }
        if let Some(ms) = self.clock.as_mut().filter(|_| self.adapts).and_then(|c| c.take(device)) {
            self.pace.note(ms);
        }
        let quality = Quality::at(self.pace.level);
        if self.sized.as_ref().is_none_or(|s| (s.size, s.detail, s.waves) != (size, k, quality.waves)) {
            self.sized = Some(Sized::new(device, size, k, quality.waves));
        }
        if self.web.width() != quality.web {
            self.web = web_tile(device, quality.web);
        }
        let measured = self.adapts && self.clock.as_ref().is_some_and(|c| c.due.is_none());
        self.stamp.set(measured.then_some(true));
        self.tilt = Tilt::of(area.map(|v| v as i32), fx.shake);
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("fx") });
        let area_fine = area.map(|v| v * k);
        let inner = (((area[2] - area[0]) * k) as usize, ((area[3] - area[1]) * k) as usize);
        let shape = fx.shape.as_ref().filter(|s| shaped && s.size == inner);
        let buffer = |v: &[f32]| {
            let bytes: Vec<u8> = v.iter().flat_map(|v| v.to_le_bytes()).collect();
            device.create_buffer_init(&BufferInitDescriptor { label: Some("fx"), contents: &bytes, usage: wgpu::BufferUsages::VERTEX })
        };
        let pieces = (!fx.shards.is_empty()).then(|| buffer(&shards(&fx.shards)));
        let count = fx.shards.len() as u32;
        let brass = (!fx.cases.is_empty()).then(|| buffer(&cases(&fx.cases)));
        let casting = pieces.as_ref().filter(|_| fx.shadows.is_some());
        // wreckage in a view with no model casts shadows too
        let bare = (casting.is_some() && shape.is_none()).then(|| Shape::bare(inner, k as usize));
        let shape = shape.or(bare.as_ref());
        let wreck = casting.zip(shape).map(|(b, s)| Wreck::of(b, fx, area, s));
        let shape = shape.filter(|s| self.follow_models(device, queue, &mut enc, s, wreck.as_ref()));
        let top = fx.shards.iter().filter(|_| wreck.is_some()).fold(shape.map_or(0.0, |s| s.top), |t, s| t.max(s.h + s.size));
        let field = shape.map_or([1.0; 2], |s| [(s.cast_size.0 * CAST) as f32, (s.cast_size.1 * CAST) as f32]);
        let lens = flares(fx, area, w as usize, k as usize);
        if asks.any {
            self.more.get_or_insert_with(|| more::More::new(device, &self.noise)).begin(queue, &mut enc, fx, area, size, k);
        }
        let more = self.more.as_ref().filter(|_| asks.any);
        let Some(s) = self.sized.as_ref() else { return false };
        upload(queue, &s.mask, &fx.mask, fine, 1);
        let shores = match &self.shores {
            Some((_, Shores::Ready(_, Some(s)))) => Some(s),
            _ => None,
        };
        let relief = match &self.shores {
            Some((_, Shores::Ready(Some(r), _))) if shaped => Some(r),
            _ => None,
        };
        let models = self.models.as_ref().filter(|_| shape.is_some());
        let sun = fx.shadows.filter(|s| s.strength > 0.0);
        let smoky = !fx.puffs.is_empty() || asks.smoke;
        let ribbon = ribbons(&fx.wakes);
        let water = shores.is_some() && (fx.water.is_some() || !ribbon.is_empty());
        // with no glow asked for, that of the holograms alone
        let bright = fx.glow.is_some_and(|g| g.0 > 0.0);
        let glow = fx.glow.filter(|_| bright).or(asks.glow.then_some((0.8, 24.0)));
        let levels = glow.map_or(0, |g| ((g.1.max(2.0) / 2.0).log2().ceil() as usize + 1).clamp(2, LEVELS));
        let wet = fx.water.unwrap_or(crate::fx::Water { time: 0.0, caustics: 0.0, scale: 48.0, surf: 0.0, surf_reach: 0.0, shallows: 0.0 });
        let flag = |on: bool| on as i32 as f32;
        let map = shores.map_or([1.0, 1.0], |s| s.2);
        // The corner is where the view's is, also when that is outside the frame.
        let corner = [(fx.camera.0 + area[0] as i32 - fx.view[0]) as f32, (fx.camera.1 + area[1] as i32 - fx.view[1]) as f32];
        let turn = self.tilt.map_or([1.0, 0.0], |t| t.turn);
        let mut p: Vec<u8> = area_fine.iter().flat_map(|v| (*v as i32).to_le_bytes()).collect();
        for v in [
            [corner[0], corner[1], map[0], map[1]],
            [wet.time, wet.caustics, wet.scale, wet.surf],
            [wet.surf_reach, flag(!ribbon.is_empty()), flag(shores.is_some()), flag(water)],
            [glow.map_or(0.0, |g| g.0), 1.0 / levels.max(1) as f32, flag(!fx.lights.is_empty()), flag(!fx.rings.is_empty() || asks.bend)],
            [w as f32, h as f32, field[0], field[1]],
            self.tilt.map_or([0.0; 4], |t| [t.shown[0], t.shown[1], t.middle[0], t.middle[1]]),
            [turn[0], turn[1], flag(!lens.is_empty()), flag(fx.crisp)],
            [fx.ground.sea as f32, flag(relief.is_some()), flag(models.is_some()), top],
            sun.map_or([0.0; 4], |s| [s.strength.min(1.0), s.softness.clamp(0.3, 24.0), 1.0, flag(s.lights)]),
            [relief.map_or(1.0, |r| r.width() as f32), relief.map_or(1.0, |r| r.height() as f32), flag(marked), flag(smoky)],
            [k as f32, quality.waves as f32, quality.step, flag(quality.rich)],
            [quality.web as f32 / 24.0, flag(bright), if shores.is_some_and(|s| s.3.is_some()) { wet.shallows } else { 0.0 }, 0.0],
            fx.grade.map_or([0.0; 4], |g| [g.hue, g.saturation, g.contrast, 1.0]),
            fx.grade.map_or([0.0; 4], |g| g.flash),
            [crowd, crowded(fx.lights.iter().map(|l| l.rgb.iter().fold(0.0, |a: f32, b| a.max(*b)) * l.radius), 10.0, 40.0), 0.0, 0.0],
        ] {
            v.iter().for_each(|v| p.extend_from_slice(&v.to_le_bytes()));
        }
        queue.write_buffer(&self.params, 0, &p);
        // the picture that moves, when it isn't the frame as it is
        let plain = frame;
        let mut frame = frame;
        if let Some(under) = fx.under.as_ref().filter(|u| self.tilt.is_some() && u.len() == (fine.0 * fine.1) as usize) {
            upload(queue, &s.under_index, under, fine, 1);
            self.draw_on(device, &mut enc, Draw { pipe: "paint", on: &s.under, and: None, clear: true, scissor: [0, 0, fine.0, fine.1], reads: &[(23, &s.under_index), (24, palette)], of: None });
            frame = &s.under;
        }
        let e = &mut enc;
        // everything outside the view is the frame's, with what lies over a moved view too (the frame-rate counter)
        e.copy_texture_to_texture(plain.as_image_copy(), s.shown.as_image_copy(), wgpu::Extent3d { width: fine.0, height: fine.1, depth_or_array_layers: 1 });
        let halves = [area[0] / 2, area[1] / 2, area[2].div_ceil(2), area[3].div_ceil(2)];
        let blank = &self.blank;
        let (pixels, cast, reach) = models.map_or((&self.no_model, blank, blank), |m| (&m.pixels, &m.cast, &m.reach));
        let what = if shaped { &s.shape } else { blank };
        if shaped {
            let reads = [(14, relief.unwrap_or(blank)), (15, pixels)];
            self.draw_on(device, e, Draw { pipe: "shape", on: &s.shape, and: None, clear: true, scissor: area_fine, reads: &reads, of: None });
            let craters: Vec<f32> = fx.marks.iter().filter(|m| m.kind == MarkKind::Crater).flat_map(|m| [m.a[0], m.a[1], m.a[0], m.a[1], m.half, 0.0, m.alpha, 3.0]).collect();
            if !craters.is_empty() && !fx.lights.is_empty() {
                let b = buffer(&craters);
                let reads = [(3, &s.mask), (8, &self.noise), (15, pixels)];
                self.draw_on(device, e, Draw { pipe: "crater_fs", on: &s.shape, and: None, clear: false, scissor: area_fine, reads: &reads, of: Some((&b, 4, craters.len() as u32 / 8)) });
            }
        }
        let bed = sun.is_some() && relief.is_some() && fx.ground.sea > 0;
        if bed {
            let reads = [(14, relief.unwrap_or(blank)), (16, cast), (17, reach)];
            self.draw_on(device, e, Draw { pipe: "bed", on: &s.bed, and: None, clear: true, scissor: area, reads: &reads, of: None });
        }
        let bed = if bed { &s.bed } else { blank };
        let mut scene = frame;
        if let Some((cells, open, _, tones)) = shores.filter(|_| water) {
            self.draw_on(device, e, Draw { pipe: "web", on: &self.web, and: None, clear: true, scissor: [0, 0, quality.web, quality.web], reads: &[], of: None });
            self.draw_on(device, e, Draw { pipe: "surf", on: &s.surface, and: None, clear: true, scissor: area, reads: &[(5, cells), (6, open), (8, &self.noise)], of: None });
            if !ribbon.is_empty() {
                let b = buffer(&ribbon);
                self.draw_on(device, e, Draw { pipe: "wake_fs", on: &s.surface, and: None, clear: false, scissor: area, reads: &[(8, &self.noise)], of: Some((&b, ribbon.len() as u32 / 7, 1)) });
            }
            let (beach, sea) = tones.as_ref().map_or((blank, blank), |[b, s]| (b, s));
            let r = quality.waves;
            let coarse = [area[0] / r, area[1] / r, area[2].div_ceil(r), area[3].div_ceil(r)];
            let reads = [(5, cells), (7, &self.web), (8, &self.noise), (9, &s.surface), (26, bed)];
            self.draw_on(device, e, Draw { pipe: "waves", on: &s.web_light, and: Some(&s.wave), clear: true, scissor: coarse, reads: &reads, of: None });
            let reads = [(3, &s.mask), (4, frame), (5, cells), (8, &self.noise), (18, what), (27, &s.web_light), (28, &s.wave), (29, beach), (30, sea)];
            // only its pixels in the view are read
            self.draw_on(device, e, Draw { pipe: "water", on: &s.scene, and: None, clear: true, scissor: area_fine, reads: &reads, of: None });
            scene = &s.scene;
        }
        if let Some(m) = more.filter(|_| asks.land) {
            scene = m.land(e, scene, &s.mask, what, palette);
        }
        let mut bend = &self.blank;
        if !fx.rings.is_empty() {
            let v: Vec<f32> = fx.rings.iter().flat_map(|r| [r.at[0], r.at[1], r.radius, r.width, r.strength]).collect();
            let b = buffer(&v);
            let of = Some((&b, 4, fx.rings.len() as u32));
            if crowd > 0.0 {
                let [sum, by] = s.many.get_or_init(|| ["fx rings", "fx rings by strength"].map(|n| tex(device, n, s.bend.width(), s.bend.height(), HDR, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING)));
                self.draw_on(device, e, Draw { pipe: "many_fs", on: sum, and: Some(by), clear: true, scissor: area, reads: &[], of });
                self.draw_on(device, e, Draw { pipe: "calm", on: &s.bend, and: None, clear: true, scissor: area, reads: &[(10, by), (13, sum)], of: None });
            } else {
                self.draw_on(device, e, Draw { pipe: "ring_fs", on: &s.bend, and: None, clear: true, scissor: area, reads: &[], of });
            }
            bend = &s.bend;
        }
        if let Some(m) = more.filter(|_| asks.bend) {
            m.bend(e, &s.bend, what, fx.rings.is_empty());
            bend = &s.bend;
        }
        if (pieces.is_some() || brass.is_some()) && !std::ptr::eq(scene, &s.scene) {
            self.draw_on(device, e, Draw { pipe: "keep", on: &s.scene, and: None, clear: true, scissor: area_fine, reads: &[(4, scene)], of: None });
            scene = &s.scene;
        }
        if let Some(b) = &pieces {
            self.draw_on(device, e, Draw { pipe: "shard_fs", on: &s.scene, and: Some(&s.shape), clear: false, scissor: area_fine, reads: &[(3, &s.mask), (15, pixels)], of: Some((b, 36, count)) });
        }
        if let Some(b) = &brass {
            for (pipe, on) in [("case_fs", &s.scene), ("case_shape", &s.shape)] {
                let of = Some((b, 4, fx.cases.len() as u32));
                self.draw_on(device, e, Draw { pipe, on, and: None, clear: false, scissor: area_fine, reads: &[(3, &s.mask), (15, pixels)], of });
            }
        }
        if sun.is_some() {
            let reads = [(14, relief.unwrap_or(blank)), (16, cast), (17, reach), (18, &s.shape)];
            self.draw_on(device, e, Draw { pipe: "shade", on: &s.shade, and: None, clear: true, scissor: area_fine, reads: &reads, of: None });
        }
        if marked {
            let kind = |k| match k {
                MarkKind::Tread => 0.0,
                MarkKind::Wheel => 1.0,
                MarkKind::Foot => 2.0,
                MarkKind::Crater => 3.0,
                MarkKind::Scorch | MarkKind::Oil => -1.0,
            };
            let v: Vec<f32> = fx.marks.iter().filter(|m| !m.kind.stains()).flat_map(|m| [m.a[0], m.a[1], m.b[0], m.b[1], m.half, m.phase, m.alpha, kind(m.kind)]).collect();
            let b = buffer(&v);
            self.draw_on(device, e, Draw { pipe: "mark_fs", on: &s.mark, and: None, clear: true, scissor: area_fine, reads: &[(8, &self.noise)], of: Some((&b, 4, v.len() as u32 / 8)) });
        }
        if let Some(m) = more.filter(|_| asks.smoke) {
            m.trails(e, &s.smoke, what);
        }
        if !fx.puffs.is_empty() {
            let b = buffer(&puffs(&fx.puffs, &fx.lights));
            let reads = [(8, &self.noise), (18, &s.shape)];
            self.draw_on(device, e, Draw { pipe: "puff_fs", on: &s.smoke, and: None, clear: !asks.smoke, scissor: halves, reads: &reads, of: Some((&b, 4, fx.puffs.len() as u32)) });
        }
        let (mut light, mut shine) = (blank, blank);
        if !fx.lights.is_empty() {
            let v = lamps(&fx.lights, ((area[2] - area[0]) * (area[3] - area[1])) as f32, &quality, sun.is_some_and(|s| s.lights) && models.is_some());
            let b = buffer(&v);
            self.draw_on(device, e, Draw { pipe: "light_fs", on: &s.light, and: Some(&s.shine), clear: true, scissor: area_fine, reads: &[(16, cast), (18, &s.shape)], of: Some((&b, 4, v.len() as u32 / 8)) });
            (light, shine) = (&s.light, &s.shine);
        }
        let mut glows = &self.blank;
        if levels > 0 {
            let whole = |t: &wgpu::Texture| [0, 0, t.width(), t.height()];
            if bright {
                self.draw_on(device, e, Draw { pipe: "bright", on: &s.glow[0], and: None, clear: true, scissor: halves, reads: &[(3, &s.mask), (4, frame)], of: None });
            }
            if let Some(m) = more.filter(|_| asks.glow) {
                m.glow(e, &s.glow[0], &s.mask, what, !bright);
            }
            if let Some(b) = pieces.as_ref().filter(|_| bright && fx.shards.iter().any(|s| s.heat > 0.02)) {
                self.draw_on(device, e, Draw { pipe: "shard_hot", on: &s.glow[0], and: None, clear: false, scissor: halves, reads: &[(3, &s.mask), (15, pixels)], of: Some((b, 36, count)) });
            }
            for i in 1..levels {
                self.draw_on(device, e, Draw { pipe: "down", on: &s.glow[i], and: None, clear: true, scissor: whole(&s.glow[i]), reads: &[(13, &s.glow[i - 1])], of: None });
            }
            for i in (1..levels).rev() {
                self.draw_on(device, e, Draw { pipe: "up", on: &s.glow[i - 1], and: None, clear: false, scissor: whole(&s.glow[i - 1]), reads: &[(13, &s.glow[i])], of: None });
            }
            glows = &s.glow[0];
        }
        if !lens.is_empty() {
            let b = buffer(&lens);
            self.draw_on(device, e, Draw { pipe: "flare_fs", on: &s.flare, and: None, clear: true, scissor: halves, reads: &[], of: Some((&b, 4, lens.len() as u32 / 8)) });
        }
        let when = |on: bool, t| if on { t } else { blank };
        let reads = [
            (3, &s.mask), (4, scene), (10, bend), (11, light), (12, glows), (18, what), (19, when(sun.is_some(), &s.shade)),
            (20, when(marked, &s.mark)), (21, when(smoky, &s.smoke)), (22, shine), (26, bed),
            (25, when(!lens.is_empty(), &s.flare)),
        ];
        self.draw_on(device, e, Draw { pipe: "last", on: &s.shown, and: None, clear: false, scissor: area_fine, reads: &reads, of: None });
        if self.tilt.is_some() {
            let all = wgpu::Extent3d { width: fine.0, height: fine.1, depth_or_array_layers: 1 };
            e.copy_texture_to_texture(s.shown.as_image_copy(), s.moved.as_image_copy(), all);
            self.draw_on(device, e, Draw { pipe: "move_view", on: &s.moved, and: None, clear: false, scissor: area_fine, reads: &[(3, &s.mask), (4, plain), (13, &s.shown)], of: None });
        }
        if let Some(c) = self.clock.as_mut().filter(|_| measured) {
            enc.resolve_query_set(&c.marks, 0..2, &c.made, 0);
            enc.copy_buffer_to_buffer(&c.made, 0, &c.read, 0, 16);
        }
        queue.submit([enc.finish()]);
        if let Some(c) = self.clock.as_mut().filter(|_| measured) {
            c.start();
        }
        true
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod pace_tests {
    use super::*;

    #[test]
    fn a_few_are_no_crowd_and_weak_ones_hardly_count() {
        let of = |v: &[f32]| crowded(v.iter().copied(), 8.0, 24.0);
        assert_eq!((of(&[]), of(&[50.0]), of(&[9.0; 8]), of(&[0.0; 90]), of(&[9.0; 24]), of(&[9.0; 64])), (0.0, 0.0, 0.0, 0.0, 1.0, 1.0));
        let mut near = vec![0.2; 60];
        near.push(50.0);
        assert_eq!(of(&near), 0.0);
        assert!((1..100).all(|n| of(&vec![3.0; n]) <= of(&vec![3.0; n + 1])));
    }

    #[test]
    fn a_slow_adapter_gets_less_work_and_a_fast_one_all_of_it() {
        let run = |p: &mut Pace, n: usize, ms: [f32; 4]| (0..n).for_each(|_| {
            p.note(ms[p.level as usize]);
        });
        let mut p = Pace::default();
        run(&mut p, 500, [4.0, 2.0, 1.0, 0.5]);
        assert_eq!(p.level, 0);
        run(&mut p, 100, [60.0, 25.0, 12.0, 8.0]);
        assert_eq!(p.level, 3);
        // it stays where it fits, and goes back up when there is room again
        run(&mut p, 5000, [60.0, 25.0, 12.0, 5.0]);
        assert_eq!(p.level, 3);
        run(&mut p, 20000, [2.0, 1.0, 1.0, 1.0]);
        assert_eq!(p.level, 0);
        // an adapter of its own may take longer, and still not too long
        let mut p = Pace { most: TOO_LONG_ALONE, ..Default::default() };
        run(&mut p, 500, [16.0, 12.0, 11.0, 10.0]);
        assert_eq!(p.level, 0);
        run(&mut p, 100, [60.0, 25.0, 12.0, 8.0]);
        assert_eq!(p.level, 2);
        // one that is too slow just above goes there ever more rarely
        let mut p = Pace::default();
        let mut turns = 0;
        for _ in 0..20000 {
            turns += p.note([20.0, 2.5, 1.0, 1.0][p.level as usize]) as u32;
        }
        assert!(turns < 20, "{turns}");
    }
}
