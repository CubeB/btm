//! The writer of `events.txt`, the digest of the sim event log (docs/events-log.md, "The digest").
//!
//! A port of tools/eventdigest.py. The kind names, the argument counts and the `Order:` pairs are in
//! `events_tables.txt` beside this file, made by tools/gen_events_tables.py from docs/sim-events.md and
//! interfaces/sim_events.csv. The runs lines (`<tick> <phase> <count> <hash>`) are written too.
//!
//! The lines come in the order of the calls (the python tool writes them in the order of the log): a tick's
//! records must be next to each other, ticks come in ascending order if the caller adds them so.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use std::sync::OnceLock;

const OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01B3;
const TABLES: &str = include_str!("events_tables.txt");
const CONTINUED: u16 = 0x8000;

/// One queue record (as `crate::events::Rec`).
#[derive(Clone, Copy, Default, Debug)]
pub struct Rec {
    pub tick: u32,
    pub kind: u16,
    pub flags: u16,
    pub args: [u32; 6],
}

struct Tables {
    names: HashMap<u16, (&'static str, usize, bool)>,
    partners: HashMap<u16, Vec<u16>>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut names = HashMap::new();
        let mut partners: HashMap<u16, Vec<u16>> = HashMap::new();
        for line in TABLES.lines() {
            let w: Vec<&str> = line.split(' ').collect();
            match w[0] {
                "kind" => {
                    names.insert(w[1].parse().unwrap(), (w[2], w[3].parse().unwrap(), w[4] == "1"));
                }
                "pair" => {
                    let (a, b): (u16, u16) = (w[1].parse().unwrap(), w[2].parse().unwrap());
                    partners.entry(a).or_default().push(b);
                    if a != b {
                        partners.entry(b).or_default().push(a);
                    }
                }
                _ => {}
            }
        }
        Tables { names, partners }
    })
}

/// HB of docs/trace-format.md, section 3, applied once to the bytes.
fn hb(data: &[u8]) -> u64 {
    let mut h = OFFSET_BASIS;
    let mut chunks = data.chunks_exact(8);
    for c in &mut chunks {
        h = (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(PRIME);
    }
    for &b in chunks.remainder() {
        h = (h ^ b as u64).wrapping_mul(PRIME);
    }
    h
}

struct TickRec {
    kind: Option<u16>,
    /// The line without the phase, with its line feed.
    raw: Vec<u8>,
}

struct Run {
    tick: u32,
    phase: String,
    count: usize,
    bytes: Vec<u8>,
}

pub struct Digest {
    lines: Vec<String>,
    run: Option<Run>,
    tick: Option<u32>,
    recs: Vec<TickRec>,
    /// what is added is dropped
    unread: bool,
}

impl Default for Digest {
    fn default() -> Digest {
        Digest::new()
    }
}

impl Digest {
    pub fn new() -> Digest {
        Digest { lines: Vec::new(), run: None, tick: None, recs: Vec::new(), unread: false }
    }

    /// A digest nobody reads, for a session that writes no `events.txt` (live.rs): it keeps nothing, and writes no line for an event.
    pub fn unread() -> Digest {
        Digest { unread: true, ..Digest::new() }
    }

    /// Adds the records of one drain, in queue order. `radar_bytes(arena offset, kind)` gives the snapshot of a
    /// radar record. A record with flag bit 15 continues the event before it (arguments 7 to 12).
    pub fn add(&mut self, recs: &[Rec], phase: &str, radar_bytes: &dyn Fn(u32, u16) -> Vec<u8>) {
        if self.unread {
            return;
        }
        let mut events: Vec<(u32, u16, u16, [u32; 12])> = Vec::new();
        for r in recs {
            if r.flags & CONTINUED != 0 {
                if let Some(e) = events.last_mut() {
                    e.3[6..].copy_from_slice(&r.args);
                }
                continue;
            }
            let mut a = [0u32; 12];
            a[..6].copy_from_slice(&r.args);
            events.push((r.tick, r.kind, r.flags, a));
        }
        let t = tables();
        for (tick, kind, flags, args) in events {
            let mut line = String::new();
            match t.names.get(&kind) {
                Some(&(name, n, radar)) => {
                    let _ = write!(line, "{tick} {phase} {name} 0x{:x}", flags & !CONTINUED);
                    if radar {
                        line.push(' ');
                        for b in radar_bytes(args[0], kind) {
                            let _ = write!(line, "{b:02x}");
                        }
                    } else {
                        for a in &args[..n] {
                            let _ = write!(line, " {a}");
                        }
                    }
                }
                None => {
                    // Not in the table (the python tool refuses the log): the number as the kind name, all six
                    // arguments of the first record.
                    let _ = write!(line, "{tick} {phase} kind{kind} 0x{:x}", flags & !CONTINUED);
                    for a in &args[..6] {
                        let _ = write!(line, " {a}");
                    }
                }
            }
            self.push(tick, phase, Some(kind), line);
        }
    }

    /// The drain's queue count of dropped events has risen: writes `<tick> <phase> dropped <total>`.
    pub fn add_dropped(&mut self, tick: u32, phase: &str, total: u32) {
        if self.unread {
            return;
        }
        self.push(tick, phase, None, format!("{tick} {phase} dropped {total}"));
    }

    fn push(&mut self, tick: u32, phase: &str, kind: Option<u16>, line: String) {
        if self.tick.is_some() && self.tick != Some(tick) {
            self.flush_run();
            self.flush_tick();
        }
        self.tick = Some(tick);
        if self.run.as_ref().is_some_and(|r| r.phase != phase) {
            self.flush_run();
        }
        let run = self.run.get_or_insert_with(|| Run { tick, phase: phase.to_string(), count: 0, bytes: Vec::new() });
        run.count += 1;
        run.bytes.extend_from_slice(line.as_bytes());
        run.bytes.push(b'\n');
        // The record without its phase word: the line minus the second word.
        let mut words = line.splitn(3, ' ');
        let (t, _, rest) = (words.next().unwrap(), words.next(), words.next().unwrap());
        let mut raw = format!("{t} {rest}").into_bytes();
        raw.push(b'\n');
        self.recs.push(TickRec { kind, raw });
    }

    fn flush_run(&mut self) {
        if let Some(r) = self.run.take() {
            self.lines.push(format!("{} {} {} {:016x}", r.tick, r.phase, r.count, hb(&r.bytes)));
        }
    }

    fn flush_tick(&mut self) {
        let Some(tick) = self.tick.take() else { return };
        let recs = std::mem::take(&mut self.recs);
        let t = tables();
        let present: BTreeSet<u16> = recs.iter().filter_map(|r| r.kind).collect();
        let mut pairs: BTreeSet<(u16, u16)> = BTreeSet::new();
        for &a in &present {
            for &b in t.partners.get(&a).map(|v| v.as_slice()).unwrap_or(&[]) {
                pairs.insert((a.min(b), a.max(b)));
            }
        }
        let mut packed = Vec::new();
        for (a, b) in pairs {
            let mut proj = Vec::new();
            for r in &recs {
                if r.kind == Some(a) || r.kind == Some(b) {
                    proj.extend_from_slice(&r.raw);
                }
            }
            packed.extend_from_slice(&a.to_le_bytes());
            packed.extend_from_slice(&b.to_le_bytes());
            packed.extend_from_slice(&hb(&proj).to_le_bytes());
        }
        let mut raws: Vec<&Vec<u8>> = recs.iter().map(|r| &r.raw).collect();
        raws.sort();
        let sorted: Vec<u8> = raws.into_iter().flatten().copied().collect();
        self.lines.push(format!("{tick} tick {} {:016x} {:016x}", recs.len(), hb(&packed), hb(&sorted)));
    }

    /// The text of events.txt (the open tick is closed in the copy, so it can be called at any time).
    pub fn text(&self) -> String {
        let mut d = Digest { lines: self.lines.clone(), run: None, tick: self.tick, recs: Vec::new(), unread: self.unread };
        if let Some(r) = &self.run {
            d.run = Some(Run { tick: r.tick, phase: r.phase.clone(), count: r.count, bytes: r.bytes.clone() });
        }
        d.recs = self.recs.iter().map(|r| TickRec { kind: r.kind, raw: r.raw.clone() }).collect();
        d.flush_run();
        d.flush_tick();
        let mut out = String::from("bt-event-digest 2\nlog bt-events 1\n");
        for l in &d.lines {
            out.push_str(l);
            out.push('\n');
        }
        out
    }
}
