//! What the effects change in the rasteriser's own drawing, operation by operation: the units drawn above their places and the features
//! drawn falling over (`Fx::lifts`, `Fx::toppled`), the plants that sway (`Fx::sway_ops`), and structures without smoothing (`Fx::crisp`).
use btm_raster::pose::{Fall, Pose};
use btm_raster::raster::Renderer;
use engine_core::play::fx::{Fx, FxGround};
use engine_core::play::present::display::LiveOp;

/// Before operation `i` is drawn: how, when not as it says.
pub fn at(r: &mut Renderer, fx: Option<&Fx>, ops: &[LiveOp], i: usize) {
    r.crisp = fx.is_some_and(|fx| fx.crisp);
    r.pose = match fx {
        Some(fx) if !fx.lift_ops.is_empty() || !fx.topple_ops.is_empty() => pose(fx, i),
        _ => None,
    };
    if let (None, Some(fx)) = (r.pose, fx.filter(|fx| !fx.sway_ops.is_empty())) {
        r.pose = sway(fx, ops, i).map(Pose::Sway);
    }
    if let (Some(s), Some(fx)) = (&mut r.surface, fx) {
        s.mark = built(fx, i);
    }
    r.whole = fx.is_some_and(|fx| whole(fx, i));
    r.cargo_marks.clear();
    if let (Some(fx), Some(LiveOp::Line(l))) = (fx.filter(|fx| !fx.build_ops.is_empty()), ops.get(i)) {
        if l.starts_with("model ") {
            r.cargo_marks.extend(cargo(ops, i).map(|(i, _)| if whole(fx, i) { built(fx, i) } else { 0 }));
        }
    }
}

/// The `cargo` items that are drawn with the `model` item `i`, in order.
pub fn cargo(ops: &[LiveOp], i: usize) -> impl Iterator<Item = (usize, &str)> {
    let lines = ops.iter().enumerate().skip(i + 1).filter_map(|(i, o)| if let LiveOp::Line(l) = o { Some((i, l.as_str())) } else { None });
    lines.take_while(|(_, l)| !l.starts_with("model ")).filter(|(_, l)| l.starts_with("cargo "))
}

/// The mark in `Surface::normals` of a unit being built: its place in `Fx::builds` and 1 (all past the 254th have 255). 0 for others.
fn built(fx: &Fx, i: usize) -> u8 {
    let of = fx.build_ops.binary_search_by_key(&i, |o| o.0).ok().map(|at| fx.build_ops[at].1);
    of.map_or(0, |b| b.saturating_add(1).min(255) as u8)
}

/// Whether operation `i` draws a unit being built that the effects show as a hologram: it is drawn complete then.
fn whole(fx: &Fx, i: usize) -> bool {
    let of = fx.build_ops.binary_search_by_key(&i, |o| o.0).ok().and_then(|at| fx.builds.get(fx.build_ops[at].1));
    of.is_some_and(|b| b.strength > 0.0)
}

/// How far the top of the plant is moved that operation `i` draws. A shadow comes just before its plant, at the same place, and is
/// moved by half, as it reaches half as far.
fn sway(fx: &Fx, ops: &[LiveOp], i: usize) -> Option<f32> {
    let of = |i: usize| Some(fx.sway_ops[fx.sway_ops.binary_search_by_key(&i, |o| o.0).ok()?].1);
    let place = |i: usize| match ops.get(i) {
        Some(LiveOp::Line(l)) if l.starts_with("sprite") => Some(l.split(' ').skip(7).take(2)),
        _ => None,
    };
    let after = of(i + 1).filter(|_| place(i).zip(place(i + 1)).is_some_and(|(a, b)| a.eq(b)));
    after.map(|s| s * 0.5).or_else(|| of(i))
}

/// The entry of operation `i` in a list by operation, and whether another operation draws the same thing after it.
fn entry(ops: &[(usize, usize)], i: usize) -> Option<(usize, bool)> {
    let at = ops.binary_search_by_key(&i, |o| o.0).ok()?;
    let of = ops[at].1;
    Some((of, ops.get(at + 1).is_some_and(|o| o.1 == of)))
}

fn pose(fx: &Fx, i: usize) -> Option<Pose> {
    if let Some((of, _)) = entry(&fx.lift_ops, i) {
        return Some(Pose::Lift(fx.lifts.get(of)?.up.clamp(-9999.0, 9999.0).round() as i32));
    }
    // a sprite's shadow comes before its picture
    let (of, shadow) = entry(&fx.topple_ops, i)?;
    let t = fx.toppled.get(of)?;
    Some(Pose::Fall(Fall { angle: t.angle, heading: t.heading, burnt: t.burnt, ground: ground(&fx.ground, t.cx, t.cz), shadow, sway: 0.0 }))
}

/// The ground's height in the middle of a cell.
fn ground(g: &FxGround, cx: i32, cz: i32) -> f32 {
    let at = |x: i32, z: i32| {
        let i = z.clamp(0, (g.depth as i32 - 1).max(0)) as usize * g.width as usize + x.clamp(0, (g.width as i32 - 1).max(0)) as usize;
        g.heights.get(i).copied().unwrap_or(0) as f32
    };
    (at(cx, cz) + at(cx.saturating_add(1), cz) + at(cx, cz.saturating_add(1)) + at(cx.saturating_add(1), cz.saturating_add(1))) / 4.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::play::fx::{Build, Lift, Topple};
    use std::sync::Arc;

    #[test]
    fn a_plant_and_its_shadow_sway() {
        let line = |name: &str, x: i32| LiveOp::Line(format!("sprite screen 0 0 9 9 {name} {x} 5"));
        let ops = [line("shadow", 1), line("tree", 1), line("rock", 2), line("bush", 3), LiveOp::Screen(1, 1), line("fern", 4)];
        let fx = Fx { sway_ops: vec![(1, 3.0), (3, -2.0), (5, 1.0), (9, 1.0)], ..Default::default() };
        let got: Vec<_> = (0..10).map(|i| sway(&fx, &ops, i)).collect();
        assert_eq!(got, [Some(1.5), Some(3.0), None, Some(-2.0), None, Some(1.0), None, None, None, Some(1.0)]);
    }

    #[test]
    fn units_being_built_are_marked_by_their_entry() {
        let fx = Fx { build_ops: vec![(1, 0), (4, 2), (5, 300)], ..Default::default() };
        assert_eq!([0, 1, 2, 4, 5, 6].map(|i| built(&fx, i)), [0, 1, 0, 3, 255, 0]);
        let of = |strength| Build { unit: 1, progress: 0.5, strength, rgb: [0.0; 3] };
        let fx = Fx { builds: vec![of(1.0), of(0.0)], build_ops: vec![(1, 0), (4, 1), (5, 300)], ..Default::default() };
        assert_eq!([0, 1, 4, 5].map(|i| whole(&fx, i)), [false, true, false, false]);
    }

    #[test]
    fn each_operation_has_the_pose_of_what_it_draws() {
        let topple = |cx, angle| Topple { cx, cz: 0, angle, heading: 2.0, burnt: 0.5 };
        let fx = Fx {
            ground: Arc::new(FxGround { width: 3, depth: 2, sea: 0, heights: vec![10, 20, 30, 10, 20, 30] }),
            lifts: vec![Lift { unit: 7, up: 41.6 }],
            toppled: vec![topple(0, 1.0), topple(1, 0.5)],
            lift_ops: vec![(4, 0), (5, 0)],
            topple_ops: vec![(1, 1), (2, 1), (3, 0), (9, 8)],
            ..Default::default()
        };
        let of = |cx, angle, shadow| Some(Pose::Fall(Fall { angle, heading: 2.0, burnt: 0.5, ground: 15.0 + 10.0 * cx as f32, shadow, sway: 0.0 }));
        let want = [None, of(1, 0.5, true), of(1, 0.5, false), of(0, 1.0, false), Some(Pose::Lift(42)), Some(Pose::Lift(42)), None, None, None, None];
        for (i, want) in want.into_iter().enumerate() {
            assert_eq!(pose(&fx, i), want, "{i}");
        }
        assert_eq!(ground(&FxGround::default(), i32::MIN, i32::MAX), 0.0);
    }
}
