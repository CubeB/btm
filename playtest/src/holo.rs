//! The units shown as holograms while they are built (`Fx::builds`): which pixels show one, and what is behind it there, for the effects
//! pass (`FxFrame::built`). The rasteriser marks a model's pixels in `Surface::normals` (`poses::at`); what is drawn over it later in the
//! world is found by its colour, so a pixel of a shot in the very colour of the unit under it counts as the unit's.
use btm_raster::model::{parse_mitem, MItem};
use btm_raster::raster::{pnum, Renderer};
use engine_core::play::fx::Fx;
use engine_core::play::present::display::LiveOp;
use host_window::fx::{Build, FxFrame};

/// The unit of one operation.
struct Unit {
    /// Its place in `Fx::builds`.
    of: usize,
    /// Where it may be on the frame, and what each plane of the screen holds there before it and with it.
    at: [usize; 4],
    /// By another, whose operation draws it.
    carried: bool,
    before: Vec<u8>,
    after: Vec<u8>,
    build: Build,
}

pub struct Holo<'a> {
    fx: Option<&'a Fx>,
    units: Vec<Unit>,
    /// The first of the operation under way, and what the planes held about it before, when it carries one.
    now: usize,
    kept: Option<([usize; 4], Vec<u8>)>,
    built: Option<Vec<u8>>,
}

fn copy(r: &Renderer, [x0, y0, x1, y1]: [usize; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0) * (r.detail() * r.detail()) as usize);
    for p in r.screen_planes() {
        for y in y0..y1 {
            out.extend_from_slice(&p.pix[y * p.w as usize..][x0..x1]);
        }
    }
    out
}

/// How far from its place a model's pixels may be, as it stands and turned any way, with room for pieces that move.
fn reach(r: &mut Renderer, model: &str) -> i32 {
    let Some(m) = r.model(model) else { return 0 };
    let long = |v: &[i32; 3]| v.iter().map(|c| (*c as f32 / 65536.0).powi(2)).sum::<f32>().sqrt();
    let mut from: Vec<f32> = Vec::with_capacity(m.pieces.len());
    let mut most = 0f32;
    for p in &m.pieces {
        let own = p.parent.and_then(|q| from.get(q)).copied().unwrap_or(0.0) + long(&p.offset);
        from.push(own);
        most = p.verts.iter().fold(most, |m, v| m.max(own + long(v)));
    }
    (most * 1.25) as i32 + 8
}

/// The place in `Fx::builds` of the unit that operation `i` draws.
fn entry(fx: &Fx, i: usize) -> Option<usize> {
    fx.build_ops.binary_search_by_key(&i, |o| o.0).ok().map(|at| fx.build_ops[at].1)
}

/// Whether operation `i` draws a unit being built, or one that carries such.
pub fn shows(fx: &Fx, ops: &[LiveOp], i: usize) -> bool {
    !fx.build_ops.is_empty() && (entry(fx, i).is_some() || crate::poses::cargo(ops, i).any(|(i, _)| entry(fx, i).is_some()))
}

/// Where the frame may show an item, `far` about its place.
fn area(r: &Renderer, clip: [i32; 4], item: &MItem, far: i32) -> Option<[usize; 4]> {
    let s = &r.targets["screen"];
    let (place, size) = ([item.x, item.y], [s.w, s.h]);
    let lo = |c: usize| clip[c].max(place[c].saturating_sub(far)).max(0);
    let hi = |c: usize| clip[2 + c].min(place[c].saturating_add(far)).min(size[c]);
    let at = [lo(0), lo(1), hi(0), hi(1)];
    (at[0] < at[2] && at[1] < at[3]).then(|| at.map(|v| v as usize))
}

impl<'a> Holo<'a> {
    pub fn new(fx: Option<&'a Fx>) -> Holo<'a> {
        Holo { fx: fx.filter(|fx| !fx.build_ops.is_empty()), units: Vec::new(), now: 0, kept: None, built: None }
    }

    /// Before operation `i` is drawn. True: `after` is to be called when it is.
    pub fn before(&mut self, i: usize, ops: &[LiveOp], r: &mut Renderer) -> bool {
        self.now = self.units.len();
        self.kept = None;
        let (Some(fx), Some(LiveOp::Line(line))) = (self.fx, ops.get(i)) else { return false };
        let tk: Vec<&str> = line.split(' ').collect();
        if tk.len() < 7 || tk[0] != "model" || tk[1] != "screen" {
            return false;
        }
        let n = |i: usize| pnum(tk[i]);
        let clip = [n(2).max(fx.view[0]), n(3).max(fx.view[1]), n(4).min(fx.view[2]), n(5).min(fx.view[3])];
        let mut around: Option<[usize; 4]> = None;
        for (i, line) in std::iter::once((i, line.as_str())).chain(crate::poses::cargo(ops, i)) {
            let Some(of) = entry(fx, i) else { continue };
            // a mark is a byte, and past the 254th one stands for several
            let Some(asked) = fx.builds.get(of).filter(|a| of < 254 && a.strength > 0.0) else { continue };
            let tk: Vec<&str> = line.split(' ').collect();
            let Some(item) = tk.get(6..).and_then(parse_mitem) else { continue };
            let far = reach(r, &item.model);
            let Some(at) = area(r, clip, &item, far) else { continue };
            let up = item.w[1] as f32 / 65536.0;
            // what is under its place is in the ground or the water
            let (foot, top) = r.model_span(&item.model).unwrap_or((0.0, 0.0));
            let build = Build { area: at.map(|v| v as i32), foot: up + foot.max(0.0), top: up + top, progress: asked.progress, strength: asked.strength, rgb: asked.rgb };
            let carried = tk[0] == "cargo";
            if carried {
                around = Some(around.map_or(at, |a| [a[0].min(at[0]), a[1].min(at[1]), a[2].max(at[2]), a[3].max(at[3])]));
            }
            self.units.push(Unit { of, at, carried, before: copy(r, at), after: Vec::new(), build });
        }
        if let (Some(a), Some(item)) = (around, parse_mitem(&tk[6..])) {
            // with room for its shadow, which must not be drawn twice
            let far = reach(r, &item.model) * 2;
            let at = area(r, clip, &item, far).map_or(a, |b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
            self.kept = Some((at, copy(r, at)));
        }
        self.now < self.units.len()
    }

    /// Whether the operation carries such a unit, behind which its carrier shows. Then the carrier is to be drawn by itself first, and
    /// `alone` called, which takes it off again.
    pub fn carries(&self) -> bool {
        self.kept.is_some()
    }

    pub fn alone(&mut self, r: &mut Renderer) {
        for u in self.units[self.now..].iter_mut().filter(|u| u.carried) {
            u.before = copy(r, u.at);
        }
        let Some(([x0, y0, x1, y1], kept)) = self.kept.take() else { return };
        let mut rows = kept.chunks_exact(x1 - x0);
        for p in r.screen_planes_mut() {
            for y in y0..y1 {
                if let (Some(of), Some(to)) = (rows.next(), p.pix.get_mut(y * p.w as usize + x0..y * p.w as usize + x1)) {
                    to.copy_from_slice(of);
                }
            }
        }
    }

    pub fn after(&mut self, r: &Renderer) {
        for u in &mut self.units[self.now..] {
            u.after = copy(r, u.at);
        }
    }

    /// Before operation `i` is drawn, or after the last: at the world's end nothing is drawn over it yet.
    pub fn reach(&mut self, i: usize, r: &Renderer) {
        if self.units.is_empty() || self.fx.is_none_or(|fx| fx.world_end != i) {
            return;
        }
        let s = &r.targets["screen"];
        let (w, h, k) = (s.w as usize, s.h as usize, r.detail().max(1) as usize);
        let Some(surface) = r.surface.as_ref().filter(|u| (u.w as usize, u.h as usize) == (w * k, h * k)) else { return };
        let mut built = vec![0u8; w * h * k * k * 2];
        for u in &self.units {
            let [x0, y0, x1, y1] = u.at;
            let (wide, mark) = (x1 - x0, u.of as u8 + 1);
            if x1 > w || y1 > h || u.before.len() != wide * (y1 - y0) * k * k || u.after.len() != u.before.len() {
                continue;
            }
            let rows = r.screen_planes().enumerate().flat_map(|(i, p)| (y0..y1).map(move |y| (i, p, y)));
            for (((i, p, y), before), after) in rows.zip(u.before.chunks_exact(wide)).zip(u.after.chunks_exact(wide)) {
                let from = (y * k + i / k) * w * k + x0 * k + i % k;
                let span = (wide - 1) * k + 1;
                let (marks, out) = (&surface.normals[from..][..span], &mut built[from * 2..][..span * 2]);
                let now = &p.pix[y * w + x0..][..wide];
                for (x, ((now, before), after)) in now.iter().zip(before).zip(after).enumerate() {
                    if marks[x * k][3] as u8 == mark && now == after {
                        (out[x * k * 2], out[x * k * 2 + 1]) = (mark, *before);
                    }
                }
            }
        }
        self.built = Some(built);
    }

    /// Gives them to the pass's frame.
    pub fn put(self, to: &mut FxFrame) {
        let (Some(fx), Some(built)) = (self.fx, self.built) else { return };
        // the numbers in the plane are places in this list, so one that isn't drawn has a place too
        let none = Build { area: [0; 4], foot: 0.0, top: 0.0, progress: 0.0, strength: 0.0, rgb: [0.0; 3] };
        to.builds = vec![none; fx.builds.len()];
        for u in self.units {
            to.builds[u.of] = u.build;
        }
        to.built = Some(built);
    }
}

#[cfg(test)]
mod tests {
    use crate::draw::Drawer;
    use engine_core::play::fx::{Build, Fx, FxGround};
    use engine_core::play::present::display::LiveOp;
    use engine_core::play::session::live::Packet;
    use host_window::fx::FxFrame;
    use std::sync::Arc;

    /// A 3DO file of one piece: a flat top of 40 by 40 at a height of 20, in a colour.
    fn plate(colour: u32) -> Vec<u8> {
        const F: i32 = 65536;
        let (verts, prims, index, name) = (52u32, 52 + 48, 52 + 48 + 32, 52 + 48 + 32 + 8);
        let mut d: Vec<u8> = [1u32, 4, 1, u32::MAX, 0, 0, 0, name, 0, verts, prims, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        for [x, z] in [[-20, -20], [-20, 20], [20, 20], [20, -20]] {
            d.extend([x * F, 20 * F, z * F].iter().flat_map(|v| v.to_le_bytes()));
        }
        d.extend([colour, 4, 0, index, 0, 0, 0, 1].iter().flat_map(|v| v.to_le_bytes()));
        d.extend([0u16, 1, 2, 3].iter().flat_map(|v| v.to_le_bytes()));
        d.extend(b"base\0");
        d
    }

    /// A drawer with the models `plate` and `deck`, of two colours. The folder is the caller's to remove.
    fn drawer(name: &str) -> (Drawer, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("btm-playtest-holo-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("palettes")).unwrap();
        std::fs::create_dir_all(dir.join("objects3d")).unwrap();
        std::fs::write(dir.join("palettes/PALETTE.PAL"), [0u8; 1024]).unwrap();
        std::fs::write(dir.join("objects3d/plate.3do"), plate(90)).unwrap();
        std::fs::write(dir.join("objects3d/deck.3do"), plate(60)).unwrap();
        (Drawer::new(dir.to_str().unwrap()).unwrap(), dir)
    }

    fn drawn(d: &mut Drawer, lines: &[String], fx: Fx) -> (Vec<u8>, FxFrame) {
        let ops = lines.iter().map(|l| LiveOp::Line(l.clone())).collect();
        let mut p = Packet { frame: 1, tick: 1, steps: 1, ops, cursor: "cursor - - -".into(), sounds: vec![], client_sounds: vec![], map: None, fx: Some(Box::new(fx)) };
        let (pix, fx) = d.draw(&mut p);
        (pix, fx.unwrap())
    }

    #[test]
    fn a_unit_in_a_factory_has_the_factory_behind_it() {
        let (mut d, dir) = drawer("carried");
        // the carrier, a finished one, and the unit on it, 20 pixels to the east and 10 up
        let item = |kind: &str, model: &str, x: i32, up: i32, build: f32, key: i32| {
            let build = build.to_bits();
            format!("{kind} screen 128 32 640 448 - {model} {x} {} {} {} {} 0 0 0 0 {build:08x} 0 0,3f800000,0 {key} n z base,3,0,0,0,0,0,0", 200 - up / 2, (x - 128) << 16, up << 16, 168 << 16)
        };
        // the detail follows from the window, and a match from its terrain
        let lines = |build: f32| ["terrain screen 128 32 640 448 none 0 0".to_string(), "fill screen 128 32 640 448 40".into(), item("model", "deck", 300, 0, 0.0, 1), item("cargo", "plate", 320, 10, build, 2)];
        for k in 1..=2usize {
            d.window = Some(crate::draw::Window { size: (640 * k as u32, 480 * k as u32), whole_steps: false });
            let mut of = |strength: f32, build: f32| {
                let fx = Fx {
                    view: [128, 32, 640, 448],
                    ground: Arc::new(FxGround::default()),
                    terrain_end: 2,
                    world_end: 4,
                    screen_start: 4,
                    builds: vec![Build { unit: 2, progress: 0.5, strength, rgb: [0.0, 1.0, 0.0] }],
                    build_ops: vec![(3, 0)],
                    ..Default::default()
                };
                drawn(&mut d, &lines(build), fx)
            };
            let (pix, fx) = of(1.0, 0.5);
            assert_eq!(pix.len(), 640 * 480 * k * k);
            let built = fx.built.unwrap();
            let at = |x: usize, y: usize| [built[(y * k * 640 * k + x * k) * 2], built[(y * k * 640 * k + x * k) * 2 + 1]];
            // the deck's west alone, the plate on the deck, and the plate past it
            let deck = pix[190 * k * 640 * k + 290 * k];
            assert!(deck != 40);
            assert_eq!((at(290, 190), at(310, 185), at(330, 185)), ([0, 0], [1, deck], [1, 40]), "at {k}");
            assert!(built.chunks(2).filter(|b| b[0] == 1).count() > 1400 * k * k);
            assert_eq!((fx.builds[0].foot, fx.builds[0].top), (30.0, 30.0));
            // the carrier and its shadow are drawn once: all is as with a finished unit
            let (plain, fx) = of(0.0, 0.0);
            assert!(fx.built.is_none());
            assert!(pix == plain, "at {k}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "a measurement"]
    fn the_time_of_the_holograms() {
        let (mut d, dir) = drawer("time");
        for (k, n) in [(1u32, 0), (1, 20), (2, 0), (2, 1), (2, 20), (2, 60)] {
            d.window = Some(crate::draw::Window { size: (1920 * k, 1080 * k), whole_steps: false });
            let mut lines = vec!["terrain screen 128 32 1920 1048 none 0 0".to_string(), "fill screen 128 32 1920 1048 40".into()];
            for i in 0..60 {
                let (x, y) = (200 + i % 12 * 130, 120 + i / 12 * 160);
                lines.push(format!("model screen 128 32 1920 1048 - plate {x} {y} {} 0 {} 0 0 0 0 3f000000 0 0,3f800000,0 {i} k z base,3,0,0,0,0,0,0", (x - 128) << 16, (y - 32) << 16));
            }
            d.r.resize_screen(1920, 1080);
            let mut took = Vec::new();
            for _ in 0..30 {
                let fx = || Fx {
                    view: [128, 32, 1920, 1048],
                    ground: Arc::new(FxGround::default()),
                    terrain_end: 2,
                    world_end: 62,
                    screen_start: 62,
                    builds: (0..n).map(|unit| Build { unit, progress: 0.5, strength: 1.0, rgb: [0.0, 1.0, 0.0] }).collect(),
                    build_ops: (0..n as usize).map(|i| (i + 2, i)).collect(),
                    ..Default::default()
                };
                let (_, mut to) = drawn(&mut d, &lines, fx());
                // the same again, with the drawing left out
                let (fx, ops) = (fx(), lines.iter().map(|l| LiveOp::Line(l.clone())).collect::<Vec<_>>());
                d.r.surface = Some(Default::default());
                d.r.surface.as_mut().unwrap().clear(1920 * k as i32, 1080 * k as i32);
                let from = std::time::Instant::now();
                let mut holo = super::Holo::new(Some(&fx));
                for i in 0..ops.len() {
                    if holo.before(i, &ops, &mut d.r) {
                        holo.after(&d.r);
                    }
                }
                holo.reach(ops.len(), &d.r);
                holo.put(&mut to);
                took.push(from.elapsed());
                assert_eq!(to.built.is_some(), n > 0);
                d.r.surface = None;
            }
            took.sort();
            println!("detail {k}, {n} holograms: {:?}, least {:?}", took[15], took[0]);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_unit_being_built_has_its_pixels_and_what_is_behind_them() {
        let (mut d, dir) = drawer("alone");
        // two units, at (300, 200) and at (400, 200), on ground of one colour, with a shot over the first and a panel over the second
        let unit = |x: i32, key: i32| {
            let half = 0.5f32.to_bits();
            format!("model screen 128 32 640 448 - plate {x} 200 {} 0 {} 0 0 0 0 {half:08x} 0 0,3f800000,0 {key} n z base,3,0,0,0,0,0,0", (x - 128) << 16, 168 << 16)
        };
        let lines = ["terrain screen 128 32 640 448 none 0 0".to_string(), "fill screen 128 32 640 448 40".into(), unit(300, 1), unit(400, 2), "fill screen 298 188 302 192 250".into(), "fill screen 390 180 400 200 7".into()];
        let ask = |unit, strength| Build { unit, progress: 0.5, strength, rgb: [0.0, 1.0, 0.0] };
        let mut draw = |k: u32, strength: f32| -> (Vec<u8>, FxFrame) {
            let fx = Fx {
                view: [128, 32, 640, 448],
                ground: Arc::new(FxGround::default()),
                terrain_end: 2,
                world_end: 5,
                screen_start: 5,
                builds: vec![ask(1, strength), ask(2, 1.0)],
                build_ops: vec![(2, 0), (3, 1)],
                ..Default::default()
            };
            d.window = Some(crate::draw::Window { size: (640 * k, 480 * k), whole_steps: false });
            drawn(&mut d, &lines, fx)
        };
        let (pix, fx) = draw(1, 1.0);
        let built = fx.built.as_ref().unwrap();
        let at = |x: usize, y: usize| [built[(y * 640 + x) * 2], built[(y * 640 + x) * 2 + 1]];
        // the top shows 10 rows over the unit's place, whole, with the ground behind it
        assert_eq!((at(290, 185), at(410, 185), at(350, 185)), ([1, 40], [2, 40], [0, 0]));
        assert_eq!(pix[185 * 640 + 290], pix[185 * 640 + 410]);
        // the shot over the first is not its; the panel is the mask's matter
        assert_eq!((at(300, 190), fx.mask[185 * 640 + 395]), ([0, 0], 0));
        let one = |mark: u8| built.chunks(2).filter(|b| b[0] == mark).count();
        assert!((1400..1800).contains(&one(1)) && one(2) == one(1) + 16, "{} {}", one(1), one(2));
        assert_eq!((fx.builds.len(), fx.builds[0].foot, fx.builds[0].top, fx.builds[1].progress), (2, 20.0, 20.0, 0.5));
        // at twice the detail each pixel is four, the edges are finer, and the places in the frame are the same
        let (fine, two) = draw(2, 1.0);
        let built = two.built.as_ref().unwrap();
        assert_eq!((fine.len(), built.len()), (1280 * 960, 1280 * 960 * 2));
        let at = |x: usize, y: usize| [built[(y * 1280 + x) * 2], built[(y * 1280 + x) * 2 + 1]];
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let spots = [(290, 185), (410, 185), (350, 185), (300, 190)].map(|(x, y)| at(x * 2 + dx, y * 2 + dy));
            assert_eq!(spots, [[1, 40], [2, 40], [0, 0], [0, 0]]);
        }
        let more = |mark: u8| built.chunks(2).filter(|b| b[0] == mark).count();
        assert!((more(1) as f32 / one(1) as f32 - 4.0).abs() < 0.3 && more(2) == more(1) + 64, "{} {}", more(1), more(2));
        assert!(built.chunks(2).zip(&fine).all(|(b, p)| b[0] != 1 || b[1] == 40 && *p == fine[185 * 2 * 1280 + 290 * 2]));
        assert_eq!((two.builds[0].area, two.builds[0].top), (fx.builds[0].area, 20.0));
        // one with no strength keeps the game's look and its number
        let (_, fx) = draw(1, 0.0);
        let built = fx.built.unwrap();
        assert!(built.chunks(2).all(|b| b[0] != 1) && built.chunks(2).any(|b| b[0] == 2));
        assert_eq!((fx.builds.len(), fx.builds[0].strength), (2, 0.0));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
