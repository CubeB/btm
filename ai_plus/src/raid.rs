//! A raiding party: a few fast units, apart from the waves, that kill what the enemy's economy stands on where nobody
//! guards it.
//!
//! An extractor has little health and pays for itself in a minute, and a wave never goes for one on purpose: it takes
//! the enemy building nearest the base. The party is the first `RAID` fighting units made, the fastest when there is a
//! choice, and one that dies is replaced from the units made after. The army neither counts nor orders them
//! (`holds`). From the moment there are `RAID_LEAST` of them they go, together, for the enemy's extractors, and then
//! for its other buildings that cannot fire and its constructors.
//!
//! They are there to kill what cannot fire back, not to fight. A place is dangerous for them when it is in the reach
//! of the enemy commander (its D-gun's, and the way it walks to an enemy), of a tower, or of more of the enemy's
//! fighting units than the raiders near it are a match for; each with a margin. A target in a dangerous place is not
//! chosen, nor one that the straight way to crosses such a place. Each pass (a second) the target is looked at again:
//! when its place has turned dangerous, or a raider firing at it stands in danger, the party leaves it for the next
//! target that is safe. With none a raider goes home to the rally point if the straight way there is clear, stays
//! where it is if not, and where it stands in danger goes to the clearest place around it.
//!
//! While an enemy fighting unit is at the base, the raiders near the base fight it, as the army's units there do.
//!
//! The enemy's units are read from the game's records, as the army reads them.

use crate::army::{self, World};
use crate::game::{self, Cell, Def, Player, Unit};
use crate::knob::knob;
use crate::terrain;

/// How many units raid. 0: none, and the mod plays as it did without this file.
const RAID: usize = knob!("RAID", 0) as usize;
/// The party sets out when it has this many, and goes on with what is left of it until none is.
const LEAST: usize = knob!("RAID_LEAST", 2) as usize;
/// What is added to an enemy's reach, in world units (a map cell is 16): raiders are told once a second, and their
/// way is not the straight line.
const MARGIN: i32 = knob!("RAID_MARGIN", 100) as i32;
/// How far the enemy commander is taken to walk to an enemy it sees, in world units, beyond its D-gun's reach. The
/// mod's own walks up to 400, but raiders are faster than it: in 12 matches they killed more with 200 than with 400
/// (171 buildings and constructors for 145) and lost no more of themselves, and with 0 they lost a third more.
const WALK: i32 = knob!("RAID_WALK", 200) as i32;
/// The enemy's fighting units near a place make it dangerous when their strength (`army::power`), times this, is
/// more than that of the raiders together there. (At 2, with `RAID_WALK` 400, the raiders killed fewer in 12
/// matches, 118 for 145, and lost about as many.)
const ODDS: f32 = knob!("RAID_ODDS", 1.0);
/// Whether the raiders that are near the base fight an enemy fighting unit that comes to it.
const DEFEND: bool = knob!("RAID_DEFEND", 1) != 0.0;
/// Whether a raider fights an enemy fighting unit that has it in its reach where the place is not dangerous. (On, in
/// 12 matches 39 raiders were lost for 27, and the enemy kept more extractors: raiders do better not to fight.)
const FIGHT: bool = knob!("RAID_FIGHT", 0) != 0.0;
/// Whether the raid's numbers are put in the debug words 0 to 3 and 7, over the plan's (`trace`).
const TRACE: bool = knob!("RAID_TRACE", 0) != 0.0;

/// The most raiders a party holds.
const MOST: usize = 8;
const SIZE: usize = if RAID > MOST { MOST } else { RAID };
/// What is added to the reach of an enemy unit that moves: it comes nearer in the second between two passes.
const ROAM: i32 = 100;
/// Raiders within this many world units of one another count as together.
const BODY: i32 = 320;
/// A raider within this many world units of its target is at it. The straight way to a target is tested from this far
/// out, so that a raider in danger can leave along it.
const NEAR: i32 = 200;
/// A raider in danger with no target and no way home looks this many world units around it for a clearer place.
const AWAY: i32 = 320;
/// The straight way to a target is tested at steps of about this many world units, and at most this many of them.
const STEP: i32 = 96;
const STEPS: i32 = 40;
/// Another building or a constructor is chosen before an extractor that is this many world units farther.
const EXTRACTOR_FIRST: f32 = 640.0;
/// How much of a target's distance from the enemy commander is taken off its distance from the raiders when the
/// targets are compared: of two about as near, the one far from the commander.
const FAR_FROM_COMMANDER: f32 = 0.5;
/// A target the raiders have come no nearer to for this long, in ticks (30 seconds), is given up (a way that is
/// shut, a constructor that keeps ahead of them), and not chosen again for `GIVEN_UP` (two minutes).
const STALLED: u32 = 900;
const GIVEN_UP: u32 = 3600;
/// A target left because a raider at it stood in danger is not chosen again for this long, in ticks (30 seconds).
const LEFT: u32 = 900;
/// A fighting unit within this many cells of the base can join the party: the rally point is inside it.
const ENLIST: i32 = 28;
/// The best targets that are tried for a clear way before the party stays home.
const TRIES: usize = 8;
/// The enemy's armed units that are looked at.
const THREATS: usize = 160;

#[derive(Clone, Copy)]
struct Raider {
    unit: Unit,
    /// When it joined.
    since: u32,
    /// Whether it was away from the base when it was last looked at.
    away: bool,
}

#[derive(Clone, Copy)]
struct Target {
    unit: Unit,
    /// What it was when it was chosen: a unit's record is another unit's after it dies.
    kind: u32,
    finished: bool,
    extractor: bool,
}

/// What the raid keeps for a player from pass to pass.
#[derive(Clone, Copy)]
struct Party {
    raiders: [Option<Raider>; MOST],
    /// The party has set out.
    out: bool,
    target: Option<Target>,
    /// The nearest a raider has been to the target, in world units, and when it last came nearer or was at it.
    nearest: i32,
    nearest_at: u32,
    /// A raider was at the target at the last pass: a target that dies then was killed by the raid.
    at_it: bool,
    /// Targets not to choose until a tick.
    barred: [Option<(Unit, u32)>; 4],
    bars: usize,
    /// For the trace: raiders enlisted and lost, the ticks the lost ones lived, the targets left for danger, and the
    /// extractors and other targets killed.
    made: u32,
    lost: u32,
    lost_away: u32,
    lived: u32,
    left: u32,
    extractors: u32,
    others: u32,
}

const NO_PARTY: Party = Party {
    raiders: [None; MOST],
    out: false,
    target: None,
    nearest: i32::MAX,
    nearest_at: 0,
    at_it: false,
    barred: [None; 4],
    bars: 0,
    made: 0,
    lost: 0,
    lost_away: 0,
    lived: 0,
    left: 0,
    extractors: 0,
    others: 0,
};

static mut PARTIES: [Party; 10] = [NO_PARTY; 10];

fn party(slot: u32) -> &'static mut Party {
    // SAFETY: the module runs on one thread, and no call of it is made while another is running.
    unsafe { &mut *(&raw mut PARTIES[slot as usize % 10]) }
}

/// A new match: the player's party is forgotten.
pub fn forget(slot: u32) {
    *party(slot) = NO_PARTY;
}

/// Whether a unit is one of the player's raiders: the army leaves those alone.
pub fn holds(slot: u32, unit: Unit) -> bool {
    SIZE != 0 && party(slot).has(unit)
}

impl Party {
    fn has(&self, unit: Unit) -> bool {
        self.raiders.iter().flatten().any(|r| r.unit == unit)
    }

    fn units(&self) -> impl Iterator<Item = Unit> + '_ {
        self.raiders.iter().flatten().map(|r| r.unit)
    }

    fn count(&self) -> usize {
        self.raiders.iter().flatten().count()
    }

    fn bar(&mut self, unit: Unit, until: u32) {
        self.barred[self.bars % self.barred.len()] = Some((unit, until));
        self.bars += 1;
    }

    fn is_barred(&self, unit: Unit, now: u32) -> bool {
        self.barred.iter().flatten().any(|&(u, until)| u == unit && now < until)
    }

    /// The strength of the raiders that are together with one at `at`.
    fn strength(&self, at: [i32; 2]) -> f32 {
        self.units().filter(|u| within(place(*u), at, BODY)).map(army::power).sum()
    }
}

/// An enemy unit that can fire.
#[derive(Clone, Copy)]
struct Threat {
    unit: Option<Unit>,
    pos: [i32; 2],
    /// How near it a place is in its reach, in world units.
    reach: i32,
    /// Its strength; none for one that no number of raiders goes near: a commander, a tower.
    power: Option<f32>,
}

struct Field {
    threats: [Threat; THREATS],
    count: usize,
}

static mut FIELD: Field = Field { threats: [Threat { unit: None, pos: [0; 2], reach: 0, power: None }; THREATS], count: 0 };

impl Field {
    /// Whether a place is dangerous for raiders of a strength.
    fn danger(&self, at: [i32; 2], strength: f32) -> bool {
        let mut foes = 0.0;
        for threat in self.threats[..self.count].iter().filter(|t| within(t.pos, at, t.reach)) {
            match threat.power {
                None => return true,
                Some(power) => foes += power,
            }
        }
        foes * ODDS > strength
    }

    /// The nearest of the enemy's fighting units that has a place in its reach, where the place is not dangerous: one
    /// the raiders there are a match for.
    fn guard(&self, at: [i32; 2], strength: f32) -> Option<Unit> {
        if self.danger(at, strength) {
            return None;
        }
        self.threats[..self.count].iter().filter(|t| within(t.pos, at, t.reach)).min_by_key(|t| far(t.pos, at) as i32).and_then(|t| t.unit)
    }

    /// Whether a place is in the reach of an enemy that no number of raiders goes near.
    fn deadly(&self, at: [i32; 2]) -> bool {
        self.threats[..self.count].iter().any(|t| t.power.is_none() && within(t.pos, at, t.reach))
    }

    /// How far a place is outside the reach of the enemy's units, in world units: below zero inside one.
    fn clearance(&self, at: [i32; 2]) -> i32 {
        self.threats[..self.count].iter().map(|t| far(t.pos, at) as i32 - t.reach).min().unwrap_or(i32::MAX / 2)
    }

    /// Whether the straight way between two places, from `NEAR` out, and its end are free of danger.
    fn clear(&self, from: [i32; 2], to: [i32; 2], strength: f32) -> bool {
        let steps = (far(from, to) as i32 / STEP).clamp(1, STEPS);
        (1..=steps).all(|k| {
            let at = [from[0] + (to[0] - from[0]) * k / steps, from[1] + (to[1] - from[1]) * k / steps];
            (k < steps && within(at, from, NEAR)) || !self.danger(at, strength)
        })
    }
}

/// Looks at the enemy's units that can fire.
fn threats(slot: u32) -> &'static Field {
    // SAFETY: the module runs on one thread, and the field is filled here before anything reads it.
    let field = unsafe { &mut *(&raw mut FIELD) };
    field.count = 0;
    for unit in enemies(slot).flat_map(Player::units).filter(|u| fires(u.def()) && !u.unfinished()) {
        if field.count == THREATS {
            break;
        }
        let def = unit.def();
        let (reach, power) = if def.is_commander() {
            (def.costly_weapon().map_or(0, |(range, _, _)| range).max(def.steady_range()) + WALK, None)
        } else if def.mobile() {
            (def.steady_range() + ROAM, Some(army::power(unit)))
        } else {
            (def.steady_range(), None)
        };
        field.threats[field.count] = Threat { unit: Some(unit), pos: place(unit), reach: reach + MARGIN, power };
        field.count += 1;
    }
    field
}

fn enemies(slot: u32) -> impl Iterator<Item = Player> {
    let me = Player::of_slot(slot);
    (0..10).filter(move |&s| s != slot && !me.allied_with(s)).map(Player::of_slot).filter(|p| p.live())
}

/// A position in whole world units, x and z.
fn place(unit: Unit) -> [i32; 2] {
    let p = unit.pos();
    [p[0] >> 16, p[2] >> 16]
}

fn within(a: [i32; 2], b: [i32; 2], r: i32) -> bool {
    let (dx, dz) = ((a[0] - b[0]) as i64, (a[1] - b[1]) as i64);
    dx * dx + dz * dz <= (r as i64) * (r as i64)
}

/// The distance between two places, in world units.
fn far(a: [i32; 2], b: [i32; 2]) -> f32 {
    let (dx, dz) = ((a[0] - b[0]) as f32, (a[1] - b[1]) as f32);
    army::sqrt(dx * dx + dz * dz)
}

/// The distance between two cells, as the army counts it.
fn cells(a: Cell, b: Cell) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

/// Whether a record still holds the unit it held.
fn alive(unit: Unit) -> bool {
    Unit::at_number(unit.number()) == Some(unit)
}

/// Whether a unit type has a weapon that does damage. (`Def::armed` says so of every type: one with no weapon of its
/// own holds the game's default weapon, which does none.)
fn fires(def: Def) -> bool {
    def.firepower() > 0.0
}

/// What raiders are sent at: a building that cannot fire, or a constructor.
fn prey(def: Def) -> bool {
    !fires(def) && !def.is_commander() && (!def.mobile() || def.is_builder())
}

/// Sends a raider to the rally point, if it is not there or on its way. One that is there is taken off an enemy it
/// was sent at: it would follow it to the enemy's base.
fn home(unit: Unit, rally: Cell) {
    let to = if cells(unit.cell(), rally) > army::RALLY_NEAR {
        rally
    } else if unit.order_target().is_some() {
        unit.cell()
    } else {
        return;
    };
    if unit.going_to() != Some(to) {
        game::order_move(unit, army::world_pos(to));
    }
}

/// What a raider with no target it can go for does. Where it is safe it goes home if the straight way is clear, and
/// else stays (the enemy commander stands between). Where it stands in danger it goes home if it is not there and the
/// way is clear, and else to the place around it that is clearest of the enemy: the enemy commander comes to the
/// rally point too. (Going to the clearest place first whenever in danger, and home only from there, lost more
/// raiders in 12 matches, 36 for 28.)
fn retreat(unit: Unit, rally: Cell, field: &Field, strength: f32) {
    let (from, at) = (place(unit), unit.cell());
    let goal = army::world_pos(rally);
    let open = field.clear(from, [goal[0] >> 16, goal[2] >> 16], strength);
    let pressed = field.danger(from, strength);
    if open && (!pressed || cells(at, rally) > army::RALLY_NEAR) {
        return home(unit, rally);
    }
    let to = if pressed {
        // An order that still takes it clear is kept: given one afresh each pass, a unit finds its way each time
        // and does not get going. But not one to a place it has found no way to (under wreckage, shut in), where
        // it would stand for good: another place is chosen.
        let middle = |c: Cell| [c.x * 16 + 8, c.y * 16 + 8];
        let shut = unit.going_to().filter(|_| unit.stranded());
        if shut.is_none() && unit.going_to().is_some_and(|to| field.clearance(middle(to)) >= field.clearance(from) + AWAY / 4) {
            return;
        }
        escape(unit, field, shut)
    } else {
        at
    };
    if unit.going_to() != Some(to) && !(to == at && unit.free()) {
        game::order_move(unit, army::world_pos(to));
    }
}

/// Where a raider in danger goes: of the places `AWAY` and twice `AWAY` from it in eight directions, the one clearest
/// of the enemy's reach, with the way there, that the ground lets it walk to; but not `shut`, which it found no way to.
fn escape(unit: Unit, field: &Field, shut: Option<Cell>) -> Cell {
    const WAYS: [(i32, i32); 8] = [(16, 0), (11, 11), (0, 16), (-11, 11), (-16, 0), (-11, -11), (0, -16), (11, -11)];
    let from = place(unit);
    let size = game::map_size();
    let mut best: Option<(i32, Cell)> = None;
    for (dx, dz) in WAYS {
        for out in [AWAY, 2 * AWAY] {
            let to = [from[0] + dx * out / 16, from[1] + dz * out / 16];
            let cell = Cell { x: to[0] >> 4, y: to[1] >> 4 };
            if cell.x < 1 || cell.y < 1 || cell.x > size.x - 2 || cell.y > size.y - 2 || shut == Some(cell) {
                continue;
            }
            if !(terrain::crosses(unit.def()) || terrain::joined(unit.cell(), cell)) {
                continue;
            }
            let half = [(from[0] + to[0]) / 2, (from[1] + to[1]) / 2];
            let clear = field.clearance(to).min(field.clearance(half));
            if best.is_none_or(|(b, _)| clear > b) {
                best = Some((clear, cell));
            }
        }
    }
    best.map_or(unit.cell(), |(_, cell)| cell)
}

/// The best target for raiders with their first at `lead`: the nearest for its distance from the enemy commander,
/// an extractor before the rest, of those in no danger that the straight way to is clear.
fn choose(p: &Party, field: &Field, slot: u32, lead: Unit, commander: Option<[i32; 2]>, crosses: bool, now: u32) -> Option<Target> {
    let from = place(lead);
    let strength = p.strength(from);
    // The best is tried first, then the best after it: the last one tried, by cost and then by number.
    let mut tried: Option<(f32, u32)> = None;
    for _ in 0..TRIES {
        let mut best: Option<(f32, Unit)> = None;
        for unit in enemies(slot).flat_map(Player::units).filter(|u| prey(u.def())) {
            let at = place(unit);
            let cost = far(from, at) - commander.map_or(0.0, |c| FAR_FROM_COMMANDER * far(at, c))
                + if unit.def().extracts_metal() { 0.0 } else { EXTRACTOR_FIRST };
            if tried.is_some_and(|(c, n)| cost < c || (cost == c && unit.number() <= n)) || best.is_some_and(|(b, _)| cost >= b) {
                continue;
            }
            if p.is_barred(unit, now) || field.danger(at, strength) || !(crosses || terrain::joined(lead.cell(), unit.cell())) {
                continue;
            }
            best = Some((cost, unit));
        }
        let (cost, unit) = best?;
        if field.clear(from, place(unit), strength) && game::can_attack(lead, unit) {
            return Some(Target { unit, kind: unit.kind(), finished: !unit.unfinished(), extractor: unit.def().extracts_metal() });
        }
        tried = Some((cost, unit.number()));
    }
    None
}

/// One pass of the raid for a player, before the army's: `wave` is the army's memory, whose units are not taken.
pub fn pass(slot: u32, wave: &army::Memory, world: &World, now: u32) {
    if SIZE == 0 {
        return;
    }
    let p = party(slot);
    let me = Player::of_slot(slot);
    // A raider is lost when its record holds no unit, or one that is being built: the next unit made has taken it.
    for held in p.raiders.iter_mut() {
        if let Some(raider) = *held {
            let unit = raider.unit;
            if !alive(unit) || unit.owner() != slot || unit.unfinished() || !army::is_fighter(unit.def()) {
                p.lost += 1;
                p.lost_away += raider.away as u32;
                p.lived = p.lived.wrapping_add(now.wrapping_sub(raider.since));
                *held = None;
            }
        }
    }
    // The party is filled from the fighting units at the base that are in no wave, the fastest first: not from what
    // is left of a wave that is over, which stands at the enemy's base. Where the land is split, from those that cross
    // the water, as a wave is.
    let goes = |def: Def| if world.split { terrain::crosses(def) } else { !def.flies() };
    let based = |unit: &Unit| cells(unit.cell(), world.home) <= ENLIST;
    while p.count() < SIZE {
        let mut best: Option<(f32, Unit)> = None;
        for unit in me.units().filter(|u| army::is_fighter(u.def()) && !u.unfinished() && goes(u.def()) && !wave.in_wave(*u) && !p.has(*u) && based(u)) {
            let speed = unit.def().speed();
            if best.is_none_or(|(b, _)| speed > b) {
                best = Some((speed, unit));
            }
        }
        let Some((_, unit)) = best else { break };
        if let Some(free) = p.raiders.iter_mut().find(|r| r.is_none()) {
            *free = Some(Raider { unit, since: now, away: false });
            p.made += 1;
        }
    }
    let count = p.count();
    if count == 0 {
        p.out = false;
        p.target = None;
    } else if count >= LEAST {
        p.out = true;
    }
    let rally = world.front;
    let field = threats(slot);
    let commander = world.commander.map(place);
    if !p.out || world.target.is_none() {
        for unit in p.units() {
            retreat(unit, rally, field, p.strength(place(unit)));
        }
        trace(p, field, commander);
        return;
    }
    // The target that was chosen: dead, or to be left, or kept.
    if let Some(target) = p.target {
        let unit = target.unit;
        if !alive(unit) || unit.kind() != target.kind || (target.finished && unit.unfinished()) {
            if p.at_it {
                p.extractors += target.extractor as u32;
                p.others += !target.extractor as u32;
            }
            p.target = None;
        } else {
            let at = place(unit);
            let lead = p.units().min_by_key(|u| far(place(*u), at) as i32).map(place).unwrap_or(at);
            let nearest = far(lead, at) as i32;
            if nearest + 16 < p.nearest {
                p.nearest = nearest;
                p.nearest_at = now;
            }
            // A raider at the target that stands in danger: the target's own place may not show it.
            let pressed = p.units().map(place).any(|r| within(r, at, NEAR) && field.danger(r, p.strength(r)));
            if pressed || field.danger(at, p.strength(lead)) {
                p.left += 1;
                if pressed {
                    p.bar(unit, now.wrapping_add(LEFT));
                }
                p.target = None;
            } else if p.at_it {
                p.nearest_at = now;
            } else if now.wrapping_sub(p.nearest_at) >= STALLED {
                p.bar(unit, now.wrapping_add(GIVEN_UP));
                p.target = None;
            } else if !field.clear(lead, at, p.strength(lead)) {
                p.target = None;
            }
            if let Some(kept) = p.target.as_mut() {
                kept.finished = !unit.unfinished();
            }
        }
    }
    if p.target.is_none() {
        // The raider that is farthest out leads: the one nearest the enemy.
        let towards = world.target.map_or([0; 2], place);
        if let Some(lead) = p.units().min_by_key(|u| far(place(*u), towards) as i32) {
            p.target = choose(p, field, slot, lead, commander, terrain::crosses(lead.def()), now);
            p.nearest = i32::MAX;
            p.nearest_at = now;
        }
    }
    // Each raider goes for the target if its own way there is clear, and home if not: one made after the party left
    // crosses the map alone.
    // But while an enemy fighting unit is at the base, the raiders near the base fight it, as the army's units there
    // do: a base that is lost while its raiders kill extractors has lost.
    let intruder = world.intruder.filter(|i| DEFEND && !field.deadly(place(*i)));
    for raider in p.raiders.iter_mut().flatten() {
        raider.away = cells(raider.unit.cell(), world.home) > army::DEFEND;
    }
    let mut at_it = false;
    for unit in p.units() {
        let from = place(unit);
        if let Some(intruder) = intruder.filter(|_| cells(unit.cell(), world.home) <= army::DEFEND && !field.deadly(from)) {
            if unit.order_target() != Some(intruder) {
                game::order_attack_unit(unit, intruder);
            }
            continue;
        }
        // An enemy fighting unit that has the raider in its reach, and that the raiders there are a match for, is
        // fought first: a raider with an order to attack a building fires at nothing else.
        if let Some(foe) = field.guard(from, p.strength(from)).filter(|_| FIGHT) {
            if unit.order_target() != Some(foe) {
                game::order_attack_unit(unit, foe);
            }
            continue;
        }
        match p.target {
            Some(target) if field.clear(from, place(target.unit), p.strength(from)) => {
                at_it |= within(from, place(target.unit), unit.def().steady_range().max(NEAR));
                if unit.order_target() != Some(target.unit) && !game::order_attack_unit(unit, target.unit) {
                    retreat(unit, rally, field, p.strength(from));
                }
            }
            _ => retreat(unit, rally, field, p.strength(from)),
        }
    }
    p.at_it = at_it;
    trace(p, field, commander);
}

/// With `RAID_TRACE`, the raid's numbers in the debug words that the plan writes (`core play --report`):
/// - 0: raiders enlisted x 10000 + lost x 100 + alive;
/// - 1: targets left for danger x 1000000 + the target's number x 10 + what the party is doing (0 waiting to set
///   out, 1 with no target, 2 after an extractor, 3 after another target);
/// - 2: how near the nearest raider is to the enemy commander, in world units (at most 9999), + the raiders that
///   stand in danger x 10000;
/// - 3: extractors killed + other targets killed x 1000 + raiders lost away from the base x 1000000;
/// - 7: seconds the lost raiders lived, together, x 10000 + how near the nearest raider is to the target.
fn trace(p: &Party, field: &Field, commander: Option<[i32; 2]>) {
    if !TRACE {
        return;
    }
    let near = |to: Option<[i32; 2]>| to.and_then(|to| p.units().map(|u| far(place(u), to) as i32).min()).unwrap_or(-1);
    let doing = match p.target {
        _ if !p.out => 0,
        None => 1,
        Some(t) if t.extractor => 2,
        Some(_) => 3,
    };
    game::mark(0, (p.made * 10000 + p.lost * 100 + p.count() as u32) as i32);
    game::mark(1, (p.left * 1_000_000 + p.target.map_or(0, |t| t.unit.number()) * 10 + doing) as i32);
    let pressed = p.units().map(place).filter(|&at| field.danger(at, p.strength(at))).count() as i32;
    game::mark(2, near(commander).min(9999) + pressed * 10000);
    game::mark(3, (p.extractors + p.others * 1000 + p.lost_away * 1_000_000) as i32);
    game::mark(7, (p.lived / 30 * 10000) as i32 + near(p.target.map(|t| place(t.unit))).clamp(0, 9999));
}
