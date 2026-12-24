//! The effects pass on the graphics adapter, on made-up frames. Without an adapter the tests pass with a message.
use crate::fx::*;
use crate::fxpass;
use crate::gpu::Gpu;
use std::sync::Arc;

const W: usize = 400;
const H: usize = 300;
const VIEW: [i32; 4] = [128, 32, 400, 268];

fn gpu() -> Option<Gpu> {
    Gpu::offscreen().map_err(|e| eprintln!("not tested: {e}")).ok()
}

/// Sea in the west of the map, a beach at pixel 160 of it, land in the east.
fn coast() -> Arc<Ground> {
    let heights = (0..40 * 40).map(|i| if i % 40 < 10 { 20 } else { 110 }).collect();
    Arc::new(Ground { width: 40, depth: 40, sea: 65, heights, art: vec![] })
}

fn palette() -> Vec<u8> {
    (0..=255u8).flat_map(|i| [i, i.wrapping_mul(7), 255 - i, 0]).collect()
}

fn pixels() -> Vec<u8> {
    (0..W * H).map(|i| (i * 31 % 251) as u8 / 2).collect()
}

fn inside(i: usize) -> bool {
    let (x, y) = ((i % W) as i32, (i / W) as i32);
    x >= VIEW[0] && y >= VIEW[1] && x < VIEW[2] && y < VIEW[3]
}

/// Frame effects with nothing asked for, all of the view the terrain's.
fn frame() -> FxFrame {
    let mask = (0..W * H).map(|i| if inside(i) { SEEN_FULL | GROUND } else { 0 }).collect();
    FxFrame { view: VIEW, camera: (40, 60), ground: coast(), mask, ..Default::default() }
}

const WATER: Water = Water { time: 3.0, caustics: 1.0, scale: 40.0, surf: 1.0, surf_reach: 60.0, shallows: 1.0 };

fn full() -> FxFrame {
    FxFrame {
        lights: vec![Light { at: [200.0, 150.0], h: 65.0, radius: 300.0, rgb: [1.0, 0.8, 0.5] }],
        rings: vec![Ring { at: [260.0, 150.0], radius: 60.0, width: 30.0, strength: 9.0 }],
        wakes: vec![Wake { a: [180.0, 100.0], b: [180.0, 200.0], half: [12.0, 20.0], height: [1.0, 0.5], foam: [1.0, 0.5] }],
        glow: Some((1.0, 40.0)),
        water: Some(WATER),
        ..frame()
    }
}

fn convert(g: &mut Gpu, pix: &[u8]) -> Vec<u8> {
    g.resize((W as u32, H as u32));
    g.upload_palette(&palette());
    g.upload_frame(pix, None);
    g.convert_frame();
    g.effects(None, true);
    g.read_shown()
}

fn with(g: &mut Gpu, fx: &FxFrame) -> Vec<u8> {
    g.effects(Some(fx), true);
    assert!(g.has_effects(), "the pass ran");
    g.read_shown()
}

/// The pixels that differ, by their place.
fn changed(a: &[u8], b: &[u8]) -> Vec<usize> {
    (0..W * H).filter(|&i| a[i * 4..i * 4 + 4] != b[i * 4..i * 4 + 4]).collect()
}

#[test]
fn a_frame_without_effects_is_its_palettes_bytes() {
    let Some(mut g) = gpu() else { return };
    let (pix, pal) = (pixels(), palette());
    let plain: Vec<u8> = pix.iter().flat_map(|&i| [pal[i as usize * 4], pal[i as usize * 4 + 1], pal[i as usize * 4 + 2], 255]).collect();
    assert_eq!(convert(&mut g, &pix), plain);
    let scaled = g.scaled_frame(2);
    assert_ne!(with(&mut g, &full()), plain);
    assert_ne!(g.scaled_frame(2), scaled);
    // the frame texture itself holds no effects, and the next frame has none left
    assert_eq!(g.read_frame_texture(), plain);
    g.effects(None, true);
    assert_eq!(g.read_shown(), plain);
    assert_eq!(g.scaled_frame(2), scaled);
}

#[test]
fn effects_that_ask_for_nothing_change_nothing() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &pixels());
    assert_eq!(with(&mut g, &frame()), plain);
    // nor does glow with nothing that gives light, nor light of no strength
    let fx = FxFrame { glow: Some((1.0, 40.0)), lights: vec![Light { at: [200.0, 150.0], h: 65.0, radius: 50.0, rgb: [0.0; 3] }], ..frame() };
    assert_eq!(with(&mut g, &fx), plain);
}

#[test]
fn nothing_outside_the_view_or_on_the_interface_changes() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &pixels());
    let mut fx = full();
    for i in (0..W * H).filter(|i| inside(*i)) {
        // a panel, and a bright shot beside it
        if (200..260).contains(&(i % W)) && (100..160).contains(&(i / W)) {
            fx.mask[i] = 0;
        } else if (260..270).contains(&(i % W)) {
            fx.mask[i] = SEEN_FULL | EMISSIVE;
        }
    }
    let c = changed(&with(&mut g, &fx), &plain);
    assert!(c.len() > 30_000);
    assert!(c.iter().all(|&i| fx.mask[i] != 0));
}

#[test]
fn glow_spreads_from_the_pixels_that_give_light() {
    let Some(mut g) = gpu() else { return };
    let mut pix = vec![20u8; W * H];
    let plain_dark = convert(&mut g, &pix);
    let mut fx = FxFrame { glow: Some((1.0, 16.0)), ..frame() };
    let spot = |i: usize| (258..262).contains(&(i % W)) && (148..152).contains(&(i / W));
    (0..W * H).filter(|&i| spot(i)).for_each(|i| pix[i] = 250);
    // as bright, and not marked: no glow
    let plain = convert(&mut g, &pix);
    assert_eq!(with(&mut g, &fx), plain);
    (0..W * H).filter(|&i| spot(i)).for_each(|i| fx.mask[i] = SEEN_FULL | EMISSIVE);
    let lit = with(&mut g, &fx);
    let far = changed(&lit, &plain).iter().map(|&i| ((i % W) as f32 - 260.0).hypot((i / W) as f32 - 150.0)).fold(0.0, f32::max);
    assert!((8.0..80.0).contains(&far), "it reaches {far} pixels");
    let red = |x: usize| lit[(150 * W + x) * 4] as i32 - plain_dark[(150 * W + x) * 4] as i32;
    assert!(red(265) > red(275) && red(275) >= red(290), "{} {} {}", red(265), red(275), red(290));
}

#[test]
fn caustics_change_the_water_and_nothing_else() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[60; W * H]);
    let mut fx = FxFrame { water: Some(Water { surf: 0.0, ..WATER }), ..frame() };
    // a ship
    for i in (0..W * H).filter(|i| (150..170).contains(&(i % W)) && (100..150).contains(&(i / W))) {
        fx.mask[i] = SEEN_FULL;
    }
    let c = changed(&with(&mut g, &fx), &plain);
    let shore = Shore::of(&fx.ground, 8192).unwrap();
    let distance = |i: usize| {
        let (x, y) = ((i % W) as i32 - VIEW[0] + fx.camera.0, (i / W) as i32 - VIEW[1] + fx.camera.1);
        shore.cells[y as usize / shore.step * shore.size.0 + x as usize / shore.step][0]
    };
    assert!(c.iter().all(|&i| distance(i) > -4.0 && fx.mask[i] & GROUND != 0));
    let water = (0..W * H).filter(|&i| inside(i) && fx.mask[i] & GROUND != 0 && distance(i) > 12.0).count();
    assert!(water > 10_000 && c.len() * 10 > water * 7, "{} of {water}", c.len());
}

/// A sea that gets deeper to the west, with its shore at column `shore` of the cells, its picture `water` and the land's `land`.
fn painted(shore: usize, water: [u8; 3], land: [u8; 3]) -> Arc<Ground> {
    let heights = (0..80 * 40).map(|i| (100 + (i % 80) as i32 * 4 - shore as i32 * 4 - 2).clamp(5, 108) as u8).collect();
    let art = (0..160 * 80).map(|i| if i % 160 < shore * 2 { water } else { land }).collect();
    Arc::new(Ground { width: 80, depth: 40, sea: 100, heights, art })
}

#[test]
fn a_blue_sea_gets_a_soft_coast_and_acid_none() {
    let Some(mut g) = gpu() else { return };
    let (sea, sand) = ([30u8, 60, 140], [210u8, 190, 150]);
    let shallows = |shallows: f32| Some(Water { caustics: 0.0, surf: 0.0, shallows, ..WATER });
    // the shore is at column 60 of the cells, 960 of the map: 272 of the picture
    let mut picture = |water: [u8; 3], much: f32| {
        let mut colours = vec![0u8; 1024];
        colours[4..7].copy_from_slice(&water);
        colours[8..11].copy_from_slice(&sand);
        let pix: Vec<u8> = (0..W * H).map(|i| if i % W < 272 { 1 } else { 2 }).collect();
        g.resize((W as u32, H as u32));
        g.upload_palette(&colours);
        g.upload_frame(&pix, None);
        g.convert_frame();
        let ground = painted(60, water, sand);
        with(&mut g, &FxFrame { ground, camera: (816, 60), water: shallows(much), ..frame() })
    };
    let column = |v: &[u8], x: usize| -> [f32; 3] { [0, 1, 2].map(|k| (60..240).map(|y| v[(y * W + x) * 4 + k] as f32).sum::<f32>() / 180.0) };
    let (plain, soft) = (picture(sea, 0.0), picture(sea, 1.0));
    let step = |v: &[u8]| (180..330).map(|x| (0..3).map(|k| (column(v, x)[k] - column(v, x + 2)[k]).abs()).fold(0.0, f32::max)).fold(0.0, f32::max);
    assert!(step(&plain) > 100.0 && step(&soft) < 40.0, "{} {}", step(&plain), step(&soft));
    // clear and greener near the shore, and dry land stays as it is
    let (near, far) = (column(&soft, 255), column(&soft, 140));
    assert!(near[1] > far[1] + 25.0 && near[0] > far[0], "{near:?} {far:?}");
    assert_eq!(column(&soft, 380), column(&plain, 380));
    let acid = [20, 110, 60];
    assert_eq!(picture(acid, 0.0), picture(acid, 1.0));
}

#[test]
fn the_coast_is_soft_and_gray_under_the_gray_fog() {
    let Some(mut g) = gpu() else { return };
    let (sea, sand) = ([30u8, 60, 140], [210u8, 190, 150]);
    let gray = |c: [u8; 3]| [((c[0] as u32 + c[1] as u32 + c[2] as u32) / 3) as u8; 3];
    let mut colours = vec![0u8; 1024];
    for (i, c) in [sea, sand, gray(sea), gray(sand)].iter().enumerate() {
        colours[4 * i + 4..4 * i + 7].copy_from_slice(c);
    }
    // the fog lies over the lower half
    let fog = |i: usize| i / W >= 150;
    let pix: Vec<u8> = (0..W * H).map(|i| (i % W >= 272) as u8 + 1 + 2 * fog(i) as u8).collect();
    g.resize((W as u32, H as u32));
    g.upload_palette(&colours);
    g.upload_frame(&pix, None);
    g.convert_frame();
    let mut fx = FxFrame { ground: painted(60, sea, sand), camera: (816, 60), water: Some(Water { caustics: 0.0, surf: 0.0, ..WATER }), ..frame() };
    for i in (0..W * H).filter(|&i| inside(i) && fog(i)) {
        fx.mask[i] = SEEN_DIM | GROUND;
    }
    let v = with(&mut g, &fx);
    let column = |x: usize, rows: std::ops::Range<usize>| -> [f32; 3] { [0, 1, 2].map(|k| rows.clone().map(|y| v[(y * W + x) * 4 + k] as f32).sum::<f32>() / rows.len() as f32) };
    let dim = |x: usize| column(x, 156..260);
    let step = (180..330).map(|x| (dim(x)[0] - dim(x + 2)[0]).abs()).fold(0.0, f32::max);
    assert!(step < 25.0, "{step}");
    for x in 135..390 {
        let (c, d) = (column(x, 100..148), dim(x));
        assert!(d.iter().all(|v| (v - d[0]).abs() < 1.5), "{x}: {d:?} isn't gray");
        assert!(((c[0] + c[1] + c[2]) / 3.0 - d[0]).abs() < 22.0, "{x}: {c:?} beside {d:?}");
    }
}

#[test]
fn the_caustics_are_in_the_shallows_and_not_over_the_deep() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[60; W * H]);
    let water = Some(Water { surf: 0.0, shallows: 0.0, scale: 16.0, ..WATER });
    // how much neighbours differ, which the web's thin lines do and a swell doesn't
    let mut web = |camera: (i32, i32)| {
        let v = with(&mut g, &FxFrame { ground: painted(60, [0; 3], [0; 3]), camera, water, ..frame() });
        assert_ne!(v, plain);
        let row = |y: usize| (140..260).map(|x| v[(y * W + x) * 4 + 1].abs_diff(v[(y * W + x + 3) * 4 + 1]) as u64).sum::<u64>();
        (40..260).map(row).sum::<u64>()
    };
    let (shallow, deep) = (web((810, 60)), web((40, 60)));
    assert!(shallow > deep * 4, "{shallow} {deep}");
}

/// How many of a ribbon's triangles lie the wrong way round.
fn folds(v: &[f32]) -> usize {
    let side = |t: &[f32]| (t[7] - t[0]) * (t[15] - t[1]) - (t[8] - t[1]) * (t[14] - t[0]);
    v.chunks(42).filter(|p| side(&p[..21]) > 0.01 || side(&p[21..42]) > 0.01).count()
}

/// The narrowest that a ribbon through these places is to one side of its middle, of what it was asked to be.
fn narrowest(at: &[[f32; 2]], half: f32) -> f32 {
    let wakes: Vec<Wake> = at.windows(2).map(|p| Wake { a: p[0], b: p[1], half: [half; 2], height: [0.5; 2], foam: [0.5; 2] }).collect();
    let v = super::ribbons(&wakes);
    assert_eq!(folds(&v), 0);
    // the ends of a section, and the middle between them, which is on the way through the places
    let near = |p: [f32; 2]| {
        let to = |a: [f32; 2], b: [f32; 2]| {
            let (d, e) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
            let t = ((d[0] * e[0] + d[1] * e[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
            ((e[0] - d[0] * t).powi(2) + (e[1] - d[1] * t).powi(2)).sqrt()
        };
        at.windows(2).map(|w| to(w[0], w[1])).fold(f32::MAX, f32::min)
    };
    v.chunks(7).map(|c| near([c[0], c[1]])).fold(f32::MAX, f32::min) / half
}

#[test]
fn a_wake_keeps_its_width_where_short_pieces_join_long_ones() {
    // the newest piece at the boat, from next to nothing to a whole one, before a long one at a slant
    for k in 1..40 {
        let head = k as f32 * 0.6;
        let width = narrowest(&[[0.0, 0.0], [head, 0.0], [head + 38.0, 20.0], [head + 80.0, 40.0]], 40.0);
        assert!(width > 0.8, "{head}: {width}");
    }
    // the curve doesn't go back or past its pieces
    let at = [[0.0f32, 0.0], [2.0, 0.0], [40.0, 20.0]];
    let wakes: Vec<Wake> = at.windows(2).map(|p| Wake { a: p[0], b: p[1], half: [1.0; 2], height: [0.5; 2], foam: [0.5; 2] }).collect();
    let v = super::ribbons(&wakes);
    let middles: Vec<f32> = v.chunks(42).map(|p| (p[14] + p[35]) / 2.0).collect();
    assert!(middles.windows(2).all(|w| w[1] > w[0]) && middles.iter().all(|x| (0.0..=40.0).contains(x)), "{middles:?}");
}

#[test]
fn a_slow_boats_wake_is_not_pinched_by_whole_pixels() {
    // places a few pixels apart on straight ways of several slopes, each rounded to a whole pixel
    for slope in [0.0f32, 0.1, 0.25, 0.4, 0.7, 1.0] {
        let at: Vec<[f32; 2]> = (0..30).map(|i| [(i * 4) as f32, (i as f32 * 4.0 * slope).round()]).collect();
        let width = narrowest(&at, 30.0);
        assert!(width > 0.85, "{slope}: {width}");
    }
}

#[test]
fn a_wake_goes_round_a_bend_in_one_piece() {
    // five pieces that turn right round by a quarter each, wider than there is room for
    let at = [[0.0f32, 0.0], [40.0, 0.0], [60.0, 30.0], [30.0, 55.0], [0.0, 30.0]];
    let wakes: Vec<Wake> = at.windows(2).map(|p| Wake { a: p[0], b: p[1], half: [40.0; 2], height: [0.0; 2], foam: [0.5; 2] }).collect();
    let v = super::ribbons(&wakes);
    let corners: Vec<&[f32]> = v.chunks(7).collect();
    assert!(corners.len() > at.len() * 6 && corners.len().is_multiple_of(6));
    assert_eq!(folds(&v), 0);
    for two in corners.chunks(6).collect::<Vec<_>>().windows(2) {
        assert_eq!((two[0][2], two[0][5]), (two[1][0], two[1][1]), "a gap");
    }
    // pieces that don't join are two ribbons
    let apart = [Wake { b: [10.0, 0.0], ..wakes[0] }, wakes[2]];
    assert_eq!(super::ribbons(&apart).len(), 2 * 6 * 7);
}

#[test]
fn a_time_has_one_picture() {
    let Some(mut g) = gpu() else { return };
    convert(&mut g, &pixels());
    let fx = full();
    let first = with(&mut g, &fx);
    let later = with(&mut g, &FxFrame { water: Some(Water { time: 3.5, ..WATER }), ..fx.clone() });
    assert_ne!(first, later);
    assert_eq!(with(&mut g, &fx), first);
}

#[test]
fn under_the_gray_of_the_fog_effects_are_faint() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[60; W * H]);
    let sum = |v: &[u8]| v.iter().zip(&plain).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>();
    let fx = full();
    let clear = sum(&with(&mut g, &fx));
    let mask = fx.mask.iter().map(|&m| if m == 0 { 0 } else { SEEN_DIM | GROUND }).collect();
    let gray = sum(&with(&mut g, &FxFrame { mask, ..fx }));
    assert!(gray > 0 && gray * 2 < clear, "{gray} of {clear}");
}

#[test]
fn a_view_or_a_mask_that_does_not_fit_shows_the_plain_frame() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &pixels());
    for fx in [FxFrame { mask: vec![0; 5], ..full() }, FxFrame { view: [390, 32, 100, 268], ..full() }] {
        g.effects(Some(&fx), true);
        assert!(!g.has_effects());
        assert_eq!(g.read_shown(), plain);
    }
    // a view that is partly off the frame is drawn where it is on it
    let fx = FxFrame { view: [128, 32, 4000, 268], ..full() };
    assert!(!changed(&with(&mut g, &fx), &plain).is_empty());
}

#[test]
fn wakes_need_no_water_effects_and_stay_off_the_land() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[60; W * H]);
    // the shore is about at column 240 of the frame
    let wake = |x: f32| vec![Wake { a: [x, 80.0], b: [x, 220.0], half: [12.0, 20.0], height: [1.0, 0.5], foam: [1.0, 0.5] }];
    let c = changed(&with(&mut g, &FxFrame { wakes: wake(170.0), ..frame() }), &plain);
    assert!(c.len() > 1500);
    assert!(c.iter().all(|&i| (140..200).contains(&(i % W)) && (75..225).contains(&(i / W))));
    assert_eq!(with(&mut g, &FxFrame { wakes: wake(330.0), ..frame() }), plain);
}

#[test]
fn a_shake_moves_the_view_and_nothing_else() {
    let Some(mut g) = gpu() else { return };
    let mut pix = pixels();
    // a bright square in the dark, with its middle at (300, 100)
    for i in (0..W * H).filter(|i| inside(*i)) {
        pix[i] = if (290..310).contains(&(i % W)) && (90..110).contains(&(i / W)) { 250 } else { 10 };
    }
    let plain = convert(&mut g, &pix);
    assert_eq!(with(&mut g, &frame()), plain);
    let fx = FxFrame { shake: Shake { x: 9.0, y: 6.0, angle: 0.15 }, ..frame() };
    let out = with(&mut g, &fx);
    assert!(changed(&out, &plain).iter().all(|&i| inside(i)));
    // each pixel shows the picture's at its source, and there is no bare corner: the panels' colours are nowhere in the view
    let t = g.tilt().unwrap();
    for i in (0..W * H).filter(|i| inside(*i)) {
        let q = t.source([(i % W) as f32 + 0.5, (i / W) as f32 + 0.5]);
        let far = (q[0] - 300.0).abs().max((q[1] - 100.0).abs());
        if !(8.5..11.5).contains(&far) {
            assert_eq!(out[i * 4], if far < 10.0 { 250 } else { 10 }, "{q:?}");
        }
    }
    // the part that is held stays, and a next frame with no shake is the plain one
    let mut fx = fx;
    let box_ = |i: usize| (280..330).contains(&(i % W)) && (80..120).contains(&(i / W));
    (0..W * H).filter(|&i| box_(i)).for_each(|i| fx.mask[i] |= STILL);
    // what moves is the picture under it: here one with no bright square at all
    fx.under = Some(vec![10; W * H]);
    let held = with(&mut g, &fx);
    for i in (0..W * H).filter(|i| inside(*i)) {
        assert_eq!(held[i * 4], if box_(i) { plain[i * 4] } else { 10 });
    }
    // outside the view the frame is as given, not as the picture under the view has it: the frame-rate counter is only there
    assert!((0..W * H).filter(|i| !inside(*i)).all(|i| held[i * 4..i * 4 + 4] == plain[i * 4..i * 4 + 4]));
    assert_eq!(with(&mut g, &frame()), plain);
    assert!(g.tilt().is_none());
}

#[test]
fn a_shake_that_dies_away_ends_in_the_still_picture() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &pixels());
    let far = |g: &mut Gpu, a: f32| {
        let out = with(g, &FxFrame { shake: Shake { x: a, y: a, angle: a * 0.01 }, ..frame() });
        out.iter().zip(&plain).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
    };
    assert!(far(&mut g, 1e-4) <= 1);
    assert!(far(&mut g, 1.5) > 20);
}

#[test]
fn a_thin_beam_glows_in_its_own_colour() {
    let Some(mut g) = gpu() else { return };
    let on_beam = |i: usize| i / W == 150 && (150..380).contains(&(i % W));
    let (dark, bright) = ([20, 30, 40, 0], [235, 225, 200, 0]);
    for ground in [dark, bright] {
        for (own, colour) in [[255, 30, 20, 0], [30, 255, 40, 0], [40, 90, 255, 0]].into_iter().enumerate() {
            let pix: Vec<u8> = (0..W * H).map(|i| on_beam(i) as u8).collect();
            g.resize((W as u32, H as u32));
            let mut pal = vec![0u8; 1024];
            pal[..4].copy_from_slice(&ground);
            pal[4..8].copy_from_slice(&colour);
            g.upload_palette(&pal);
            g.upload_frame(&pix, None);
            g.convert_frame();
            let mut fx = FxFrame { glow: Some((1.0, 40.0)), ..frame() };
            (0..W * H).filter(|&i| on_beam(i)).for_each(|i| fx.mask[i] = SEEN_FULL | EMISSIVE | BEAM);
            let out = with(&mut g, &fx);
            let at = |x: usize, y: usize| -> [i32; 3] { std::array::from_fn(|c| out[(y * W + x) * 4 + c] as i32) };
            // along its whole length: the core near white, and 8 pixels off a clear halo with the beam's part the strongest
            for x in [170, 260, 360] {
                assert!(at(x, 150).iter().all(|&c| c > 170), "{:?}", at(x, 150));
                let gain: [i32; 3] = std::array::from_fn(|c| at(x, 158)[c] - ground[c] as i32);
                for c in (0..3).filter(|&c| c != own) {
                    assert!(gain[own] > gain[c] + 25, "{colour:?} on {ground:?}: {gain:?}");
                }
            }
        }
    }
}

#[test]
fn everything_at_its_most_leaves_a_picture() {
    let Some(mut g) = gpu() else { return };
    // a chequer of two grays, all of it giving light
    let pix: Vec<u8> = (0..W * H).map(|i| if (i % W / 8 + i / W / 8).is_multiple_of(2) { 30 } else { 160 }).collect();
    convert(&mut g, &pix);
    let mask = frame().mask.iter().map(|m| if *m == 0 { 0 } else { SEEN_FULL | GROUND | EMISSIVE }).collect();
    let fx = FxFrame {
        mask,
        lights: vec![Light { at: [260.0, 150.0], h: 65.0, radius: 4096.0, rgb: [16.0; 3] }; 1024],
        rings: vec![Ring { at: [260.0, 150.0], radius: 80.0, width: 1024.0, strength: 64.0 }; 64],
        wakes: vec![Wake { a: [180.0, 60.0], b: [180.0, 200.0], half: [512.0, 0.0], height: [1.0; 2], foam: [1.0; 2] }; 4096],
        glow: Some((4.0, 64.0)),
        water: Some(Water { time: 1e6, caustics: 3.0, scale: 4.0, surf: 1.0, surf_reach: 1024.0, shallows: 1.0 }),
        shake: Shake { x: 96.0, y: -96.0, angle: 0.2 },
        ..frame()
    };
    let out = with(&mut g, &fx);
    // on land, where the picture is only lit and bent: neither white all over nor without contrast, nor black as a NaN would be
    let land: Vec<i32> = (0..W * H).filter(|&i| i % W > 330 && inside(i)).map(|i| out[i * 4] as i32).collect();
    let (low, high) = (*land.iter().min().unwrap(), *land.iter().max().unwrap());
    assert!(low > 60 && low < 240 && high - low > 10, "{low} to {high}");
    assert!((0..W * H).filter(|&i| inside(i)).all(|i| out[i * 4 + 1] > 0 || out[i * 4 + 2] > 0));
}

/// A frame of one gray, with a wall on the land: 20 pixels wide and 40 high, seen from above and from the south.
fn wall() -> FxFrame {
    let mut normals = vec![[0i8; 4]; W * H];
    let mut heights = vec![0u16; W * H];
    // the land is 110 high; the wall's foot is in row 170 and its top's lower edge 20 rows above that
    for i in 0..W * H {
        let (x, y) = (i % W, i / W);
        if (330..350).contains(&x) && (140..170).contains(&y) {
            let top = y < 150;
            normals[i] = if top { [0, 127, 0, 0] } else { [0, 0, 127, 0] };
            heights[i] = if top { 150 * 16 } else { (110 + (170 - y as u16) * 2) * 16 };
        }
    }
    let mut fx = frame();
    let area = VIEW.map(|v| v as usize);
    fx.shape = Shape::of(area, 1, fx.camera, W, &normals, &heights, &fx.ground);
    assert!(fx.shape.is_some());
    fx
}

const GRAY: usize = 90;

fn mean(v: &[u8], x: std::ops::Range<usize>, y: std::ops::Range<usize>) -> f32 {
    let n = (x.len() * y.len()) as f32;
    y.flat_map(|y| x.clone().map(move |x| y * W + x)).map(|i| v[i * 4] as f32).sum::<f32>() / n
}

#[test]
fn a_wall_shades_the_ground_on_its_far_side_from_the_sun() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[GRAY as u8; W * H]);
    let sun = Shadows { strength: 1.0, softness: 3.0, lights: false };
    let out = with(&mut g, &FxFrame { shadows: Some(sun), ..wall() });
    assert!(changed(&out, &plain).iter().all(|&i| inside(i)));
    // the sun is in the west and a little south: the shadow lies to the east
    let (east, west) = (mean(&out, 354..364, 155..162), mean(&out, 312..322, 155..162));
    assert!(east < GRAY as f32 * 0.6 && west > GRAY as f32 * 0.97, "{east} {west}");
    // 40 high reaches 32 pixels
    assert!(mean(&out, 392..398, 150..165) > GRAY as f32 * 0.95);
}

#[test]
fn a_plane_beside_a_tank_casts_a_shadow_of_its_own() {
    let Some(mut g) = gpu() else { return };
    convert(&mut g, &[GRAY as u8; W * H]);
    // two plates that meet on the map: one 20 over the land, and one 110 over it
    let mut normals = vec![[0i8; 4]; W * H];
    let mut heights = vec![0u16; W * H];
    for (x0, y0, wide, up) in [(280, 150, 10, 130), (240, 105, 40, 220)] {
        for i in (y0..y0 + 30).flat_map(|y| (x0..x0 + wide).map(move |x| y * W + x)) {
            normals[i] = [0, 127, 0, 0];
            heights[i] = up * 16;
        }
    }
    // the tank's south side, down to the ground
    for i in (180..190).flat_map(|y| (280..290).map(move |x| y * W + x)) {
        normals[i] = [0, 0, 127, 0];
        heights[i] = (130 - (i / W - 180) as u16 * 2) * 16;
    }
    let mut fx = frame();
    fx.shape = Shape::of(VIEW.map(|v| v as usize), 1, fx.camera, W, &normals, &heights, &fx.ground);
    fx.shadows = Some(Shadows { strength: 1.0, softness: 3.0, lights: false });
    let out = with(&mut g, &fx);
    // its own upper side is in the sun
    assert!(mean(&out, 250..270, 115..125) > GRAY as f32 * 0.98, "{}", mean(&out, 250..270, 115..125));
    // the plane's is 88 to the east of it and 28 to the north, whole, with a soft edge
    let row = |x: std::ops::Range<usize>| mean(&out, x, 142..152);
    assert!(row(336..360) < GRAY as f32 * 0.6, "{}", row(336..360));
    // between it and the tank's own is light: no wall joins the two
    assert!(row(310..318) > GRAY as f32 * 0.95, "{}", row(310..318));
    let edge = [360, 366, 372].map(|x| row(x..x + 4));
    assert!(edge[0] + 5.0 < edge[1] && edge[1] + 5.0 < edge[2], "{edge:?}");
    assert!(row(376..384) > GRAY as f32 * 0.95, "{}", row(376..384));
}

#[test]
fn a_light_is_on_the_sides_that_face_it_and_a_wall_hides_it() {
    let Some(mut g) = gpu() else { return };
    convert(&mut g, &[GRAY as u8; W * H]);
    // in front of the wall, 20 over the ground, whose point is 30 south of the wall's foot
    let light = |y: f32| vec![Light { at: [340.0, y - 10.0], h: 130.0, radius: 120.0, rgb: [1.0; 3] }];
    let front = with(&mut g, &FxFrame { lights: light(200.0), ..wall() });
    let behind = with(&mut g, &FxFrame { lights: light(120.0), ..wall() });
    let face = |v: &[u8]| mean(v, 332..348, 154..168);
    assert!(face(&front) > GRAY as f32 * 1.5, "{}", face(&front));
    assert!((face(&behind) - GRAY as f32).abs() < 3.0, "{}", face(&behind));
    // with its shadows, the ground before the wall gets less of the light behind it
    let sun = Shadows { strength: 1.0, softness: 3.0, lights: true };
    let ground = |v: &[u8]| mean(v, 336..344, 174..184);
    let hidden = with(&mut g, &FxFrame { lights: light(120.0), shadows: Some(sun), ..wall() });
    let open = with(&mut g, &FxFrame { lights: light(120.0), shadows: Some(Shadows { lights: false, ..sun }), ..wall() });
    assert!(ground(&hidden) + 8.0 < ground(&open), "{} {}", ground(&hidden), ground(&open));
}

#[test]
fn marks_are_on_the_land_and_under_what_stands_on_it() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[GRAY as u8; W * H]);
    let mark = |kind, a, b| Mark { kind, a, b, half: 4.0, phase: 0.0, alpha: 1.0 };
    let marks = vec![mark(MarkKind::Tread, [135.0, 155.0], [395.0, 155.0]), mark(MarkKind::Foot, [300.0, 200.0], [312.0, 200.0])];
    let mut fx = FxFrame { marks, ..wall() };
    let on = |i: usize| (330..350).contains(&(i % W)) && (140..170).contains(&(i / W));
    (0..W * H).filter(|&i| on(i)).for_each(|i| fx.mask[i] = SEEN_FULL);
    let c = changed(&with(&mut g, &fx), &plain);
    // the sea ends at about column 240, no mark is on it nor on the wall
    assert!(c.iter().all(|&i| i % W > 225 && !on(i)));
    for x in [300, 370] {
        assert!(c.iter().any(|&i| i % W == x && i / W == 155));
    }
    assert!(c.iter().any(|&i| (300..312).contains(&(i % W)) && i / W == 200));
}

#[test]
fn smoke_hides_what_is_under_it_and_nothing_of_the_interface() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[10; W * H]);
    let puff = |x: f32| Puff { at: [x, 100.0], h: 130.0, radius: 24.0, alpha: 0.9, rgb: [0.7; 3], seed: 3.0 };
    let mut fx = FxFrame { puffs: vec![puff(200.0), puff(300.0)], ..frame() };
    let panel = |i: usize| (290..310).contains(&(i % W)) && (80..120).contains(&(i / W));
    (0..W * H).filter(|&i| panel(i)).for_each(|i| fx.mask[i] = 0);
    let out = with(&mut g, &fx);
    let c = changed(&out, &plain);
    assert!(c.iter().all(|&i| inside(i) && !panel(i) && (i / W).abs_diff(100) < 30));
    assert!(mean(&out, 194..206, 94..106) > 60.0);
}

#[test]
fn a_crisp_picture_has_no_pixel_of_a_blended_colour() {
    let Some(mut g) = gpu() else { return };
    let pix: Vec<u8> = (0..W * H).map(|i| if (i % W + i / W).is_multiple_of(2) { 30 } else { 160 }).collect();
    let plain = convert(&mut g, &pix);
    let two = |v: &[u8]| v.chunks(4).all(|c| c == &plain[..4] || c == &plain[4..8]);
    // moved, and bent by a ring that adds no light where it is flat
    let shake = Shake { x: 5.3, y: -3.7, angle: 0.07 };
    let soft = with(&mut g, &FxFrame { shake, ..frame() });
    let crisp = with(&mut g, &FxFrame { shake, crisp: true, ..frame() });
    assert!(!two(&soft) && two(&crisp));
    assert!(!changed(&crisp, &plain).is_empty());
    // scaled by a half more
    let mut shown = |crisp| {
        g.effects(Some(&FxFrame { crisp, ..frame() }), true);
        g.scaled_to((W as u32 * 3 / 2, H as u32 * 3 / 2), true)
    };
    let inner = |v: &[u8]| v.chunks(4).all(|c| c[..3] == plain[..3] || c[..3] == plain[4..7]);
    assert!(!inner(&shown(false)) && inner(&shown(true)));
    // and a frame without effects is scaled as ever
    g.effects(None, true);
    assert!(!inner(&g.scaled_to((W as u32 * 3 / 2, H as u32 * 3 / 2), true)));
}

#[test]
fn light_leaves_the_pixels_it_does_not_reach_as_they_are() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &pixels());
    let light = Light { at: [300.0, 150.0], h: 130.0, radius: 40.0, rgb: [1.0; 3] };
    let fx = FxFrame { lights: vec![light], crisp: true, water: Some(WATER), ..wall() };
    let c = changed(&with(&mut g, &fx), &plain);
    // the sea and its shore end at about column 250
    assert!(c.iter().all(|&i| i % W < 260 || ((i % W) as f32 - 300.0).hypot((i / W) as f32 - 150.0) < 60.0));
}

fn flare(at: [f32; 2]) -> Flare {
    Flare { at, size: 40.0, strength: 1.0, rgb: [1.0, 0.8, 0.5] }
}

#[test]
fn a_flare_is_in_the_world_only_and_many_leave_a_picture() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[GRAY as u8; W * H]);
    let mut fx = FxFrame { flares: vec![flare([300.0, 100.0])], ..frame() };
    let panel = |i: usize| (310..330).contains(&(i % W)) && (90..110).contains(&(i / W));
    (0..W * H).filter(|&i| panel(i)).for_each(|i| fx.mask[i] = 0);
    let c = changed(&with(&mut g, &fx), &plain);
    assert!(!c.is_empty() && c.iter().all(|&i| inside(i) && !panel(i)));
    // the streak is far to its left, and a ghost beyond the view's middle
    assert!(c.iter().any(|&i| i % W < 200 && i / W == 100) && c.iter().any(|&i| i % W < 240 && i / W > 180));
    // one behind the interface, or outside the view, isn't seen
    for at in [[320.0, 100.0], [60.0, 100.0], [f32::NAN, 100.0]] {
        assert_eq!(changed(&with(&mut g, &FxFrame { flares: vec![flare(at)], ..fx.clone() }), &plain), []);
    }
    let many = (0..40).map(|i| flare([160.0 + (i % 8) as f32 * 30.0, 60.0 + (i / 8) as f32 * 40.0])).collect();
    let out = with(&mut g, &FxFrame { flares: many, ..frame() });
    let white = (0..W * H).filter(|&i| out[i * 4..i * 4 + 3].iter().all(|v| *v > 245)).count();
    assert!(white < 272 * 236 / 25, "{white}");
    assert!(mean(&out, 130..398, 34..266) < 190.0, "{}", mean(&out, 130..398, 34..266));
}

fn shard(at: [f32; 2], h: f32, heat: f32) -> Shard {
    Shard { at, h, size: 26.0, turn: [0.0; 3], rgb: [0.9; 3], heat }
}

fn case(at: [f32; 2], length: f32) -> Case {
    Case { at, h: 150.0, length, angle: 0.0, rgb: [1.0, 0.7, 0.25], thick: 0.36, alpha: 1.0 }
}

#[test]
fn wreckage_is_solid_lit_and_casts_a_shadow() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[GRAY as u8; W * H]);
    let sun = Some(Shadows { strength: 1.0, softness: 2.0, lights: false });
    // one lies flat 40 over the land with no model about: its shadow is 32 east of it, and 10 north on the map, so 10 south in the picture
    let fx = FxFrame { shards: vec![shard([290.0, 120.0], 150.0, 0.0)], shadows: sun, ..frame() };
    let out = with(&mut g, &fx);
    assert!(mean(&out, 288..293, 118..122) > GRAY as f32 * 1.5);
    assert!(mean(&out, 320..325, 128..132) < GRAY as f32 * 0.85, "{}", mean(&out, 320..325, 128..132));
    // and the next frame has nothing of it
    let after = with(&mut g, &FxFrame { shards: vec![], ..fx.clone() });
    assert_eq!(changed(&after, &plain), []);
    // turned on its edge it is thin
    let thin = FxFrame { shards: vec![Shard { turn: [0.0, 0.0, 1.571], ..shard([290.0, 120.0], 150.0, 0.0) }], ..frame() };
    let wide = |v: &[u8]| changed(v, &plain).iter().filter(|&&i| i / W == 120).count();
    let flat = with(&mut g, &FxFrame { shadows: None, ..fx });
    assert!(wide(&with(&mut g, &thin)) * 2 < wide(&flat));
    // the wall's top is 40 high: it hides one behind it, and one above it hides the wall
    let at = |h| FxFrame { shards: vec![shard([340.0, 145.0], h, 0.0)], ..wall() };
    let (low, high) = (with(&mut g, &at(115.0)), with(&mut g, &at(170.0)));
    assert_eq!(mean(&low, 338..342, 144..146), GRAY as f32);
    assert!(mean(&high, 338..342, 144..146) > GRAY as f32 * 1.5);
}

#[test]
fn an_explosion_hides_the_wreckage_behind_it() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[GRAY as u8; W * H]);
    let piece = |heat| FxFrame { shards: vec![shard([290.0, 120.0], 150.0, heat)], ..frame() };
    // it covers the piece's western part, with a gap in it, and a lone pixel of it is on the eastern part
    let blast = |mut fx: FxFrame| {
        for i in (0..W * H).filter(|i| (260..290).contains(&(i % W)) && (100..140).contains(&(i / W)) && *i != 120 * W + 284) {
            fx.mask[i] = SEEN_FULL | EMISSIVE | BLAST;
        }
        fx.mask[120 * W + 295] = SEEN_FULL | EMISSIVE | BLAST;
        fx
    };
    let drawn = |g: &mut Gpu, fx: FxFrame| {
        // the explosion's own glow is the same with the piece and without it
        let none = with(g, &FxFrame { shards: vec![], ..fx.clone() });
        changed(&with(g, &fx), &none)
    };
    // without the glow, which spreads what is left of the piece about
    let all = drawn(&mut g, piece(0.0));
    let part = drawn(&mut g, blast(piece(0.0)));
    assert!(all.iter().any(|i| i % W < 284) && all.contains(&(120 * W + 284)));
    assert_eq!(part, all.iter().copied().filter(|i| i % W >= 290).collect::<Vec<_>>());
    assert!(part.contains(&(120 * W + 295)));
    // one that is wholly behind it gives no glow either
    let mut fx = FxFrame { glow: Some((1.0, 30.0)), ..blast(piece(1.0)) };
    fx.shards[0].size = 8.0;
    fx.shards[0].at[0] = 275.0;
    let (hidden, none) = (with(&mut g, &fx), with(&mut g, &FxFrame { shards: vec![], ..fx.clone() }));
    let seen = with(&mut g, &FxFrame { mask: fx.mask.iter().map(|m| m & !BLAST).collect(), ..fx });
    assert!(seen.iter().zip(&none).any(|(a, b)| a.abs_diff(*b) > 20));
    assert!(hidden.iter().zip(&none).all(|(a, b)| a.abs_diff(*b) <= 1));
    assert_eq!(with(&mut g, &frame()), plain);
}

#[test]
fn the_light_of_an_explosion_hides_the_wreckage_pixel_by_pixel() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[GRAY as u8; W * H]);
    let piece = FxFrame { shards: vec![shard([290.0, 120.0], 150.0, 0.0)], ..frame() };
    let mut lit = piece.clone();
    // all of it in the west, every other pixel in the east
    for i in (0..W * H).filter(|i| i % W < 285 || (i % W + i / W).is_multiple_of(2)) {
        lit.mask[i] |= FLASH;
    }
    let all = changed(&with(&mut g, &piece), &plain);
    let part = changed(&with(&mut g, &lit), &plain);
    assert!(all.iter().any(|i| i % W < 285));
    assert_eq!(part, all.iter().copied().filter(|i| i % W >= 285 && (i % W + i / W) % 2 == 1).collect::<Vec<_>>());
    // it does nothing else
    assert_eq!(with(&mut g, &FxFrame { shards: vec![], ..lit }), plain);
}

#[test]
fn a_cartridge_case_is_seen_from_its_side_whatever_its_turn() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[GRAY as u8; W * H]);
    let mut draw = |angle: f32, alpha: f32| {
        let out = with(&mut g, &FxFrame { cases: vec![Case { angle, alpha, ..case([300.0, 140.0], 60.0) }], ..frame() });
        let on = changed(&out, &plain);
        (out, on)
    };
    // its base in the west: the rim is thicker than the body, and the body than the neck
    let (out, on) = draw(0.0, 1.0);
    let high = |x: usize| on.iter().filter(|&&i| i % W == x).count();
    let (rim, body, neck) = (high(272), high(292), high(322));
    assert!(rim > body && body > neck + 1 && neck > 4, "{rim} {body} {neck}");
    // brass, with a bright line along it and a dark side, and a dark mouth
    let red: Vec<u8> = (0..H).filter(|y| on.contains(&(y * W + 292))).map(|y| out[(y * W + 292) * 4]).collect();
    let (dark, light) = (*red.iter().min().unwrap(), *red.iter().max().unwrap());
    assert!(light > 230 && dark < 120, "{red:?}");
    assert!(out[(140 * W + 328) * 4] < 50 && out[(140 * W + 318) * 4] > 100);
    // turned, it is as long and as thick
    for angle in [0.7, 1.571, 3.0, 5.0] {
        let n = draw(angle, 1.0).1.len();
        assert!(n.abs_diff(on.len()) * 12 < on.len(), "{angle}: {n} {}", on.len());
    }
    let up = draw(1.571, 1.0).1;
    let reach = |k: fn(usize) -> usize| up.iter().map(|&i| k(i)).max().unwrap() - up.iter().map(|&i| k(i)).min().unwrap() + 1;
    assert!(reach(|i| i / W).abs_diff(60) <= 1 && reach(|i| i % W) < 26);
    // and it fades
    let (half, _) = draw(0.0, 0.5);
    // where it isn't brighter than the picture can be
    assert!(on.iter().filter(|&&i| out[i * 4] < 250).all(|&i| (half[i * 4] as i32 * 2 - out[i * 4] as i32 - plain[i * 4] as i32).abs() <= 4));
    assert_eq!(draw(0.0, 0.0).1, []);
}

#[test]
fn a_small_cartridge_case_is_never_lost_between_the_pixels() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[GRAY as u8; W * H]);
    for i in 0..24 {
        let t = i as f32 * 0.37;
        let c = Case { thick: 0.05, angle: t, ..case([300.0 + t, 140.0 + t], 4.0) };
        let n = changed(&with(&mut g, &FxFrame { cases: vec![c], ..frame() }), &plain).len();
        assert!((3..14).contains(&n), "{i}: {n}");
    }
}

#[test]
fn a_cartridge_case_is_behind_explosions_and_higher_models_and_over_wreckage() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[GRAY as u8; W * H]);
    let fx = FxFrame { cases: vec![case([290.0, 120.0], 26.0)], ..frame() };
    let all = changed(&with(&mut g, &fx), &plain);
    let mut lit = fx.clone();
    (0..W * H).filter(|i| i % W < 290).for_each(|i| lit.mask[i] |= FLASH);
    let part = changed(&with(&mut g, &lit), &plain);
    assert_eq!(part, all.iter().copied().filter(|i| i % W >= 290).collect::<Vec<_>>());
    assert!(!part.is_empty() && part.len() < all.len());
    // the wall's top is 40 high
    let at = |h| FxFrame { cases: vec![Case { h, ..case([340.0, 145.0], 26.0) }], ..wall() };
    let none = with(&mut g, &wall());
    let [low, high] = [115.0, 170.0].map(|h| changed(&with(&mut g, &at(h)), &none).len());
    assert!(low < high / 4 && high > 100, "{low} {high}");
    let piece = Shard { rgb: [0.0, 0.0, 1.0], ..shard([290.0, 120.0], 190.0, 0.0) };
    let both = with(&mut g, &FxFrame { shards: vec![piece], ..fx.clone() });
    let alone = with(&mut g, &fx);
    assert!(all.iter().all(|i| both[i * 4..i * 4 + 3] == alone[i * 4..i * 4 + 3]));
}

#[test]
fn what_is_laid_on_the_ground_and_the_water_is_not_laid_on_a_cartridge_case() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[GRAY as u8; W * H]);
    let tread = Mark { kind: MarkKind::Tread, a: [250.0, 155.0], b: [395.0, 155.0], half: 14.0, phase: 0.0, alpha: 1.0 };
    let sun = Shadows { strength: 1.0, softness: 3.0, lights: false };
    // on a tread mark, high over the wall's shadow, and over a boat's on the bed of water that has no effects of its own
    let cases = [
        ("mark", FxFrame { marks: vec![tread], ..frame() }, case([300.0, 155.0], 26.0)),
        ("shadow", FxFrame { shadows: Some(sun), ..wall() }, case([364.0, 158.0], 26.0)),
        ("water", over_sea(|_| 40, 106, 180), case([228.0, 132.0], 14.0)),
    ];
    for (name, under, c) in cases {
        let alone = with(&mut g, &FxFrame { cases: vec![c], ..frame() });
        let on = changed(&alone, &plain);
        let without = with(&mut g, &under);
        let mut at = |alpha| with(&mut g, &FxFrame { cases: vec![Case { alpha, ..c }], ..under.clone() });
        let red = |v: &[u8]| on.iter().map(|&i| v[i * 4] as f32).sum::<f32>() / on.len() as f32;
        // the test is of a place that is darker than the picture
        assert!(red(&without) < GRAY as f32 * 0.85, "{name}: {}", red(&without));
        let full = at(1.0);
        assert!(on.iter().all(|&i| (0..3).all(|k| full[i * 4 + k].abs_diff(alone[i * 4 + k]) <= 1)), "{name}");
        assert!(at(0.0).iter().zip(&without).all(|(a, b)| a.abs_diff(*b) <= 1), "{name}");
        // it goes in small steps
        let steps: Vec<f32> = (0..=10).map(|k| red(&at(k as f32 / 10.0))).collect();
        let whole = steps[10] - steps[0];
        assert!(whole > 10.0 && steps.windows(2).all(|w| (w[1] - w[0]).abs() < whole * 0.25), "{name}: {steps:?}");
    }
}

#[test]
fn hot_wreckage_glows() {
    let Some(mut g) = gpu() else { return };
    convert(&mut g, &[10; W * H]);
    let mut around = |heat| {
        let out = with(&mut g, &FxFrame { shards: vec![shard([290.0, 120.0], 150.0, heat)], glow: Some((1.0, 30.0)), ..frame() });
        mean(&out, 285..295, 134..138)
    };
    let (cold, hot) = (around(0.0), around(1.0));
    assert!(cold <= 11.0 && hot > 20.0, "{cold} {hot}");
}

#[test]
fn a_crater_is_a_bowl_in_the_land_and_never_in_the_water() {
    let Some(mut g) = gpu() else { return };
    let plain = convert(&mut g, &[GRAY as u8; W * H]);
    let crater = |x: f32| Mark { kind: MarkKind::Crater, a: [x, 140.0], b: [x, 140.0], half: 40.0, phase: 0.0, alpha: 1.0 };
    let out = with(&mut g, &FxFrame { marks: vec![crater(335.0), crater(200.0)], ..frame() });
    // the sea ends at about column 240
    assert!(changed(&out, &plain).iter().all(|&i| i % W > 225 && inside(i)));
    // The sun is in the west: the bowl's western side is turned from it and its eastern one faces it.
    let (west, east) = (mean(&out, 308..322, 134..146), mean(&out, 348..362, 134..146));
    assert!(west < GRAY as f32 * 0.6 && west + 12.0 < east, "{west} {east}");
}

/// A plate of 40 by 20 in the picture at height `h` with its middle over the map's place under (x, y) of a sea `deep` over its bed.
fn over_sea(deep: impl Fn(usize) -> u8, h: u16, x: usize) -> FxFrame {
    let heights = (0..40 * 40).map(|i| 100 - deep(i % 40)).collect();
    let ground = Arc::new(Ground { width: 40, depth: 40, sea: 100, heights, art: vec![] });
    let mut normals = vec![[0i8; 4]; W * H];
    let mut tops = vec![0u16; W * H];
    // the same place on the map whatever its height
    let y0 = 160 - h as usize / 2;
    for i in (y0..y0 + 20).flat_map(|y| (x..x + 40).map(move |x| y * W + x)) {
        normals[i] = [0, 127, 0, 0];
        tops[i] = h * 16;
    }
    let mut fx = FxFrame { ground, camera: (0, 60), ..frame() };
    fx.shape = Shape::of(VIEW.map(|v| v as usize), 1, fx.camera, W, &normals, &tops, &fx.ground);
    fx.shadows = Some(Shadows { strength: 1.0, softness: 4.0, lights: false });
    fx
}

/// Where the shadow of `over_sea`'s plate is in the picture: its middle, its darkest, and how many columns its eastern edge is wide.
fn shadow(g: &mut Gpu, fx: &FxFrame) -> ([f32; 2], f32, usize) {
    let out = with(g, fx);
    let lost = |i: usize| (GRAY as f32 - out[i * 4] as f32).max(0.0);
    let (mut sum, mut at) = (0.0, [0.0; 2]);
    for i in (0..W * H).filter(|&i| inside(i)) {
        sum += lost(i);
        at = [at[0] + lost(i) * (i % W) as f32, at[1] + lost(i) * (i / W) as f32];
    }
    let most = (0..W * H).filter(|&i| inside(i)).map(lost).fold(0.0, f32::max);
    let row = (at[1] / sum.max(1.0)) as usize;
    let edge = ((at[0] / sum.max(1.0)) as usize..W).filter(|x| (0.1..0.9).contains(&(lost(row * W + x) / most.max(1.0)))).count();
    ([at[0] / sum.max(1.0), at[1] / sum.max(1.0)], most, edge)
}

#[test]
fn a_boats_shadow_is_on_the_bed_farther_and_softer_the_deeper_it_is() {
    let Some(mut g) = gpu() else { return };
    convert(&mut g, &[GRAY as u8; W * H]);
    let at = [12u8, 40, 90].map(|deep| (deep as f32, shadow(&mut g, &over_sea(|_| deep, 106, 180))));
    for (deep, (p, most, _)) in at {
        // the plate's middle is at (200, 170 - 53) in the picture, over the row 170 from the view's; the light goes 0.53 across for each 1 down
        let (x, y) = (200.0 + 0.8 * 6.0 + 0.527 * deep, 170.0 - 0.25 * 6.0 - 0.165 * deep - (100.0 - deep) / 2.0);
        // near by the plate hides some of it, and far off it is as soft as it is wide
        assert!((p[0] - x).abs() < 6.0 && (p[1] - y).abs() < 4.0 + deep / 20.0, "{deep}: {p:?}, not {x} {y}");
        assert!(most > 15.0, "{deep}: {most}");
    }
    let [(_, a), (_, b), (_, c)] = at;
    assert!(a.1 > b.1 && b.1 > c.1, "{at:?}");
    assert!(a.2 < b.2 && b.2 < c.2, "{at:?}");
    // one that dives is nearer to its shadow; and with the shadows off there is none
    let dive = shadow(&mut g, &over_sea(|_| 90, 50, 180));
    assert!(dive.1 > 15.0 && dive.0[0] + 15.0 < c.0[0], "{dive:?}");
    let off = with(&mut g, &FxFrame { shadows: None, ..over_sea(|_| 40, 106, 180) });
    assert!(off.chunks(4).all(|c| c[0] == GRAY as u8));
}

#[test]
fn a_shadow_goes_from_the_bed_up_the_beach_with_no_seam() {
    let Some(mut g) = gpu() else { return };
    convert(&mut g, &[GRAY as u8; W * H]);
    // The bed rises to the east by a height in each 4 pixels and comes out of the water at column 14 of the cells, 352 of the picture. The
    // wide thing in the air over it throws its shadow on both.
    let mut fx = over_sea(|_| 0, 100, 180);
    let heights = (0..40 * 40).map(|i| (100 - (56 - 4 * (i % 40) as i32).clamp(-20, 60)) as u8).collect();
    fx.ground = Arc::new(Ground { width: 40, depth: 40, sea: 100, heights, art: vec![] });
    let (mut normals, mut tops) = (vec![[0i8; 4]; W * H], vec![0u16; W * H]);
    for i in (60..110).flat_map(|y| (200..330).map(move |x| y * W + x)) {
        normals[i] = [0, 127, 0, 0];
        tops[i] = 170 * 16;
    }
    fx.shape = Shape::of(VIEW.map(|v| v as usize), 1, fx.camera, W, &normals, &tops, &fx.ground);
    let out = with(&mut g, &fx);
    let row: Vec<i32> = (320..372).map(|x| out[(118 * W + x) * 4] as i32).collect();
    assert!(row.iter().all(|v| *v < GRAY as i32 * 3 / 4), "{row:?}");
    assert!(row.windows(2).all(|p| (p[0] - p[1]).abs() <= 6), "{row:?}");
}

/// Everything at once over sea, beach and land, with a box that stands on the land and one that flies over the sea.
fn busy() -> FxFrame {
    let mut fx = full();
    let (mut normals, mut tops) = (vec![[0i8; 4]; W * H], vec![0u16; W * H]);
    for (x0, y0, h) in [(300, 120, 140u16), (180, 170, 130)] {
        for (x, y) in (y0..y0 + 30).flat_map(|y| (x0..x0 + 40).map(move |x| (x, y))) {
            normals[y * W + x] = if y < y0 + 20 { [0, 127, 0, 0] } else { [0, 0, 127, 0] };
            tops[y * W + x] = if y < y0 + 20 { h * 16 } else { (h - 2 * (y - y0 - 19) as u16) * 16 };
            fx.mask[y * W + x] = SEEN_FULL;
        }
    }
    for i in (60..64).flat_map(|y| (240..250).map(move |x| y * W + x)) {
        fx.mask[i] = SEEN_FULL | EMISSIVE;
    }
    fx.shape = Shape::of(VIEW.map(|v| v as usize), 1, fx.camera, W, &normals, &tops, &fx.ground);
    fx.shadows = Some(Shadows { strength: 0.8, softness: 3.0, lights: true });
    fx.marks = vec![Mark { kind: MarkKind::Crater, a: [340.0, 210.0], b: [340.0, 210.0], half: 24.0, phase: 0.0, alpha: 1.0 }];
    fx.puffs = vec![Puff { at: [320.0, 90.0], h: 120.0, radius: 20.0, alpha: 0.6, rgb: [0.6; 3], seed: 0.3 }];
    fx
}

/// Each pixel `k` times each way.
fn larger<T: Copy>(v: &[T], w: usize, k: usize) -> Vec<T> {
    v.chunks(w).flat_map(|row| std::iter::repeat_n(row, k).flat_map(move |row| row.iter().flat_map(move |p| std::iter::repeat_n(*p, k)))).collect()
}

#[test]
fn a_finer_picture_has_the_same_effects_at_the_same_size() {
    let Some(mut g) = gpu() else { return };
    let pix: Vec<u8> = (0..W * H).map(|i| 50 + (i % W / 16 % 2 * 20 + i / W / 16 % 2 * 20) as u8).collect();
    convert(&mut g, &pix);
    let mut fx = busy();
    fx.shake = Shake { x: 5.0, y: -3.0, angle: 0.02 };
    let one = with(&mut g, &fx);
    let plain = convert(&mut g, &pix);
    for k in [2, 3] {
        let shape = fx.shape.as_ref().unwrap();
        // the shape again from what the first one was made of, larger
        let (w, rows) = (shape.size.0, shape.rows.clone());
        let area = VIEW.map(|v| v as usize);
        let (mut normals, mut tops) = (vec![[0i8; 4]; W * H * k * k], vec![0u16; W * H * k * k]);
        for (n, p) in shape.pixels.chunks(4).enumerate().filter(|(_, p)| p[0] != 0x80) {
            let (x, y) = (area[0] + n % w, area[1] + rows.start + n / w);
            let (nx, nz) = (p[0] as i8, p[1] as i8);
            let up = (127.0f32.powi(2) - (nx as f32).powi(2) - (nz as f32).powi(2)).max(0.0).sqrt() as i8;
            for i in (0..k * k).map(|i| (y * k + i / k) * W * k + x * k + i % k) {
                (normals[i], tops[i]) = ([nx, up, nz, 0], u16::from_le_bytes([p[2], p[3]]));
            }
        }
        let shape = Shape::of(area, k, fx.camera, W * k, &normals, &tops, &fx.ground);
        let finer = FxFrame { detail: k as u32, mask: larger(&fx.mask, W, k), shape, ..fx.clone() };
        g.resize(((W * k) as u32, (H * k) as u32));
        g.upload_frame(&larger(&pix, W, k), None);
        g.convert_frame();
        g.effects(Some(&finer), true);
        assert!(g.has_effects());
        assert_eq!(g.tilt().unwrap().middle, [264.0 * k as f32, 150.0 * k as f32]);
        let out = g.read_shown();
        // the mean of the pixels of each one, against the coarse picture's: over 8 by 8, as edges are finer
        let (mut worst, mut sum, mut changed) = (0f32, 0f32, 0f32);
        let (cols, lines) = (W / 8, H / 8);
        for (bx, by) in (0..lines).flat_map(|y| (0..cols).map(move |x| (x, y))) {
            let mean = |v: &[u8], k: usize| (0..64 * k * k).map(|i| v[((by * 8 * k + i / (8 * k)) * W * k + bx * 8 * k + i % (8 * k)) * 4 + 1] as f32).sum::<f32>() / (64 * k * k) as f32;
            let (a, b) = (mean(&one, 1), mean(&out, k));
            (worst, sum, changed) = (worst.max((a - b).abs()), sum + (a - b).abs(), changed + (a - mean(&plain, 1)).abs());
        }
        let n = (cols * lines) as f32;
        eprintln!("{k}: worst {worst}, mean {}, the effects themselves {}", sum / n, changed / n);
        assert!(worst < 24.0 && sum < changed * 0.12, "{k}: {worst} {sum} {changed}");
    }
}

#[test]
fn less_work_looks_alike_and_never_touches_what_has_no_effect() {
    let Some(mut g) = gpu() else { return };
    let pix: Vec<u8> = pixels();
    let plain = convert(&mut g, &pix);
    let busy = busy();
    let whole = with(&mut g, &busy);
    // with lights only: what they don't reach is the picture's own, and no light goes over an outline on what is turned from it
    let mut lit = FxFrame { lights: vec![Light { at: [320.0, 90.0], h: 115.0, radius: 90.0, rgb: [2.0, 1.6, 1.0] }], ..busy.clone() };
    (lit.rings, lit.wakes, lit.glow, lit.water, lit.shadows) = (vec![], vec![], None, None, None);
    (lit.marks, lit.puffs) = (vec![], vec![]);
    for level in 0..=fxpass::LOWEST {
        g.set_effects_level(Some(level));
        assert_eq!(with(&mut g, &busy), with(&mut g, &busy));
        let out = with(&mut g, &busy);
        let off = out.iter().zip(&whole).map(|(a, b)| a.abs_diff(*b) as f32).sum::<f32>() / out.len() as f32;
        let all = plain.iter().zip(&whole).map(|(a, b)| a.abs_diff(*b) as f32).sum::<f32>() / out.len() as f32;
        eprintln!("level {level}: {off} of {all}");
        assert!(off < all * 0.35, "{level}: {off} of {all}");
        let out = with(&mut g, &lit);
        let mut side = 0;
        for i in 0..W * H {
            let (x, y) = ((i % W) as f32, (i / W) as f32);
            if (x - 320.0).hypot((y - 90.0) * 0.8) > 130.0 {
                assert_eq!(out[i * 4..i * 4 + 4], plain[i * 4..i * 4 + 4], "level {level} at {x} {y}");
            }
            // the box's south side, away from the light in the north
            if (300.0..340.0).contains(&x) && (140.0..150.0).contains(&y) {
                side = side.max((0..3).map(|c| out[i * 4 + c].abs_diff(plain[i * 4 + c])).max().unwrap());
            }
        }
        assert!(side <= 2, "level {level}: {side}");
    }
}

#[test]
fn many_rings_bend_the_picture_little_and_a_few_as_ever() {
    let Some(mut g) = gpu() else { return };
    // bars of 12 pixels on land: how far their edges get
    let pix: Vec<u8> = (0..W * H).map(|i| if (i % W / 12).is_multiple_of(2) { 30 } else { 160 }).collect();
    let plain = convert(&mut g, &pix);
    let mut moved = |n: usize| {
        let ring = |i: usize| Ring { at: [360.0 + (i % 8) as f32 * 7.0, 90.0 + (i / 8) as f32 * 12.0], radius: 30.0, width: 14.0, strength: 9.0 };
        let out = with(&mut g, &FxFrame { rings: (0..n).map(ring).collect(), ..frame() });
        (0..W * H).filter(|i| out[i * 4].abs_diff(plain[i * 4]) > 60).count()
    };
    let (few, many) = (moved(8), moved(64));
    eprintln!("8 rings: {few} pixels, 64: {many}");
    assert!(few > 1000 && many < few, "{few}, {many}");
}
