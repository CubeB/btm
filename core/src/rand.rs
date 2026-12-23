//! The `rand` group: the random streams of the game logic and the generator of `RandomInt`, as the engine module answers them
//! (`specs/engine.md`, sections 4.1, 4.2 and 5), through the host of `engine.rs`.
use crate::engine::{self as eng, Group};
use crate::loader::Loader;
use crate::Call;

fn num(s: &str) -> i64 {
    s.trim().parse::<i64>().unwrap_or(0)
}

fn head(which: i64) -> u32 {
    if which == 1 {
        eng::HEAD_LOAD
    } else {
        eng::HEAD_MAIN
    }
}

fn stream_of(a: &[String]) -> i64 {
    if a.first().map(|s| s.as_str()) == Some("load") {
        1
    } else {
        0
    }
}

struct Rig {
    l: Loader<Group>,
    base: u32,
}

impl Rig {
    fn word(&mut self, which: i64) -> u32 {
        eng::rd32(&mut self.l.store, self.base + head(which))
    }
    fn seed(&mut self) -> u32 {
        let at = eng::seed_addr(&mut self.l.store);
        eng::rd32(&mut self.l.store, at)
    }
    /// One `GameRand` draw: the value and the stream's word afterwards.
    fn draw(&mut self, which: i64) -> (u32, u32) {
        let v = eng::call(&mut self.l.store, "GameRand", &[which as i32]).unwrap_or(0) as u32;
        (v, self.word(which))
    }
}

pub fn run(calls: &[Call]) -> Vec<String> {
    let mut out = Vec::new();
    let l = match eng::group_rig(true, 0) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("the engine module did not load: {e}");
            return out;
        }
    };
    let base = l.store.data().eng.block_base;
    let mut rig = Rig { l, base };
    for c in calls {
        let a = &c.args;
        let v = match c.name.as_str() {
            "srand" => {
                let which = stream_of(a);
                eng::wr32(&mut rig.l.store, base + head(which), num(&a[1]) as u32);
                format!("{}", rig.word(which))
            }
            "rand" => {
                let (v, w) = rig.draw(stream_of(a));
                format!("[{},{}]", v, w)
            }
            "shuffle" => {
                // the draw of a shuffle: one `GameRand` draw, widened 15 bits at a time while the range is above the draw's reach
                let (draw, w) = rig.draw(stream_of(a));
                let d = num(&a[1]) as u32;
                let (mut r, mut m) = (draw, 0x7fffu32);
                while m < d && m != 0xffff_ffff {
                    m = (m << 15) | 0x7fff;
                    r = (r << 15) | 0x7fff;
                }
                format!("[{},{}]", if d == 0 { 0 } else { r % d }, w)
            }
            "seed" => {
                let s = num(&a[0]) as u32;
                let at = eng::seed_addr(&mut rig.l.store);
                eng::wr32(&mut rig.l.store, at, (s ^ 0x66e2_9572) | 1);
                format!("{}", rig.seed())
            }
            "int" => {
                let v = eng::call(&mut rig.l.store, "RandomInt", &[num(&a[0]) as i32]).unwrap_or(0) as u32;
                format!("[{},{}]", v, rig.seed())
            }
            "state" => {
                let (m, l, s) = (rig.word(0), rig.word(1), rig.seed());
                format!("[{},{},{}]", m, l, s)
            }
            _ => "null".to_string(),
        };
        out.push(format!("{}\t{}", c.name, v));
    }
    out
}
