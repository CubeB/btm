//! The air arm of a player, and its answer to an enemy's.
//!
//! **Bombers** (`AIR`). On a map where the ground units reach the enemy, a player that has its first factory and some
//! fighting units builds an aircraft plant as its second factory, and the plant makes bombers and nothing else. The
//! bombers are no part of the wave: they are sent at what the enemy's economy stands on (its extractors, its energy
//! buildings, its constructors) wherever no anti-air weapon reaches, and at the enemy commander with the bombers the
//! others have no need of. A commander's D-gun cannot hit them, and only weapons that follow their target hit them
//! often: an anti-air tower of the first tier takes a third of a bomber's health a hit.
//!
//! **Anti-air** (`AA`). When the enemy has aircraft that can attack, the factories make anti-air units in proportion
//! to them, the constructors put an anti-air tower by the base and by the extractors away from it, the anti-air
//! units stay at home, and the commander goes home while an aircraft is near it.
//!
//! A bomber is an aircraft whose first weapon is dropped from above, and an anti-air weapon one that tracks its target
//! or fires at aircraft only (`Def::bomb`, `Def::anti_air`): the types are told apart by their definitions, as
//! everywhere. The enemy's units are read from the game's records, as focus fire and the D-gun read them.
//!
//! Both are off unless built with their knob, and with both off nothing here does anything.

use crate::army::{self, World};
use crate::game::{self, Cell, Def, Player, Unit};
use crate::knob::knob;
use crate::plan;

/// The bombers a player keeps, made again as they are lost (0: no air arm).
pub const AIR: u32 = knob!("AIR", 3) as u32;
/// The fighting units on the ground a player has had at once before its aircraft plant is wanted. A plant costs
/// eight of them: with none first the economy stops for it, and after six the bombers come too late for the match.
const AIR_AFTER: u32 = knob!("AIR_AFTER", 3) as u32;
/// The bombers that are sent out together: with fewer, those at home wait for the next. A plant makes a bomber in two
/// minutes, so that waiting for more than one costs most of the bombing of a match.
const AIR_LEAST: u32 = knob!("AIR_LEAST", 1) as u32;
/// The anti-air units a player makes for each armed aircraft the enemy has had at once (0: no anti-air), to
/// `AA_MOST` of them; and the anti-air towers it builds, to `AA_TOWERS`, `AA_HOME` of them by the base.
pub const AA: f32 = knob!("AA", 1);
const AA_MOST: u32 = knob!("AA_MOST", 6) as u32;
const AA_TOWERS: u32 = knob!("AA_TOWERS", 6) as u32;
const AA_HOME: u32 = knob!("AA_HOME", 2) as u32;

/// The cells added to the reach of an enemy's anti-air weapon: a bomber does not fly straight to its target.
const CLEAR: i32 = 8;
/// A bomber begins its run this many cells from its target, and goes back as far when its bombs are away. Nearer than
/// 30 cells (480 world units) the game's air strike first flies on far past the target to turn (`specs/orders.md`,
/// `AirStrike` state 1).
const RUN: i32 = 40;
/// A bomber no nearer its target than `RUN_LEAST` cells and no farther than `RUN_NEAR` begins its run from where it is.
const RUN_LEAST: i32 = 32;
const RUN_NEAR: i32 = 64;
/// The states of the game's air strike in which a bomber flies its last leg to the target, and begins to drop.
const STRIKE_LEG: u32 = 4;
const STRIKE_DROP: u32 = 5;
/// A bomber this near its target after its last leg has dropped what can hit it: a bomb falls for two seconds and
/// some 30 cells on.
const DROPPED: i32 = 8;
/// The kind of the order a bomber is given for an attack (`AirStrike`).
const ORDER_STRIKE: u32 = 2;
/// The kind of the order an aircraft has to fly to a place (`VTOL_Move`). A bomber within `ARRIVING` cells of the
/// place has nothing to do: left to arrive, it would land there, among the enemy.
const ORDER_FLY: u32 = 55;
const ARRIVING: i32 = 4;
/// A tower guards what stands within this many cells of it: half the reach of the first tier's (700 world units).
const COVER: i32 = 22;
/// A bomber with nothing to do, or an anti-air unit, farther than this many cells from its place is sent there.
const AWAY: i32 = 10;
/// The bombs of one run that are taken to hit a building, for how many bombers a target needs: one or two do.
const BOMBS_HIT: u32 = 2;
/// What a target is worth to the enemy, against the bombers it needs and the way to it: an extractor pays for itself
/// in a minute, a constructor is what rebuilds the rest, and an energy building is the dearest of them to kill.
const WORTH_EXTRACTOR: f32 = 3.0;
const WORTH_CONSTRUCTOR: f32 = 6.0;
const WORTH_ENERGY: f32 = 3.0;
/// The enemy commander, which takes every bomber there is: at full health it is worth less than any of the others
/// for the bombers it takes, so it is what the bombers go for that the others have no need of, and the more the less
/// health it has left (twice at half, to four times).
const WORTH_COMMANDER: f32 = 8.0;
const COMMANDER_NEED: u32 = 8;
/// The cells added to the way to a target: two targets near a bomber count alike.
const WAY: i32 = 24;
/// A building that is there for its energy gives at least this much (as the plan's `ENERGY_WORTH`).
const ENERGY_WORTH: f32 = 10.0;

/// What the air arm keeps for a player from pass to pass.
#[derive(Clone, Copy)]
pub struct Memory {
    /// The player has had its first factory and the fighting units of `AIR_AFTER`: from then on it wants a plant.
    ready: bool,
    /// The most armed aircraft the enemy has had at once, finished or not: one in its plant will fly.
    most: u32,
    /// The bombers that have come to the last leg of their run, by their place in the unit table; 0 is none.
    run: [u32; BOMBERS],
}

pub const NO_MEMORY: Memory = Memory { ready: false, most: 0, run: [0; BOMBERS] };

impl Memory {
    fn on_run(&self, unit: Unit) -> bool {
        self.run.contains(&unit.number())
    }

    fn set_run(&mut self, unit: Unit, on: bool) {
        let number = unit.number();
        let held = self.run.iter().position(|&n| n == number);
        match (held, on) {
            (Some(i), false) => self.run[i] = 0,
            (None, true) => {
                if let Some(i) = self.run.iter().position(|&n| n == 0) {
                    self.run[i] = number;
                }
            }
            _ => {}
        }
    }
}

/// What `look` found, for the plan's questions in the pass in hand.
#[derive(Clone, Copy)]
struct Seen {
    plant_wanted: bool,
    /// A plant stands idle for want of the energy to begin a bomber with.
    energy_wanted: bool,
    /// The player's bombers and anti-air units, finished or not.
    bombers: u32,
    guns: u32,
    guns_wanted: u32,
    /// The most armed aircraft the enemy has had at once (`Memory::most`).
    most: u32,
}

static mut SEEN: Seen = Seen { plant_wanted: false, energy_wanted: false, bombers: 0, guns: 0, guns_wanted: 0, most: 0 };

fn seen() -> &'static mut Seen {
    // SAFETY: the module runs on one thread, and no two of these references are held at once.
    unsafe { &mut *(&raw mut SEEN) }
}

fn distance(a: Cell, b: Cell) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

/// The units of the players a player is at war with.
fn enemies(slot: u32) -> impl Iterator<Item = Unit> {
    let me = Player::of_slot(slot);
    (0..10).filter(move |&s| s != slot && !me.allied_with(s)).map(Player::of_slot).filter(|p| p.live()).flat_map(Player::units)
}

/// A bomber: an aircraft whose first weapon is dropped from above.
fn is_bomber(def: Def) -> bool {
    def.mobile() && def.flies() && !def.is_builder() && def.bomb().is_some()
}

/// A factory that makes bombers.
fn is_plant(def: Def) -> bool {
    !def.mobile() && def.builds().any(|kind| is_bomber(Def::of_kind(kind)))
}

/// An anti-air unit: a unit on the ground whose first weapon is one against aircraft.
fn is_gun(def: Def) -> bool {
    def.mobile() && !def.flies() && !def.is_builder() && !def.is_commander() && def.anti_air().is_some_and(|(slot, _, _)| slot == 0)
}

/// An anti-air tower, built on land.
fn is_tower(def: Def) -> bool {
    !def.mobile() && !def.is_builder() && !def.needs_water() && def.anti_air().is_some()
}

/// What an anti-air weapon does for the metal of what carries it.
fn gun_worth(def: Def) -> f32 {
    def.anti_air().map_or(0.0, |(_, _, power)| power) / def.metal_cost().max(1.0)
}

/// The best of the types a builder builds that pass a test, by a rating.
fn best_of(builder: Def, test: impl Fn(Def) -> bool, rating: impl Fn(Def) -> f32) -> Option<u32> {
    let mut pick: Option<(u32, f32)> = None;
    for kind in builder.builds() {
        let def = Def::of_kind(kind);
        if test(def) {
            let r = rating(def);
            if pick.is_none_or(|(_, best)| r > best) {
                pick = Some((kind, r));
            }
        }
    }
    pick.map(|(kind, _)| kind)
}

/// Looks at what the player and its enemy have in the air, before the plan's pass.
pub fn look(slot: u32, memory: &mut Memory, world: &World) {
    if AIR == 0 && AA == 0.0 {
        return;
    }
    let (mut bombers, mut guns, mut fighters, mut factories, mut plants) = (0, 0, 0, 0, 0);
    let mut waiting = false;
    let me = Player::of_slot(slot);
    for unit in me.units() {
        let def = unit.def();
        if is_bomber(def) {
            bombers += 1;
        } else if is_gun(def) {
            guns += 1;
        } else if army::is_fighter(def) {
            fighters += (!def.flies() && !unit.unfinished()) as u32;
        } else if !def.mobile() && def.is_builder() {
            factories += 1;
            if is_plant(def) {
                plants += 1;
                waiting |= !unit.unfinished() && unit.idle();
            }
        }
    }
    memory.ready |= factories > 0 && fighters >= AIR_AFTER;
    let flying = enemies(slot).filter(|u| u.def().flies() && u.def().armed()).count() as u32;
    memory.most = memory.most.max(flying);
    // One for each so many, rounded up.
    let wanted = AA * memory.most as f32;
    let guns_wanted = (wanted as u32 + (wanted > (wanted as u32) as f32) as u32).min(AA_MOST);
    let air = AIR > 0 && !world.split;
    *seen() = Seen {
        plant_wanted: air && memory.ready && plants == 0,
        energy_wanted: air && waiting && bombers < AIR && short_of_energy(me),
        bombers,
        guns,
        guns_wanted,
        most: memory.most,
    };
}

/// Whether a player has too little energy stored to begin a bomber.
fn short_of_energy(player: Player) -> bool {
    player.energy() < BOMBER_ENERGY * player.energy_capacity()
}

/// Whether the builders are to build energy first: a plant is waiting for it.
pub fn energy_wanted() -> bool {
    AIR > 0 && seen().energy_wanted
}

/// Whether the player's next factory is to be an aircraft plant.
pub fn plant_wanted() -> bool {
    AIR > 0 && seen().plant_wanted
}

/// The rating of a factory while an aircraft plant is wanted: a plant that makes bombers before every other, the
/// cheaper the better.
pub fn rate_plant(def: Def) -> Option<f32> {
    (plant_wanted() && is_plant(def)).then(|| 2_000_000.0 - def.metal_cost())
}

/// A bomber is begun with the energy store at least this full: a bomber takes six times the energy of a ground unit
/// of its metal, and one begun with none stored stops the other factory too.
const BOMBER_ENERGY: f32 = 0.25;

/// What an idle factory makes for the air arm or against the enemy's, if this is for it to say: a plant makes bombers
/// to the number kept and then nothing; any other factory makes an anti-air unit while the player is short of them.
/// A plant does not wait for metal to spare as other factories do: a bomber takes a fifth of the metal a second that
/// a ground unit does, and behind the ground units it would never be begun.
pub fn produce(factory: Unit, player: Player, world: &World) -> Option<Option<u32>> {
    if AIR == 0 && AA == 0.0 {
        return None;
    }
    let seen = seen();
    let def = factory.def();
    if AIR > 0 && !world.split && is_plant(def) {
        if seen.bombers >= AIR || short_of_energy(player) {
            return Some(None);
        }
        seen.bombers += 1;
        // The bomber whose bombs do most for its metal.
        return Some(best_of(def, is_bomber, |d| d.firepower() / d.metal_cost().max(1.0)));
    }
    if AA > 0.0 && seen.guns < seen.guns_wanted {
        if let Some(kind) = best_of(def, is_gun, gun_worth) {
            seen.guns += 1;
            return Some(Some(kind));
        }
    }
    None
}

/// Whether a fighting unit is the air arm's to order, and not the army's: a bomber, or an anti-air unit.
pub fn keeps(def: Def, world: &World) -> bool {
    (AIR > 0 && !world.split && is_bomber(def)) || (AA > 0.0 && is_gun(def))
}

/// An enemy aircraft that can attack, this near the commander in cells, sends it home (`AA`): a bomber begins its
/// run from as far.
const RAID: i32 = 40;

/// Whether the commander is to go home from the enemy's aircraft: at home stand the towers and the anti-air units,
/// and away from them a few bombers wear it down run by run, with nothing it has that can hit them.
pub fn raided(commander: Unit) -> bool {
    AA > 0.0 && seen().most > 0 && enemies(commander.owner()).any(|u| u.def().flies() && u.def().armed() && !u.unfinished() && distance(u.cell(), commander.cell()) <= RAID)
}

/// The most places with an anti-air tower that are looked at.
const TOWERS: usize = 32;

/// An anti-air tower for a builder to build, and the place to build it around: by the base first, then by the
/// extractor nearest the builder that has none within `COVER`. None while the enemy has had no aircraft that can
/// attack, when the builder has no such tower to build, and when the player has the towers of `AA_TOWERS`.
pub fn tower(builder: Unit, world: &World) -> Option<(u32, Cell)> {
    if AA == 0.0 || seen().most == 0 {
        return None;
    }
    let kind = best_of(builder.def(), is_tower, gun_worth)?;
    let me = Player::of_slot(builder.owner());
    // Where the towers stand, and where a builder is on its way to build one.
    let mut have = [Cell { x: 0, y: 0 }; TOWERS];
    let mut count = 0;
    for unit in me.units() {
        let def = unit.def();
        let at = if is_tower(def) {
            unit.cell()
        } else if let Some(order) = unit.order().filter(|o| def.mobile() && o.kind() == game::ORDER_BUILD && is_tower(Def::of_kind(o.build_kind()))) {
            order.cell()
        } else {
            continue;
        };
        if count < TOWERS {
            have[count] = at;
            count += 1;
        }
    }
    if count as u32 >= AA_TOWERS {
        return None;
    }
    let near = |at: Cell| have[..count].iter().filter(|c| distance(**c, at) <= COVER).count() as u32;
    if near(world.home) < AA_HOME {
        return Some((kind, world.home));
    }
    let bare = me.units().filter(|u| u.def().extracts_metal() && near(u.cell()) == 0);
    bare.min_by_key(|u| distance(u.cell(), builder.cell())).map(|u| (kind, u.cell()))
}

const BOMBERS: usize = 32;
const TARGETS: usize = 96;
const GUNS: usize = 64;

/// A unit of the enemy that the bombers may be sent at.
#[derive(Clone, Copy)]
struct Target {
    unit: Unit,
    worth: f32,
    /// The bombers it takes, and those that are on it.
    need: u32,
    sent: u32,
}

/// What an enemy unit is worth to the bombers, if it is one of their targets.
fn target_worth(unit: Unit) -> Option<f32> {
    let def = unit.def();
    if def.is_commander() {
        Some(WORTH_COMMANDER * 100.0 / unit.health_percent().clamp(25, 100) as f32)
    } else if def.extracts_metal() {
        Some(WORTH_EXTRACTOR)
    } else if plan::is_constructor(def) {
        Some(WORTH_CONSTRUCTOR)
    } else if !def.mobile() && !def.is_builder() && !def.makes_metal() && def.energy_out() >= ENERGY_WORTH {
        Some(WORTH_ENERGY)
    } else {
        None
    }
}

/// Whether the straight way from `a` to `b` comes within `reach` cells of `p`.
fn passes(a: Cell, b: Cell, p: Cell, reach: i32) -> bool {
    let (dx, dy) = ((b.x - a.x) as f32, (b.y - a.y) as f32);
    let (px, py) = ((p.x - a.x) as f32, (p.y - a.y) as f32);
    let length = dx * dx + dy * dy;
    // The share of the way at which it is nearest, kept between the way's two ends.
    let share = if length > 0.0 { ((px * dx + py * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    let (nx, ny) = (px - share * dx, py - share * dy);
    nx * nx + ny * ny <= (reach * reach) as f32
}

/// How far two cells are apart in a straight line, in cells.
fn span(a: Cell, b: Cell) -> i32 {
    army::sqrt(((a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y)) as f32) as i32
}

/// The place `far` cells from `of` on the side of `towards`, on the map.
fn beside(of: Cell, towards: Cell, far: i32) -> Cell {
    let (dx, dy) = ((towards.x - of.x) as f32, (towards.y - of.y) as f32);
    let length = army::sqrt(dx * dx + dy * dy).max(1.0);
    let size = game::map_size();
    Cell { x: (of.x + (dx * far as f32 / length) as i32).clamp(0, size.x - 1), y: (of.y + (dy * far as f32 / length) as i32).clamp(0, size.y - 1) }
}

/// Sends the bombers.
///
/// A bomber is ordered to attack its target itself: for an aircraft whose weapon is dropped the game makes that an air
/// strike. Left to itself the strike flies run after run until the target is dead, with no way home to load bombs
/// between them, but each run goes on 90 cells past the target and comes back from another side, over whatever
/// stands there. So a run is begun from a place `RUN` cells short of the target, on the bomber's side of it, and when
/// the bombs are away the bomber is sent as far on, or back, and ordered again from there: its way is then the
/// straight way to the target and from it, which is what is looked at for anti-air weapons.
///
/// A target is one that no anti-air weapon reaches, by a way that none reaches. With fewer than `AIR_LEAST` bombers
/// they wait at home. A bomber that has nothing to do is given a target by the game itself, the nearest enemy; that
/// one is not kept.
fn bombers(slot: u32, memory: &mut Memory, world: &World) {
    let me = Player::of_slot(slot);
    let mut flight = [None; BOMBERS];
    let mut count = 0;
    for unit in me.units().filter(|u| is_bomber(u.def()) && !u.unfinished()) {
        if count < BOMBERS {
            flight[count] = Some(unit);
            count += 1;
        }
    }
    // A bomber that is gone is on no run.
    for kept in &mut memory.run {
        if !flight[..count].iter().flatten().any(|u: &Unit| u.number() == *kept) {
            *kept = 0;
        }
    }
    if count == 0 {
        return;
    }
    let bomb = flight[0].and_then(|u: Unit| u.def().bomb()).unwrap_or(1).max(1);
    // The enemy's anti-air weapons on the ground, each with its reach in cells.
    let mut guns = [(Cell { x: 0, y: 0 }, 0); GUNS];
    let mut gun_count = 0;
    for unit in enemies(slot).filter(|u| !u.unfinished() && !u.def().flies()) {
        if let Some((_, reach, _)) = unit.def().anti_air() {
            if gun_count < GUNS {
                guns[gun_count] = (unit.cell(), reach / 16 + CLEAR);
                gun_count += 1;
            }
        }
    }
    let guns = &guns[..gun_count];
    let reached = |at: Cell| guns.iter().any(|&(gun, reach)| distance(gun, at) <= reach);
    let open = |from: Cell, to: Cell| !guns.iter().any(|&(gun, reach)| passes(from, to, gun, reach));
    // The targets no anti-air weapon reaches.
    let mut targets = [None; TARGETS];
    let mut target_count = 0;
    for unit in enemies(slot).filter(|u| !reached(u.cell())) {
        if let Some(worth) = target_worth(unit) {
            if target_count < TARGETS {
                let need = if unit.def().is_commander() { COMMANDER_NEED } else { unit.health().div_ceil(BOMBS_HIT * bomb).max(1) };
                targets[target_count] = Some(Target { unit, worth, need, sent: 0 });
                target_count += 1;
            }
        }
    }
    let targets = &mut targets[..target_count];
    // The unit a bomber is on: only an attack names one (an order to go to a place keeps other things there).
    let aim_of = |bomber: Unit| bomber.order().filter(|o| o.kind() == ORDER_STRIKE).and_then(|o| o.target());
    for &bomber in flight[..count].iter().flatten() {
        if let Some(target) = aim_of(bomber).and_then(|aim| targets.iter_mut().flatten().find(|x| x.unit == aim)) {
            target.sent += 1;
        }
    }
    let home = army::world_pos(world.home);
    for &bomber in flight[..count].iter().flatten() {
        let at = bomber.cell();
        let order = bomber.order();
        let aim = aim_of(bomber);
        if let Some(aim) = aim.filter(|aim| targets.iter().flatten().any(|x| x.unit == *aim)) {
            // On a run: when the bombs are away (near the target after the last leg), or the run went wide, back to
            // where the next begins.
            let leg = order.map_or(0, |o| o.state());
            if leg == STRIKE_LEG {
                memory.set_run(bomber, true);
            }
            let far = distance(at, aim.cell());
            if memory.on_run(bomber) && leg != STRIKE_LEG && leg != STRIKE_DROP && (far <= DROPPED || far > RUN) {
                memory.set_run(bomber, false);
                // Straight on past the target where that way is open: the next run comes back over it, with one turn
                // the fewer. Else towards the base, and where that is not open either, away from the nearest weapon.
                let aim = aim.cell();
                let mut back = beside(aim, Cell { x: 2 * aim.x - at.x, y: 2 * aim.y - at.y }, RUN);
                if far > DROPPED || at == aim || !open(aim, back) {
                    back = beside(aim, world.home, RUN);
                    if !open(aim, back) {
                        if let Some(&(gun, _)) = guns.iter().min_by_key(|&&(gun, _)| distance(gun, aim)) {
                            back = beside(aim, Cell { x: 2 * aim.x - gun.x, y: 2 * aim.y - gun.y }, RUN);
                        }
                    }
                }
                game::order_move(bomber, army::world_pos(back));
            }
            continue;
        }
        // One on its way to a place is left to it until it is there. Any other has nothing to do: it has no order, or
        // one to land where it is, or one of the game's own to look for an enemy, or to attack one it has found.
        if order.is_some_and(|o| o.kind() == ORDER_FLY && distance(at, o.cell()) > ARRIVING) {
            continue;
        }
        // Where this bomber's run at a target begins: where it is, when that is neither too near for a run nor far,
        // and else the place `RUN` cells from the target on its side. None where an anti-air weapon reaches the way.
        let start = |aim: Cell| {
            if (RUN_LEAST..=RUN_NEAR).contains(&span(at, aim)) {
                return open(at, aim).then_some(at);
            }
            let from = beside(aim, at, RUN);
            (open(at, from) && open(from, aim)).then_some(from)
        };
        // The best target for the way to it that has not its bombers yet, or with every one of them taken the best of all.
        let score = |x: &Target| x.worth / (x.need as f32 * (distance(x.unit.cell(), at) + WAY) as f32);
        let mut best: Option<(f32, usize)> = None;
        if count as u32 >= AIR_LEAST {
            for full in [false, true] {
                for (i, x) in targets.iter().enumerate() {
                    let Some(x) = x else { continue };
                    if (full || x.sent < x.need) && best.is_none_or(|(s, _)| score(x) > s) && start(x.unit.cell()).is_some() {
                        best = Some((score(x), i));
                    }
                }
                if best.is_some() {
                    break;
                }
            }
        }
        if let Some(target) = best.and_then(|(_, i)| targets[i].as_mut()) {
            let aim = target.unit;
            target.sent += 1;
            match start(aim.cell()) {
                Some(from) if from != at => {
                    game::order_move(bomber, army::world_pos(from));
                    continue;
                }
                _ => {
                    memory.set_run(bomber, false);
                    if game::order_attack_unit(bomber, aim) {
                        continue;
                    }
                }
            }
        }
        // With nothing to attack it goes home.
        if distance(at, world.home) > AWAY {
            game::order_move(bomber, home);
        }
    }
}

/// Keeps the anti-air units at home: between the middle of the base and its front, where the enemy's aircraft come in.
fn guns(slot: u32, world: &World) {
    let stand = Cell { x: (world.home.x + world.front.x) / 2, y: (world.home.y + world.front.y) / 2 };
    for unit in Player::of_slot(slot).units().filter(|u| is_gun(u.def()) && !u.unfinished() && u.free()) {
        if distance(unit.cell(), stand) > AWAY {
            game::order_move(unit, army::world_pos(stand));
        }
    }
}

/// One pass of the air arm for a player, after the army's.
pub fn pass(slot: u32, memory: &mut Memory, world: &World) {
    if AIR > 0 && !world.split {
        bombers(slot, memory, world);
    }
    if AA > 0.0 {
        guns(slot, world);
    }
}
