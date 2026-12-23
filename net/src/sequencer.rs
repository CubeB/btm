//! The host's sequencing (docs/multiplayer-implementation.md, section 4.1): for each tick one bundle, the commands of every player the host had
//! when it closed the tick, ordered by slot and then by each player's own order. A command that comes later goes into a later bundle.
use crate::msg::{Bundle, Command, MAX_BUNDLE_BYTES};
use std::collections::VecDeque;

/// The most commands of one slot in one bundle; the rest wait for the next tick.
pub const MAX_PER_SLOT: usize = 64;
/// The most commands of a guest that still go out before its `Leave`: the rest would keep its units in the match for seconds.
pub const MAX_BEFORE_LEAVE: usize = 512;
/// The wire form of the command that takes a player out of the match (the core's `Cmd::Leave`).
pub const LEAVE: [u8; 1] = [3];
/// The wire form of a player's request to pause or to go on (the core's `Cmd::Pause`). It is not put in a bundle: while the match is
/// paused no bundle is closed, so a bundle could never carry the request to go on. The host acts on it when it arrives (section 4.9).
pub const PAUSE: [u8; 1] = [1];

pub struct Sequencer {
    /// the tick of the next bundle
    next: u32,
    /// the host's own commands are held back this many ticks, so that it has no advantage over a guest
    delay: u32,
    host_slot: u8,
    held: VecDeque<(u32, Command)>,
    waiting: [VecDeque<Command>; 10],
    /// a slot that left: None while it plays, Some(false) until its `Leave` is in a bundle, Some(true) after
    left: [Option<bool>; 10],
}

impl Sequencer {
    /// The first bundle closed is that of tick `first_tick`.
    pub fn new(first_tick: u32, delay: u32, host_slot: u8) -> Sequencer {
        Sequencer { next: first_tick, delay, host_slot: host_slot.min(9), held: VecDeque::new(), waiting: Default::default(), left: [None; 10] }
    }
    pub fn next_tick(&self) -> u32 {
        self.next
    }
    /// A command of a guest, as it arrived. The slot is the link's, which the host set.
    pub fn push(&mut self, slot: u8, cmd: Command) {
        if slot < 10 && self.left[slot as usize].is_none() {
            if cmd == LEAVE {
                self.waiting[slot as usize].truncate(MAX_BEFORE_LEAVE);
            }
            self.waiting[slot as usize].push_back(cmd);
        }
    }
    /// A command of the host's own player.
    pub fn push_host(&mut self, cmd: Command) {
        self.held.push_back((self.next + self.delay, cmd));
    }
    /// The slot leaves the match: its `Leave` goes into the next bundle, after what it had already given (the first `MAX_BEFORE_LEAVE`), and
    /// nothing of it follows.
    pub fn leave(&mut self, slot: u8) {
        if slot < 10 && self.left[slot as usize].is_none() {
            self.waiting[slot as usize].truncate(MAX_BEFORE_LEAVE);
            self.left[slot as usize] = Some(false);
        }
    }
    pub fn has_left(&self, slot: u8) -> bool {
        slot < 10 && self.left[slot as usize].is_some()
    }
    /// How many commands of a slot wait for a bundle.
    pub fn waiting(&self, slot: u8) -> usize {
        self.waiting.get(slot as usize).map(|q| q.len()).unwrap_or(0)
    }

    /// Closes the next tick: its number and its bundle.
    pub fn close(&mut self) -> (u32, Bundle) {
        let tick = self.next;
        self.next += 1;
        while self.held.front().is_some_and(|(due, _)| *due <= tick) {
            let (_, c) = self.held.pop_front().unwrap();
            if self.left[self.host_slot as usize].is_none() {
                self.waiting[self.host_slot as usize].push_back(c);
            }
        }
        // the bundle must fit a datagram. The room is shared a command at a time in turn, so that a player who gives many commands
        // delays its own and not the others'; the bundle is then written in the order of slots
        let mut take = [0usize; 10];
        let mut bytes = 2;
        let mut full = [false; 10];
        loop {
            let mut any = false;
            for slot in 0..10usize {
                if full[slot] || take[slot] >= MAX_PER_SLOT {
                    continue;
                }
                match self.waiting[slot].get(take[slot]) {
                    Some(c) if bytes + 2 + c.len() <= MAX_BUNDLE_BYTES => {
                        bytes += 2 + c.len();
                        take[slot] += 1;
                        any = true;
                    }
                    _ => full[slot] = true,
                }
            }
            if !any {
                break;
            }
        }
        let mut out = Vec::new();
        for slot in 0..10u8 {
            let q = &mut self.waiting[slot as usize];
            for c in q.drain(..take[slot as usize]) {
                out.push((slot, c));
            }
            // the leave comes after everything the player gave, so it waits while a command of it is still queued
            if self.left[slot as usize] == Some(false) && q.is_empty() && bytes + 3 <= MAX_BUNDLE_BYTES {
                bytes += 3;
                out.push((slot, LEAVE.to_vec()));
                self.left[slot as usize] = Some(true);
            }
        }
        (tick, Bundle(out))
    }
}
