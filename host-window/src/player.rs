//! The music player (`specs/host-display.md`, section 4.8, "Music"): the presentation's music requests played on the music device,
//! with the fades, the gap after one, the narration's delay and the ends it reports. It runs on a clock of 30 units a second.

/// The slots and requests the player uses, and its clock.
pub trait Device {
    /// The clock, in thirtieths of a second.
    fn units(&self) -> u64;
    fn open(&mut self) -> i32;
    fn track_count(&mut self) -> i32;
    fn track_is_audio(&mut self, track: i32) -> i32;
    fn track_start(&mut self, track: i32) -> i32;
    fn play_tracks(&mut self, first: i32, last: i32) -> i32;
    fn play_range(&mut self, from_ms: i32, to_ms: i32) -> i32;
    fn playing(&mut self) -> i32;
    fn pause(&mut self);
    fn stop(&mut self);
    /// Sets the music line, a 16-bit volume in both halves.
    fn set_line(&mut self, volume: u32);
    fn stream(&mut self, path: &str);
}

const STEP_UNITS: u64 = 2;
const STEPS: i32 = 18;
const GAP_UNITS: u64 = 120;
const NARRATION_UNITS: u64 = 60;
const REFUSED_UNITS: u64 = 30;
const DEFAULT_VOLUME: i32 = 32;

/// The play the last `PlayTrack` started. The two pauses are apart: it sounds only when neither holds it.
struct Play {
    track: i32,
    by_module: bool,
    by_focus: bool,
}

impl Play {
    fn held(&self) -> bool {
        self.by_module || self.by_focus
    }
}

enum Phase {
    Lowering { level: i32 },
    /// The wait after a fade to category 0, and the track the fade ended.
    Gap { track: i32 },
}

struct Fade {
    phase: Phase,
    step: i32,
    to_building: bool,
    next: u64,
}

pub struct Player<D: Device> {
    device: D,
    /// The device's first audio track, and its number of tracks.
    first: i32,
    count: i32,
    tracks: i32,
    volume: i32,
    play: Option<Play>,
    fade: Option<Fade>,
    narration: Option<(u64, String)>,
    focus: bool,
    /// From `PauseMusic` to the next `ResumeMusic`, `PlayTrack` or `StopMusic`, whether or not a track plays.
    paused: bool,
    /// A track that did not start with nothing else playing, and when its end is reported.
    refused: Option<(u64, i32)>,
    ends: Vec<i32>,
}

fn line_volume(setting: i32) -> i32 {
    setting.saturating_mul(1024).clamp(0, 65535)
}

impl<D: Device> Player<D> {
    /// Opens the music device, so it is made before the presentation module's `Load`.
    pub fn new(mut device: D) -> Player<D> {
        let (mut first, mut count, mut tracks) = (1, 0, 0);
        if device.open() == 1 {
            count = device.track_count().max(0);
            if let Some(k) = (1..=count).find(|&k| device.track_is_audio(k) == 1) {
                first = k;
                tracks = count - first + 1;
            }
        }
        let mut p = Player {
            device,
            first,
            count,
            tracks,
            volume: line_volume(DEFAULT_VOLUME),
            play: None,
            fade: None,
            narration: None,
            focus: true,
            paused: false,
            refused: None,
            ends: Vec::new(),
        };
        p.set_line(p.volume);
        p
    }

    /// `TrackCount` of a session that starts at the menus.
    pub fn track_count(&self) -> i32 {
        self.tracks
    }

    pub fn playing(&mut self) -> bool {
        self.device.playing() == 1
    }

    pub fn play_track(&mut self, track: i32) {
        self.tick();
        if !(1..=self.tracks).contains(&track) {
            return;
        }
        if let Some(f) = self.fade.take() {
            let faded = match f.phase {
                Phase::Lowering { .. } => self.play.as_ref().map_or(0, |p| p.track),
                Phase::Gap { track } => track,
            };
            self.ends.push(faded);
        }
        self.set_line(self.volume);
        self.paused = false;
        self.refused = None;
        let from = self.first + track - 1;
        let to = if from + 1 > self.count { 0 } else { from + 1 };
        // The device keeps the play it has when a new one does not start, and so does the player.
        if self.device.play_tracks(from, to) != 1 {
            if self.play.is_none() {
                self.refused = Some((self.device.units() + REFUSED_UNITS, track));
            }
            return;
        }
        if !self.focus {
            self.device.pause();
        }
        self.play = Some(Play {
            track,
            by_module: false,
            by_focus: !self.focus,
        });
    }

    pub fn set_category(&mut self, category: i32, fade: bool) {
        self.tick();
        if !fade {
            return;
        }
        self.set_line(self.volume);
        self.fade = Some(Fade {
            phase: Phase::Lowering { level: self.volume },
            step: self.volume / STEPS,
            to_building: category == 0,
            next: self.device.units() + STEP_UNITS,
        });
    }

    pub fn stop(&mut self) {
        self.tick();
        self.stop_play();
        self.fade = None;
        self.paused = false;
        self.refused = None;
        self.ends.clear();
        self.set_line(self.volume);
    }

    pub fn pause(&mut self) {
        self.tick();
        self.paused = true;
        if let Some(p) = &mut self.play {
            if !p.held() {
                self.device.pause();
            }
            p.by_module = true;
        }
    }

    pub fn resume(&mut self) {
        self.tick();
        self.paused = false;
        if let Some(p) = self.play.as_mut().filter(|p| p.by_module) {
            p.by_module = false;
            self.go_on();
        }
    }

    /// The window has the focus, or lacks it.
    pub fn set_focus(&mut self, focus: bool) {
        if focus == self.focus {
            return;
        }
        self.tick();
        self.focus = focus;
        if let Some(p) = &mut self.play {
            if !focus && !p.held() {
                self.device.pause();
            }
            p.by_focus = !focus;
            if focus {
                self.go_on();
            }
        }
    }

    pub fn set_volume(&mut self, setting: i32) {
        self.tick();
        self.volume = line_volume(setting);
        if let Some(Fade {
            phase: Phase::Lowering { level },
            ..
        }) = &mut self.fade
        {
            *level = self.volume;
        }
        self.set_line(self.volume);
    }

    pub fn start_narration(&mut self, path: &str) {
        self.narration = Some((self.device.units() + NARRATION_UNITS, path.to_string()));
    }

    /// A `stop_stream` before the narration's delay has run out; the stream itself is the sound requests' to stop.
    pub fn cancel_narration(&mut self) {
        self.narration = None;
    }

    /// The ends since the last call, in the order they came: a track's number, or 0 for a fade that ended none. The module picks
    /// nothing at an end while it is paused, nor at its resume, so the ends wait for the resume.
    pub fn take_ends(&mut self) -> Vec<i32> {
        self.tick();
        if self.paused {
            return Vec::new();
        }
        std::mem::take(&mut self.ends)
    }

    /// Runs what is due. Called often, also while no frame runs.
    pub fn tick(&mut self) {
        let now = self.device.units();
        // The device's playing state and not its end notice, which could reach a play that has since replaced the ended one.
        if self.play.as_ref().is_some_and(|p| !p.held()) && self.device.playing() != 1 {
            self.end_play();
        }
        if let Some((_, track)) = self.refused.take_if(|(at, _)| *at <= now) {
            self.ends.push(track);
        }
        while self.fade.as_ref().is_some_and(|f| f.next <= now) {
            self.fade_step();
        }
        if let Some((_, path)) = self.narration.take_if(|(at, _)| *at <= now) {
            self.device.stream(&path);
        }
    }

    fn fade_step(&mut self) {
        let Some(f) = &mut self.fade else { return };
        let track = match &mut f.phase {
            Phase::Lowering { level } => {
                *level -= f.step;
                // A fade that started at volume 0 has no step to lower a later volume by: it ends here.
                if *level > 0 && f.step > 0 {
                    let level = *level;
                    f.next += STEP_UNITS;
                    self.set_line(level);
                    return;
                }
                self.set_line(0);
                self.stop_play()
            }
            Phase::Gap { track } => *track,
        };
        match &mut self.fade {
            Some(f) if f.to_building && matches!(f.phase, Phase::Lowering { .. }) => {
                f.phase = Phase::Gap { track };
                f.next += GAP_UNITS;
            }
            _ => {
                self.fade = None;
                self.set_line(self.volume);
                self.ends.push(track);
            }
        }
    }

    /// Plays a paused play on to the end it would have had, once nothing holds it.
    fn go_on(&mut self) {
        let Some(p) = self.play.as_ref().filter(|p| !p.held()) else {
            return;
        };
        let next = self.first + p.track;
        let to = if next > self.count {
            -1
        } else {
            self.device.track_start(next)
        };
        // Nothing starts when it was paused at its very end: that end is reported, or the module would wait for it for ever.
        if self.device.play_range(-1, to) != 1 {
            self.device.stop();
            self.end_play();
        }
    }

    fn end_play(&mut self) {
        if let Some(p) = self.play.take() {
            self.ends.push(p.track);
        }
    }

    fn stop_play(&mut self) -> i32 {
        self.play.take().map_or(0, |p| {
            self.device.stop();
            p.track
        })
    }

    fn set_line(&mut self, volume: i32) {
        let v = volume as u32;
        self.device.set_line((v << 16) | v);
    }
}

/// The host's own slots and stream request.
pub struct Slots {
    mixer: i32,
}

impl Slots {
    pub fn new() -> Slots {
        Slots {
            mixer: crate::slots::host_mixer_cd_device(),
        }
    }
}

impl Default for Slots {
    fn default() -> Slots {
        Slots::new()
    }
}

impl Device for Slots {
    fn units(&self) -> u64 {
        (crate::state::shared().epoch.elapsed().as_millis() * 30 / 1000) as u64
    }
    fn open(&mut self) -> i32 {
        crate::slots::host_music_open()
    }
    fn track_count(&mut self) -> i32 {
        crate::slots::host_music_track_count()
    }
    fn track_is_audio(&mut self, track: i32) -> i32 {
        crate::slots::host_music_track_is_audio(track)
    }
    fn track_start(&mut self, track: i32) -> i32 {
        crate::slots::host_music_track_start(track)
    }
    fn play_tracks(&mut self, first: i32, last: i32) -> i32 {
        crate::slots::host_music_play_tracks(first, last)
    }
    fn play_range(&mut self, from_ms: i32, to_ms: i32) -> i32 {
        crate::slots::host_music_play_range(from_ms, to_ms)
    }
    fn playing(&mut self) -> i32 {
        crate::slots::host_music_playing()
    }
    fn pause(&mut self) {
        crate::slots::host_music_pause();
    }
    fn stop(&mut self) {
        crate::slots::host_music_stop();
    }
    fn set_line(&mut self, volume: u32) {
        crate::slots::host_mixer_set(crate::slots::MIXER_CD, self.mixer, volume);
    }
    fn stream(&mut self, path: &str) {
        crate::requests::stream_request(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tracks of 1000 ms each, on a clock the test moves.
    #[derive(Default)]
    struct Fake {
        now: u64,
        count: i32,
        /// Tracks 1 to this are data.
        data: i32,
        closed: bool,
        playing: bool,
        refuse: bool,
        lines: Vec<u32>,
        calls: Vec<String>,
    }

    impl Device for Fake {
        fn units(&self) -> u64 {
            self.now
        }
        fn open(&mut self) -> i32 {
            !self.closed as i32
        }
        fn track_count(&mut self) -> i32 {
            self.count
        }
        fn track_is_audio(&mut self, track: i32) -> i32 {
            (track > self.data) as i32
        }
        fn track_start(&mut self, track: i32) -> i32 {
            (track - 1) * 1000
        }
        fn play_tracks(&mut self, first: i32, last: i32) -> i32 {
            self.calls.push(format!("tracks {first} {last}"));
            self.playing |= !self.refuse;
            !self.refuse as i32
        }
        fn play_range(&mut self, from_ms: i32, to_ms: i32) -> i32 {
            self.calls.push(format!("range {from_ms} {to_ms}"));
            self.playing |= !self.refuse;
            !self.refuse as i32
        }
        fn playing(&mut self) -> i32 {
            self.playing as i32
        }
        fn pause(&mut self) {
            self.calls.push("pause".into());
            self.playing = false;
        }
        fn stop(&mut self) {
            self.calls.push("stop".into());
            self.playing = false;
        }
        fn set_line(&mut self, volume: u32) {
            assert_eq!(volume >> 16, volume & 0xFFFF);
            self.lines.push(volume & 0xFFFF);
        }
        fn stream(&mut self, path: &str) {
            self.calls.push(format!("stream {path}"));
        }
    }

    fn player(count: i32, data: i32) -> Player<Fake> {
        Player::new(Fake {
            count,
            data,
            ..Default::default()
        })
    }

    /// Moves the clock on a unit at a time; gives the unit, from now, at which each end came.
    fn run(p: &mut Player<Fake>, units: u64) -> Vec<(u64, i32)> {
        let mut out = Vec::new();
        for n in 1..=units {
            p.device.now += 1;
            out.extend(p.take_ends().into_iter().map(|k| (n, k)));
        }
        out
    }

    fn calls(p: &mut Player<Fake>) -> Vec<String> {
        std::mem::take(&mut p.device.calls)
    }

    #[test]
    fn the_tracks_are_counted_from_the_first_audio_track() {
        assert_eq!(player(18, 0).track_count(), 18);
        assert_eq!(player(0, 0).track_count(), 0);
        assert_eq!(player(3, 3).track_count(), 0);
        let mut p = player(5, 1);
        assert_eq!(p.track_count(), 4);
        p.play_track(1);
        p.play_track(4);
        p.play_track(5);
        assert_eq!(calls(&mut p), ["tracks 2 3", "tracks 5 0"]);
        let closed = Fake {
            count: 5,
            closed: true,
            ..Default::default()
        };
        assert_eq!(Player::new(closed).track_count(), 0);
    }

    #[test]
    fn a_track_that_ends_by_itself_is_reported_once() {
        let mut p = player(3, 0);
        p.play_track(2);
        assert!(run(&mut p, 5).is_empty());
        p.device.playing = false;
        assert_eq!(run(&mut p, 5), [(1, 2)]);
    }

    #[test]
    fn a_fade_takes_19_steps_and_a_gap_follows_one_to_category_0() {
        let mut p = player(3, 0);
        p.play_track(2);
        p.device.lines.clear();
        p.set_category(1, true);
        assert_eq!(run(&mut p, 200), [(38, 2)]);
        // the line at the fade's start, 19 steps of 1820, and the volume again
        let lines = std::mem::take(&mut p.device.lines);
        assert_eq!(lines.len(), 21);
        assert_eq!(lines[..3], [32768, 30948, 29128]);
        assert_eq!(lines[18..], [8, 0, 32768]);
        assert!(!p.playing());

        p.set_category(0, true);
        assert_eq!(run(&mut p, 200), [(158, 0)]);
        p.set_category(1, false);
        assert!(run(&mut p, 200).is_empty());
    }

    #[test]
    fn the_steps_follow_the_volume() {
        let mut p = player(3, 0);
        p.set_volume(9);
        p.set_category(1, true);
        assert_eq!(run(&mut p, 200), [(36, 0)]);
        p.set_volume(0);
        p.set_category(1, true);
        assert_eq!(run(&mut p, 200), [(2, 0)]);
        // a volume set while a fade from 0 runs cannot keep it from ending
        p.set_category(1, true);
        p.set_volume(64);
        assert_eq!(run(&mut p, 200), [(2, 0)]);
        assert_eq!(p.device.lines.last(), Some(&65535));
    }

    #[test]
    fn a_new_fade_replaces_the_one_that_runs() {
        let mut p = player(3, 0);
        p.play_track(1);
        p.set_category(0, true);
        assert!(run(&mut p, 20).is_empty());
        p.set_category(1, true);
        assert_eq!(run(&mut p, 200), [(38, 1)]);
    }

    #[test]
    fn a_play_ends_the_fade_or_the_gap_with_its_one_end() {
        let mut p = player(3, 0);
        p.play_track(1);
        p.set_category(1, true);
        run(&mut p, 10);
        p.play_track(3);
        assert_eq!(p.device.lines.last(), Some(&32768));
        assert_eq!(run(&mut p, 200), [(1, 1)]);
        assert!(p.playing());

        p.set_category(0, true);
        assert!(run(&mut p, 60).is_empty());
        p.play_track(2);
        assert_eq!(run(&mut p, 200), [(1, 3)]);
    }

    #[test]
    fn a_track_that_ends_in_a_fade_reports_its_own_end() {
        let mut p = player(3, 0);
        p.play_track(1);
        p.set_category(1, true);
        run(&mut p, 10);
        p.device.playing = false;
        assert_eq!(run(&mut p, 200), [(1, 1), (28, 0)]);
    }

    #[test]
    fn a_stop_reports_nothing() {
        let mut p = player(3, 0);
        p.play_track(1);
        p.set_category(0, true);
        run(&mut p, 10);
        p.stop();
        assert_eq!(p.device.lines.last(), Some(&32768));
        assert!(run(&mut p, 300).is_empty());
        // nor an end that came and was not yet taken
        p.set_category(1, true);
        p.device.now += 100;
        p.tick();
        p.stop();
        assert!(run(&mut p, 300).is_empty());
    }

    #[test]
    fn a_play_that_does_not_start_leaves_the_one_that_plays() {
        let mut p = player(3, 0);
        p.play_track(1);
        p.device.refuse = true;
        p.play_track(2);
        p.device.playing = false;
        assert_eq!(run(&mut p, 50), [(1, 1)]);
    }

    #[test]
    fn a_play_that_does_not_start_in_silence_ends_a_second_later() {
        let mut p = player(3, 0);
        p.device.refuse = true;
        p.play_track(2);
        assert_eq!(run(&mut p, 100), [(30, 2)]);
        p.play_track(2);
        p.stop();
        assert!(run(&mut p, 100).is_empty());
    }

    #[test]
    fn the_ends_of_a_pause_wait_for_the_resume() {
        let mut p = player(3, 0);
        p.play_track(1);
        p.set_category(0, true);
        run(&mut p, 10);
        p.pause();
        assert!(run(&mut p, 300).is_empty());
        p.resume();
        assert_eq!(run(&mut p, 50), [(1, 1)]);

        // a track that ended just before the pause
        p.play_track(2);
        p.device.playing = false;
        p.pause();
        assert!(run(&mut p, 50).is_empty());
        p.resume();
        assert_eq!(run(&mut p, 50), [(1, 2)]);
    }

    #[test]
    fn the_module_and_the_focus_pause_apart() {
        let mut p = player(3, 0);
        p.play_track(2);
        p.pause();
        p.set_focus(false);
        p.set_focus(true);
        assert_eq!(calls(&mut p), ["tracks 2 3", "pause"]);
        assert!(run(&mut p, 50).is_empty());
        p.set_focus(false);
        p.resume();
        assert_eq!(calls(&mut p), Vec::<String>::new());
        p.set_focus(true);
        assert_eq!(calls(&mut p), ["range -1 2000"]);
        assert!(p.playing());
        p.resume();
        assert_eq!(calls(&mut p), Vec::<String>::new());
    }

    #[test]
    fn a_play_started_without_the_focus_waits_for_it() {
        let mut p = player(3, 0);
        p.set_focus(false);
        p.play_track(3);
        assert!(run(&mut p, 50).is_empty());
        p.set_focus(true);
        assert_eq!(calls(&mut p), ["tracks 3 0", "pause", "range -1 -1"]);
    }

    #[test]
    fn a_play_paused_at_its_end_ends_when_it_goes_on() {
        let mut p = player(3, 0);
        p.play_track(1);
        p.pause();
        p.device.refuse = true;
        p.resume();
        assert_eq!(run(&mut p, 5), [(1, 1)]);
    }

    #[test]
    fn a_narration_starts_after_two_seconds_unless_it_is_cancelled() {
        let mut p = player(0, 0);
        p.start_narration("camps\\briefs\\A.WAV");
        run(&mut p, 59);
        assert!(calls(&mut p).is_empty());
        run(&mut p, 60);
        assert_eq!(calls(&mut p), ["stream camps\\briefs\\A.WAV"]);
        p.start_narration("b.wav");
        run(&mut p, 30);
        p.cancel_narration();
        run(&mut p, 100);
        assert!(calls(&mut p).is_empty());
    }
}
