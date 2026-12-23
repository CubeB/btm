//! What the client scripts ask of the effects pass (`specs/client-lua.md`, section 4.14): the calls of `Fx`, the explosions of the view by
//! number, and the frame's `Fx` for the window.
use super::api::{bad, point_seen, Out};
use super::lua::{Arg, Enc};
use super::running;
use crate::play::fx::{
    Build, Flare, Fx, FxGround, Glow, Grade, Gust, Haze, Lift, Light, Mark, MarkKind, Puff, Ring, Shadows, Shake, Shard, Topple, Trail, Wake, Water, Wind, MAX_BUILDS, MAX_FLARES, MAX_GUSTS, MAX_HAZES, MAX_LIFTS, MAX_LIGHTS, MAX_MARKS, MAX_PUFFS, MAX_RINGS, MAX_SHAKE, MAX_SHARDS, MAX_TILT, MAX_TOPPLED,
    MAX_TRAILS, MAX_WAKES,
};
use crate::play::host::{Host, VIEW_BASE};
use crate::play::layout_gen as L;
use crate::play::machine::host;
use crate::play::mem::Mem;
use crate::play::present::display::LiveOp;
use crate::play::view::layout::{PlayerView as PV, ViewDebris, ViewProjectile};
use crate::wasm::Caller;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

type C<'a, 'b> = &'a mut Caller<'b, Host>;

/// The things of one kind that the scripts asked for in this frame, in the order of the calls. The window gets at most `MAX`.
struct List<T, const MAX: usize> {
    all: Vec<T>,
    /// Whose they are: a mod's place, and how many of its things follow each other.
    of: Vec<(usize, usize)>,
}

impl<T, const MAX: usize> Default for List<T, MAX> {
    fn default() -> Self {
        List { all: Vec::new(), of: Vec::new() }
    }
}

impl<T, const MAX: usize> List<T, MAX> {
    /// How many more are kept of a mod: alone it can have all that a frame holds.
    fn room(&self, who: usize) -> usize {
        MAX - self.of.iter().filter(|o| o.0 == who).map(|o| o.1).sum::<usize>()
    }

    /// Those the frame has. When there are too many, each mod has an equal share, and what one doesn't need of its own goes to the
    /// others; of a mod's things the first ones stay.
    fn shared(mut self) -> Vec<T> {
        if self.all.len() <= MAX {
            return self.all;
        }
        let mut left: Vec<(usize, usize)> = Vec::new();
        for (who, n) in &self.of {
            match left.iter_mut().find(|l| l.0 == *who) {
                Some(l) => l.1 += n,
                None => left.push((*who, *n)),
            }
        }
        left.sort_by_key(|l| l.1);
        let (mut free, mods) = (MAX, left.len());
        for (i, l) in left.iter_mut().enumerate() {
            l.1 = l.1.min(free / (mods - i));
            free -= l.1;
        }
        let mut who = self.of.iter().flat_map(|(who, n)| std::iter::repeat_n(*who, *n));
        self.all.retain(|_| {
            let mine = who.next().and_then(|w| left.iter_mut().find(|l| l.0 == w)).filter(|l| l.1 > 0);
            mine.map(|l| l.1 -= 1).is_some()
        });
        self.all
    }
}

/// What the scripts asked for in this frame.
#[derive(Default)]
struct Asked {
    /// The mod whose call it is.
    who: usize,
    any: bool,
    lights: List<Light, MAX_LIGHTS>,
    rings: List<Ring, MAX_RINGS>,
    wakes: List<Wake, MAX_WAKES>,
    glow: Option<Glow>,
    water: Option<Water>,
    shake: Shake,
    puffs: List<Puff, MAX_PUFFS>,
    marks: List<Mark, MAX_MARKS>,
    shadows: Option<Shadows>,
    flares: List<Flare, MAX_FLARES>,
    shards: List<Shard, MAX_SHARDS>,
    lifts: List<Lift, MAX_LIFTS>,
    toppled: List<Topple, MAX_TOPPLED>,
    crisp: bool,
    hazes: List<Haze, MAX_HAZES>,
    trails: List<Trail, MAX_TRAILS>,
    wind: Option<Wind>,
    gusts: List<Gust, MAX_GUSTS>,
    builds: List<Build, MAX_BUILDS>,
    grade: Option<Grade>,
}

#[derive(Default)]
pub struct State {
    /// The "draw" callbacks run.
    pub open: bool,
    /// The operations of the frame when the battle's last item was drawn; none while the view is covered.
    pub world: Option<usize>,
    /// The operations of the frame when the world layer's callbacks were over.
    pub fog: Option<usize>,
    /// The operations of the frame when the screen layer's callbacks began.
    pub screen: Option<usize>,
    /// The colours that the frame's nano particles are drawn in, as the presentation was given them.
    pub nano: [i32; 7],
    asked: Asked,
    ground: Option<Arc<FxGround>>,
    pub blasts: Blasts,
    pub deaths: super::deaths::Deaths,
    pub hits: super::hits::Hits,
}

impl State {
    /// A frame starts, whatever became of the one before.
    pub fn start_frame(&mut self) {
        (self.world, self.fog, self.screen) = (None, None, None);
        self.open = false;
        if self.asked.any {
            self.asked = Asked::default();
        }
    }
}

// ---- the calls

/// Argument `i` as a number in the range: a finite one outside it is taken to its nearest end.
pub fn real(a: &[Arg], i: usize, low: f64, high: f64) -> Out<f32> {
    match a.get(i).and_then(finite) {
        Some(v) => Ok(v.clamp(low, high) as f32),
        None => bad(format!("argument {} is not a finite number", i + 1)),
    }
}

fn finite(a: &Arg) -> Option<f64> {
    match a {
        Arg::Int(v) => Some(*v as f64),
        Arg::Float(v) if v.is_finite() => Some(*v),
        _ => None,
    }
}

/// What the frame asks for, inside a "draw" callback only.
fn asked<'a>(c: C<'a, '_>) -> Out<&'a mut Asked> {
    let h: &'a mut Host = host(c);
    let cl = running(h).0;
    if !cl.fx.open {
        return bad("only a \"draw\" callback can ask for effects");
    }
    cl.fx.asked.who = cl.cur;
    Ok(&mut cl.fx.asked)
}

/// The numbers of one light, wake, mark, puff or ring, by their ranges.
type Ranges<const N: usize> = [(f64, f64); N];
const PLACE: (f64, f64) = (-16384.0, 16384.0);
const HEIGHT: (f64, f64) = (-1024.0, 4096.0);
const PART: (f64, f64) = (0.0, 1.0);
const LIGHT: (f64, f64) = (0.0, 16.0);
const LENGTH: (f64, f64) = (-1e6, 1e6);
const LIGHTS: Ranges<7> = [PLACE, PLACE, (0.0, 4096.0), LIGHT, LIGHT, LIGHT, HEIGHT];
/// The number of a light that may be left out: its height.
const LIGHT_HEIGHT: usize = 6;
const RINGS: Ranges<5> = [PLACE, PLACE, (0.0, 4096.0), (0.0, 1024.0), (0.0, 64.0)];
const WAKES: Ranges<10> = [PLACE, PLACE, PLACE, PLACE, (0.0, 512.0), (0.0, 512.0), PART, PART, PART, PART];
const MARKS: Ranges<7> = [PLACE, PLACE, PLACE, PLACE, (0.0, 256.0), LENGTH, PART];
const FLARES: Ranges<7> = [PLACE, PLACE, (0.0, 1024.0), LIGHT, LIGHT, LIGHT, LIGHT];
const SHARDS: Ranges<11> = [PLACE, PLACE, HEIGHT, (0.0, 256.0), LENGTH, LENGTH, LENGTH, LIGHT, LIGHT, LIGHT, PART];
/// As `SHARDS`, but for the last: how thick it is.
const CASES: Ranges<11> = [PLACE, PLACE, HEIGHT, (0.0, 256.0), LENGTH, LENGTH, LENGTH, LIGHT, LIGHT, LIGHT, (0.05, 1.0)];
const LIFTS: Ranges<2> = [(0.0, 65535.0), (0.0, 4096.0)];
const TOPPLES: Ranges<5> = [(0.0, 65535.0), (0.0, 65535.0), (0.0, std::f64::consts::PI), LENGTH, PART];
const PUFFS: Ranges<9> = [PLACE, PLACE, HEIGHT, (0.0, 1024.0), PART, LIGHT, LIGHT, LIGHT, LENGTH];
const ANGLE: (f64, f64) = LENGTH;
const HALF: (f64, f64) = (0.0, 256.0);
const HAZES: Ranges<5> = [PLACE, PLACE, HEIGHT, (0.0, 1024.0), (0.0, 32.0)];
const TRAILS: Ranges<13> = [PLACE, PLACE, PLACE, PLACE, HALF, HALF, HEIGHT, HEIGHT, PART, PART, LIGHT, LIGHT, LIGHT];
const WINDS: Ranges<2> = [(0.0, 4.0), ANGLE];
const GUSTS: Ranges<5> = [PLACE, PLACE, (0.0, 4096.0), (0.0, 1024.0), (0.0, 4.0)];
const BUILDS: Ranges<5> = [(0.0, 65535.0), (0.0, 4.0), LIGHT, LIGHT, LIGHT];

/// The numbers of one, in the arguments from `first`. One that may be left out, and is, is not a number.
fn one<const N: usize>(a: &[Arg], first: usize, ranges: &Ranges<N>, optional: usize) -> Out<[f32; N]> {
    let mut v = [f32::NAN; N];
    for (i, (low, high)) in ranges.iter().enumerate() {
        if i != optional || !matches!(a.get(first + i), None | Some(Arg::Nil)) {
            v[i] = real(a, first + i, *low, *high)?;
        }
    }
    Ok(v)
}

/// The numbers of many: each argument from `first` is a list with one for each, or one number for all, and after them comes how many
/// of the lists' entries are meant, all of them without it. The first argument is always a list.
fn many<const N: usize>(a: &[Arg], first: usize, ranges: &Ranges<N>, optional: usize) -> Out<Vec<[f32; N]>> {
    let length = |i: usize| match a.get(i) {
        Some(Arg::Ints(v)) => Some(v.len()),
        Some(Arg::Floats(v)) => Some(v.len()),
        Some(Arg::Strs(v)) if v.is_empty() => Some(0),
        _ => None,
    };
    let Some(all) = length(first) else { return bad(format!("argument {} is not a list of numbers", first + 1)) };
    let n = match super::api::opt_int(a, first + N)? {
        None => all,
        Some(n) => match usize::try_from(n) {
            Ok(n) if n <= all => n,
            _ => return bad(format!("argument {} is more than the lists have", first + N + 1)),
        },
    };
    let mut out = vec![[f32::NAN; N]; n];
    for (i, (low, high)) in ranges.iter().enumerate() {
        let k = first + i;
        match a.get(k) {
            None | Some(Arg::Nil) if i == optional => {}
            Some(Arg::Ints(v)) if v.len() >= n => out.iter_mut().zip(v).for_each(|(o, v)| o[i] = (*v as f64).clamp(*low, *high) as f32),
            Some(Arg::Floats(v)) if v.len() >= n => {
                for (o, v) in out.iter_mut().zip(v) {
                    if !v.is_finite() {
                        return bad(format!("argument {} has a number that is not finite", k + 1));
                    }
                    o[i] = (*v as f64).clamp(*low, *high) as f32;
                }
            }
            Some(Arg::Ints(_) | Arg::Floats(_)) => return bad(format!("argument {} is a shorter list than it should be", k + 1)),
            Some(Arg::Strs(v)) if v.is_empty() && n == 0 => {}
            _ => {
                let v = real(a, k, *low, *high)?;
                out.iter_mut().for_each(|o| o[i] = v);
            }
        }
    }
    Ok(out)
}

/// Adds to a list of the frame. Those past the most that a mod can have are left out, and the script isn't told.
fn add<T, const MAX: usize, const N: usize>(list: &mut List<T, MAX>, (who, any): (usize, &mut bool), new: &[[f32; N]], make: impl FnMut(&[f32; N]) -> T) -> Out {
    let n = new.len().min(list.room(who));
    if n > 0 {
        list.all.extend(new[..n].iter().map(make));
        match list.of.last_mut().filter(|o| o.0 == who) {
            Some(o) => o.1 += n,
            None => list.of.push((who, n)),
        }
        *any = true;
    }
    Ok(())
}

/// The height of the ground, or of the sea where that is higher, that is drawn at a place of the frame. A slope can hide another behind
/// it: this gives one of them.
fn shown_height(h: &Host, [left, top, sx, sz]: [i32; 4], x: f32, y: f32) -> f32 {
    let sea = h.mem.r32(VIEW_BASE + PV::seaLevel as u32) as i32;
    let (px, row) = (x as i32 - left + sx, y as i32 - top + sz);
    let mut high = 0;
    for _ in 0..6 {
        let next = super::ground(h, px, row + high / 2).max(sea);
        if next == high {
            break;
        }
        high = next;
    }
    high as f32
}

fn add_lights(c: C, mut new: Vec<[f32; 7]>) -> Out {
    let k = asked(c)?;
    // of those left out no height is worked out
    new.truncate(k.lights.room(k.who));
    let h = host(c);
    let w = running(h).0.state.w;
    let at = [w[super::word::RECT], w[super::word::RECT + 1], w[super::word::SCROLL], w[super::word::SCROLL + 1]];
    for l in new.iter_mut().filter(|l| l[LIGHT_HEIGHT].is_nan()) {
        l[LIGHT_HEIGHT] = shown_height(h, at, l[0], l[1]);
    }
    let k = asked(c)?;
    add(&mut k.lights, (k.who, &mut k.any), &new, |v| Light { x: v[0], y: v[1], h: v[LIGHT_HEIGHT], radius: v[2], rgb: [v[3], v[4], v[5]] })
}

pub fn light(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_lights(c, vec![one(a, 0, &LIGHTS, LIGHT_HEIGHT)?])
}

pub fn lights(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_lights(c, many(a, 0, &LIGHTS, LIGHT_HEIGHT)?)
}

pub fn ring(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let new = [one(a, 0, &RINGS, NONE)?];
    let k = asked(c)?;
    add(&mut k.rings, (k.who, &mut k.any), &new, |v| Ring { x: v[0], y: v[1], radius: v[2], width: v[3], strength: v[4] })
}

/// No number may be left out.
const NONE: usize = usize::MAX;

fn add_wakes(c: C, new: &[[f32; 10]]) -> Out {
    let k = asked(c)?;
    let make = |v: &[f32; 10]| Wake { a: [v[0], v[1]], b: [v[2], v[3]], half: [v[4], v[5]], height: [v[6], v[7]], foam: [v[8], v[9]] };
    add(&mut k.wakes, (k.who, &mut k.any), new, make)
}

pub fn wake(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_wakes(c, &[one(a, 0, &WAKES, NONE)?])
}

pub fn wakes(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_wakes(c, &many(a, 0, &WAKES, NONE)?)
}

fn mark_kind(a: &[Arg]) -> Out<MarkKind> {
    match a.first() {
        Some(Arg::Str(s)) if s == b"tread" => Ok(MarkKind::Tread),
        Some(Arg::Str(s)) if s == b"wheel" => Ok(MarkKind::Wheel),
        Some(Arg::Str(s)) if s == b"foot" => Ok(MarkKind::Foot),
        Some(Arg::Str(s)) if s == b"crater" => Ok(MarkKind::Crater),
        Some(Arg::Str(s)) if s == b"scorch" => Ok(MarkKind::Scorch),
        Some(Arg::Str(s)) if s == b"oil" => Ok(MarkKind::Oil),
        _ => bad("a mark is a \"tread\", a \"wheel\", a \"foot\", a \"crater\", a \"scorch\" or \"oil\""),
    }
}

fn add_marks(c: C, kind: MarkKind, new: &[[f32; 7]]) -> Out {
    let k = asked(c)?;
    add(&mut k.marks, (k.who, &mut k.any), new, |v| Mark { kind, a: [v[0], v[1]], b: [v[2], v[3]], half: v[4], phase: v[5], alpha: v[6] })
}

/// The arguments of marks with those that a crater or a stain has no use for: it ends where it is, and has no track before it.
fn mark_args(kind: MarkKind, a: &[Arg]) -> Vec<Arg> {
    let mut a = a.to_vec();
    if matches!(kind, MarkKind::Crater | MarkKind::Scorch | MarkKind::Oil) {
        a.resize(a.len().max(7), Arg::Nil);
        (a[3], a[4], a[6]) = (a[1].clone(), a[2].clone(), Arg::Int(0));
    }
    a
}

pub fn mark(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let kind = mark_kind(a)?;
    add_marks(c, kind, &[one(&mark_args(kind, a), 1, &MARKS, NONE)?])
}

pub fn marks(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let kind = mark_kind(a)?;
    add_marks(c, kind, &many(&mark_args(kind, a), 1, &MARKS, NONE)?)
}

pub fn flare(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let new = [one(a, 0, &FLARES, NONE)?];
    let k = asked(c)?;
    add(&mut k.flares, (k.who, &mut k.any), &new, |v| Flare { x: v[0], y: v[1], size: v[2], strength: v[3], rgb: [v[4], v[5], v[6]] })
}

/// `over` says for each whether it is drawn over explosions.
/// `case`: the last number is how thick a cartridge case is, not a plate's heat.
fn add_shards(c: C, new: &[[f32; 11]], case: bool, over: impl Fn(usize) -> bool) -> Out {
    let k = asked(c)?;
    let (heat, round) = if case { (0.0, 1.0) } else { (1.0, 0.0) };
    let mut i = 0..;
    let make = |v: &[f32; 11]| Shard { x: v[0], y: v[1], h: v[2], size: v[3], turn: [v[4], v[5], v[6]], rgb: [v[7], v[8], v[9]], heat: v[10] * heat, round: v[10] * round, over: i.next().is_some_and(&over) };
    add(&mut k.shards, (k.who, &mut k.any), new, make)
}

pub fn shard(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_shards(c, &[one(a, 0, &SHARDS, NONE)?], false, |_| super::api::flag(a, SHARDS.len()))
}

pub fn shards(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let new = many(a, 0, &SHARDS, NONE)?;
    // after how many there are: one word for all, or a list with a number for each, 0 for no
    let k = SHARDS.len() + 1;
    let length = match a.get(k) {
        Some(Arg::Ints(v)) => v.len(),
        Some(Arg::Floats(v)) => v.len(),
        Some(Arg::Strs(v)) if v.is_empty() => 0,
        None | Some(Arg::Nil | Arg::Bool(_)) => new.len(),
        _ => return bad(format!("argument {} is neither true or false nor a list of numbers", k + 1)),
    };
    if length < new.len() {
        return bad(format!("argument {} is a shorter list than it should be", k + 1));
    }
    add_shards(c, &new, false, |i| match a.get(k) {
        Some(Arg::Ints(v)) => v[i] != 0,
        Some(Arg::Floats(v)) => v[i] != 0.0,
        _ => super::api::flag(a, k),
    })
}

pub fn case(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_shards(c, &[one(a, 0, &CASES, NONE)?], true, |_| false)
}

pub fn cases(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_shards(c, &many(a, 0, &CASES, NONE)?, true, |_| false)
}

/// What the player's view doesn't show is left out at the frame's end (`moved::lifts`), and a script isn't told.
pub fn lift(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let new = [one(a, 0, &LIFTS, NONE)?];
    let k = asked(c)?;
    add(&mut k.lifts, (k.who, &mut k.any), &new, |v| Lift { unit: v[0] as i32, up: v[1] })
}

fn add_topples(c: C, new: &[[f32; 5]]) -> Out {
    let k = asked(c)?;
    let make = |v: &[f32; 5]| Topple { cx: v[0] as i32, cz: v[1] as i32, angle: v[2], heading: v[3], burnt: v[4] };
    add(&mut k.toppled, (k.who, &mut k.any), new, make)
}

pub fn topple(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_topples(c, &[one(a, 0, &TOPPLES, NONE)?])
}

pub fn topples(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_topples(c, &many(a, 0, &TOPPLES, NONE)?)
}

fn add_puffs(c: C, new: &[[f32; 9]]) -> Out {
    let k = asked(c)?;
    let make = |v: &[f32; 9]| Puff { x: v[0], y: v[1], h: v[2], radius: v[3], alpha: v[4], rgb: [v[5], v[6], v[7]], seed: v[8] };
    add(&mut k.puffs, (k.who, &mut k.any), new, make)
}

pub fn puff(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_puffs(c, &[one(a, 0, &PUFFS, NONE)?])
}

pub fn puffs(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_puffs(c, &many(a, 0, &PUFFS, NONE)?)
}

fn add_hazes(c: C, new: &[[f32; 5]]) -> Out {
    let k = asked(c)?;
    add(&mut k.hazes, (k.who, &mut k.any), new, |v| Haze { x: v[0], y: v[1], h: v[2], radius: v[3], strength: v[4] })
}

pub fn haze(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_hazes(c, &[one(a, 0, &HAZES, NONE)?])
}

pub fn hazes(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_hazes(c, &many(a, 0, &HAZES, NONE)?)
}

fn add_trails(c: C, new: &[[f32; 13]]) -> Out {
    let k = asked(c)?;
    let make = |v: &[f32; 13]| Trail { a: [v[0], v[1]], b: [v[2], v[3]], half: [v[4], v[5]], height: [v[6], v[7]], alpha: [v[8], v[9]], rgb: [v[10], v[11], v[12]] };
    add(&mut k.trails, (k.who, &mut k.any), new, make)
}

pub fn trail(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_trails(c, &[one(a, 0, &TRAILS, NONE)?])
}

pub fn trails(c: C, a: &[Arg], _: &mut Enc) -> Out {
    add_trails(c, &many(a, 0, &TRAILS, NONE)?)
}

pub fn wind(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let [strength, heading] = one(a, 0, &WINDS, NONE)?;
    let k = asked(c)?;
    (k.wind, k.any) = (Some(Wind { time: 0.0, strength, heading }), true);
    Ok(())
}

pub fn gust(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let new = [one(a, 0, &GUSTS, NONE)?];
    let k = asked(c)?;
    add(&mut k.gusts, (k.who, &mut k.any), &new, |v| Gust { x: v[0], y: v[1], radius: v[2], width: v[3], strength: v[4] })
}

/// How far the unit is built is the view's (`moved::builds`).
pub fn build(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let new = [one(a, 0, &BUILDS, NONE)?];
    let k = asked(c)?;
    add(&mut k.builds, (k.who, &mut k.any), &new, |v| Build { unit: v[0] as i32, progress: 0.0, strength: v[1], rgb: [v[2], v[3], v[4]] })
}

/// The calls of a frame come one on the other.
pub fn grade(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let Some(Arg::Fields(given)) = a.first() else { return bad("argument 1 is not a table") };
    let mut g = Grade { hue: 0.0, saturation: 1.0, contrast: 1.0, flash: [0.0; 4] };
    for (name, value) in given {
        let (to, low, high) = match name.as_slice() {
            b"hue" => (&mut g.hue, ANGLE.0, ANGLE.1),
            b"saturation" => (&mut g.saturation, 0.0, 4.0),
            b"contrast" => (&mut g.contrast, 0.0, 4.0),
            b"flash" => {
                let four = match value {
                    Arg::Floats(v) => <[f32; 4]>::try_from(v.as_slice()).ok().filter(|v| v.iter().all(|x| x.is_finite())),
                    _ => None,
                };
                let Some([r, green, b, a]) = four else { return bad("flash is not a list of 4 finite numbers") };
                g.flash = [r.clamp(0.0, 4.0), green.clamp(0.0, 4.0), b.clamp(0.0, 4.0), a.clamp(0.0, 1.0)];
                continue;
            }
            _ => return bad(format!("no field {}", String::from_utf8_lossy(name))),
        };
        match finite(value) {
            Some(v) => *to = v.clamp(low, high) as f32,
            None => return bad(format!("{} is not a finite number", String::from_utf8_lossy(name))),
        }
    }
    let k = asked(c)?;
    (k.grade, k.any) = (Some(k.grade.map_or(g, |under| over(under, g))), true);
    Ok(())
}

/// A grade on another: what one flash hides of the picture, it hides of the flash under it too.
fn over(under: Grade, g: Grade) -> Grade {
    let (a, b) = (under.flash[3], g.flash[3]);
    let alpha = b + a * (1.0 - b);
    let mix = |i: usize| if alpha > 0.0 { (g.flash[i] * b + under.flash[i] * a * (1.0 - b)) / alpha } else { 0.0 };
    Grade {
        hue: under.hue + g.hue,
        saturation: (under.saturation * g.saturation).min(4.0),
        contrast: (under.contrast * g.contrast).min(4.0),
        flash: [mix(0), mix(1), mix(2), alpha],
    }
}

pub fn shadows(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let s = Shadows { strength: real(a, 0, 0.0, 1.0)?, softness: real(a, 1, 0.0, 64.0)?, lights: super::api::flag(a, 2) };
    let k = asked(c)?;
    (k.shadows, k.any) = (Some(s), true);
    Ok(())
}

pub fn crisp(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let on = super::api::flag(a, 0);
    let k = asked(c)?;
    (k.crisp, k.any) = (on, true);
    Ok(())
}

pub fn glow(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let g = Glow { strength: real(a, 0, 0.0, 4.0)?, radius: real(a, 1, 0.0, 64.0)? };
    let k = asked(c)?;
    (k.glow, k.any) = (Some(g), true);
    Ok(())
}

pub fn water(c: C, a: &[Arg], _: &mut Enc) -> Out {
    // the time is the frame's (`take`)
    let mut w = Water { time: 0.0, caustics: 0.0, scale: 64.0, surf: 0.0, surf_reach: 96.0 };
    let Some(Arg::Fields(given)) = a.first() else { return bad("argument 1 is not a table") };
    for (name, value) in given {
        let (to, low, high) = match name.as_slice() {
            b"caustics" => (&mut w.caustics, 0.0, 3.0),
            b"scale" => (&mut w.scale, 4.0, 1024.0),
            b"surf" => (&mut w.surf, 0.0, 1.0),
            b"reach" => (&mut w.surf_reach, 0.0, 1024.0),
            _ => return bad(format!("no field {}", String::from_utf8_lossy(name))),
        };
        match finite(value) {
            Some(v) => *to = v.clamp(low, high) as f32,
            None => return bad(format!("{} is not a finite number", String::from_utf8_lossy(name))),
        }
    }
    let k = asked(c)?;
    (k.water, k.any) = (Some(w), true);
    Ok(())
}

/// The calls of a frame add up, and their sum is held to the limits.
pub fn shake(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let (most, tilt) = (MAX_SHAKE as f64, MAX_TILT as f64);
    let s = Shake { x: real(a, 0, -most, most)?, y: real(a, 1, -most, most)?, angle: real(a, 2, -tilt, tilt)? };
    let k = asked(c)?;
    let sum = |a: f32, b: f32, most: f32| (a + b).clamp(-most, most);
    k.shake = Shake { x: sum(k.shake.x, s.x, MAX_SHAKE), y: sum(k.shake.y, s.y, MAX_SHAKE), angle: sum(k.shake.angle, s.angle, MAX_TILT) };
    k.any = true;
    Ok(())
}

// ---- the explosions

/// The numbers of the view's explosions. The view has none: an explosion is the row of the tick before with the same picture and
/// place, since a row keeps its place in the order and doesn't move.
#[derive(Default)]
pub struct Blasts {
    tick: Option<i32>,
    pub last: i32,
    known: Vec<Blast>,
}

#[derive(Clone, Copy)]
struct Blast {
    row: u32,
    sprite: u16,
    frame: u16,
    place: [i32; 3],
    /// 0 until the player sees it: a number tells nothing of the explosions that were never seen.
    id: i32,
    seen: bool,
}

const NO_SPRITE: u16 = 0xffff;

/// The debris rows of the view that have a picture.
fn blast_rows(m: &Mem) -> Vec<Blast> {
    use ViewDebris as D;
    let n = (m.r32(VIEW_BASE + PV::debrisCount as u32) as usize).min(PV::debris_N);
    let word = |r: u32, f: usize| m.r32(r + f as u32) as i32;
    (0..n)
        .map(|i| VIEW_BASE + (PV::debris + D::SIZE * i) as u32)
        .filter(|r| m.r16(r + D::sprite as u32) != NO_SPRITE)
        .map(|r| {
            let place = [word(r, D::x), word(r, D::y), word(r, D::z)];
            Blast { row: r, sprite: m.r16(r + D::sprite as u32), frame: m.r16(r + D::frame as u32), place, id: 0, seen: point_seen(m, place) }
        })
        .collect()
}

impl Blasts {
    pub fn update(&mut self, m: &Mem) {
        let tick = m.r32(VIEW_BASE + PV::tick as u32) as i32;
        if self.tick == Some(tick) {
            return;
        }
        // a picture goes on by a frame a tick at the most
        let passed = self.tick.map_or(0, |t| tick.saturating_sub(t).max(0));
        let mut now = blast_rows(m);
        let mut from = 0;
        for b in now.iter_mut() {
            let same = |k: &Blast| (k.sprite, k.place) == (b.sprite, b.place) && (0..=passed).contains(&(b.frame as i32 - k.frame as i32));
            if let Some(i) = self.known[from..].iter().position(same) {
                b.id = self.known[from + i].id;
                from += i + 1;
            }
            if b.id == 0 && b.seen {
                self.last += 1;
                b.id = self.last;
            }
        }
        (self.known, self.tick) = (now, Some(tick));
    }
}

impl Blasts {
    /// The pictures and places of the explosions that the player first sees in this tick and that just began. `update` made the numbers;
    /// `last` was the highest before it.
    pub fn new_since(&self, last: i32, passed: i32) -> impl Iterator<Item = (u16, [i32; 3])> + '_ {
        self.known.iter().filter(move |b| b.id > last && b.frame as i32 <= passed).map(|b| (b.sprite, b.place))
    }
}

/// The rows of `View.explosions`, with their numbers.
pub fn explosions(h: &mut Host) -> Vec<(u32, i32)> {
    let m = h.mem;
    let b = &mut running(h).0.fx.blasts;
    b.update(&m);
    b.known.iter().filter(|b| b.seen).map(|b| (b.row, b.id)).collect()
}

/// Whether the picture of the catalogue (`specs/presentation-battle.md`, 4.D.6.1) is a splash of water.
pub fn is_splash(sprite: u16, lava: bool) -> bool {
    sprite == 0 || !lava && sprite != NO_SPRITE && sprite >= 9 && (sprite - 9) % 2 == 0
}

/// The sequence the match has loaded for a picture of the catalogue, or 0.
pub fn sequence(h: &Host, sprite: u16) -> u32 {
    use L::WeaponDef as W;
    let weapon = |i: u16| h.game + L::Game::weapons + W::SIZE * (i as u32 / 2);
    match sprite {
        0..=8 => h.g32(L::Game::src1 + 4 * sprite as u32),
        9..=520 if sprite % 2 == 1 => h.mem.r32(weapon(sprite - 9) + W::splash),
        9..=520 => h.mem.r32(weapon(sprite - 10) + W::explosionSeq),
        _ => 0,
    }
}

/// The longer side in pixels of a frame of a picture of the catalogue.
pub fn picture_size(h: &Host, sprite: u16, frame: u16) -> i32 {
    let sequence = sequence(h, sprite);
    if sequence == 0 || frame >= h.mem.r16(sequence) {
        return 0;
    }
    let picture = h.mem.r32(sequence + 40 + 8 * frame as u32);
    if picture == 0 {
        return 0;
    }
    h.mem.r16(picture + L::GafFrame::width).max(h.mem.r16(picture + L::GafFrame::height)) as i32
}

// ---- the frame's end

/// The effects of the frame whose operations are given, or None when no script asked for any or the battle isn't shown.
pub fn take(h: &mut Host, ops: &[LiveOp], tick: u32) -> Option<Box<Fx>> {
    let menu = super::menu::shown(h.client.as_deref()?);
    let fx = &mut h.client.as_deref_mut()?.fx;
    let (world, fog, screen, nano) = (fx.world.take(), fx.fog.take(), fx.screen.take(), fx.nano);
    if !fx.asked.any {
        return None;
    }
    let asked = std::mem::take(&mut fx.asked);
    let world_end = world?.min(ops.len());
    let fog_start = fog.unwrap_or(world_end).clamp(world_end, ops.len());
    let (terrain, view, camera) = ops[..world_end].iter().enumerate().find_map(|(i, op)| terrain(op).map(|(v, c)| (i, v, c)))?;
    let ground = match &fx.ground {
        Some(g) => g.clone(),
        None => {
            let g = Arc::new(ground(h));
            h.client.as_deref_mut()?.fx.ground = Some(g.clone());
            g
        }
    };
    let lit = Lit::new(h, camera, nano);
    let world = terrain + 1..world_end;
    let bursts = if asked.shards.all.is_empty() { Vec::new() } else { super::moved::bursts(&super::api::feature_blasts(h), ops, world.clone()) };
    let (lifts, lift_ops) = super::moved::lifts(ops, world.clone(), asked.lifts.shared());
    let time = (tick as f64 / 30.0) as f32;
    let (builds, build_ops) = super::moved::builds(h, ops, world.clone(), asked.builds.shared());
    let wind = asked.wind.map(|w| Wind { time, ..w });
    let (asked_topples, gusts) = (asked.toppled.shared(), asked.gusts.shared());
    let still: HashSet<(i32, i32)> = asked_topples.iter().map(|t| (t.cx, t.cz)).collect();
    let sway_ops = super::moved::sways(h, ops, world.clone(), &still, (time, wind, &gusts), camera, &ground);
    let (toppled, topple_ops) = super::moved::topples(h, ops, world.clone(), asked_topples, camera, &ground);
    Some(Box::new(Fx {
        view,
        camera,
        ground,
        terrain_end: terrain + 1,
        world_end,
        fog_start,
        screen_start: screen.unwrap_or(ops.len()).clamp(fog_start, ops.len()),
        bursts,
        emissive: lit.ranges(ops, world, view),
        lights: asked.lights.shared(),
        rings: asked.rings.shared(),
        wakes: asked.wakes.shared(),
        glow: asked.glow,
        water: asked.water.map(|w| Water { time, ..w }),
        // the game is told the pointer's place in the picture before it was moved, and the menu's panel stays still
        shake: if menu { Shake::default() } else { asked.shake },
        puffs: asked.puffs.shared(),
        marks: asked.marks.shared(),
        shadows: asked.shadows,
        flares: asked.flares.shared(),
        shards: asked.shards.shared(),
        lifts,
        toppled,
        lift_ops,
        topple_ops,
        crisp: asked.crisp,
        hazes: asked.hazes.shared(),
        trails: asked.trails.shared(),
        wind,
        gusts,
        sway_ops,
        builds,
        build_ops,
        grade: asked.grade,
        time,
    }))
}

/// The battle view and the scroll of a `terrain` item.
fn terrain(op: &LiveOp) -> Option<([i32; 4], (i32, i32))> {
    let LiveOp::Line(l) = op else { return None };
    let w: Vec<&str> = l.strip_prefix("terrain screen ")?.split(' ').collect();
    let n = |i: usize| w.get(i)?.parse::<i32>().ok();
    Some(([n(0)?, n(1)?, n(2)?, n(3)?], (n(w.len().checked_sub(2)?)?, n(w.len() - 1)?)))
}

fn ground(h: &Host) -> FxGround {
    let (width, depth) = super::map_size(&h.mem);
    let (width, depth) = (width.max(0) as u32, depth.max(0) as u32);
    let cells = h.blk(h.g32(L::Game::cells));
    let heights = (0..width * depth).map(|i| h.mem.r8(cells + i * L::Cell::SIZE + L::Cell::height)).collect();
    FxGround { width, depth, sea: h.mem.r32(VIEW_BASE + PV::seaLevel as u32).min(255) as u8, heights }
}

/// The places in the frame of what gives light and whose items don't say so by themselves.
struct Lit {
    /// The lines of the beams, with their ends in order.
    beams: HashSet<[i32; 4]>,
    /// The two ends of each lightning.
    bolts: Vec<[f32; 4]>,
    /// The explosions in sight: the frames of the pictures at a place.
    blasts: HashMap<(i32, i32), Vec<u16>>,
    nano: [i32; 7],
}

fn whole(v: i32) -> i32 {
    (v >> 16) as i16 as i32
}

/// A line's ends in one order, whichever it was drawn from.
fn ordered(l: [i32; 4]) -> [i32; 4] {
    if (l[0], l[1]) <= (l[2], l[3]) { l } else { [l[2], l[3], l[0], l[1]] }
}

impl Lit {
    fn new(h: &Host, camera: (i32, i32), nano: [i32; 7]) -> Lit {
        let m = &h.mem;
        let lava = lava(h);
        let on = |p: [i32; 3]| (whole(p[0]) - camera.0 as i16 as i32 + 128, whole(p[2]) - (whole(p[1]) >> 1) - camera.1 as i16 as i32 + 32);
        let mut lit = Lit { beams: HashSet::new(), bolts: Vec::new(), blasts: HashMap::new(), nano };
        for b in blast_rows(m).into_iter().filter(|b| b.seen && !is_splash(b.sprite, lava)) {
            lit.blasts.entry(on(b.place)).or_default().push(b.frame);
        }
        use ViewProjectile as P;
        let n = (m.r32(VIEW_BASE + PV::projectileCount as u32) as usize).min(PV::projectiles_N);
        for r in (0..n).map(|i| VIEW_BASE + (PV::projectiles + P::SIZE * i) as u32) {
            let kind = super::api::shot_kind(h, m.r16(r + P::weaponIndex as u32));
            if kind != BEAM && kind != LIGHTNING {
                continue;
            }
            let place = |f: usize| [0, 4, 8].map(|k| m.r32(r + (f + k) as u32) as i32);
            let ((x1, y1), (x2, y2)) = (on(place(P::x)), on(place(P::startX)));
            if kind == LIGHTNING {
                lit.bolts.push([x1 as f32, y1 as f32, x2 as f32, y2 as f32]);
                continue;
            }
            // the beam itself, and the line of its second colour: a pixel above, or a pixel longer at each end
            lit.beams.insert(ordered([x1, y1, x2, y2]));
            lit.beams.insert(ordered([x1, y1 - 1, x2, y2 - 1]));
            if y1 <= y2 {
                lit.beams.insert(ordered([x1 - 1, y1, x2 + 1, y2]));
            }
            if y2 < y1 {
                lit.beams.insert(ordered([x2 - 1, y2, x1 + 1, y1]));
            }
        }
        lit
    }

    /// The operations of the range that draw light, neighbours as one range.
    fn ranges(&self, ops: &[LiveOp], within: Range<usize>, view: [i32; 4]) -> Vec<Range<usize>> {
        let mut out: Vec<Range<usize>> = Vec::new();
        for i in within {
            let LiveOp::Line(l) = &ops[i] else { continue };
            if !self.gives_light(l, view) {
                continue;
            }
            match out.last_mut() {
                Some(r) if r.end == i => r.end = i + 1,
                _ => out.push(i..i + 1),
            }
        }
        out
    }

    fn gives_light(&self, line: &str, view: [i32; 4]) -> bool {
        let Some((kind, rest)) = line.split_once(' ') else { return false };
        if !matches!(kind, "projectile" | "sprite" | "sprite_blend" | "fill" | "line") {
            return false;
        }
        let Some(rest) = rest.strip_prefix("screen ") else { return false };
        let mut w = rest.split(' ');
        let mut area = [0; 4];
        for v in &mut area {
            match w.next().and_then(|t| t.parse().ok()) {
                Some(n) => *v = n,
                None => return false,
            }
        }
        // the panels' items are drawn among the battle's
        if area[0] < view[0] || area[1] < view[1] || area[2] > view[2] || area[3] > view[3] {
            return false;
        }
        let number = |w: &mut std::str::Split<char>| w.next().and_then(|t| t.parse::<i32>().ok());
        match kind {
            "projectile" => true,
            "sprite_blend" => w.next().is_some_and(|name| entry(name).is_some_and(|e| e.eq_ignore_ascii_case("flamestream"))),
            "sprite" => {
                let Some(name) = w.next() else { return false };
                if entry(name).is_some_and(|e| SHELLS.iter().any(|s| e.eq_ignore_ascii_case(s))) {
                    return true;
                }
                let (Some(x), Some(y)) = (number(&mut w), number(&mut w)) else { return false };
                let frame = name.rsplit(':').next().and_then(|f| f.parse::<u16>().ok());
                frame.is_some_and(|f| self.blasts.get(&(x, y)).is_some_and(|all| all.contains(&f)))
            }
            "fill" => area[2] - area[0] <= 2 && area[3] - area[1] <= 2 && number(&mut w).is_some_and(|c| self.nano.contains(&c)),
            _ => {
                if self.beams.is_empty() && self.bolts.is_empty() {
                    return false;
                }
                let mut at = [0; 4];
                for v in &mut at {
                    match number(&mut w) {
                        Some(n) => *v = n,
                        None => return false,
                    }
                }
                self.beams.contains(&ordered(at)) || self.is_bolt(at)
            }
        }
    }

    /// Whether the line is a piece of a lightning: short, with both ends near the straight line between the lightning's.
    fn is_bolt(&self, l: [i32; 4]) -> bool {
        const NEAR: f32 = 9.0;
        const LONGEST: i32 = 24;
        if (l[0] - l[2]).abs() > LONGEST || (l[1] - l[3]).abs() > LONGEST {
            return false;
        }
        let near = |b: &[f32; 4], x: f32, y: f32| {
            let (dx, dy) = (b[2] - b[0], b[3] - b[1]);
            let t = (((x - b[0]) * dx + (y - b[1]) * dy) / (dx * dx + dy * dy).max(1.0)).clamp(0.0, 1.0);
            (x - b[0] - t * dx).hypot(y - b[1] - t * dy) <= NEAR
        };
        self.bolts.iter().any(|b| near(b, l[0] as f32, l[1] as f32) && near(b, l[2] as f32, l[3] as f32))
    }
}

/// The shot kinds of a line and of lightning (`specs/presentation-battle.md`, 4.D.5).
pub const BEAM: i32 = 0;
pub const LIGHTNING: i32 = 7;
const SHELLS: [&str; 4] = ["cannonshell", "plasmasm", "plasmamd", "ultrashell"];

/// The entry of a picture of `anims/fx.gaf`.
fn entry(name: &str) -> Option<&str> {
    const FILE: &str = "anims/fx.gaf:";
    name.get(..FILE.len()).filter(|f| f.eq_ignore_ascii_case(FILE))?;
    name[FILE.len()..].split(':').next()
}

/// Whether the map's sea is lava.
pub fn lava(h: &Host) -> bool {
    h.mem.r32(h.blk(h.g32(L::Game::net)) + L::Mission::lavaWorld) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: [i32; 4] = [128, 32, 640, 448];

    fn ops(lines: &[&str]) -> Vec<LiveOp> {
        lines.iter().map(|l| LiveOp::Line(l.to_string())).collect()
    }

    fn dark() -> Lit {
        Lit { beams: HashSet::new(), bolts: Vec::new(), blasts: HashMap::new(), nano: std::array::from_fn(|i| 161 + i as i32) }
    }

    #[test]
    fn what_gives_light_is_told_by_its_item() {
        let all = ops(&[
            "projectile screen 128 32 640 448 armmiss:base 0 0 0 1 2 3",
            "sprite screen 200 200 210 210 anims/fx.gaf:cannonshell:0 205 205",
            "sprite_blend screen 200 200 210 210 anims/fx.gaf:shadow:0 205 205",
            "sprite_blend screen 200 200 210 210 anims/fx.gaf:flamestream:4 205 205",
            "sprite_blend screen 200 200 210 210 anims/fx.gaf:smoke%201:4 205 205",
            "fill screen 200 200 202 202 164",
            // a wake, a wide box, a dot of the minimap and one on another target
            "fill screen 200 200 202 202 97",
            "fill screen 200 200 210 202 164",
            "fill screen 20 60 22 62 164",
            "fill panel 200 200 202 202 164",
            "sprite screen 200 200 210 210 anims/armpw.gaf:cannonshell:0 205 205",
        ]);
        assert_eq!(dark().ranges(&all, 0..all.len(), VIEW), [0..2, 3..4, 5..6]);
        assert_eq!(dark().ranges(&all, 1..4, VIEW), [1..2, 3..4]);
    }

    #[test]
    fn beams_and_lightning_are_told_by_the_views_rows() {
        let mut lit = dark();
        lit.beams.insert(ordered([300, 100, 200, 90]));
        lit.bolts.push([200.0, 300.0, 300.0, 300.0]);
        let all = ops(&[
            "line screen 200 90 301 101 200 90 300 100 5",
            "line screen 200 90 301 101 300 100 200 90 5",
            "line screen 200 90 301 101 200 91 300 100 5",
            "line screen 220 295 231 304 220 296 230 303 5",
            "line screen 220 295 231 330 220 296 230 329 5",
            "line screen 200 300 301 301 200 300 300 300 5",
        ]);
        assert_eq!(lit.ranges(&all, 0..6, VIEW), [0..2, 3..4]);
    }

    #[test]
    fn explosions_are_told_by_place_and_frame() {
        let mut lit = dark();
        lit.blasts.insert((300, 200), vec![3]);
        let all = ops(&[
            "sprite screen 280 180 320 220 anims/fx.gaf:Explode3:3 300 200",
            "sprite screen 280 180 320 220 anims/fx.gaf:Explode3:4 300 200",
            "sprite screen 280 180 320 220 anims/fx.gaf:Explode3:3 301 200",
        ]);
        assert_eq!(lit.ranges(&all, 0..3, VIEW), std::slice::from_ref(&(0..1)));
    }

    #[test]
    fn a_feature_that_blows_up_is_told_by_its_picture() {
        let blasts = HashSet::from([b"green trees:tree boom".to_vec()]);
        let all = ops(&[
            "sprite screen 280 180 320 220 anims/Green%20Trees.gaf:Tree%20Boom:3 300 200",
            "sprite screen 280 180 320 220 anims/green%20trees.gaf:tree1:3 300 200",
            "sprite_shadow screen 280 180 320 220 anims/green%20trees.gaf:tree%20boom:3 300 200",
            "sprite_blend screen 280 180 320 220 anims/green%20trees.gaf:tree%20boom:0 300 200",
        ]);
        assert_eq!(super::super::moved::bursts(&blasts, &all, 0..4), [0, 3]);
        assert_eq!(super::super::moved::bursts(&blasts, &all, 1..3), [0; 0]);
        assert_eq!(dark().ranges(&all, 0..4, VIEW), [0..0; 0]);
    }

    #[test]
    fn water_splashes_are_no_light() {
        assert_eq!([0, 1, 2, 9, 10, 11, NO_SPRITE].map(|s| is_splash(s, false)), [true, false, false, true, false, true, false]);
        assert_eq!([0, 1, 9, 10].map(|s| is_splash(s, true)), [true, false, false, false]);
    }

    #[test]
    fn a_terrain_item_gives_the_view_and_the_scroll() {
        let op = |l: &str| terrain(&LiveOp::Line(l.into()));
        assert_eq!(op("terrain screen 128 32 640 448 Coast%20To%20Coast 700 -12"), Some((VIEW, (700, -12))));
        assert_eq!(op("fill screen 128 32 640 448 0"), None);
    }
}
