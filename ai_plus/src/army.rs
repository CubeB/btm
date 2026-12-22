//! The army of a player: where its fighting units gather, when they attack, and what they attack.
//!
//! Units gather at a rally point in front of the base. When there are enough of them they leave together as a wave for
//! the nearest enemy building; units made later follow in batches. A wave that is worn down is over, and the gathering
//! starts again. Units at home go for an enemy that comes near the base.
//!
//! Where water splits the land between the base and the enemy, only units that cross it (aircraft, hovercraft,
//! amphibious units) go in the waves, and the ground units stay to guard the base.
//!
//! The enemy's units are read from the game's records with no test of what the player has seen: as the game's own
//! computer player finds its targets; or, with `sight::FOG`, from what the player has seen (`sight::look` in place of
//! `look`, and `sight::cell` and `sight::health_percent` for where an enemy is and the health it has).

use crate::game::{self, Cell, Def, Player, Unit};
use crate::{sight, terrain};

/// The size of the army that leaves as a wave.
const WAVE_SIZE: u32 = crate::knob::knob!("WAVE_SIZE", 6) as u32;
/// After this long gathering a smaller army leaves too, in ticks (2 minutes), if it has at least `WAVE_LEAST`.
const PATIENCE: u32 = crate::knob::knob!("PATIENCE", 3600) as u32;
pub(crate) const WAVE_LEAST: u32 = crate::knob::knob!("WAVE_LEAST", 3) as u32;
/// A wave with fewer units left than this is over.
const WAVE_SPENT: u32 = crate::knob::knob!("WAVE_SPENT", 3) as u32;
/// A wave out for at least `WORN_OUT` ticks (a minute) and worn down to `WORN` of the most it has had comes home to
/// the rally point, and its units join the next wave, which leaves when enough of them stand there.
const WORN_ON: bool = crate::knob::knob!("WORN_ON", 0) != 0.0;
const WORN: f32 = crate::knob::knob!("WORN", 0.3);
const WORN_OUT: u32 = crate::knob::knob!("WORN_OUT", 1800) as u32;
/// A wave worn below `WAVE_SPENT` comes home as well.
const SPENT_HOME: bool = crate::knob::knob!("SPENT_HOME", 0) != 0.0;
/// A wave has arrived within this many cells of its target; one that for `STALLED` ticks (5 minutes) has not arrived
/// and has seen nothing killed or lost is stuck.
const ARRIVED: i32 = 40;
const STALLED: u32 = 9000;
/// A unit that cannot attack its target stays within this many cells of it.
const ESCORT: i32 = 12;
/// A wave of at least this many goes for the enemy commander, if it is this many times as strong as what guards it.
const STRIKE: u32 = crate::knob::knob!("STRIKE", 8) as u32;
const ODDS: f32 = crate::knob::knob!("ODDS", 1.5);
/// A strike also needs the metal of the wave's units to be this many times the commander's (0: no such rule).
const STRIKE_METAL: f32 = crate::knob::knob!("STRIKE_METAL", 0.0);
/// A player whose chance of winning (`World::chance`) is below `LOSING` calls its wave home (but a strike gaining on
/// the commander, and units near the base) and sends none (`RETREAT_ON`); one whose chance is at least `AHEAD` goes
/// for the commander with a wave of `STRIKE_AHEAD` (`AHEAD_ON`). The chance is worked out either way, for the plan.
const RETREAT_ON: bool = crate::knob::knob!("RETREAT_ON", 0) != 0.0;
const LOSING: f32 = crate::knob::knob!("LOSING", 0.3);
const AHEAD_ON: bool = crate::knob::knob!("AHEAD_ON", 0) != 0.0;
const AHEAD: f32 = crate::knob::knob!("AHEAD", 0.6);
const STRIKE_AHEAD: u32 = crate::knob::knob!("STRIKE_AHEAD", 6) as u32;
/// The weights of the chance of winning: of the difference in the logarithms of the armed metal, and of all metal.
const ARMED_WEIGHT: f32 = 1.5;
const TOTAL_WEIGHT: f32 = 0.5;
/// What a commander's metal is taken to be: its type costs some thirty thousand, so that it cannot be built, which
/// would make it outweigh any army.
pub(crate) const COMMANDER_METAL: f32 = 800.0;
/// What stands within this many cells of a unit guards it.
pub(crate) const GUARD: i32 = 24;
/// A strike on the commander that has not brought its health lower for this long, in ticks (a minute), is given up, and
/// none is begun again for `STRIKE_REST` (three minutes).
const STRIKE_GAIN: u32 = crate::knob::knob!("STRIKE_GAIN", 1800) as u32;
const STRIKE_REST: u32 = crate::knob::knob!("STRIKE_REST", 5400) as u32;
/// Units made after a wave left follow it in batches of this many.
const BATCH: u32 = crate::knob::knob!("BATCH", 3) as u32;
/// How far in front of the base the rally point is, and how near to it a unit counts as there, in cells.
const RALLY_OUT: i32 = 14;
pub(crate) const RALLY_NEAR: i32 = 6;
/// An enemy fighting unit this near the base is gone for, in cells.
pub(crate) const DEFEND: i32 = 56;

/// The units of the wave, by their place in the unit table.
const MARKS: usize = 8192;

/// What the army keeps for a player from pass to pass.
#[derive(Clone, Copy)]
pub struct Memory {
    wave: [u32; MARKS / 32],
    attacking: bool,
    /// When the gathering began.
    since: u32,
    /// What the player had killed and lost when its wave was last seen fighting or near its target, and when that was.
    fought: u32,
    fought_at: u32,
    /// The waves do not arrive: ground units cannot reach the enemy, whatever the survey of the land says.
    stuck: bool,
    /// The wave has gone for the enemy commander, and keeps at it while the commander's health keeps falling: the
    /// lowest it has been, and when that was. When the last strike was given up.
    striking: bool,
    low: u32,
    low_at: u32,
    gave_up_at: Option<u32>,
    /// When the strike began.
    struck_at: u32,
    /// The wave has gathered short of its target and gone in, and when the gathering began.
    staged: bool,
    gather_at: u32,
    /// When the wave left, and the most units it has had.
    left_at: u32,
    peak: u32,
    /// The last wave came home: the next leaves when enough units stand at the rally point, not when enough live.
    regroup: bool,
}

pub const NO_MEMORY: Memory = Memory {
    wave: [0; MARKS / 32],
    attacking: false,
    since: 0,
    fought: 0,
    fought_at: 0,
    stuck: false,
    striking: false,
    low: 0,
    low_at: 0,
    gave_up_at: None,
    struck_at: 0,
    staged: false,
    gather_at: 0,
    left_at: 0,
    peak: 0,
    regroup: false,
};

impl Memory {
    pub(crate) fn in_wave(&self, unit: Unit) -> bool {
        let n = unit.number() as usize % MARKS;
        self.wave[n / 32] & (1 << (n % 32)) != 0
    }

    /// Whether the player's ground units have been found unable to reach the enemy.
    pub fn stuck(&self) -> bool {
        self.stuck
    }

    fn join(&mut self, unit: Unit) {
        let n = unit.number() as usize % MARKS;
        self.wave[n / 32] |= 1 << (n % 32);
    }
}

pub(crate) fn is_fighter(def: Def) -> bool {
    // Sea: a ship is the navy's to order (`plan::sea`), and none of the army's, the raiders' or the scouts'.
    def.mobile() && def.armed() && !def.is_builder() && !def.is_commander() && !crate::plan::sea::keeps(def)
}

/// What a unit is worth in a fight: by Lanchester's square law the strength of a force is the square of the sum of
/// this over its units, so forces are compared by the sums. Health left and firepower count alike.
pub fn power(unit: Unit) -> f32 {
    let def = unit.def();
    sqrt(def.max_health() as f32 * unit.health_percent() as f32 / 100.0 * def.steady_firepower())
}

pub(crate) fn sqrt(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    // A first guess from the exponent's bits, then Newton's steps.
    let mut r = f32::from_bits((x.to_bits() >> 1) + 0x1FC0_0000);
    for _ in 0..4 {
        r = 0.5 * (r + x / r);
    }
    r
}

/// The natural logarithm of `x` (above zero).
fn ln(x: f32) -> f32 {
    if x <= 0.0 {
        return f32::MIN;
    }
    // x = m * 2^e with m in [1, 2); ln m by the series of artanh.
    let bits = x.to_bits();
    let e = ((bits >> 23) & 0xFF) as i32 - 127;
    let m = f32::from_bits((bits & 0x007F_FFFF) | 0x3F80_0000);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let series = t * (1.0 + t2 * (1.0 / 3.0 + t2 * (1.0 / 5.0 + t2 * (1.0 / 7.0 + t2 * (1.0 / 9.0 + t2 / 11.0)))));
    e as f32 * core::f32::consts::LN_2 + 2.0 * series
}

/// e to the power `x`.
fn exp(x: f32) -> f32 {
    let x = x.clamp(-60.0, 60.0);
    // x = n ln 2 + r with |r| at most half ln 2; e^r by its series.
    let n = (x / core::f32::consts::LN_2 + if x < 0.0 { -0.5 } else { 0.5 }) as i32;
    let r = x - n as f32 * core::f32::consts::LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..9 {
        term *= r / i as f32;
        sum += term;
    }
    sum * f32::from_bits(((n + 127) as u32) << 23)
}

fn sigmoid(z: f32) -> f32 {
    1.0 / (1.0 + exp(-z))
}

/// The chance, 0 to 1, that the side with `armed` metal in armed units (`mine`) beats the side with `theirs`, given
/// the metal of all their finished units (`total`, `their_total`): a logistic of the differences of the logarithms,
/// with weights set by hand. Armed metal counts most, all metal (what makes more) less.
pub(crate) fn chance(armed: f32, total: f32, their_armed: f32, their_total: f32) -> f32 {
    sigmoid(ARMED_WEIGHT * (ln(armed + 1.0) - ln(their_armed + 1.0)) + TOTAL_WEIGHT * (ln(total + 1.0) - ln(their_total + 1.0)))
}

/// The metal a unit of a type is worth: its cost, but a commander's at most `COMMANDER_METAL`.
pub(crate) fn metal(def: Def) -> f32 {
    if def.is_commander() { def.metal_cost().min(COMMANDER_METAL) } else { def.metal_cost() }
}

fn distance(a: Cell, b: Cell) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

/// What a player's plan and army go by: its base, the enemy, and the land between them.
pub struct World {
    /// The middle of the player's base.
    pub home: Cell,
    /// A place in front of the base, towards the enemy: where the army gathers and the towers stand.
    pub front: Cell,
    /// The enemy building nearest the base, or with no building left the nearest unit.
    pub target: Option<Unit>,
    /// The enemy fighting unit nearest the base, when one is near it.
    pub intruder: Option<Unit>,
    /// The enemy commander nearest the base.
    pub commander: Option<Unit>,
    /// Water, or ground no land unit can cross, lies between the base and the enemy.
    pub split: bool,
    /// The power (`power`) of the enemy's armed units near the target, and near the enemy commander.
    pub guard_target: f32,
    pub guard_commander: f32,
    /// The chance, 0 to 1, that the player wins, from the metal of its finished units and its enemies' (`chance`):
    /// above 0.6 it is ahead, below 0.3 it is losing.
    pub chance: f32,
    /// The power (`power`) of the player's finished fighting units together, and of its enemies' armed units, towers
    /// among them, with `DGUN_WORTH` more for each commander that has a D-gun.
    pub mine: f32,
    pub theirs: f32,
}

/// A wave's target is a building more than this many cells from the enemy commander, while there is one (0: any).
pub(crate) const AVOID: i32 = crate::knob::knob!("AVOID", 0) as i32;
/// No wave leaves until the player's fighting units are this many times as strong as the enemy's armed units (0: no
/// such rule), and one that is out comes home below `HOLD_BACK` times. A commander with a D-gun counts `DGUN_WORTH` more.
const HOLD: f32 = crate::knob::knob!("HOLD", 0);
const HOLD_BACK: f32 = crate::knob::knob!("HOLD_BACK", 0);
pub(crate) const DGUN_WORTH: f32 = crate::knob::knob!("DGUN_WORTH", 100);

/// A wave this many times as strong as what guards the commander strikes again without the rest (0: never).
const OVERWHELM: f32 = crate::knob::knob!("OVERWHELM", 0);
/// Whether a strike gathers short of the commander before it goes in (as `STAGE` does for a wave), and whether the
/// units made while it is on stay at home.
const STRIKE_STAGE: bool = crate::knob::knob!("STRIKE_STAGE", 0) != 0.0;
const STRIKE_SHUT: bool = crate::knob::knob!("STRIKE_SHUT", 0) != 0.0;

/// A siege: this share of the army is units whose weapon reaches `SIEGE_RANGE` world units or more, beyond a
/// commander's D-gun and its walk towards an enemy; the strike on the commander is theirs alone, when the wave has
/// `SIEGE_STRIKE` of them, and the units of shorter reach keep to the buildings. 0: no siege.
pub const SIEGE_SHARE: f32 = crate::knob::knob!("SIEGE_SHARE", 0);
pub const SIEGE_RANGE: i32 = crate::knob::knob!("SIEGE_RANGE", 400) as i32;
const SIEGE_STRIKE: u32 = crate::knob::knob!("SIEGE_STRIKE", 5) as u32;

/// Whether a wave gathers `STAGE_OUT` cells short of its target before it attacks: until `STAGE_SHARE` tenths of it
/// stand within `STAGE_NEAR` cells of the place, or `STAGE_WAIT` ticks after it left. A target nearer the base than
/// that is attacked at once.
const STAGE: bool = crate::knob::knob!("STAGE", 0) != 0.0;
const STAGE_OUT: i32 = crate::knob::knob!("STAGE_OUT", 32) as i32;
const STAGE_NEAR: i32 = crate::knob::knob!("STAGE_NEAR", 8) as i32;
const STAGE_SHARE: u32 = crate::knob::knob!("STAGE_SHARE", 7) as u32;
const STAGE_WAIT: u32 = crate::knob::knob!("STAGE_WAIT", 2700) as u32;

/// Where a wave from `home` gathers before it attacks `target`: on the way, `STAGE_OUT` cells short of it.
fn stage_point(home: Cell, target: Cell) -> Option<Cell> {
    let far = distance(home, target);
    if far <= STAGE_OUT + RALLY_OUT {
        return None;
    }
    Some(Cell { x: target.x + (home.x - target.x) * STAGE_OUT / far, y: target.y + (home.y - target.y) * STAGE_OUT / far })
}

/// Whether a strike's clock waits for the wave to arrive, for at most `STRIKE_WALK` ticks, and whether units made after
/// a wave left join it by their number, wherever they stand.
const STRIKE_ARRIVE: bool = crate::knob::knob!("STRIKE_ARRIVE", 0) != 0.0;
const STRIKE_WALK: u32 = crate::knob::knob!("STRIKE_WALK", 3600) as u32;
const JOIN_ANY: bool = crate::knob::knob!("JOIN_ANY", 0) != 0.0;

/// Whether an enemy fighting unit within `DEFEND_NEAR` cells of any of the player's buildings is gone for, as one
/// near the base is: the extractors far from the base are what a raid kills.
pub(crate) const DEFEND_ALL: bool = crate::knob::knob!("DEFEND_ALL", 0) != 0.0;
pub(crate) const DEFEND_NEAR: i32 = crate::knob::knob!("DEFEND_NEAR", 16) as i32;
pub(crate) const BUILDINGS_SEEN: usize = 128;

/// Whether the wave's target is the nearest enemy building that the army can beat what guards, not the nearest of all:
/// one whose guard, times `SAFE_ODDS`, is no stronger than the player's fighting units together.
pub(crate) const SAFE_TARGET: bool = crate::knob::knob!("SAFE_TARGET", 0) != 0.0;
pub(crate) const SAFE_ODDS: f32 = crate::knob::knob!("SAFE_ODDS", 1.0);
/// The enemy's armed units that `safe_target` looks at.
const ARMED_SEEN: usize = 128;

/// The nearest enemy building to `home` whose guard the player's fighting units can beat, if there is one.
fn safe_target(me: Player, slot: u32, home: Cell) -> Option<Unit> {
    let strength: f32 = me.units().filter(|u| is_fighter(u.def()) && !u.unfinished()).map(power).sum();
    let mut armed = [(Cell { x: 0, y: 0 }, 0.0f32); ARMED_SEEN];
    let mut count = 0;
    let enemies = || (0..10).filter(move |&s| s != slot && !me.allied_with(s)).map(Player::of_slot).filter(|p| p.live());
    for unit in enemies().flat_map(Player::units).filter(|u| u.def().armed() && !u.unfinished()) {
        if count < ARMED_SEEN {
            armed[count] = (unit.cell(), power(unit));
            count += 1;
        }
    }
    let mut best: Option<(i32, Unit)> = None;
    for unit in enemies().flat_map(Player::units).filter(|u| !u.def().mobile()) {
        let d = distance(unit.cell(), home);
        if best.is_some_and(|(b, _)| d >= b) {
            continue;
        }
        let at = unit.cell();
        let guard: f32 = armed[..count].iter().filter(|(c, _)| distance(*c, at) <= GUARD).map(|(_, p)| p).sum();
        if guard * SAFE_ODDS <= strength {
            best = Some((d, unit));
        }
    }
    best.map(|(_, u)| u)
}

/// Looks at the enemy of a player whose base is at `home`. `stuck`: its waves on the ground have been found not to arrive.
pub fn look(slot: u32, home: Cell, stuck: bool) -> World {
    if sight::FOG {
        return sight::look(slot, home, stuck);
    }
    let me = Player::of_slot(slot);
    // Where the player's buildings stand, for an enemy that comes near one of them far from the base.
    let mut mine = [Cell { x: 0, y: 0 }; BUILDINGS_SEEN];
    let mut mine_count = 0;
    if DEFEND_ALL {
        for unit in me.units().filter(|u| !u.def().mobile()) {
            if mine_count < BUILDINGS_SEEN {
                mine[mine_count] = unit.cell();
                mine_count += 1;
            }
        }
    }
    let raided = |at: Cell| mine[..mine_count].iter().any(|c| distance(*c, at) <= DEFEND_NEAR);
    let mut building: Option<(i32, Unit)> = None;
    let mut any: Option<(i32, Unit)> = None;
    let mut intruder: Option<(i32, Unit)> = None;
    let mut commander: Option<(i32, Unit)> = None;
    for other in (0..10).filter(|&s| s != slot && !me.allied_with(s)) {
        let them = Player::of_slot(other);
        if !them.live() {
            continue;
        }
        for unit in them.units() {
            let def = unit.def();
            let d = distance(unit.cell(), home);
            let nearer = |best: &Option<(i32, Unit)>| best.is_none_or(|(b, _)| d < b);
            if nearer(&any) {
                any = Some((d, unit));
            }
            if !def.mobile() && nearer(&building) {
                building = Some((d, unit));
            }
            if def.is_commander() && nearer(&commander) {
                commander = Some((d, unit));
            }
            if def.mobile() && def.armed() && !unit.unfinished() && nearer(&intruder) && (d <= DEFEND || raided(unit.cell())) {
                intruder = Some((d, unit));
            }
        }
    }
    let mut target = building.or(any).map(|(_, u)| u);
    let commander = commander.map(|(_, u)| u);
    if SAFE_TARGET {
        if let Some(safe) = safe_target(me, slot, home) {
            target = Some(safe);
        }
    }
    // A wave keeps clear of the enemy commander, whose D-gun is half of what kills it: its target is the nearest
    // building farther than `AVOID` cells from the commander, while there is one.
    if AVOID > 0 {
        if let Some(c) = commander {
            let clear = (0..10)
                .filter(|&s| s != slot && !me.allied_with(s))
                .map(Player::of_slot)
                .filter(|p| p.live())
                .flat_map(Player::units)
                .filter(|u| !u.def().mobile() && distance(u.cell(), c.cell()) > AVOID)
                .min_by_key(|u| distance(u.cell(), home));
            if clear.is_some() {
                target = clear;
            }
        }
    }
    // What guards the target and the commander: the armed units, the commander and the towers among them, near each.
    let (mut guard_target, mut guard_commander) = (0.0, 0.0);
    // The metal of the finished units of the player and of its enemies, all and armed.
    let (mut total, mut armed, mut their_total, mut their_armed) = (0.0, 0.0, 0.0, 0.0);
    let (mut mine, mut theirs) = (0.0, 0.0);
    for unit in me.units().filter(|u| !u.unfinished()) {
        let metal = metal(unit.def());
        total += metal;
        armed += if unit.def().armed() { metal } else { 0.0 };
        mine += if is_fighter(unit.def()) { power(unit) } else { 0.0 };
    }
    for other in (0..10).filter(|&s| s != slot && !me.allied_with(s)) {
        let them = Player::of_slot(other);
        if !them.live() {
            continue;
        }
        for unit in them.units().filter(|u| !u.unfinished()) {
            let metal = metal(unit.def());
            their_total += metal;
            their_armed += if unit.def().armed() { metal } else { 0.0 };
        }
        for unit in them.units().filter(|u| u.def().armed() && !u.unfinished()) {
            theirs += power(unit) + if unit.def().costly_weapon().is_some() { DGUN_WORTH } else { 0.0 };
            let near = |of: Option<Unit>| of.is_some_and(|o| distance(o.cell(), unit.cell()) <= GUARD);
            if near(target) || near(commander) {
                let p = power(unit);
                guard_target += if near(target) { p } else { 0.0 };
                guard_commander += if near(commander) { p } else { 0.0 };
            }
        }
    }
    World {
        home,
        front: front(home, target.map_or(home, Unit::cell)),
        target,
        intruder: intruder.map(|(_, u)| u),
        commander,
        split: stuck || target.is_some_and(|t| !terrain::joined(home, t.cell())),
        guard_target,
        guard_commander,
        chance: chance(armed, total, their_armed, their_total),
        mine,
        theirs,
    }
}

/// The rally point of a base at `home`: `RALLY_OUT` cells from it towards `towards`.
pub(crate) fn front(home: Cell, towards: Cell) -> Cell {
    let (dx, dy) = (towards.x - home.x, towards.y - home.y);
    let far = dx.abs().max(dy.abs()).max(1);
    Cell { x: home.x + dx * RALLY_OUT / far, y: home.y + dy * RALLY_OUT / far }
}

/// The middle of a cell in the world, on the ground.
pub fn world_pos(cell: Cell) -> [i32; 3] {
    [(cell.x << 20) + (1 << 19), 0, (cell.y << 20) + (1 << 19)]
}

/// Sends a unit against an enemy: it is ordered to attack the enemy itself, which takes it there and ends when the
/// enemy is dead. (An order to attack a place never ends: the unit fires at the ground there for good.) A unit that
/// cannot attack it (an anti-air unit sent at a building) goes along.
fn strike(unit: Unit, enemy: Unit) {
    // Sight: the enemy is where the player takes it to be.
    if !game::order_attack_unit(unit, enemy) && distance(unit.cell(), sight::cell(unit.owner(), enemy)) > ESCORT {
        game::order_move(unit, enemy.pos());
    }
}

/// One pass of the army for a player.
pub fn pass(slot: u32, memory: &mut Memory, world: &World, now: u32) {
    let me = Player::of_slot(slot);
    let Some(target) = world.target else { return };
    let rally = world.front;
    // Sight: where an enemy is, and the health it has, are what the player knows of them: with `sight::FOG` off, what
    // its record has.
    let cell = |enemy: Unit| sight::cell(slot, enemy);
    // The units that go in a wave: where the land is split, those that cross the water; elsewhere those on the ground.
    let goes = |def: Def| if world.split { terrain::crosses(def) } else { !def.flies() };
    // Air arm: bombers and anti-air units are not the army's to order (`air::keeps`), nor are the raiders (`raid::holds`).
    let army = || me.units().filter(|u| is_fighter(u.def()) && !u.unfinished() && !crate::air::keeps(u.def(), world) && !crate::raid::holds(slot, *u));
    // What the army has to send: all of it, the wave, and the units at the rally point that are not of the wave.
    let (mut all, mut wave, mut waiting) = (0, 0, 0);
    for unit in army().filter(|u| goes(u.def())) {
        all += 1;
        if memory.in_wave(unit) {
            wave += 1;
        } else if distance(unit.cell(), rally) <= RALLY_NEAR {
            waiting += 1;
        }
    }
    // A wave on the ground that for a long while neither comes near its target nor fights is not going to arrive.
    if memory.attacking && !world.split {
        let nearest = army().filter(|u| memory.in_wave(*u)).map(|u| distance(u.cell(), cell(target))).min().unwrap_or(i32::MAX);
        if nearest <= ARRIVED || me.fought() != memory.fought {
            memory.fought = me.fought();
            memory.fought_at = now;
        } else if now.wrapping_sub(memory.fought_at) >= STALLED {
            memory.stuck = true;
        }
    }
    // A wave worn down to a third of what it was, or out while the player is losing, comes home and joins the next:
    // what is left of it does little alone, and dies one by one. A strike that is gaining on the commander stays.
    // The army stays at home, where the commander's D-gun and the units just made fight with it, until it is `HOLD`
    // times as strong as all the enemy has; a wave that is out comes home when it is below `HOLD_BACK` times.
    let holding = HOLD > 0.0 && world.mine < if memory.attacking { HOLD_BACK } else { HOLD } * world.theirs;
    let losing = (RETREAT_ON && world.chance < LOSING) || holding;
    let mut joining = false;
    let mut home: Option<Memory> = None;
    let mut ended = false;
    if memory.attacking {
        memory.peak = memory.peak.max(wave);
        let worn = WORN_ON && now.wrapping_sub(memory.left_at) >= WORN_OUT && (wave as f32) <= WORN * memory.peak as f32;
        let called = (worn || losing || (SPENT_HOME && wave < WAVE_SPENT)) && !memory.striking;
        if wave < WAVE_SPENT || called {
            ended = true;
            if called {
                home = Some(*memory);
            }
            *memory = Memory { since: now, stuck: memory.stuck, gave_up_at: memory.gave_up_at, regroup: called, ..NO_MEMORY };
        } else {
            // By count (`JOIN_ANY`): the units at home that fight an intruder never stand at the rally point.
            joining = if JOIN_ANY { all - wave >= BATCH } else { waiting >= BATCH };
        }
    }
    // After a wave came home, the next leaves with the units that stand at the rally point (the ones that came home
    // among them), not with all that live: those still on their way would be sent out again before they arrived.
    let ready = if memory.regroup { waiting } else { all };
    if !memory.attacking && !ended && !losing && (ready >= WAVE_SIZE || (ready >= WAVE_LEAST && now.wrapping_sub(memory.since) >= PATIENCE)) {
        memory.attacking = true;
        memory.regroup = false;
        memory.fought = me.fought();
        memory.fought_at = now;
        memory.left_at = now;
        memory.gather_at = now;
        joining = true;
    }
    // A wave that has grown strong goes for the enemy commander: its loss ends the enemy where the game is so set, and
    // where it is not the commander is still the enemy's best builder. Once gone for, the commander stays the target
    // while its health keeps falling, losses or not: a wave that turned back to a building as it was worn down left
    // the commander to repair itself, and split itself between the two. A strike that gets nowhere is given up for
    // the buildings, which a wave can win by.
    // With a siege, the strike on the commander is made by the units that outrange it; the rest keep to the buildings.
    let sieging = SIEGE_SHARE > 0.0;
    let outranges = |u: &Unit| !sieging || u.def().steady_range() >= SIEGE_RANGE;
    let strength: f32 = army().filter(|u| memory.in_wave(*u) && goes(u.def()) && outranges(u)).map(power).sum();
    let strikers = if sieging { army().filter(|u| memory.in_wave(*u) && goes(u.def()) && outranges(u)).count() as u32 } else { wave };
    let wave_metal: f32 = army().filter(|u| memory.in_wave(*u) && goes(u.def())).map(|u| metal(u.def())).sum();
    let health = world.commander.map_or(0, |c| sight::health_percent(slot, c));
    let rested = memory.gave_up_at.is_none_or(|t| now.wrapping_sub(t) >= STRIKE_REST);
    // A wave many times as strong as the commander's guard does not wait out the rest after a strike given up.
    let strength_all: f32 = army().filter(|u| memory.in_wave(*u) && goes(u.def())).map(power).sum();
    let rested = rested || (OVERWHELM > 0.0 && strength_all >= OVERWHELM * world.guard_commander.max(1.0));
    let least = if AHEAD_ON && world.chance >= AHEAD { STRIKE_AHEAD } else { STRIKE };
    let begins = memory.attacking
        && !memory.striking
        && rested
        && strikers >= if sieging { SIEGE_STRIKE } else { least }
        && world.commander.is_some_and(|c| wave_metal >= STRIKE_METAL * metal(c.def()))
        && strength >= ODDS * world.guard_commander;
    if begins {
        memory.struck_at = now;
        if STRIKE_STAGE {
            // The strike gathers short of the commander first, as a wave does short of its target.
            memory.staged = false;
            memory.gather_at = now;
        }
    }
    // While a strike is on, units made later stay at home (`STRIKE_SHUT`): sent after it in threes they arrive alone.
    if STRIKE_SHUT && memory.striking {
        joining = false;
    }
    // The clock of a strike runs from when the wave is there: one begun from far off was given up before it arrived.
    let walking = STRIKE_ARRIVE
        && memory.striking
        && now.wrapping_sub(memory.struck_at) < STRIKE_WALK
        && world.commander.is_some_and(|c| army().filter(|u| memory.in_wave(*u)).map(|u| distance(u.cell(), cell(c))).min().is_none_or(|d| d > ARRIVED));
    if begins || health < memory.low || walking {
        memory.low = health;
        memory.low_at = now;
    }
    let gives_up = memory.striking && now.wrapping_sub(memory.low_at) >= STRIKE_GAIN;
    if gives_up {
        memory.gave_up_at = Some(now);
    }
    memory.striking = (memory.striking || begins) && !gives_up && world.commander.is_some();
    let building = target;
    let target = world.commander.filter(|_| memory.striking).unwrap_or(target);
    let striking = memory.striking;
    let aim = |unit: Unit| if striking && sieging && unit.def().steady_range() < SIEGE_RANGE { building } else { target };
    // The wave is sent afresh when it turns to the commander or away from it.
    let mut turns = begins || gives_up;
    // A wave gathers short of its target before it attacks, so that it arrives together and not strung out by its
    // units' speeds. It attacks when most of it is there, or after a while.
    let stage = stage_point(world.home, cell(target));
    if memory.striking && !STRIKE_STAGE {
        memory.staged = true;
    }
    let mut staging = (STAGE || (STRIKE_STAGE && memory.striking)) && memory.attacking && !memory.staged;
    if staging {
        let there = stage.map_or(0, |at| army().filter(|u| memory.in_wave(*u) && distance(u.cell(), at) <= STAGE_NEAR).count() as u32);
        let gathered = wave > 0 && 10 * there >= STAGE_SHARE * wave;
        if stage.is_none() || gathered || now.wrapping_sub(memory.gather_at) >= STAGE_WAIT {
            memory.staged = true;
            staging = false;
            turns = true;
        }
    }
    // A strike's clock does not run while it gathers.
    if staging && memory.striking {
        memory.low_at = now;
    }
    let send = |unit: Unit| match stage {
        Some(at) if staging => {
            if distance(unit.cell(), at) > STAGE_NEAR {
                game::order_move(unit, world_pos(at));
            }
        }
        _ => strike(unit, aim(unit)),
    };
    game::mark(12, strength as i32);
    game::mark(13, world.guard_commander as i32);
    game::mark(14, world.guard_target as i32);
    game::mark(15, world.commander.map_or(-1, |c| sight::health_percent(slot, c) as i32));
    game::mark(8, army().filter(|u| memory.in_wave(*u)).map(|u| distance(u.cell(), cell(target))).min().unwrap_or(-1));
    game::mark(9, distance(world.home, cell(target)));
    game::mark(10, army().filter(|u| memory.in_wave(*u) && u.free()).count() as i32);
    game::mark(11, memory.stuck as i32);
    game::mark(4, all as i32);
    game::mark(5, wave as i32);
    game::mark(6, memory.attacking as i32 + 10 * world.split as i32);
    for unit in army() {
        let goes = goes(unit.def());
        // A wave called home goes to the rally point, but for its units that are already near the base.
        if home.is_some_and(|m| m.in_wave(unit)) {
            if distance(unit.cell(), world.home) > DEFEND {
                game::order_move(unit, world_pos(rally));
            }
            continue;
        }
        if goes && joining && !memory.in_wave(unit) {
            memory.join(unit);
            send(unit);
            continue;
        }
        // A unit with an order it was given is left to it: an order is given once, but for a wave that turns.
        if turns && goes && memory.in_wave(unit) {
            send(unit);
            continue;
        }
        if !unit.free() {
            continue;
        }
        if goes && memory.in_wave(unit) {
            send(unit);
        } else if let Some(intruder) = world.intruder {
            strike(unit, intruder);
        } else if distance(unit.cell(), rally) > RALLY_NEAR {
            game::order_move(unit, world_pos(rally));
        }
    }
}
