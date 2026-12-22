//! The host's music player, shared by the game's thread, which makes the requests, and the window's, which keeps its clock.
use engine_core::play::present::MusicPlayer;
use host_window::player::{Player, Slots};
use host_window::state::lock;
use std::sync::{Arc, Mutex};

pub type Shared = Arc<Mutex<Player<Slots>>>;

pub fn open() -> Shared {
    let p = Player::new(Slots::new());
    eprintln!("{} music tracks", p.track_count());
    Arc::new(Mutex::new(p))
}

pub struct Music(pub Shared);

impl MusicPlayer for Music {
    fn track_count(&mut self) -> i32 {
        lock(&self.0).track_count()
    }
    fn playing(&mut self) -> bool {
        lock(&self.0).playing()
    }
    fn set_category(&mut self, category: i32, fade: bool) {
        lock(&self.0).set_category(category, fade)
    }
    fn play_track(&mut self, track: i32) {
        lock(&self.0).play_track(track)
    }
    fn start_narration(&mut self, path: &str) {
        lock(&self.0).start_narration(path)
    }
    fn cancel_narration(&mut self) {
        lock(&self.0).cancel_narration()
    }
    fn stop(&mut self) {
        lock(&self.0).stop()
    }
    fn pause(&mut self) {
        lock(&self.0).pause()
    }
    fn resume(&mut self) {
        lock(&self.0).resume()
    }
    fn set_volume(&mut self, volume: i32) {
        lock(&self.0).set_volume(volume)
    }
    fn take_ends(&mut self) -> Vec<i32> {
        lock(&self.0).take_ends()
    }
}
