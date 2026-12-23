//! The sim event queue (docs/sim-events.md, "The queue"; specs/engine-core.md, section 5).
use crate::Call;


#[derive(Clone, Copy, Default)]
pub struct Rec {
    pub kind: u16,
    pub flags: u16,
    pub tick: u32,
    pub args: [u32; 6],
}

pub const CAP: u32 = 4096;

/// The queue of a block, as the module keeps it (`docs/sim-events.md`, "The queue"; `specs/engine.md`, section 3): the host reads the
/// records, drains them and empties the arena as section 19 of the ABI says.
pub struct View {
    pub queue: u32,
    pub arena: u32,
}

pub fn parse_rec(b: &[u8]) -> Rec {
    let u32at = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let mut args = [0u32; 6];
    for (i, a) in args.iter_mut().enumerate() {
        *a = u32at(8 + 4 * i);
    }
    Rec { kind: u16::from_le_bytes([b[0], b[1]]), flags: u16::from_le_bytes([b[2], b[3]]), tick: u32at(4), args }
}

fn rec_json(r: &Rec) -> String {
    format!(
        "[{},{},{},[{}]]",
        r.kind,
        r.flags,
        r.tick,
        r.args.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(",")
    )
}

fn num(s: &str) -> i64 {
    s.trim().parse::<i64>().unwrap_or(0)
}


use crate::engine::{self as eng, Group};

fn rec_at(rig: &mut crate::loader::Loader<Group>, q: u32, n: u32) -> Rec {
    let at = (q + 16 + (n % CAP) * 32) as usize;
    parse_rec(&eng::bytes(&mut rig.store)[at..at + 32])
}

pub fn run(calls: &[Call]) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(mut rig) = eng::group_rig(true, 0) else { return out };
    let base = rig.store.data().eng.block_base;
    let game = rig.store.data().eng.game;
    let q = base + eng::rd32(&mut rig.store, base + eng::HEAD_QUEUE);
    let arena = base + eng::rd32(&mut rig.store, base + eng::HEAD_ARENA);
    let scratch = 720896u32;
    for c in calls {
        let a = &c.args;
        let v: String = match c.name.as_str() {
            "mode" => {
                rig.store.data_mut().eng.test_mode = a.first().map(|s| s.as_str()) != Some("play");
                "null".into()
            }
            "tick" => {
                eng::wr32(&mut rig.store, game + 232007, num(&a[0]) as u32);
                "null".into()
            }
            "record" | "repeat" => {
                let (count, rest) = if c.name == "repeat" { (num(&a[0]), &a[1..]) } else { (1, &a[..]) };
                let kind = num(&rest[0]) as i32;
                let flags = num(&rest[1]) as i32;
                let args: Vec<u32> = rest[2..].iter().map(|s| num(s) as u32).collect();
                for (i, w) in args.iter().enumerate() {
                    eng::wr32(&mut rig.store, scratch + 4 * i as u32, *w);
                }
                let mut ok = true;
                for _ in 0..count {
                    if eng::call(&mut rig.store, "RecordSimEvent", &[kind, flags, scratch as i32, args.len() as i32]).is_err() {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    let (h, t, d) = (eng::rd32(&mut rig.store, q), eng::rd32(&mut rig.store, q + 4), eng::rd32(&mut rig.store, q + 8));
                    format!("[{},{},{}]", h, t, d)
                } else {
                    out.push(format!("{}\t\"full\"", c.name));
                    break;
                }
            }
            "counters" => {
                let w: Vec<u32> = (0..4).map(|i| eng::rd32(&mut rig.store, q + 4 * i)).collect();
                format!("[{},{},{},{}]", w[0], w[1], w[2], w[3])
            }
            "ring" => rec_json(&rec_at(&mut rig, q, num(&a[0]) as u32)),
            "pending" | "drain" => {
                let (h, t) = (eng::rd32(&mut rig.store, q), eng::rd32(&mut rig.store, q + 4));
                let mut recs = Vec::new();
                let mut i = h;
                while i != t {
                    recs.push(rec_at(&mut rig, q, i));
                    i = i.wrapping_add(1);
                }
                if c.name == "drain" {
                    // the host adds 1 to `head` for each record, and empties the arena once it has handed over the last
                    eng::wr32(&mut rig.store, q, t);
                    eng::wr32(&mut rig.store, arena, 0);
                    eng::wr32(&mut rig.store, arena + 4, 0);
                }
                format!("[{}]", recs.iter().map(rec_json).collect::<Vec<_>>().join(","))
            }
            _ => "null".into(),
        };
        out.push(format!("{}\t{}", c.name, v));
    }
    out
}
