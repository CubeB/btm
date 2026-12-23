//! The second part of the effects pass on the graphics adapter, on made-up frames. Without an adapter the tests pass with a message.
use super::{seed, vapour, winds, Asks, VERTEX};
use crate::fx::*;
use crate::gpu::Gpu;
use std::sync::Arc;

const W: usize = 400;
const H: usize = 300;
const VIEW: [i32; 4] = [128, 32, 400, 268];
/// The palette's numbers of the ground's colours: green, sand, and what is behind a unit; and a unit's.
const GREEN: u8 = 10;
const SAND: u8 = 11;
const RED: u8 = 12;
const UNIT: u8 = 13;

fn gpu() -> Option<Gpu> {
    Gpu::offscreen().map_err(|e| eprintln!("not tested: {e}")).ok()
}

fn palette() -> Vec<u8> {
    let mut p: Vec<u8> = (0..=255u8).flat_map(|i| [i, i, i, 0]).collect();
    for (i, c) in [(GREEN, [70, 88, 40]), (SAND, [160, 140, 100]), (RED, [180, 30, 20]), (UNIT, [90, 100, 120])] {
        p[i as usize * 4..][..3].copy_from_slice(&c);
    }
    p
}

fn inside(i: usize) -> bool {
    let (x, y) = ((i % W) as i32, (i / W) as i32);
    x >= VIEW[0] && y >= VIEW[1] && x < VIEW[2] && y < VIEW[3]
}

/// All of the view is land; `sea` puts it all under water.
fn frame(sea: bool) -> FxFrame {
    let mask = (0..W * H).map(|i| if inside(i) { SEEN_FULL | GROUND } else { 0 }).collect();
    let ground = Arc::new(Ground { width: 40, depth: 40, sea: if sea { 90 } else { 0 }, heights: vec![if sea { 20 } else { 100 }; 1600], art: vec![] });
    FxFrame { view: VIEW, camera: (40, 60), ground, mask, time: 3.0, crisp: true, ..Default::default() }
}

/// Green in the west of the view, sand in the east.
fn field() -> Vec<u8> {
    (0..W * H).map(|i| if i % W < 264 { GREEN } else { SAND }).collect()
}

fn show(g: &mut Gpu, pix: &[u8], fx: &FxFrame) -> Vec<u8> {
    let k = fx.detail.max(1) as usize;
    g.resize(((W * k) as u32, (H * k) as u32));
    g.upload_palette(&palette());
    g.upload_frame(pix, None);
    g.convert_frame();
    g.effects(Some(fx), true);
    assert!(g.has_effects(), "the pass ran");
    g.read_shown()
}

/// The pixels that differ, by their place.
fn changed(a: &[u8], b: &[u8]) -> Vec<usize> {
    (0..a.len() / 4).filter(|&i| a[i * 4..i * 4 + 4] != b[i * 4..i * 4 + 4]).collect()
}

fn at(p: &[u8], x: usize, y: usize) -> [i32; 3] {
    std::array::from_fn(|c| p[(y * W + x) * 4 + c] as i32)
}

const HAZE: Haze = Haze { at: [264.0, 150.0], h: 100.0, radius: 60.0, strength: 8.0 };
const TRAIL: Trail = Trail { a: [160.0, 100.0], b: [360.0, 100.0], half: [6.0; 2], height: [180.0; 2], alpha: [0.9; 2], rgb: [0.95; 3] };
const WIND: Wind = Wind { time: 3.0, strength: 1.0, heading: 0.3 };
const GUST: Gust = Gust { at: [200.0, 150.0], radius: 50.0, width: 20.0, strength: 2.0 };

fn stain(kind: MarkKind, a: [f32; 2]) -> Mark {
    Mark { kind, a, b: a, half: 24.0, phase: 0.0, alpha: 1.0 }
}

/// A box from (180, 120) to (240, 180) that goes from height 100 at its foot to 160 at its top, half built, and its picture.
fn built() -> (Vec<u8>, FxFrame) {
    let mut fx = frame(false);
    let mut pix = field();
    let on = |i: usize| (180..240).contains(&(i % W)) && (120..180).contains(&(i / W));
    let up = |i: usize| 160 - (i / W - 120.min(i / W)) as u16;
    let normals: Vec<[i8; 4]> = (0..W * H).map(|i| if on(i) { [0, 90, 90, 0] } else { [0; 4] }).collect();
    let heights: Vec<u16> = (0..W * H).map(|i| if on(i) { up(i) * 16 } else { 0 }).collect();
    fx.shape = Shape::of(VIEW.map(|v| v as usize), 1, fx.camera, W, &normals, &heights, &fx.ground);
    fx.built = Some((0..W * H).flat_map(|i| if on(i) { [1, RED] } else { [0, 0] }).collect());
    fx.builds = vec![Build { area: [180, 120, 240, 180], foot: 100.0, top: 160.0, progress: 0.5, strength: 1.0, rgb: [0.2, 1.0, 0.4] }];
    for i in (0..W * H).filter(|&i| on(i)) {
        (pix[i], fx.mask[i]) = (UNIT, SEEN_FULL);
    }
    (pix, fx)
}

fn everything() -> (Vec<u8>, FxFrame) {
    let (pix, mut fx) = built();
    fx.hazes = vec![HAZE];
    fx.trails = vec![TRAIL, Trail { rgb: [3.0, 1.0, 0.4], a: [160.0, 220.0], b: [300.0, 240.0], ..TRAIL }];
    (fx.wind, fx.gusts) = (Some(WIND), vec![GUST]);
    fx.marks = vec![stain(MarkKind::Scorch, [300.0, 200.0]), stain(MarkKind::Oil, [160.0, 200.0])];
    fx.grade = Some(Grade { hue: 0.5, saturation: 1.4, contrast: 1.2, flash: [1.0, 1.0, 1.0, 0.2] });
    (pix, fx)
}

#[test]
fn nothing_is_asked_for_by_a_frame_with_none_of_it_or_with_no_strength() {
    assert_eq!(Asks::of(&frame(false)), Asks::default());
    let none = FxFrame {
        hazes: vec![Haze { strength: 0.0, ..HAZE }],
        wind: Some(Wind { strength: 0.0, ..WIND }),
        gusts: vec![Gust { strength: 0.0, ..GUST }],
        marks: vec![Mark { alpha: 0.0, ..stain(MarkKind::Scorch, [200.0, 100.0]) }, stain(MarkKind::Crater, [200.0, 100.0])],
        ..frame(false)
    };
    assert_eq!(Asks::of(&none), Asks::default());
    // a build with no plane of its pixels can't be drawn
    assert!(!Asks::of(&FxFrame { built: None, ..built().1 }).any);
}

#[test]
fn no_part_touches_the_interface_and_a_time_has_one_picture() {
    let Some(mut g) = gpu() else { return };
    let (pix, mut fx) = everything();
    for i in (0..W * H).filter(|i| (190..310).contains(&(i % W)) && (90..130).contains(&(i / W))) {
        fx.mask[i] = 0;
    }
    let plain = show(&mut g, &pix, &frame(false));
    let out = show(&mut g, &pix, &fx);
    let c = changed(&out, &plain);
    assert!(c.len() > 40_000, "{}", c.len());
    assert!(c.iter().all(|&i| fx.mask[i] & SEEN != 0));
    assert!(show(&mut g, &pix, &fx) == out);
}

#[test]
fn hot_air_moves_whole_pixels_within_its_circle_and_as_time_goes_by() {
    let Some(mut g) = gpu() else { return };
    let pix: Vec<u8> = (0..W * H).map(|i| if (i % W / 5 + i / W / 5).is_multiple_of(2) { GREEN } else { SAND }).collect();
    let plain = show(&mut g, &pix, &frame(false));
    let fx = FxFrame { hazes: vec![HAZE], ..frame(false) };
    let out = show(&mut g, &pix, &fx);
    let c = changed(&out, &plain);
    assert!(c.len() > 1000, "{}", c.len());
    let far = c.iter().map(|&i| ((i % W) as f32 - 264.0).hypot((i / W) as f32 - 150.0)).fold(0.0, f32::max);
    assert!((30.0..61.0).contains(&far), "{far}");
    // no colour that wasn't there
    let two = [at(&plain, 130, 40), at(&plain, 135, 40)];
    assert!(two[0] != two[1] && c.iter().all(|&i| two.contains(&at(&out, i % W, i / W))));
    assert!(show(&mut g, &pix, &FxFrame { time: 3.2, ..fx }) != out);
}

#[test]
fn trails_join_with_no_seam_in_any_order() {
    let bend = |p: [f32; 2], q: [f32; 2]| Trail { a: p, b: q, ..TRAIL };
    let (a, b, c) = ([0.0, 0.0], [100.0, 0.0], [180.0, 60.0]);
    // the corners of the first piece at `b`, and of the second
    for (one, two) in [(bend(a, b), bend(b, c)), (bend(b, a), bend(b, c)), (bend(a, b), bend(c, b))] {
        let v = vapour(&[one, two], &[]);
        let near = |t: usize, all: &[f32]| -> Vec<[u32; 2]> {
            let mut p: Vec<[u32; 2]> = all.chunks(VERTEX).skip(t).take(6).map(|v| [v[0], v[1]]).filter(|p| (p[0] - 100.0).hypot(p[1]) < 20.0).map(|p| p.map(f32::to_bits)).collect();
            p.sort();
            p.dedup();
            p
        };
        // each piece is six corners and a faded end of six
        assert_eq!(v.len(), 24 * VERTEX);
        assert_eq!((near(0, &v).len(), near(0, &v)), (2, near(12, &v)));
    }
    // one of no length is nothing
    assert!(vapour(&[bend(a, a)], &[]).is_empty());
}

#[test]
fn a_trail_is_over_the_ground_lit_and_under_what_is_higher() {
    let Some(mut g) = gpu() else { return };
    let (pix, mut fx) = built();
    (fx.builds, fx.built) = (vec![], None);
    let plain = show(&mut g, &pix, &fx);
    let across = Trail { a: [150.0, 150.0], b: [380.0, 150.0], ..TRAIL };
    fx.trails = vec![across];
    let high = show(&mut g, &pix, &fx);
    assert!(at(&high, 300, 150)[2] > at(&plain, 300, 150)[2] + 20 && at(&high, 210, 150)[0] > at(&plain, 210, 150)[0] + 20);
    fx.trails = vec![Trail { height: [101.0; 2], ..across }];
    let low = show(&mut g, &pix, &fx);
    assert!(at(&low, 300, 150)[2] > at(&plain, 300, 150)[2] + 20 && at(&low, 210, 150) == at(&plain, 210, 150));
    // the light is taken at the ends of its pieces, so these are short
    let pieces = (0..23).map(|i| Trail { a: [150.0 + 10.0 * i as f32, 150.0], b: [160.0 + 10.0 * i as f32, 150.0], ..TRAIL }).collect();
    // a light at its height
    let red = |v: &[u8]| (290..310).map(|x| at(v, x, 150)[0] - at(v, x, 150)[2]).sum::<i32>();
    let lamp = |rgb| vec![Light { at: [300.0, 150.0], h: 180.0, radius: 60.0, rgb }];
    fx.trails = pieces;
    fx.lights = lamp([1.5, 0.2, 0.0]);
    let warm = show(&mut g, &pix, &fx);
    fx.lights = lamp([0.0, 0.2, 1.5]);
    let cold = show(&mut g, &pix, &fx);
    assert!(red(&warm) > red(&cold) + 400, "{} {}", red(&warm), red(&cold));
}

#[test]
fn stains_darken_the_land_around_them_and_never_the_water() {
    let Some(mut g) = gpu() else { return };
    let pix = field();
    let marks = vec![stain(MarkKind::Scorch, [330.0, 100.0]), stain(MarkKind::Oil, [330.0, 200.0])];
    let plain = show(&mut g, &pix, &frame(false));
    let out = show(&mut g, &pix, &FxFrame { marks: marks.clone(), ..frame(false) });
    for y in [100, 200] {
        assert!(at(&out, 330, y)[0] < at(&plain, 330, y)[0] / 2, "{y}: {:?}", at(&out, 330, y));
    }
    let far = changed(&out, &plain).iter().map(|&i| ((i % W) as f32 - 330.0).hypot(((i / W) as f32 - 100.0).abs().min(((i / W) as f32 - 200.0).abs()))).fold(0.0, f32::max);
    assert!((26.0..75.0).contains(&far), "{far}");
    let sea = show(&mut g, &pix, &frame(true));
    assert!(show(&mut g, &pix, &FxFrame { marks, ..frame(true) }) == sea);
}

#[test]
fn a_stain_keeps_its_look_as_the_view_goes_along() {
    let m = |x: f32| stain(MarkKind::Scorch, [x, 100.0]);
    assert_eq!(seed(&m(200.0), [1000.0, 500.0]), seed(&m(190.0), [1010.0, 500.0]));
    assert_ne!(seed(&m(200.0), [1000.0, 500.0]), seed(&m(260.0), [1000.0, 500.0]));
}

#[test]
fn wind_and_gusts_light_the_green_ground_only() {
    let Some(mut g) = gpu() else { return };
    let pix = field();
    let plain = show(&mut g, &pix, &frame(false));
    let one = show(&mut g, &pix, &FxFrame { wind: Some(WIND), ..frame(false) });
    let c = changed(&one, &plain);
    assert!(c.len() > 15_000 && c.iter().all(|i| i % W < 264), "{}", c.len());
    // it is subtle, and it moves
    let most = c.iter().map(|&i| (at(&one, i % W, i / W)[1] - 88).abs()).max();
    assert!(most.is_some_and(|m| (6..40).contains(&m)), "{most:?}");
    assert!(show(&mut g, &pix, &FxFrame { wind: Some(Wind { time: 4.0, ..WIND }), ..frame(false) }) != one);
    let gust = show(&mut g, &pix, &FxFrame { gusts: vec![GUST], ..frame(false) });
    let c = changed(&gust, &plain);
    let reach = |i: &usize| ((i % W) as f32 - 200.0).hypot((i / W) as f32 - 150.0);
    assert!(c.len() > 1000 && c.iter().all(|i| i % W < 264 && (22.0..78.0).contains(&reach(i))), "{}", c.len());
    // water is no grass, however green it is
    let sea = show(&mut g, &pix, &frame(true));
    assert!(show(&mut g, &pix, &FxFrame { wind: Some(WIND), gusts: vec![GUST], ..frame(true) }) == sea);
}

#[test]
fn a_turning_wind_makes_no_jump() {
    let near = |a: ([f32; 4], f32), b: ([f32; 4], f32)| {
        // how much of each of the 16 ways there is
        let part = |w: ([f32; 4], f32)| {
            let mut p = [0f32; 17];
            for (i, t) in [(0, 1.0 - w.1), (2, w.1)] {
                p[(w.0[i + 1].atan2(w.0[i]).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * 16.0).round() as usize % 16] += t;
            }
            p
        };
        part(a).iter().zip(part(b)).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    };
    for i in -700..700 {
        let h = i as f32 * 0.01;
        assert!(near(winds(h), winds(h + 0.01)) < 0.05, "{h}");
    }
}

#[test]
fn a_build_is_itself_below_its_front_and_glass_above() {
    let Some(mut g) = gpu() else { return };
    let (pix, fx) = built();
    let plain = show(&mut g, &pix, &FxFrame { builds: vec![], built: None, ..fx.clone() });
    let out = show(&mut g, &pix, &fx);
    let row = |v: &[u8], y: usize, c: usize| (190..230).map(|x| at(v, x, y)[c]).sum::<i32>() / 40;
    // the front is where the height is 130, 30 rows down
    assert!(row(&out, 150, 1) > row(&plain, 150, 1) + 60);
    for y in [160, 170] {
        assert!((row(&out, y, 0) - row(&plain, y, 0)).abs() < 8, "{y}");
    }
    // the red behind it shows
    let glass = (125..145).map(|y| row(&out, y, 0) - row(&out, y, 2)).max();
    assert!(glass.is_some_and(|r| r > 30), "{glass:?}");
    assert!(at(&out, 210, 120)[1] > at(&out, 210, 126)[1], "its edge is bright");
    // it glows on the ground beside it, also when nothing else does
    assert!(at(&out, 176, 135)[1] > at(&plain, 176, 135)[1] + 3);
    let done = FxFrame { builds: vec![Build { progress: 1.0, strength: 0.0, ..fx.builds[0] }], ..fx.clone() };
    assert!(show(&mut g, &pix, &done) == plain);
    // planes and areas that don't fit
    show(&mut g, &pix, &FxFrame { built: Some(vec![1; 7]), ..fx.clone() });
    show(&mut g, &pix, &FxFrame { builds: vec![Build { area: [-900, 9000, 9000, -5], ..fx.builds[0] }], ..fx });
}

#[test]
fn a_build_that_glows_leaves_a_beam_its_colour() {
    let Some(mut g) = gpu() else { return };
    let (pix, mut fx) = built();
    // a beam far from the building, and no glow asked for
    let beam = 60 * W + 300;
    fx.mask[beam] |= EMISSIVE | BEAM;
    let plain = show(&mut g, &pix, &FxFrame { builds: vec![], built: None, ..fx.clone() });
    let far = |out: &[u8]| (0..3).map(|c| (at(out, 300, 60)[c] - at(&plain, 300, 60)[c]).abs()).max().unwrap();
    assert!(fx.glow.is_none() && far(&show(&mut g, &pix, &fx)) < 20);
    assert!(far(&show(&mut g, &pix, &FxFrame { glow: Some((1.0, 24.0)), ..fx })) > 40);
}

#[test]
fn a_grade_is_over_all_of_the_view_and_one_that_changes_nothing_does_nothing() {
    let Some(mut g) = gpu() else { return };
    let pix = field();
    let plain = show(&mut g, &pix, &frame(false));
    let with = |g: &mut Gpu, grade| show(g, &pix, &FxFrame { grade: Some(grade), ..frame(false) });
    let same = Grade { hue: 0.0, saturation: 1.0, contrast: 1.0, flash: [1.0, 1.0, 1.0, 0.0] };
    let out = with(&mut g, same);
    assert!((0..W * H * 4).all(|i| out[i].abs_diff(plain[i]) <= 1));
    let gray = with(&mut g, Grade { saturation: 0.0, ..same });
    let [r, gr, b] = at(&gray, 200, 150);
    assert!((r - gr).abs() <= 1 && (gr - b).abs() <= 1, "{r} {gr} {b}");
    let white = with(&mut g, Grade { flash: [1.0; 4], ..same });
    assert!((0..W * H).all(|i| if inside(i) { white[i * 4] == 255 } else { white[i * 4..][..4] == plain[i * 4..][..4] }));
}

#[test]
fn a_finer_picture_has_the_same_effects_at_the_same_size() {
    let Some(mut g) = gpu() else { return };
    let (pix, mut fx) = everything();
    fx.shape = None;
    let coarse = show(&mut g, &pix, &fx);
    fn larger<T: Copy>(v: &[T], w: usize, k: usize) -> Vec<T> {
        v.chunks(w).flat_map(|row| (0..k).flat_map(move |_| row.iter().flat_map(move |p| (0..k).map(move |_| *p)))).collect()
    }
    for k in [2, 3] {
        let two: Vec<[u8; 2]> = fx.built.as_ref().unwrap().chunks(2).map(|p| [p[0], p[1]]).collect();
        let built = larger(&two, W, k).concat();
        let fine = show(&mut g, &larger(&pix, W, k), &FxFrame { detail: k as u32, mask: larger(&fx.mask, W, k), built: Some(built), ..fx.clone() });
        // the mean of each pixel's own
        let mut off = 0.0;
        for i in (0..W * H).filter(|i| inside(*i)) {
            for c in 0..3 {
                let sum: u32 = (0..k * k).map(|j| fine[((i / W * k + j / k) * W * k + i % W * k + j % k) * 4 + c] as u32).sum();
                off += (sum as f32 / (k * k) as f32 - coarse[i * 4 + c] as f32).abs();
            }
        }
        let off = off / (272 * 236 * 3) as f32;
        assert!(off < 6.0, "{k}: {off}");
    }
}

#[test]
fn everything_at_its_most_leaves_a_picture() {
    let Some(mut g) = gpu() else { return };
    let (pix, mut fx) = everything();
    fx.hazes = vec![Haze { strength: 32.0, radius: 1024.0, ..HAZE }; 256];
    fx.trails = vec![Trail { half: [256.0; 2], rgb: [16.0; 3], ..TRAIL }; 2048];
    fx.gusts = vec![Gust { radius: 4096.0, width: 1024.0, strength: 4.0, ..GUST }; 64];
    fx.marks = vec![stain(MarkKind::Scorch, [200.0, 100.0]); 2000];
    fx.wind = Some(Wind { time: 1e6, strength: 4.0, heading: 1e9 });
    fx.builds[0].strength = 4.0;
    fx.grade = Some(Grade { hue: 1e6, saturation: 4.0, contrast: 4.0, flash: [4.0, 0.0, 0.0, 0.5] });
    let out = show(&mut g, &pix, &fx);
    assert!((0..W * H).filter(|i| !inside(*i)).all(|i| out[i * 4..][..3] == [palette()[pix[i] as usize * 4], palette()[pix[i] as usize * 4 + 1], palette()[pix[i] as usize * 4 + 2]]));
}

/// The time of each step by the adapter's own clock, the least of many: `WGPU_POWER_PREF=high cargo test --release --lib -- --ignored
/// --nocapture the_time_of_each_step`
#[test]
#[ignore]
fn the_time_of_each_step() {
    const N: u32 = 32;
    let Some(g) = gpu() else { return };
    let (device, queue) = (&g.device, &g.queue);
    let (w, h) = (1920u32, 1080u32);
    let any = |i: u32, k: u32| (i.wrapping_mul(0x9e37_79b1).wrapping_add(k * 77_777).wrapping_mul(0x2c1b_3c6d) >> 8) as f32 / 16_777_216.0;
    let place = |i: u32, k: u32| [128.0 + 1790.0 * any(i, k), 32.0 + 1010.0 * any(i, k + 1)];
    let all = (w * h) as usize;
    let area = [128, 32, w, h - 32];
    let mut fx = FxFrame { view: area.map(|v| v as i32), mask: vec![], ..everything().1 };
    fx.hazes = (0..256).map(|i| Haze { at: place(i, 1), radius: 20.0 + 40.0 * any(i, 3), ..HAZE }).collect();
    fx.trails = (0..34).flat_map(|i| {
        let ([x, y], (s, c)) = (place(i, 4), (any(i, 6) * 6.3).sin_cos());
        let at = move |k: u32| [x + c * k as f32 * 9.0, y + s * k as f32 * 9.0];
        (0..60).map(move |k| Trail { a: at(k), b: at(k + 1), half: [1.0 + k as f32 * 0.12, 1.1 + k as f32 * 0.12], alpha: [0.6; 2], ..TRAIL })
    }).collect();
    fx.marks = (0..400).map(|i| Mark { half: 8.0 + 30.0 * any(i, 9), ..stain(if i % 4 == 0 { MarkKind::Oil } else { MarkKind::Scorch }, place(i, 7)) }).collect();
    fx.gusts = (0..6).map(|i| Gust { at: place(i, 10), radius: 120.0, width: 60.0, strength: 1.0 }).collect();
    fx.lights = (0..200).map(|i| Light { at: place(i, 12), h: 120.0, radius: 120.0, rgb: [1.0, 0.7, 0.3] }).collect();
    // twenty buildings of 100 by 100
    let mut plane = vec![0u8; all * 2];
    fx.builds = (0..20).map(|i| {
        let [x, y] = [200 + (i % 7) * 230, 100 + (i / 7) * 300];
        for p in (y..y + 100).flat_map(|y| (x..x + 100).map(move |x| y * w + x)) {
            plane[p as usize * 2] = i as u8 + 1;
        }
        Build { area: [x, y, x + 100, y + 100].map(|v| v as i32), foot: 100.0, top: 160.0, progress: 0.5, strength: 1.0, rgb: [0.2, 1.0, 0.4] }
    }).collect();
    fx.built = Some(plane);
    use wgpu::{BufferUsages as B, TextureFormat as F, TextureUsages as U};
    let on = U::TEXTURE_BINDING | U::COPY_DST | U::RENDER_ATTACHMENT;
    let new = |name, (w, h), f| crate::gpu::tex(device, name, w, h, f, on);
    let (scene, mask, shape) = (new("scene", (w, h), F::Rgba16Float), new("mask", (w, h), F::R8Uint), new("shape", (w, h), F::Rgba16Float));
    let (bend, half, pal, noise) = (new("bend", (w, h), F::Rgba16Float), new("half", (w / 2, h / 2), F::Rgba16Float), new("pal", (256, 1), F::Rgba8Uint), new("noise", (256, 256), F::Rgba8Unorm));
    let fill = |t: &wgpu::Texture, one: &[u8]| super::super::upload(queue, t, &one.repeat((t.width() * t.height()) as usize), (t.width(), t.height()), one.len() as u32);
    // green ground, all of it seen
    let px = [0.27, 0.35, 0.16, 1.0].map(|v| crate::fx::half(v).to_le_bytes()).concat();
    fill(&scene, &px);
    fill(&mask, &[SEEN_FULL | GROUND]);
    fill(&pal, &[90, 80, 70, 0]);
    super::super::upload(queue, &noise, &super::super::noise_tile(), (256, 256), 4);
    let mut more = super::More::new(device, &noise);
    let mut least = std::collections::BTreeMap::<&str, f64>::new();
    let mut cpu = f64::MAX;
    for _ in 0..60 {
        let set = device.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: N });
        *more.clock.borrow_mut() = Some((set.clone(), vec![]));
        let mut enc = device.create_command_encoder(&Default::default());
        let from = std::time::Instant::now();
        more.begin(queue, &mut enc, &fx, area, (w, h), 1);
        more.land(&mut enc, &scene, &mask, &shape, &pal);
        more.bend(&mut enc, &bend, &shape, true);
        more.trails(&mut enc, &half, &shape);
        more.glow(&mut enc, &half, &mask, &shape, true);
        cpu = cpu.min(from.elapsed().as_secs_f64() * 1e3);
        let buffer = |usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: N as u64 * 8, usage, mapped_at_creation: false });
        let (a, b) = (buffer(B::QUERY_RESOLVE | B::COPY_SRC), buffer(B::MAP_READ | B::COPY_DST));
        enc.resolve_query_set(&set, 0..N, &a, 0);
        enc.copy_buffer_to_buffer(&a, 0, &b, 0, N as u64 * 8);
        queue.submit([enc.finish()]);
        b.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let bytes = b.slice(..).get_mapped_range().unwrap();
        let t = |i: usize| u64::from_le_bytes(std::array::from_fn(|k| bytes[i * 8 + k]));
        let names = more.clock.borrow_mut().take().unwrap().1;
        for (i, n) in names.iter().enumerate() {
            let ms = t(i * 2 + 1).saturating_sub(t(i * 2)) as f64 * queue.get_timestamp_period() as f64 / 1e6;
            let l = least.entry(n).or_insert(f64::MAX);
            *l = l.min(ms);
        }
    }
    println!("{}, 1920x1080, in ms: {least:.3?}, all {:.2}; the processor's part {cpu:.2}", g.adapter.get_info().name, least.values().sum::<f64>());
}

/// `cargo test --release --lib -- --ignored --nocapture the_time_of_the_ribbons`
#[test]
#[ignore]
fn the_time_of_the_ribbons() {
    let trails: Vec<Trail> = (0..2048).map(|i| (i % 60, i / 60)).map(|(k, i)| {
        let at = |k: i32| [130.0 + 50.0 * i as f32, 100.0 + 9.0 * k as f32];
        Trail { a: at(k), b: at(k + 1), ..TRAIL }
    }).collect();
    let lights: Vec<Light> = (0..200).map(|i| Light { at: [150.0 + 8.0 * i as f32, 300.0], h: 120.0, radius: 120.0, rgb: [1.0; 3] }).collect();
    let run = |l: &[Light]| (0..50).map(|_| {
        let t = std::time::Instant::now();
        std::hint::black_box(vapour(&trails, l));
        t.elapsed()
    }).min().unwrap();
    println!("2048 pieces: {:?}, with 200 lights {:?}", run(&[]), run(&lights));
}
