//! What a player has seen of the enemy: a memory of the enemy units its own units have seen, or its radar has shown,
//! and the targets of the army taken from that memory in place of the game's records.
//!
//! It is behind a switch, `FOG`. Off, the army reads every enemy unit from the records as before, which is what the
//! game's own computer player does; on, it knows only what it has seen.

use crate::army::{self, World};
use crate::game::{self, Cell, Def, Player, Unit};
use crate::terrain;

/// The army takes its targets from what the player has seen.
pub const FOG: bool = crate::knob::knob!("FOG", 0) != 0.0;

/// How many enemy units are remembered, for all the players the mod plays for together.
const CONTACTS: usize = 1024;
/// A mobile unit counts as a threat, or a target, for this long after it was last seen, in ticks (30 seconds).
const FRESH: u32 = 900;
/// How many of the player's own units are looked through.
const EYES: usize = 512;
/// Unit numbers marked in a pass.
const MARKS: usize = 8192;

/// What a contact is known to be.
const MOBILE: u8 = 1;
const ARMED: u8 = 2;
const COMMANDER: u8 = 4;
const UNFINISHED: u8 = 8;
/// Shown by radar only: its type is not known.
const BLIP: u8 = 16;

/// The observer of an empty entry.
const NOBODY: u8 = 0xff;

/// One enemy unit as a player last saw it.
#[derive(Clone, Copy)]
struct Contact {
    number: u16,
    kind: u16,
    x: i16,
    y: i16,
    seen: u32,
    /// The player that saw it, and the player it belongs to.
    observer: u8,
    owner: u8,
    flags: u8,
    health: u8,
}

const EMPTY: Contact = Contact { number: 0, kind: 0, x: 0, y: 0, seen: 0, observer: NOBODY, owner: 0, flags: 0, health: 0 };

/// One of the player's own units as an eye: where it is, how far it sees and how far its radar reaches, in cells.
#[derive(Clone, Copy)]
struct Eye {
    x: i16,
    y: i16,
    sight: u16,
    radar: u16,
}

const BLIND: Eye = Eye { x: 0, y: 0, sight: 0, radar: 0 };

struct Store {
    contacts: [Contact; CONTACTS],
    eyes: [Eye; EYES],
    eye_count: usize,
    /// The units of the table kept for the player of this pass.
    known: [u32; MARKS / 32],
    /// Where each player started, as every player knows: where its commander stood when first looked at.
    starts: [Option<Cell>; 10],
    /// For each player the mod plays for, the starts its army has been to and found empty.
    looked: [u16; 10],
}

static mut STORE: Store = Store {
    contacts: [EMPTY; CONTACTS],
    eyes: [BLIND; EYES],
    eye_count: 0,
    known: [0; MARKS / 32],
    starts: [None; 10],
    looked: [0; 10],
};

fn store() -> &'static mut Store {
    // SAFETY: the module runs on one thread, and no call of it is made while another is running.
    unsafe { &mut *(&raw mut STORE) }
}

fn cells(world_units: i32) -> i32 {
    world_units >> 4
}

fn near2(a: Cell, b: Cell, r: i32) -> bool {
    let (dx, dy) = (a.x - b.x, a.y - b.y);
    dx * dx + dy * dy <= r * r
}

fn distance(a: Cell, b: Cell) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

fn enemies(slot: u32) -> impl Iterator<Item = u32> {
    let me = Player::of_slot(slot);
    (0..10).filter(move |&s| s != slot && !me.allied_with(s) && Player::of_slot(s).live())
}

impl Store {
    /// Whether a place is in the sight of one of the eyes, and whether it is on radar.
    fn sees(&self, at: Cell) -> (bool, bool) {
        let mut radar = false;
        for eye in &self.eyes[..self.eye_count] {
            let c = Cell { x: eye.x as i32, y: eye.y as i32 };
            if near2(c, at, eye.sight as i32) {
                return (true, true);
            }
            radar |= eye.radar != 0 && near2(c, at, eye.radar as i32);
        }
        (false, radar)
    }

    fn mark(&mut self, number: u32) {
        let n = number as usize % MARKS;
        self.known[n / 32] |= 1 << (n % 32);
    }

    fn marked(&self, number: u32) -> bool {
        let n = number as usize % MARKS;
        self.known[n / 32] & (1 << (n % 32)) != 0
    }

    /// Writes what is seen of a unit into an entry.
    fn see(entry: &mut Contact, unit: Unit, full: bool, now: u32) {
        let def = unit.def();
        let at = unit.cell();
        entry.x = at.x as i16;
        entry.y = at.y as i16;
        entry.seen = now;
        if full {
            entry.flags = (if def.mobile() { MOBILE } else { 0 })
                | (if def.armed() { ARMED } else { 0 })
                | (if def.is_commander() { COMMANDER } else { 0 })
                | (if unit.unfinished() { UNFINISHED } else { 0 });
            entry.health = unit.health_percent() as u8;
        } else if entry.flags & BLIP != 0 {
            // Radar shows that it moves, not what it is: a moving blip is taken as armed.
            entry.flags = BLIP | if def.mobile() { MOBILE | ARMED } else { 0 };
        }
    }

    /// Adds a unit first seen now; when the table is full, it takes the place of the contact seen longest ago.
    fn add(&mut self, observer: u32, unit: Unit, full: bool, now: u32) {
        let slot = match self.contacts.iter().position(|c| c.observer == NOBODY) {
            Some(i) => i,
            None => {
                let oldest = self.contacts.iter().enumerate().max_by_key(|(_, c)| now.wrapping_sub(c.seen));
                oldest.map_or(0, |(i, _)| i)
            }
        };
        let entry = &mut self.contacts[slot];
        *entry = Contact {
            number: unit.number() as u16,
            kind: unit.kind() as u16,
            observer: observer as u8,
            owner: unit.owner() as u8,
            flags: if full { 0 } else { BLIP },
            health: 100,
            ..EMPTY
        };
        Store::see(entry, unit, full, now);
    }
}

/// Looks again for a player: the units it sees now are added or brought up to date, and those it knows to be gone are
/// forgotten. A contact is forgotten when its unit is dead (its place in the unit table is empty or holds another), or
/// when the place it was last seen at is in sight and it is not there.
pub fn update(slot: u32, now: u32) {
    let s = store();
    let me = Player::of_slot(slot);
    s.eye_count = 0;
    for unit in me.units().filter(|u| !u.unfinished()) {
        if s.eye_count == EYES {
            break;
        }
        let def = unit.def();
        let at = unit.cell();
        let radar = if unit.switched_on() { cells(def.radar()) } else { 0 };
        s.eyes[s.eye_count] = Eye { x: at.x as i16, y: at.y as i16, sight: cells(def.sight()) as u16, radar: radar as u16 };
        s.eye_count += 1;
    }
    // The starts are known from the first look on, as a player knows them from the map.
    for other in enemies(slot) {
        if s.starts[other as usize].is_none() {
            s.starts[other as usize] = Player::of_slot(other).units().find(|u| u.def().is_commander()).map(Unit::cell);
        }
    }
    s.known = [0; MARKS / 32];
    for i in 0..CONTACTS {
        let c = s.contacts[i];
        if c.observer != slot as u8 {
            continue;
        }
        let unit = Unit::at_number(c.number as u32).filter(|u| u.kind() == c.kind as u32 && u.owner() == c.owner as u32);
        let Some(unit) = unit else {
            s.contacts[i] = EMPTY;
            continue;
        };
        let (seen, radar) = if unit.cloaked() { (false, false) } else { s.sees(unit.cell()) };
        if seen || radar {
            let mut entry = c;
            if seen {
                entry.flags &= !BLIP;
            }
            Store::see(&mut entry, unit, seen, now);
            s.contacts[i] = entry;
        } else if s.sees(Cell { x: c.x as i32, y: c.y as i32 }).0 {
            s.contacts[i] = EMPTY;
            continue;
        }
        s.mark(c.number as u32);
    }
    for other in enemies(slot) {
        for unit in Player::of_slot(other).units() {
            if s.marked(unit.number()) || unit.cloaked() {
                continue;
            }
            let (seen, radar) = s.sees(unit.cell());
            if seen || radar {
                s.add(slot, unit, seen, now);
            }
        }
    }
}

/// The nearest start of an enemy that the player's army has not found empty; when all have been, they are looked at
/// again.
fn scout_point(slot: u32, home: Cell) -> Option<Cell> {
    let s = store();
    let nearest = |s: &Store| {
        enemies(slot)
            .filter(|&o| s.looked[slot as usize] & (1 << o) == 0)
            .filter_map(|o| s.starts[o as usize])
            .min_by_key(|&c| distance(c, home))
    };
    nearest(s).or_else(|| {
        s.looked[slot as usize] = 0;
        nearest(s)
    })
}

/// What a remembered enemy unit is worth in a fight (`army::power`), with its health as last seen.
fn power(def: Def, health: u8) -> f32 {
    army::sqrt(def.max_health() as f32 * health as f32 / 100.0 * def.steady_firepower())
}

/// `army::look` from the memory: the enemy as the player has seen it. A target that moves is followed by the orders
/// given against it (an order names the unit, not a place), but is chosen by where it was last seen.
pub fn look(slot: u32, home: Cell, stuck: bool) -> World {
    let now = game::ticks();
    let s = store();
    let mut building: Option<(i32, Contact)> = None;
    let mut any: Option<(i32, Contact)> = None;
    let mut intruder: Option<(i32, Contact)> = None;
    let mut commander: Option<(i32, Contact)> = None;
    let fresh = |c: &Contact| c.flags & MOBILE == 0 || now.wrapping_sub(c.seen) <= FRESH;
    for c in s.contacts.iter().filter(|c| c.observer == slot as u8 && fresh(c)) {
        let d = distance(Cell { x: c.x as i32, y: c.y as i32 }, home);
        let nearer = |best: &Option<(i32, Contact)>| best.is_none_or(|(b, _)| d < b);
        if nearer(&any) {
            any = Some((d, *c));
        }
        if c.flags & MOBILE == 0 && nearer(&building) {
            building = Some((d, *c));
        }
        if c.flags & COMMANDER != 0 && nearer(&commander) {
            commander = Some((d, *c));
        }
        if d <= army::DEFEND && c.flags & (MOBILE | ARMED) == MOBILE | ARMED && c.flags & UNFINISHED == 0 && nearer(&intruder) {
            intruder = Some((d, *c));
        }
    }
    let unit = |best: Option<(i32, Contact)>| best.and_then(|(_, c)| Unit::at_number(c.number as u32));
    let place = |best: Option<(i32, Contact)>| best.map(|(_, c)| Cell { x: c.x as i32, y: c.y as i32 });
    let target_at = place(building.or(any));
    let commander_at = place(commander);
    let (mut guard_target, mut guard_commander) = (0.0, 0.0);
    for c in s.contacts.iter().filter(|c| c.observer == slot as u8 && fresh(c) && c.flags & ARMED != 0 && c.flags & UNFINISHED == 0) {
        let at = Cell { x: c.x as i32, y: c.y as i32 };
        let near = |of: Option<Cell>| of.is_some_and(|o| distance(o, at) <= army::GUARD);
        if near(target_at) || near(commander_at) {
            let p = if c.flags & BLIP != 0 { 0.0 } else { power(Def::of_kind(c.kind as u32), c.health) };
            guard_target += if near(target_at) { p } else { 0.0 };
            guard_commander += if near(commander_at) { p } else { 0.0 };
        }
    }
    let target = unit(building.or(any));
    // With nothing remembered, the army goes to look where the enemy started.
    let towards = target_at.or_else(|| scout_point(slot, home)).unwrap_or(home);
    World {
        home,
        front: army::front(home, towards),
        target,
        // Not worked out from what has been seen yet: an even chance.
        chance: 0.5,
        mine: 0.0,
        theirs: 0.0,
        intruder: unit(intruder),
        commander: unit(commander),
        split: stuck || !terrain::joined(home, towards),
        guard_target,
        guard_commander,
    }
}

/// With no enemy remembered, the player's fighting units look for one: once there are a few, those with nothing to do
/// go to the nearest enemy start, and the start is marked as looked at when one of them gets there and still nothing
/// is remembered. Until then they gather in front of the base.
pub fn scout(slot: u32, world: &World) {
    if !FOG || world.target.is_some() {
        return;
    }
    let me = Player::of_slot(slot);
    let Some(point) = scout_point(slot, world.home) else { return };
    let goes = |def: Def| if world.split { terrain::crosses(def) } else { !def.flies() };
    let army = || me.units().filter(|u| army::is_fighter(u.def()) && !u.unfinished() && goes(u.def()));
    if army().any(|u| distance(u.cell(), point) <= cells(u.def().sight()).max(4) / 2) {
        // Found empty: the start is passed over until the others have been looked at.
        for other in enemies(slot) {
            if store().starts[other as usize] == Some(point) {
                store().looked[slot as usize] |= 1 << other;
            }
        }
    }
    let out = army().count() as u32 >= army::WAVE_LEAST;
    for unit in army().filter(|u| u.free()) {
        if out {
            game::order_move(unit, army::world_pos(point));
        } else if distance(unit.cell(), world.front) > army::RALLY_NEAR {
            game::order_move(unit, army::world_pos(world.front));
        }
    }
}
