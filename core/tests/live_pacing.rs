//! The frames of a match between people tell the front when their wait is over (`live::Front::paced`), which it times their work from. On
//! made game data (`made-data`), as `made_data.rs`.
#![cfg(feature = "jit")]
use engine_core::play::frame_types::FInput;
use engine_core::play::lockstep_hook::{Cmd, Command, Gate, Lockstep};
use engine_core::play::session::live;

/// The tick the other player leaves before; the match ends some 150 ticks later.
const LEAVES: u32 = 10;
/// The frames drawn around the load, which wait for nothing.
const LOAD: u32 = 3;
/// Well past the match's end, so that the frames after it are seen too.
const FRAMES: u32 = 300;

#[derive(Default)]
struct Front {
    paced: u32,
    /// The frames shown with other than one `paced` since the frame before.
    wrong: Vec<(u32, u32)>,
}

impl live::Front for Front {
    fn input(&mut self, _frame: u32, _battle: bool) -> Vec<FInput> {
        Vec::new()
    }
    fn present(&mut self, p: live::Packet) -> bool {
        let paced = std::mem::take(&mut self.paced);
        if p.frame > LOAD && paced != 1 {
            self.wrong.push((p.frame, paced));
        }
        p.frame < FRAMES
    }
    fn wait_active(&mut self) -> bool {
        true
    }
    fn realtime(&self) -> bool {
        false
    }
    fn paced(&mut self) {
        self.paced += 1;
    }
}

/// A match at a tick a frame.
#[derive(Default)]
struct Hook {
    played: bool,
}

impl Lockstep for Hook {
    fn submit(&mut self, _cmd: Command) {}
    fn gate(&mut self, next_tick: u32) -> Gate {
        self.played = !self.played;
        match (self.played, next_tick) {
            (false, _) => Gate::Wait,
            (true, LEAVES) => Gate::Ready(vec![Command { slot: 1, cmd: Cmd::Leave }]),
            (true, _) => Gate::Ready(Vec::new()),
        }
    }
    fn hash(&mut self, _tick: u32, _sync: u64) {}
}

#[test]
fn every_frame_after_the_load_is_paced_once() {
    let dir = std::env::temp_dir().join(format!("btm-live-pacing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    btm_made_data::write(&dir).unwrap();
    let game = dir.to_string_lossy().into_owned();
    // the core's modules call each other deeply
    let run = std::thread::Builder::new().stack_size(1 << 28).spawn(move || {
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let scenario = format!(
            "game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nview_seed 5\nticks 100000\nstart_positions fixed\n\
            player0.controller human\nplayer0.side {red}\nplayer1.controller human\nplayer1.side {blue}\n",
            btm_made_data::MAP
        );
        let mut front = Front::default();
        let m = live::NetMatch { scenario, hash_every: 30, dump_dir: None };
        let why = live::run_match(&game, &mut front, &m, &mut Hook::default()).unwrap();
        (why, front.wrong)
    });
    let done = run.unwrap().join();
    let _ = std::fs::remove_dir_all(&dir);
    let (why, wrong) = done.unwrap();
    assert!(why.starts_with("the match is over after tick"), "{why}");
    assert!(wrong.is_empty(), "{} frames not paced once, the first (frame, times): {:?}", wrong.len(), wrong[0]);
}
