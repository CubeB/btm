//! The kept pictures of a live match (specs/engine-play.md, 4.11 "Kept pictures"), with the real presentation: a unit that turns while an
//! enemy aims at it is drawn at the turn it has. Needs the game data: `TA_DIR` names it, and the test does nothing without it.
#![cfg(feature = "jit")]
use engine_core::play::frame_types::FInput;
use engine_core::play::lockstep_hook::{Command, Gate, Lockstep};
use engine_core::play::present::display::LiveOp;
use engine_core::play::session::{live, parse_input};
use std::collections::{HashMap, HashSet};

const FRAMES: u32 = 500;

/// What the match's front saw of the models it was asked to draw.
#[derive(Default)]
struct Front {
    /// What the player does: the frame of each `input` line.
    script: Vec<(u32, String)>,
    /// By the item's key: the turn its kept picture was made at.
    made: HashMap<String, [i16; 3]>,
    /// The items that reused a picture, and those that reused one of another turn.
    reused: u32,
    outdated: Vec<String>,
    /// The headings of the ship, unit 2.
    headings: HashSet<i16>,
}

impl live::Front for Front {
    fn input(&mut self, frame: u32, _battle: bool) -> Vec<FInput> {
        self.script.iter().filter(|(f, _)| *f == frame).map(|(_, l)| parse_input(l).expect("an input line")).collect()
    }
    fn present(&mut self, p: live::Packet) -> bool {
        for op in &p.ops {
            let LiveOp::Line(l) = op else { continue };
            let w: Vec<&str> = l.split(' ').collect();
            if w[0] != "model" {
                continue;
            }
            let turn = [13, 14, 15].map(|k| w[k].parse::<i16>().unwrap());
            let (key, cache) = (w[20], w[21]);
            if key == "2" {
                self.headings.insert(turn[1]);
            }
            if cache == "n" {
                self.made.insert(key.to_string(), turn);
            } else if let (true, Some(of)) = (cache == "k", self.made.get(key)) {
                self.reused += 1;
                if turn.iter().zip(of).any(|(a, b)| a.wrapping_sub(*b).unsigned_abs() >= 8) {
                    self.outdated.push(format!("frame {}: {} at {turn:?}, its picture at {of:?}", p.frame, w[6]));
                }
            }
        }
        p.frame < FRAMES
    }
    fn wait_active(&mut self) -> bool {
        true
    }
    fn realtime(&self) -> bool {
        false
    }
}

/// One player's match at a tick a frame.
#[derive(Default)]
struct Hook {
    played: bool,
    given: Vec<Command>,
}

impl Lockstep for Hook {
    fn submit(&mut self, cmd: Command) {
        self.given.push(cmd);
    }
    fn gate(&mut self, _next_tick: u32) -> Gate {
        self.played = !self.played;
        if self.played {
            Gate::Ready(std::mem::take(&mut self.given))
        } else {
            Gate::Wait
        }
    }
    fn hash(&mut self, _tick: u32, _sync: u64) {}
}

/// Plays a match on the game in `game` and returns what its front saw.
fn play(game: &str, scenario: String, script: Vec<(u32, String)>) -> Front {
    let game = game.to_string();
    // the core's modules call each other deeply
    let run = std::thread::Builder::new().stack_size(1 << 28).spawn(move || {
        let mut front = Front { script, ..Default::default() };
        let m = live::NetMatch { scenario, hash_every: 0, dump_dir: None };
        live::run_match(&game, &mut front, &m, &mut Hook::default()).unwrap();
        front
    });
    run.unwrap().join().unwrap()
}

#[test]
fn a_ship_that_is_aimed_at_is_drawn_at_the_turn_it_has() {
    let Ok(game) = std::env::var("TA_DIR") else {
        eprintln!("skipped: TA_DIR isn't set");
        return;
    };
    // a transport in the view, whose script moves no piece as it sails, and two boats of the other side in range of it
    let scenario = "game_type 2\nmap Coast To Coast\ngame_seed 1\ncrt_seed 1\nview_seed 1\nticks 100000\nstart_positions fixed\nmapping 0\nline_of_sight 0\n\
        player0.controller human\nplayer0.side ARM\nplayer1.controller human\nplayer1.side CORE\n\
        spawn 5 0 ARMTSHIP 2650 250\nspawn 5 1 CORPT 2600 100\nspawn 5 1 CORPT 3000 440\n";
    // the player selects it and sends it round
    let mut script = Vec::new();
    for (at, x, y) in [(20, 266, 240), (40, 516, 240), (130, 516, 390), (220, 316, 390), (310, 266, 190), (400, 416, 140)] {
        for (k, what) in ["move", "left down", "left up"].into_iter().enumerate() {
            script.push((at + k as u32, format!("mouse {what} {x} {y}")));
        }
    }
    let front = play(&game, scenario.into(), script);
    assert!(front.headings.len() > 15, "the ship had only {} headings", front.headings.len());
    assert!(front.reused > 500, "only {} items reused a picture", front.reused);
    assert!(front.outdated.is_empty(), "{} of {} items reused a picture of another turn, the first: {}", front.outdated.len(), front.reused, front.outdated[0]);
}
