//! What the effects pass is given with a frame (`fxpass`), and the shores of a map, worked out on the processor.
//!
//! The pass is an extra of the host's for the scripts of mods (`specs/client-lua.md`). A frame without it goes the way of
//! section 4.4 and nothing here is made or run.

use std::sync::{Arc, Mutex, OnceLock};

/// `FxFrame::mask`: how much of an effect a pixel takes: none (the interface, unexplored ground), a part (under the gray of the
/// fog of war) or all.
pub const SEEN: u8 = 3;
pub const SEEN_NONE: u8 = 0;
pub const SEEN_DIM: u8 = 1;
pub const SEEN_FULL: u8 = 2;
/// The pixel is still the terrain's own.
pub const GROUND: u8 = 4;
/// The pixel gives light.
pub const EMISSIVE: u8 = 8;
/// With `EMISSIVE`: a beam's or a lightning's, whose line is thin and is to glow all the same.
pub const BEAM: u8 = 16;
/// The pixel is of something that a moved view leaves where it is.
pub const STILL: u8 = 32;
/// Of a picture of an explosion, a flame or a shell, which hides what flies behind it (`Shard`).
pub const BLAST: u8 = 64;
/// Of the white light of an explosion: a pixel of what flies isn't drawn on it. Where the light is weaker fewer pixels have it.
pub const FLASH: u8 = 128;

/// The map's ground: a height for each corner of its cells of 16 by 16 pixels, and the level of the sea.
#[derive(Debug, Default)]
pub struct Ground {
    pub width: u32,
    pub depth: u32,
    pub sea: u8,
    pub heights: Vec<u8>,
    /// The mean colour of each block of `ART` by `ART` pixels of the map's picture, row by row; empty when it isn't known.
    pub art: Vec<[u8; 3]>,
}

/// The side of a block of `Ground::art` in pixels.
pub const ART: usize = 8;

#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub at: [f32; 2],
    /// Its height on the map's scale.
    pub h: f32,
    pub radius: f32,
    pub rgb: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub at: [f32; 2],
    pub radius: f32,
    pub width: f32,
    pub strength: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Wake {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub half: [f32; 2],
    pub height: [f32; 2],
    pub foam: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub at: [f32; 2],
    pub h: f32,
    pub radius: f32,
    pub alpha: f32,
    pub rgb: [f32; 3],
    pub seed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Tread,
    Wheel,
    Foot,
    /// `half` is its radius, `a` its middle.
    Crater,
    /// As `Crater`: a burn with ragged rays, and a dark stain with a faint sheen. `fxpass::more` draws these two.
    Scorch,
    Oil,
}

impl MarkKind {
    /// It colours the ground and has no relief.
    pub fn stains(self) -> bool {
        matches!(self, MarkKind::Scorch | MarkKind::Oil)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub kind: MarkKind,
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub half: f32,
    pub phase: f32,
    pub alpha: f32,
}

/// A camera's lens flare on something bright.
#[derive(Clone, Copy, Debug)]
pub struct Flare {
    pub at: [f32; 2],
    pub size: f32,
    pub strength: f32,
    pub rgb: [f32; 3],
}

/// A flying piece of wreckage: a solid plate `size` long, turned by the angles about the map's x, y and z axes.
#[derive(Clone, Copy, Debug)]
pub struct Shard {
    pub at: [f32; 2],
    pub h: f32,
    pub size: f32,
    pub turn: [f32; 3],
    pub rgb: [f32; 3],
    /// 0 to 1: how much it glows.
    pub heat: f32,
}

/// A cartridge case in the air or on the ground: a flat picture of one from its side, its base at one end of its `length` and its open
/// mouth at the other. `angle` is where the mouth points on the screen, clockwise from the right; `thick` a part of the length.
#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub at: [f32; 2],
    pub h: f32,
    pub length: f32,
    pub angle: f32,
    pub rgb: [f32; 3],
    pub thick: f32,
    /// 0 to 1: how much it hides.
    pub alpha: f32,
}

/// Shadows cast from `FxFrame::shape`.
#[derive(Clone, Copy, Debug)]
pub struct Shadows {
    pub strength: f32,
    /// About how many pixels wide the edge of the shadow of a thing 50 pixels up is.
    pub softness: f32,
    /// The strongest lights cast them too.
    pub lights: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Water {
    pub time: f32,
    pub caustics: f32,
    pub scale: f32,
    pub surf: f32,
    pub surf_reach: f32,
    pub shallows: f32,
}

/// The view moved as a whole: turned by `angle` radians, clockwise on the screen, about its middle, moved by (x, y) pixels, and
/// enlarged by just enough to leave no bare edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shake {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
}

/// Where a pixel of a moved view shows the picture. The pass and the pointer both go by it, so that a click is at what is seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tilt {
    view: [i32; 4],
    /// The middle of the picture as it is shown, and as it is.
    pub shown: [f32; 2],
    pub middle: [f32; 2],
    /// The cosine and the sine of the turn, over the enlargement.
    pub turn: [f32; 2],
}

impl Tilt {
    /// None for a view that is not moved.
    pub fn of(view: [i32; 4], s: Shake) -> Option<Tilt> {
        let finite = [s.x, s.y, s.angle].iter().all(|v| v.is_finite());
        if s == Shake::default() || !finite || view[0] >= view[2] || view[1] >= view[3] {
            return None;
        }
        let half = [(view[2] - view[0]) as f32 / 2.0, (view[3] - view[1]) as f32 / 2.0];
        let middle = [view[0] as f32 + half[0], view[1] as f32 + half[1]];
        let (sin, cos) = s.angle.sin_cos();
        // The view's corners, moved back, are to be on the picture. The greatest need of any is a continuous function of the
        // shake, 1 for none, so the size never jumps.
        let mut size = 1f32;
        for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let d = [i * half[0] - s.x, j * half[1] - s.y];
            size = size.max((cos * d[0] + sin * d[1]).abs() / half[0]).max((cos * d[1] - sin * d[0]).abs() / half[1]);
        }
        Some(Tilt { view, shown: [middle[0] + s.x, middle[1] + s.y], middle, turn: [cos / size, sin / size] })
    }

    /// The same for a frame with `k` pixels to each one, each way.
    pub fn finer(&self, k: u32) -> Tilt {
        let by = |v: [f32; 2]| v.map(|v| v * k as f32);
        Tilt { view: self.view.map(|v| v * k as i32), shown: by(self.shown), middle: by(self.middle), turn: self.turn }
    }

    /// The place on the picture that is shown at a place of the frame.
    pub fn source(&self, p: [f32; 2]) -> [f32; 2] {
        let d = [p[0] - self.shown[0], p[1] - self.shown[1]];
        let [c, s] = self.turn;
        [self.middle[0] + c * d[0] + s * d[1], self.middle[1] + c * d[1] - s * d[0]]
    }

    /// The pixel of the picture under the pointer at a pixel of a frame of `size`: another one only in the view. At the
    /// frame's own edge, which scrolls the map, the pointer is where it is; and from nowhere else is it taken there.
    pub fn pointer(&self, (x, y): (i32, i32), size: (i32, i32)) -> (i32, i32) {
        let v = self.view;
        let edge = x <= 0 || y <= 0 || x >= size.0 - 1 || y >= size.1 - 1;
        if x < v[0] || y < v[1] || x >= v[2] || y >= v[3] || edge {
            return (x, y);
        }
        let p = self.source([x as f32 + 0.5, y as f32 + 0.5]);
        let within = |p: f32, low: i32, high: i32, side: i32| (p.floor() as i32).min(high.min(side - 1) - 1).max(low.max(1));
        (within(p[0], v[0], v[2], size.0), within(p[1], v[1], v[3], size.1))
    }
}

/// Hot air that bends what is behind it by up to `strength` pixels, in a circle at height `h`.
#[derive(Clone, Copy, Debug)]
pub struct Haze {
    pub at: [f32; 2],
    pub h: f32,
    pub radius: f32,
    pub strength: f32,
}

/// A piece of a ribbon of vapour in the air. Pieces with an end at the same place join there.
#[derive(Clone, Copy, Debug)]
pub struct Trail {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub half: [f32; 2],
    pub height: [f32; 2],
    pub alpha: [f32; 2],
    pub rgb: [f32; 3],
}

/// `heading` is on the screen in radians, 0 to the right, clockwise.
#[derive(Clone, Copy, Debug)]
pub struct Wind {
    pub time: f32,
    pub strength: f32,
    pub heading: f32,
}

/// A blast's push in a band about a circle.
#[derive(Clone, Copy, Debug)]
pub struct Gust {
    pub at: [f32; 2],
    pub radius: f32,
    pub width: f32,
    pub strength: f32,
}

/// A unit being built, whose pixels `FxFrame::built` names. `foot` and `top` are the heights on the map's scale where it begins and ends.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    /// Around its pixels in the frame: x0, y0, x1, y1, the last two exclusive.
    pub area: [i32; 4],
    pub foot: f32,
    pub top: f32,
    pub progress: f32,
    pub strength: f32,
    pub rgb: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct Grade {
    pub hue: f32,
    pub saturation: f32,
    pub contrast: f32,
    pub flash: [f32; 4],
}

/// The effects of one frame.
#[derive(Clone, Debug, Default)]
pub struct FxFrame {
    /// x0, y0, x1, y1 of the battle view in the frame, the last two exclusive.
    pub view: [i32; 4],
    /// The map's pixel at the view's top left corner.
    pub camera: (i32, i32),
    /// The same `Arc` for as long as the map is the same.
    pub ground: Arc<Ground>,
    /// A byte for each pixel of the frame: `SEEN`, `GROUND`, `EMISSIVE`, `BEAM`, `STILL`, `BLAST`, `FLASH`.
    pub mask: Vec<u8>,
    pub lights: Vec<Light>,
    pub rings: Vec<Ring>,
    pub wakes: Vec<Wake>,
    /// Strength and radius in pixels.
    pub glow: Option<(f32, f32)>,
    pub water: Option<Water>,
    pub shake: Shake,
    /// For a moved view with pixels that stay (`STILL`): the frame without what those show, in the palette's numbers. The view is made of
    /// it, and the pixels that stay are the frame's own.
    pub under: Option<Vec<u8>>,
    pub puffs: Vec<Puff>,
    pub marks: Vec<Mark>,
    pub flares: Vec<Flare>,
    pub shards: Vec<Shard>,
    pub cases: Vec<Case>,
    /// The frame's picture, `mask`, `under` and `shape` have this many pixels to one of the frame's, each way (0 is 1 too). All places and
    /// sizes, `view`'s too, are in the frame's.
    pub detail: u32,
    /// The picture's own pixels are never blended: moved, bent and scaled, each is the nearest one.
    pub crisp: bool,
    /// None too while the frame has the game's own flat shadows.
    pub shadows: Option<Shadows>,
    /// The models of the frame; with none, all of it is ground to the lights.
    pub shape: Option<Shape>,
    /// In seconds; it stands still while the game is paused.
    pub time: f32,
    pub hazes: Vec<Haze>,
    pub trails: Vec<Trail>,
    pub wind: Option<Wind>,
    pub gusts: Vec<Gust>,
    pub builds: Vec<Build>,
    /// With `builds`, two bytes for each pixel of the picture: which of them shows there, counted from 1, or 0; and the number in
    /// the palette of what is behind it.
    pub built: Option<Vec<u8>>,
    pub grade: Option<Grade>,
}

/// The way to the sun in map axes (x to the right, y up, z down the screen), as in the `light` of the game's model items
/// (`specs/presentation-battle.md`, 4.C.9), not of length 1.
pub const SUN: [f32; 3] = [-0.8, 1.0, 0.25];

/// The side in pixels of a texel of `Shape::cast`, and of a block of `Shape::reach`.
pub const CAST: usize = 2;
pub const BLOCK: usize = 16;
/// Rows of the map past the view's lower edge that its pixels may show: the tallest thing's height by half.
const BEYOND: usize = 256;

/// Bytes whose memory is used again for a later frame's: a frame's are some megabytes, and new memory costs more than filling it.
#[derive(Clone, Debug, Default)]
pub struct Plane(Vec<u8>);

static SPARE: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

impl Plane {
    /// `size` bytes, of any value.
    fn any(size: usize) -> Plane {
        let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
        // the least that is large enough
        let best = (0..spare.len()).filter(|&i| spare[i].capacity() >= size).min_by_key(|&i| spare[i].capacity());
        let mut v = best.map(|i| spare.swap_remove(i)).unwrap_or_default();
        drop(spare);
        v.resize(size, 0);
        Plane(v)
    }
}

impl Drop for Plane {
    fn drop(&mut self) {
        let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
        // those of the frames under way: two each of the one drawn, the one waiting and the one shown
        if self.0.capacity() > 0 && spare.len() < 6 {
            spare.push(std::mem::take(&mut self.0));
        }
    }
}

impl std::ops::Deref for Plane {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.0
    }
}

/// The models of the view: what each pixel shows of them, and the same as things standing on the map, to cast shadows.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    /// The part of the picture in the view, in its own pixels.
    pub size: (usize, usize),
    /// For each of its pixels, four bytes: the x and z of the normal times 127, and the height in sixteenths of a pixel, the low
    /// byte first. An x of -128: no model's.
    /// Only the rows of `rows` are there: no other has a model.
    pub pixels: Plane,
    pub rows: std::ops::Range<usize>,
    /// Over the map from the view's corner on, as 16-bit floats of four parts to a texel: whether a model stands there and its top,
    /// and whether one flies there and its top.
    pub cast_size: (usize, usize),
    pub cast: Plane,
    pub cast_rows: std::ops::Range<usize>,
    /// 255 for a block of the frame where a model or its shadow may be.
    pub reach_size: (usize, usize),
    pub reach: Vec<u8>,
    /// The highest top.
    pub top: f32,
}

const MOST_THREADS: usize = 6;

/// Pixels done at a time: a whole number of texels at a detail of 1 to 4.
const RUN: usize = 48;

/// How many threads a job over so many pixels is worth: a thread costs about as much as some tens of thousands of them.
fn threads(pixels: usize) -> usize {
    static CORES: OnceLock<usize> = OnceLock::new();
    let cores = *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    (pixels / 100_000 + 1).min(MOST_THREADS).min((cores / 2).max(1))
}

fn any_model(n: &[[i8; 4]]) -> bool {
    n.iter().fold(0, |a, n| a | u32::from_ne_bytes(n.map(|v| v as u8))) != 0
}

/// The sizes of what a `Band` holds: the texels of `Shape::cast`, the blocks, the map's rows, and the picture's pixels to one of the frame's.
struct Tops {
    cast: (usize, usize),
    blocks: (usize, usize),
    rows: usize,
    k: usize,
}

impl Tops {
    /// The row of the map that a point stands on which is `t` sixteenths high and shows in row `y`.
    fn row(&self, y: usize, t: u16) -> usize {
        (y + t as usize / 32).min(self.rows - 1)
    }
}

/// What some rows of the picture tell of the things that cast shadows.
struct Band {
    /// The texels to a row.
    wide: usize,
    /// The tops in sixteenths, for each texel; and the rows of them that have one.
    tops: Vec<u16>,
    rows: std::ops::Range<usize>,
    /// Which heights each block has, a bit for each 8 pixels, and its highest.
    has: Vec<u64>,
    high: Vec<u16>,
}

/// Those of the last frame, whose memory is used again.
static BANDS: Mutex<Vec<Band>> = Mutex::new(Vec::new());

impl Band {
    fn new(s: &Tops) -> Band {
        let (texels, blocks) = (s.cast.0 * s.cast.1, s.blocks.0 * s.blocks.1);
        let kept = BANDS.lock().unwrap_or_else(|e| e.into_inner()).pop().filter(|b| b.wide == s.cast.0 && b.tops.len() == texels && b.has.len() == blocks);
        let Some(mut b) = kept else {
            return Band { wide: s.cast.0, tops: vec![0; texels], rows: s.cast.1..0, has: vec![0; blocks], high: vec![0; blocks] };
        };
        // only the rows it wrote are to be made blank
        if !b.rows.is_empty() {
            b.tops[b.rows.start * b.wide..b.rows.end * b.wide].fill(0);
        }
        b.rows = s.cast.1..0;
        b.has.fill(0);
        b.high.fill(0);
        b
    }

    /// A row of the picture, `y` in the frame's: `out` gets its pixels in the pass's form, and the band what it casts.
    // Kept a function of its own: made part of the thread's closure its loops were no longer of vectors, and took three times as long.
    #[inline(never)]
    fn row(&mut self, s: &Tops, y: usize, normals: &[[i8; 4]], heights: &[u16], out: &mut [[u8; 4]]) {
        const NONE: u32 = 0x80;
        for (run, ((n, t), out)) in normals.chunks(RUN).zip(heights.chunks(RUN)).zip(out.chunks_mut(RUN)).enumerate() {
            if !any_model(n) {
                out.fill(NONE.to_le_bytes());
                continue;
            }
            // in small loops over arrays of one size, which the compiler makes of vectors
            let (mut ns, mut ts) = ([0u32; RUN], [0u16; RUN]);
            ns.iter_mut().zip(n).for_each(|(a, n)| *a = u32::from_le_bytes(n.map(|v| v as u8)));
            ts[..t.len()].copy_from_slice(t);
            ts.iter_mut().for_each(|t| *t = (*t).max(1));
            let part = |shift: u32| std::array::from_fn::<f32, RUN, _>(|i| ((ns[i] << shift) as i32 >> 24) as f32);
            let (a, b, c) = (part(24), part(16), part(8));
            // one between the normals of a face's corners is shorter than they are
            let long: [f32; RUN] = std::array::from_fn(|i| 127.0 / (a[i] * a[i] + b[i] * b[i] + c[i] * c[i]).sqrt());
            let whole = |v: &[f32; RUN]| std::array::from_fn::<i32, RUN, _>(|i| (v[i] * long[i]) as i32);
            let (a, c) = (whole(&a), whole(&c));
            let there: [bool; RUN] = std::array::from_fn(|i| ns[i] & 0xff_ffff != 0);
            let made: [u32; RUN] = std::array::from_fn(|i| {
                let own = a[i] as u32 & 255 | (c[i] as u32 & 255) << 8 | (ts[i] as u32) << 16;
                if ns[i] & 0xff_ffff != 0 { own } else { NONE }
            });
            out.iter_mut().zip(&made).for_each(|(o, m)| *o = m.to_le_bytes());
            match s.k * CAST {
                2 => self.texels::<2>(s, y, run, &ts, &there),
                4 => self.texels::<4>(s, y, run, &ts, &there),
                6 => self.texels::<6>(s, y, run, &ts, &there),
                _ => self.texels::<1>(s, y, run, &ts, &there),
            }
        }
    }

    /// What the pixels of run `run` tell, `CELL` of them to a texel (1: any number, each by itself).
    fn texels<const CELL: usize>(&mut self, s: &Tops, y: usize, run: usize, ts: &[u16; RUN], there: &[bool; RUN]) {
        let (ts, there) = (ts.as_chunks::<CELL>().0, there.as_chunks::<CELL>().0);
        for (i, (t, there)) in ts.iter().zip(there).enumerate() {
            let any = there.iter().fold(false, |a, b| a | b);
            if !any {
                continue;
            }
            let all = there.iter().fold(true, |a, b| a & b);
            let (low, high) = t.iter().fold((u16::MAX, 0), |a, t| (a.0.min(*t), a.1.max(*t)));
            let x = (run * RUN + i * CELL) / (s.k * CAST);
            // they mostly stand on one row and in one step of height: then their highest tells all
            if all && low / 128 == high / 128 && s.row(y, low) / CAST == s.row(y, high) / CAST {
                self.stand(s, x, s.row(y, high), high);
            } else {
                t.iter().zip(there).filter(|t| *t.1).for_each(|(t, _)| self.stand(s, x, s.row(y, *t), *t));
            }
        }
    }

    /// Something stands on row `z` of the map, in column `x` of the texels, and is `t` high.
    fn stand(&mut self, s: &Tops, x: usize, z: usize, t: u16) {
        let cz = z / CAST;
        let top = &mut self.tops[cz * s.cast.0 + x];
        *top = (*top).max(t);
        self.rows = self.rows.start.min(cz)..self.rows.end.max(cz + 1);
        let b = z / BLOCK * s.blocks.0 + x * CAST / BLOCK;
        self.has[b] |= 1 << (t / 128).min(63);
        self.high[b] = self.high[b].max(t);
    }
}

impl Shape {
    /// That of a view with no model, for what is added to it.
    pub fn bare(size: (usize, usize), k: usize) -> Shape {
        let (w, h) = (size.0 / k, size.1 / k);
        let reach_size = (w.div_ceil(BLOCK) + 1, h.div_ceil(BLOCK) + 1);
        Shape { size, cast_size: (w.div_ceil(CAST), (h + BEYOND).div_ceil(CAST)), reach: vec![0; reach_size.0 * reach_size.1], reach_size, ..Default::default() }
    }

    /// `normals` (times 127 or shorter, four bytes each) and `heights` (in sixteenths) are those of each pixel of a frame `width` wide; the
    /// normal of a pixel that is no model's is all 0. None when the view holds no model. The picture's pixels are `k` to one of the frame's,
    /// and `area` is in the frame's, `width` in the picture's.
    pub fn of(area: [usize; 4], k: usize, camera: (i32, i32), width: usize, normals: &[[i8; 4]], heights: &[u16], ground: &Ground) -> Option<Shape> {
        let [x0, y0, x1, y1] = area.map(|v| v * k);
        let (w, h) = (x1.checked_sub(x0)?, y1.checked_sub(y0)?);
        if w == 0 || h == 0 || normals.len() < y1 * width || heights.len() < y1 * width {
            return None;
        }
        // most of a view has no model, and most of its rows in most frames
        let has_model = |y: &usize| any_model(&normals[(y + y0) * width + x0..][..w]);
        let first = (0..h).find(has_model)?;
        let last = (first..h).rev().find(has_model)?;
        let mut pixels = Plane::any(w * (last + 1 - first) * 4);
        // what casts shadows is kept at the frame's size
        let (fw, fh) = (w / k, h / k);
        let (cw, ch) = (fw.div_ceil(CAST), (fh + BEYOND).div_ceil(CAST));
        let (bw, bh) = (fw.div_ceil(BLOCK), (fh + BEYOND).div_ceil(BLOCK));
        let size = Tops { cast: (cw, ch), blocks: (bw, bh), rows: fh + BEYOND, k };
        let count = last + 1 - first;
        let each = count.div_ceil(threads(count * w));
        let bands: Vec<Band> = std::thread::scope(|s| {
            let band = |(i, out): (usize, &mut [u8])| {
                let mut band = Band::new(&size);
                for (y, out) in (first + i * each..).zip(out.chunks_exact_mut(w * 4)) {
                    let from = (y + y0) * width + x0;
                    band.row(&size, y / k, &normals[from..from + w], &heights[from..from + w], out.as_chunks_mut::<4>().0);
                }
                band
            };
            let mut parts = pixels.0.chunks_mut(each * w * 4).enumerate();
            let own = parts.next();
            let others: Vec<_> = parts.map(|p| s.spawn(move || band(p))).collect();
            own.map(band).into_iter().chain(others.into_iter().map(|t| t.join().expect("a band's thread"))).collect()
        });
        let (mut has, mut high) = (vec![0u64; bw * bh], vec![0u16; bw * bh]);
        for b in &bands {
            has.iter_mut().zip(&b.has).for_each(|(a, b)| *a |= b);
            high.iter_mut().zip(&b.high).for_each(|(a, b)| *a = (*a).max(*b));
        }
        let top = high.iter().copied().max().unwrap_or(0);
        let floor = |x: usize, z: usize| {
            if !ground.valid() {
                return 0.0;
            }
            ground.height((camera.0 as f32 + x as f32) / 16.0, (camera.1 as f32 + z as f32) / 16.0).max(ground.sea as f32)
        };
        // What flies has a gap under it: no height is seen around between it and the ground. What stands is seen down to its foot.
        let near: Vec<u64> = (0..bw * bh)
            .map(|b| {
                if has[b] == 0 {
                    return 0;
                }
                let (i, j) = (b % bw, b / bw);
                (j.saturating_sub(1)..(j + 4).min(bh)).flat_map(|j| (i.saturating_sub(2)..(i + 3).min(bw)).map(move |i| j * bw + i)).fold(0, |a, b| a | has[b])
            })
            .collect();
        let one = half(1.0).to_le_bytes();
        // Where a shadow falls: from each block of models away from the sun, until it is on the ground.
        let (rw, rh) = (fw.div_ceil(BLOCK) + 1, fh.div_ceil(BLOCK) + 1);
        let falls = || {
            let mut reach = vec![0u8; rw * rh];
            for (b, &t) in high.iter().enumerate().filter(|(_, t)| **t > 0) {
                let (x, z) = ((b % bw * BLOCK + BLOCK / 2) as f32, (b / bw * BLOCK + BLOCK / 2) as f32);
                let t = t as f32 / 16.0;
                let fall = (t - floor(x as usize, z as usize)).clamp(0.0, 400.0) + 24.0;
                for k in 0..=(fall / 8.0) as i32 {
                    let down = k as f32 * 8.0;
                    let (sx, sz) = (x - SUN[0] * down, z - SUN[2] * down);
                    // the block itself is drawn from its top down to its foot
                    let rows = if k == 0 { [t, t - fall] } else { [t - down; 2] };
                    // over the sea the light goes on to the bed, from each height of what stands there
                    if k % 2 == 0 && ground.valid() && (k == 0 || t - down > ground.sea as f32) {
                        let level = (t - down).min(ground.sea as f32);
                        let up = (t - level).min(down);
                        if let Some(p) = ground.sink([x - SUN[0] * up, z - SUN[2] * up], level, camera) {
                            mark_block(&mut reach, (rw, rh), p, 1);
                        }
                    }
                    let (r0, r1) = ((sz - rows[0] / 2.0) / BLOCK as f32, (sz - rows[1] / 2.0) / BLOCK as f32);
                    for j in (r0.floor() as i32 - 1).max(0)..=(r1.floor() as i32 + 1).min(rh as i32 - 1) {
                        for i in ((sx / BLOCK as f32).floor() as i32 - 1).max(0)..=((sx / BLOCK as f32).floor() as i32 + 1).min(rw as i32 - 1) {
                            reach[j as usize * rw + i as usize] = 255;
                        }
                    }
                }
            }
            reach
        };
        let cast_rows = bands.iter().fold(ch..0, |r, b| r.start.min(b.rows.start)..r.end.max(b.rows.end));
        let mut cast = Plane::any(cw * cast_rows.len() * 8);
        let row = |z: usize, out: &mut [u8]| {
            out.fill(0);
            // the bands' tops of this row together
            let mut tops = vec![0u16; cw];
            for b in bands.iter().filter(|b| b.rows.contains(&z)) {
                tops.iter_mut().zip(&b.tops[z * cw..][..cw]).for_each(|(a, b)| *a = (*a).max(*b));
            }
            for (x, &t) in tops.iter().enumerate().filter(|(_, t)| **t > 0) {
                let (at, z) = (x * CAST, z * CAST);
                let seen = near[z / BLOCK * bw + at / BLOCK];
                let mut bit = (t / 128).min(63) as i32;
                while bit > 0 && (seen >> (bit - 1) & 1 != 0 || bit > 1 && seen >> (bit - 2) & 1 != 0) {
                    bit -= 1;
                }
                let foot = bit as f32 * 8.0;
                // what is under water is seen from above only too, and the bed is far below it
                let flies = foot > floor(at, z) + 14.0 || ground.valid() && t / 16 < ground.sea as u16;
                let c = &mut out[x * 8 + flies as usize * 4..][..4];
                c[..2].copy_from_slice(&one);
                c[2..].copy_from_slice(&half(t as f32 / 16.0).to_le_bytes());
            }
        };
        let each = cast_rows.len().div_ceil(threads(cw * cast_rows.len() * 2)).max(1);
        let reach = std::thread::scope(|s| {
            let part = |(i, out): (usize, &mut [u8])| (cast_rows.start + i * each..).zip(out.chunks_exact_mut(cw * 8)).for_each(|(z, out)| row(z, out));
            let mut parts = cast.0.chunks_mut(each * cw * 8).enumerate();
            let own = parts.next();
            for p in parts {
                s.spawn(move || part(p));
            }
            let reach = falls();
            own.into_iter().for_each(part);
            reach
        });
        let mut kept = BANDS.lock().unwrap_or_else(|e| e.into_inner());
        kept.extend(bands);
        kept.truncate(MOST_THREADS);
        drop(kept);
        Some(Shape { size: (w, h), pixels, rows: first..last + 1, cast_size: (cw, ch), cast, cast_rows, reach_size: (rw, rh), reach, top: top as f32 / 16.0 })
    }
}

/// The ground as the lights take it: for each of its heights, the height, the mean around it, and how much of the sun is there past
/// the hills (0 to 1), as 16-bit floats of four parts.
pub struct Relief {
    pub size: (usize, usize),
    pub cells: Vec<u16>,
}

impl Relief {
    pub fn of(g: &Ground, limit: usize) -> Option<Relief> {
        let (w, d) = (g.width as usize, g.depth as usize);
        if !g.valid() || w > limit || d > limit {
            return None;
        }
        let sea = g.sea as f32;
        let mut cells = Vec::with_capacity(w * d * 4);
        for z in 0..d {
            for x in 0..w {
                let own = g.heights[z * w + x] as f32;
                let (mut sum, mut all) = (0.0, 0.0);
                for (dz, a) in [(-1i32, 1.0), (0, 2.0), (1, 1.0)] {
                    for (dx, b) in [(-1i32, 1.0), (0, 2.0), (1, 1.0)] {
                        let (i, j) = ((x as i32 + dx).clamp(0, w as i32 - 1) as usize, (z as i32 + dz).clamp(0, d as i32 - 1) as usize);
                        sum += g.heights[j * w + i] as f32 * a * b;
                        all += a * b;
                    }
                }
                let mut sun = 1f32;
                for k in 1..16 {
                    let t = k as f32 * 12.0;
                    let up = own.max(sea) + t * SUN[1];
                    if up > 255.0 {
                        break;
                    }
                    let over = g.height(x as f32 + t * SUN[0] / 16.0, z as f32 + t * SUN[2] / 16.0) - up;
                    sun = sun.min(1.0 - ((over + 2.0) / (6.0 + t * 0.12)).clamp(0.0, 1.0));
                }
                cells.extend([half(own), half(sum / all), half(sun), 0]);
            }
        }
        Some(Relief { size: (w, d), cells })
    }
}

/// The farthest distance to a shore that is kept.
const FAR: f32 = 400.0;
/// The side in map pixels of a cell of `Shore::open`.
const OPEN_CELL: usize = 32;

/// The shores of a map as they are drawn: a grid over the map's picture, where the point (x, z) at height h is in row z - h / 2.
pub struct Shore {
    /// The map's size in pixels.
    pub map: [f32; 2],
    /// The side of a cell in pixels, and the grid's size.
    pub step: usize,
    pub size: (usize, usize),
    /// For each cell, at its middle: the distance to the shore (above 0 on water, below 0 on land), and the depth of the water,
    /// or less the height of land over the sea.
    pub cells: Vec<[f32; 2]>,
    /// How wide the water around is, from 0 for a pond or a brook to 1 for a sea, in cells of `OPEN_CELL`.
    pub open_size: (usize, usize),
    pub open: Vec<u8>,
}

impl Ground {
    pub(crate) fn valid(&self) -> bool {
        self.width > 0 && self.depth > 0 && self.heights.len() >= self.width as usize * self.depth as usize
    }

    /// The height at a map position in cells, between the four around it.
    /// Where in the view the sun's ray that is at height `level` in the water over a place of the map comes to the bed. None: no water is there.
    pub(crate) fn sink(&self, [x, z]: [f32; 2], level: f32, camera: (i32, i32)) -> Option<[f32; 2]> {
        let bed = |x: f32, z: f32| self.height((x + camera.0 as f32) / 16.0, (z + camera.1 as f32) / 16.0);
        if bed(x, z) >= level {
            return None;
        }
        (0..64).map(|k| k as f32 * 4.0).map(|d| (x + 0.527 * d, z - 0.165 * d, level - d)).find(|p| p.2 <= bed(p.0, p.1)).map(|(x, z, h)| [x, z - h * 0.5])
    }

    pub(crate) fn height(&self, x: f32, z: f32) -> f32 {
        let (w, d) = (self.width as usize, self.depth as usize);
        let (x, z) = (x.clamp(0.0, (w - 1) as f32), z.clamp(0.0, (d - 1) as f32));
        let (i, j) = (x as usize, z as usize);
        let (i1, j1) = ((i + 1).min(w - 1), (j + 1).min(d - 1));
        let (u, v) = (x - i as f32, z - j as f32);
        let h = |i: usize, j: usize| self.heights[j * w + i] as f32;
        (h(i, j) * (1.0 - u) + h(i1, j) * u) * (1.0 - v) + (h(i, j1) * (1.0 - u) + h(i1, j1) * u) * v
    }
}

impl Shore {
    /// None for a map with no water, or one whose grid would have more than `limit` cells on a side.
    pub fn of(g: &Ground, limit: usize) -> Option<Shore> {
        if !g.valid() || g.sea == 0 || g.heights.iter().all(|&h| h >= g.sea) {
            return None;
        }
        let (mw, mh) = (g.width as usize * 16, g.depth as usize * 16);
        let step = [4, 8, 16].into_iter().find(|s| (mw / s) * (mh / s) <= 6_000_000 || *s == 16)?;
        let (w, h) = (mw / step, mh / step);
        if w > limit || h > limit {
            return None;
        }
        let (s, sea) = (step as f32, g.sea as f32);
        // How far the land in front of a pixel is over the line of sight to the sea there. The sight goes down the map from the
        // point of the sea in row `y`, 2 up for each pixel: land that crosses it hides the water. Below 0: the pixel is water.
        let mut over = vec![0f32; w * h];
        let mut row = vec![f32::MIN; w];
        // rows below the map's end count too, as its last row goes on: land there is drawn above it
        for y in (0..h + 128 / step).rev() {
            let z = ((y as f32 + 0.5) * s + sea / 2.0) / 16.0;
            for (x, r) in row.iter_mut().enumerate() {
                let up = g.height((x as f32 + 0.5) * s / 16.0, z) - sea;
                *r = up.max(*r - 2.0 * s);
                if y < h {
                    over[y * w + x] = *r;
                }
            }
        }
        // the nearest crossing of the shore for each cell, from its neighbours' on a sweep down and one up
        const NONE: [f32; 2] = [f32::MAX, f32::MAX];
        let mut near = vec![NONE; w * h];
        let dist = |p: [f32; 2], x: usize, y: usize| if p[0] == f32::MAX { f32::MAX } else { (p[0] - x as f32).powi(2) + (p[1] - y as f32).powi(2) };
        for y in 0..h {
            for x in 0..w {
                let here = over[y * w + x];
                for (dx, dy) in [(1, 0), (0, 1)] {
                    if x + dx >= w || y + dy >= h {
                        continue;
                    }
                    let i = (y + dy) * w + x + dx;
                    let there = over[i];
                    if (here < 0.0) == (there < 0.0) {
                        continue;
                    }
                    let t = (here / (here - there)).clamp(0.0, 1.0);
                    let p = [x as f32 + t * dx as f32, y as f32 + t * dy as f32];
                    for (i, x, y) in [(y * w + x, x, y), (i, x + dx, y + dy)] {
                        if dist(p, x, y) < dist(near[i], x, y) {
                            near[i] = p;
                        }
                    }
                }
            }
        }
        let mut take = |x: usize, y: usize, dx: isize, dy: isize| {
            let (i, j) = (x as isize + dx, y as isize + dy);
            if i >= 0 && j >= 0 && i < w as isize && j < h as isize {
                let p = near[j as usize * w + i as usize];
                if dist(p, x, y) < dist(near[y * w + x], x, y) {
                    near[y * w + x] = p;
                }
            }
        };
        for y in 0..h {
            for x in 0..w {
                [(-1, 0), (0, -1), (-1, -1), (1, -1)].into_iter().for_each(|(dx, dy)| take(x, y, dx, dy));
            }
            for x in (0..w).rev() {
                take(x, y, 1, 0);
            }
        }
        for y in (0..h).rev() {
            for x in (0..w).rev() {
                [(1, 0), (0, 1), (1, 1), (-1, 1)].into_iter().for_each(|(dx, dy)| take(x, y, dx, dy));
            }
            for x in 0..w {
                take(x, y, -1, 0);
            }
        }
        let (ow, oh) = (mw.div_ceil(OPEN_CELL), mh.div_ceil(OPEN_CELL));
        let mut widest = vec![0f32; ow * oh];
        let mut cells = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let d2 = dist(near[i], x, y);
                let d = if d2 == f32::MAX { FAR } else { (d2.sqrt() * s).min(FAR) };
                let water = over[i] < 0.0;
                cells.push([if water { d } else { -d }, -over[i]]);
                if water {
                    let o = &mut widest[y * step / OPEN_CELL * ow + x * step / OPEN_CELL];
                    *o = o.max(d);
                }
            }
        }
        let open = spread(&widest, ow, oh, 5).iter().map(|&d| (((d - 20.0) / 70.0).clamp(0.0, 1.0) * 255.0) as u8).collect();
        Some(Shore { map: [mw as f32, mh as f32], step, size: (w, h), cells, open_size: (ow, oh), open })
    }
}

/// The side in map pixels of a cell of `Tones`.
const TONE: usize = 16;

/// The colours that a map's own picture has at its coasts, spread over all of it so that they change slowly: with these the water
/// goes over into the land, whatever a map's water and beaches look like.
pub struct Tones {
    pub size: (usize, usize),
    /// Of the land near the shore, and how flat it is there.
    pub beach: Vec<[u8; 4]>,
    /// Of the water away from the shore, and how much it is clear water: not lava, acid or oil.
    pub sea: Vec<[u8; 4]>,
}

impl Tones {
    pub fn of(g: &Ground, s: &Shore) -> Option<Tones> {
        let (aw, ah) = (g.width as usize * 16 / ART, g.depth as usize * 16 / ART);
        let (w, h) = (g.width as usize * 16 / TONE, g.depth as usize * 16 / TONE);
        // a map's picture is of whole tiles of 32 pixels
        let row = aw / (32 / ART) * (32 / ART);
        if row == 0 || g.art.len() < row {
            return None;
        }
        let rows = (g.art.len() / row).min(ah);
        let (mut beach, mut sea) = (vec![[0f32; 5]; w * h], vec![[0f32; 5]; w * h]);
        for (i, (beach, sea)) in beach.iter_mut().zip(&mut sea).enumerate() {
            let (x, y) = (i % w, i / w);
            let [d, deep] = s.cells[(y * TONE + TONE / 2) / s.step * s.size.0 + (x * TONE + TONE / 2) / s.step];
            let mut c = [0f32; 3];
            for k in 0..4 {
                let (ax, ay) = ((x * TONE / ART + k % 2).min(row - 1), (y * TONE / ART + k / 2).min(rows - 1));
                (0..3).for_each(|j| c[j] += g.art[ay * row + ax][j] as f32 / 1020.0);
            }
            if d < 0.0 {
                // the painted shore is up to a cell from that of the heights
                let part = if (-80.0..-18.0).contains(&d) && deep > -60.0 { 1.0 } else { 1e-4 };
                *beach = [c[0], c[1], c[2], (1.0 - (-deep - 10.0) / 34.0).clamp(0.0, 1.0), part];
            } else {
                *sea = [c[0], c[1], c[2], clear(c), (d / 110.0).min(1.0).powi(3) + 1e-5];
            }
        }
        let bytes = |v: Vec<[f32; 5]>| fill(v, w, h).iter().map(|c| [0, 1, 2, 3].map(|k| (c[k] * 255.0).round().clamp(0.0, 255.0) as u8)).collect();
        Some(Tones { size: (w, h), beach: bytes(beach), sea: bytes(sea) })
    }
}

/// How much a colour is that of water: more blue than anything else, and not nearly black.
fn clear([r, g, b]: [f32; 3]) -> f32 {
    let most = r.max(g).max(b);
    ((b - r.max(g)) / most.max(0.01) * 5.0).clamp(0.0, 1.0) * ((most - 0.07) * 16.0).clamp(0.0, 1.0)
}

/// Spreads the values of the cells that have them (four, and their weight) over those that have none.
fn fill(v: Vec<[f32; 5]>, w: usize, h: usize) -> Vec<[f32; 5]> {
    let mix = |a: [f32; 5], b: [f32; 5]| {
        let sum = a[4] + b[4];
        if sum <= 0.0 { a } else { [0, 1, 2, 3, 4].map(|k| if k == 4 { sum } else { (a[k] * a[4] + b[k] * b[4]) / sum }) }
    };
    let mut out = v;
    if w > 1 || h > 1 {
        let (sw, sh) = (w.div_ceil(2), h.div_ceil(2));
        let mut small = vec![[0f32; 5]; sw * sh];
        for (i, c) in out.iter().enumerate() {
            let s = &mut small[i / w / 2 * sw + i % w / 2];
            *s = mix(*s, *c);
        }
        small.iter_mut().for_each(|s| s[4] = s[4].min(1.0));
        let small = fill(small, sw, sh);
        for (i, c) in out.iter_mut().enumerate() {
            let part = c[4].min(1.0);
            // between the four nearest of the coarser cells
            let at = |v: usize, n: usize| {
                let p = ((v as f32 - 0.5) / 2.0).clamp(0.0, (n - 1) as f32);
                (p as usize, (p as usize + 1).min(n - 1), p.fract())
            };
            let ((x0, x1, u), (y0, y1, t)) = (at(i % w, sw), at(i / w, sh));
            for k in 0..4 {
                let f = |x: usize, y: usize| small[y * sw + x][k];
                let below = (f(x0, y0) * (1.0 - u) + f(x1, y0) * u) * (1.0 - t) + (f(x0, y1) * (1.0 - u) + f(x1, y1) * u) * t;
                // what there is of a cell's own is mostly its neighbours' too
                c[k] = c[k] * part * 0.4 + below * (1.0 - part * 0.4);
            }
        }
    }
    out
}

/// The greatest value within `r` cells, then the mean of those within `r / 2`.
fn spread(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let pass = |v: &[f32], r: usize, across: bool, f: &dyn Fn(&mut dyn Iterator<Item = f32>) -> f32| -> Vec<f32> {
        let mut out = Vec::with_capacity(v.len());
        for y in 0..h {
            for x in 0..w {
                let (at, end) = if across { (x, w) } else { (y, h) };
                let span = at.saturating_sub(r)..(at + r + 1).min(end);
                out.push(f(&mut span.map(|k| if across { v[y * w + k] } else { v[k * w + x] })));
            }
        }
        out
    };
    let most = |i: &mut dyn Iterator<Item = f32>| i.fold(0.0, f32::max);
    let mean = |i: &mut dyn Iterator<Item = f32>| {
        let (s, n) = i.fold((0.0, 0.0), |(s, n), v| (s + v, n + 1.0));
        s / n
    };
    let v = pass(&pass(v, r, true, &most), r, false, &most);
    pass(&pass(&v, r / 2, true, &mean), r / 2, false, &mean)
}

/// The 16-bit float nearest below a value in size; a value too small for a normal one is 0.
/// Marks the blocks around a place of the view.
pub(crate) fn mark_block(reach: &mut [u8], (w, h): (usize, usize), at: [f32; 2], wide: i32) {
    let [i, j] = at.map(|v| (v / BLOCK as f32).floor() as i32);
    for j in (j - wide).max(0)..=(j + wide).min(h as i32 - 1) {
        for i in (i - wide).max(0)..=(i + wide).min(w as i32 - 1) {
            reach[j as usize * w + i as usize] = 255;
        }
    }
}

pub fn half(v: f32) -> u16 {
    let b = v.to_bits();
    let sign = (b >> 16 & 0x8000) as u16;
    let e = (b >> 23 & 255) as i32 - 112;
    match e {
        ..=0 => sign,
        31.. => sign | 0x7bff,
        _ => sign | (e as u16) << 10 | (b >> 13 & 0x3ff) as u16,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves() {
        for (v, h) in [(0.0, 0), (1.0, 0x3c00), (-2.0, 0xc000), (0.5, 0x3800), (400.0, 0x5e40), (1e9, 0x7bff), (1e-9, 0)] {
            assert_eq!(half(v), h, "{v}");
        }
    }

    const VIEW: [i32; 4] = [128, 32, 1280, 928];

    /// A flat top 20 by 20 pixels at (50, 60) of a frame of 200 by 200, at a height.
    fn plate(height: u16) -> Shape {
        let on = |i: usize| (50..70).contains(&(i % 200)) && (60..80).contains(&(i / 200));
        let normals: Vec<[i8; 4]> = (0..200 * 200).map(|i| if on(i) { [0, 127, 0, 0] } else { [0; 4] }).collect();
        let heights: Vec<u16> = (0..200 * 200).map(|i| if on(i) { height * 16 } else { 0 }).collect();
        let g = Ground { width: 20, depth: 20, sea: 0, heights: vec![10; 400], art: vec![] };
        Shape::of([10, 10, 200, 200], 1, (0, 0), 200, &normals, &heights, &g).unwrap()
    }

    #[test]
    fn a_models_shape_stands_on_the_map_under_its_picture() {
        let s = plate(24);
        assert_eq!(s.size, (190, 190));
        assert_eq!(s.rows, 50..70);
        assert_eq!(s.pixels[((55 - 50) * 190 + 45) * 4..][..4], [0, 0, 128, 1]);
        assert_eq!(s.pixels[..4], [0x80, 0, 0, 0]);
        // 24 up is 12 rows down the map
        let at = |s: &Shape, x: usize, z: usize| -> [u16; 4] {
            if !s.cast_rows.contains(&(z / 2)) {
                return [0; 4];
            }
            let i = ((z / 2 - s.cast_rows.start) * s.cast_size.0 + x / 2) * 8;
            std::array::from_fn(|k| u16::from_le_bytes([s.cast[i + k * 2], s.cast[i + k * 2 + 1]]))
        };
        assert_eq!(at(&s, 45, 70), [half(1.0), half(24.0), 0, 0]);
        assert_eq!((at(&s, 45, 60)[0], at(&s, 45, 90)[0]), (0, 0));
        assert_eq!(s.top, 24.0);
        // its shadow falls to the right
        let near = |x: usize, y: usize| s.reach[y / 16 * s.reach_size.0 + x / 16];
        assert_eq!((near(45, 55), near(65, 60), near(160, 60), near(45, 160)), (255, 255, 0, 0));
        // what is far over the ground is kept apart
        let s = plate(90);
        assert_eq!(at(&s, 45, 100), [0, 0, half(1.0), half(90.0)]);
    }

    #[test]
    fn a_view_with_no_model_has_no_shape() {
        assert!(Shape::of([0, 0, 8, 8], 1, (0, 0), 8, &[[0; 4]; 64], &[0; 64], &Ground::default()).is_none());
    }

    #[test]
    fn a_hill_shades_the_ground_on_its_far_side_from_the_sun() {
        let heights = (0..40 * 40).map(|i| if i % 40 < 20 { 200 } else { 20 }).collect();
        let r = Relief::of(&Ground { width: 40, depth: 40, sea: 0, heights, art: vec![] }, 8192).unwrap();
        let sun = |x: usize| r.cells[(20 * 40 + x) * 4 + 2];
        assert_eq!((sun(5), sun(38)), (half(1.0), half(1.0)));
        assert_eq!(sun(22), 0);
    }

    #[test]
    fn a_moved_view_has_no_bare_corner_and_is_no_larger_than_it_needs() {
        assert_eq!(Tilt::of(VIEW, Shake::default()), None);
        assert_eq!(Tilt::of(VIEW, Shake { x: f32::NAN, ..Shake::default() }), None);
        for (x, y, angle) in [(5.0, 0.0, 0.0), (0.0, -3.0, 0.01), (96.0, 96.0, 0.2), (-96.0, 40.0, -0.2), (0.0, 0.0, 0.2)] {
            let t = Tilt::of(VIEW, Shake { x, y, angle }).unwrap();
            let mut spare = f32::MAX;
            for p in [[128.0, 32.0], [1280.0, 32.0], [128.0, 928.0], [1280.0, 928.0]] {
                let q = t.source(p);
                spare = spare.min(q[0] - 128.0).min(1280.0 - q[0]).min(q[1] - 32.0).min(928.0 - q[1]);
            }
            assert!((-0.01..0.01).contains(&spare), "{x} {y} {angle}: {spare}");
        }
    }

    #[test]
    fn a_view_turns_clockwise_and_moves_right_and_down() {
        let t = Tilt::of(VIEW, Shake { x: 10.0, y: 20.0, angle: 0.1 }).unwrap();
        assert_eq!(t.source([714.0, 500.0]), [704.0, 480.0]);
        // to the right of the middle is shown what is to the right and above: it has turned down
        let q = t.source([914.0, 500.0]);
        assert!(q[0] > 704.0 && q[1] < 480.0);
    }

    #[test]
    fn the_size_follows_a_small_shake_with_no_jump() {
        let size = |a: f32| {
            let [c, s] = Tilt::of(VIEW, Shake { x: a * 30.0, y: a * -20.0, angle: a * 0.1 }).unwrap().turn;
            1.0 / c.hypot(s)
        };
        assert!((size(1e-4) - 1.0).abs() < 1e-3);
        for i in 1..400 {
            let a = i as f32 / 400.0;
            assert!((size(a + 0.0025) - size(a)).abs() < 2e-3, "{a}");
        }
    }

    #[test]
    fn the_pointer_is_at_what_is_seen_and_is_itself_outside_the_view() {
        let size = (1280, 960);
        let t = Tilt::of(VIEW, Shake { x: 12.0, y: -7.0, angle: 0.08 }).unwrap();
        for p in [(60, 400), (127, 300), (700, 31), (700, 928), (1279, 500), (0, 0)] {
            assert_eq!(t.pointer(p, size), p);
        }
        for p in [(128, 32), (700, 500), (1278, 927), (1278, 32), (128, 927)] {
            let q = t.pointer(p, size);
            let s = t.source([p.0 as f32 + 0.5, p.1 as f32 + 0.5]);
            assert!((q.0 as f32 + 0.5 - s[0]).abs() <= 2.0 && (q.1 as f32 + 0.5 - s[1]).abs() <= 1.0, "{p:?}: {q:?} {s:?}");
            assert!(q.0 >= 128 && q.0 <= 1278 && q.1 >= 32 && q.1 <= 927);
        }
        assert_ne!(t.pointer((1000, 200), size), (1000, 200));
    }

    /// Land over the sea in the columns from 20 on.
    fn east(land: u8, floor: u8) -> Ground {
        Ground { width: 40, depth: 40, sea: 80, heights: (0..1600).map(|i| if i % 40 >= 20 { land } else { floor }).collect(), art: vec![] }
    }

    #[test]
    fn the_shore_is_between_the_heights_and_the_distance_grows_from_it() {
        let s = Shore::of(&east(120, 40), 8192).unwrap();
        assert_eq!((s.step, s.size), (4, (160, 160)));
        // from 40 at column 19 to 120 at column 20: at the sea's 80 half way, 312 pixels in
        let at = |x: usize| s.cells[80 * 160 + x / 4][0];
        for x in [2usize, 102, 202, 290, 350, 450] {
            assert!((at(x) - (312.0 - x as f32)).abs() < 1.5, "{x}: {}", at(x));
        }
        assert_eq!(s.cells[80 * 160][1], 40.0);
    }

    #[test]
    fn a_cliff_in_front_hides_the_water_behind_it() {
        // Land of height 200 from row 20 on (z = 320) is drawn from row 320 - 100 on; the sea there is drawn from its row less 40.
        let g = Ground { width: 40, depth: 40, sea: 80, heights: (0..1600).map(|i| if i / 40 >= 20 { 200 } else { 0 }).collect(), art: vec![] };
        let s = Shore::of(&g, 8192).unwrap();
        let water = |y: usize| s.cells[y / 4 * 160 + 80][0] > 0.0;
        assert!(water(200));
        assert!(!water(232));
    }

    #[test]
    fn a_map_with_no_water_or_no_heights_has_no_shore() {
        assert!(Shore::of(&east(120, 90), 8192).is_none());
        assert!(Shore::of(&Ground::default(), 8192).is_none());
        assert!(Shore::of(&east(120, 40), 100).is_none());
    }

    #[test]
    fn a_wide_sea_is_open_and_a_brook_is_not() {
        let s = Shore::of(&east(120, 40), 8192).unwrap();
        assert!(s.open[10 * s.open_size.0] > 200);
        let brook = Ground { width: 40, depth: 40, sea: 80, heights: (0..1600).map(|i| if i % 40 == 20 { 0 } else { 100 }).collect(), art: vec![] };
        assert!(Shore::of(&brook, 8192).unwrap().open.iter().all(|&o| o == 0));
    }
}
