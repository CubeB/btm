//! The match of `--headless --scenario`: one player's, on the path of a match between people, at a tick a frame.
use engine_core::play::lockstep_hook::{Command, Gate, Local, Lockstep};

pub struct Alone {
    hook: Local,
    played: bool,
}

impl Alone {
    pub fn new() -> Alone {
        Alone { hook: Local::new(0, None), played: false }
    }
}

impl Lockstep for Alone {
    fn submit(&mut self, cmd: Command) {
        self.hook.submit(cmd);
    }
    /// The loop asks for ticks until it is told to wait, and then draws the frame.
    fn gate(&mut self, next_tick: u32) -> Gate {
        self.played = !self.played;
        if self.played { self.hook.gate(next_tick) } else { Gate::Wait }
    }
    fn hash(&mut self, _tick: u32, _sync: u64) {}
}
