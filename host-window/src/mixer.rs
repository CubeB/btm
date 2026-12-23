//! The mixer of section 4.7: a function from the requests and the clock to stereo samples. It needs no audio device.

use std::sync::Arc;

use crate::music;
use crate::sound::Sound;

/// A line of the sound table.
#[derive(Clone)]
pub struct TableEntry {
    pub logical: Option<String>,
    pub file: String,
    pub sound: Option<Arc<Sound>>,
}

#[derive(Clone)]
struct Voice {
    sound: Arc<Sound>,
    /// The position in source frames.
    pos: f64,
    looping: bool,
    /// The factor of the request's volume.
    base: f64,
    /// The gains of the left and right channel for a placed sound (1 and 1 for one that is not).
    lr: (f64, f64),
    playing: bool,
}

impl Voice {
    fn new(sound: Arc<Sound>, looping: bool, base: f64, lr: (f64, f64)) -> Voice {
        Voice {
            sound,
            pos: 0.0,
            looping,
            base,
            lr,
            playing: true,
        }
    }
}

/// A counted start of a sound.
#[derive(Clone, Copy)]
struct Start {
    what: What,
    looping: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum What {
    Table(usize, usize),
    File(usize),
}

/// The amplitude factor of a volume in hundredths of a decibel of attenuation.
pub fn volume_factor(v: i32) -> f64 {
    if v <= -10000 {
        0.0
    } else {
        10f64.powf(v.min(0) as f64 / 2000.0)
    }
}

/// The gains of a sound placed at `(x, z)`: the distance gain times the gain of each channel.
pub fn placement(x: i32, z: i32, dmin: f64, dmax: f64) -> (f64, f64) {
    let (x, z) = (x as f64, z as f64);
    let d = (x * x + z * z).sqrt();
    let dist = if d <= dmin {
        1.0
    } else if d <= dmax {
        dmin / d
    } else {
        dmin / dmax
    };
    let p = if d == 0.0 { 0.0 } else { x / d };
    (
        dist * ((1.0 - p) / 2.0).sqrt(),
        dist * ((1.0 + p) / 2.0).sqrt(),
    )
}

/// How many sounds of the client scripts play at once.
pub const CLIENT_VOICES: usize = 16;

pub struct Mixer {
    pub rate: u32,
    table: Vec<TableEntry>,
    slots: Vec<[Option<Voice>; 4]>,
    files: Vec<Option<Voice>>,
    starts: Vec<Start>,
    /// The mixing-voices setting: how many starts are counted at once.
    pub max_voices: usize,
    stream: Option<Voice>,
    plain: Option<Voice>,
    /// The sounds of the client scripts, the oldest first. They count for none of the rules of the game's own.
    client: Vec<Voice>,
    /// The effects and music master lines, each `value / 65535`.
    pub effects: f64,
    pub music_master: f64,
    /// The packed values last set for the two lines of `host_mixer_set`.
    pub line_values: [u32; 2],
    dmin: f64,
    dmax: f64,
    last_notice_ms: u32,
    /// The sum of a render, kept between calls so that the audio callback allocates nothing.
    acc: Vec<i32>,
    pub music: music::Device,
}

impl Mixer {
    pub fn new(rate: u32) -> Mixer {
        Mixer {
            rate,
            table: Vec::new(),
            slots: Vec::new(),
            files: Vec::new(),
            starts: Vec::new(),
            max_voices: 8,
            stream: None,
            plain: None,
            client: Vec::new(),
            effects: 1.0,
            music_master: 1.0,
            line_values: [0xFFFF_FFFF; 2],
            dmin: 464.0,
            dmax: 5216.0,
            last_notice_ms: 0,
            acc: Vec::new(),
            music: music::Device::default(),
        }
    }

    pub fn set_table(&mut self, table: Vec<TableEntry>) {
        self.stop_all();
        self.slots = table.iter().map(|_| [None, None, None, None]).collect();
        self.table = table;
    }

    /// The distance limits of a placed sound: `dmin` from the main view and `dmax` from the map's size in cells.
    pub fn set_limits(&mut self, map_w: i32, map_h: i32) {
        self.dmin = 464.0;
        self.dmax = ((map_w as i64 + map_h as i64) * 16).max(1) as f64;
    }

    /// The first entry of this logical name (ignoring case), or of this file name when the entry has no logical name.
    pub fn lookup(&self, name: &str) -> Option<usize> {
        // Names compare on their first 32 characters, ignoring case.
        let same = |a: &str, b: &str| {
            a.chars()
                .take(32)
                .map(|c| c.to_ascii_lowercase())
                .eq(b.chars().take(32).map(|c| c.to_ascii_lowercase()))
        };
        self.table
            .iter()
            .position(|e| e.logical.as_deref().map(|l| same(l, name)).unwrap_or(false))
            .or_else(|| {
                self.table
                    .iter()
                    .position(|e| e.logical.is_none() && same(&e.file, name))
            })
    }

    pub fn entry_sound(&self, entry: usize) -> Option<Arc<Sound>> {
        self.table.get(entry).and_then(|e| e.sound.clone())
    }

    fn stop_what(&mut self, what: What) {
        match what {
            What::Table(e, v) => {
                if let Some(Some(voice)) = self.slots.get_mut(e).map(|s| &mut s[v]) {
                    voice.playing = false;
                }
            }
            What::File(i) => {
                if let Some(Some(voice)) = self.files.get_mut(i) {
                    voice.playing = false;
                }
            }
        }
    }

    /// Cut the oldest counted start that does not loop. Returns false when every one loops.
    fn cut_for_room(&mut self) -> bool {
        match self.starts.iter().position(|s| !s.looping) {
            Some(i) => {
                let s = self.starts.remove(i);
                self.stop_what(s.what);
                true
            }
            None => false,
        }
    }

    /// A `play` (or `loop`) request of a table entry: the cuts, the choice of a voice and the start.
    pub fn play(&mut self, entry: usize, looping: bool, volume: i32, place: Option<(i32, i32)>) {
        if entry >= self.table.len() {
            return;
        }
        if looping && self.starts.iter().any(|s| s.looping) {
            return;
        }
        while self.starts.len() >= self.max_voices.clamp(1, 32) {
            if !self.cut_for_room() {
                return;
            }
        }
        let Some(sound) = self.table[entry].sound.clone() else {
            return;
        };
        let base = volume_factor(volume);
        let lr = place
            .map(|(x, z)| placement(x, z, self.dmin, self.dmax))
            .unwrap_or((1.0, 1.0));
        let make = |s: &Arc<Sound>| Voice::new(s.clone(), looping, base, lr);
        let slot = &mut self.slots[entry];
        let chosen = slot.iter().position(|v| matches!(v, Some(v) if !v.playing));
        let idx = match chosen {
            Some(i) => i,
            None if slot[0].is_none() => 0,
            None => match (1..4).rev().find(|&i| slot[i].is_none()) {
                Some(i) => i,
                None => {
                    // All four sound: the one that has played the furthest is cut and restarted.
                    let mut best = 0;
                    for i in 1..4 {
                        if slot[i].as_ref().map(|v| v.pos).unwrap_or(0.0)
                            > slot[best].as_ref().map(|v| v.pos).unwrap_or(0.0)
                        {
                            best = i;
                        }
                    }
                    best
                }
            },
        };
        slot[idx] = Some(make(&sound));
        self.starts.push(Start {
            what: What::Table(entry, idx),
            looping,
        });
    }

    /// A `play_file` request: finished sounds are noticed first; at most 8 file sounds are held.
    pub fn play_file(&mut self, sound: Option<Arc<Sound>>, volume: i32, now_ms: u32) {
        self.notice(now_ms);
        if self.files.iter().flatten().count() >= 8 {
            return;
        }
        let Some(sound) = sound else {
            return;
        };
        while self.starts.len() >= self.max_voices.clamp(1, 32) {
            if !self.cut_for_room() {
                return;
            }
        }
        let voice = Voice::new(sound, false, volume_factor(volume), (1.0, 1.0));
        let id = match self.files.iter().position(|f| f.is_none()) {
            Some(i) => {
                self.files[i] = Some(voice);
                i
            }
            None => {
                self.files.push(Some(voice));
                self.files.len() - 1
            }
        };
        self.starts.push(Start {
            what: What::File(id),
            looping: false,
        });
    }

    /// Finished sounds stop counting, and finished file sounds are released.
    pub fn notice(&mut self, now_ms: u32) {
        self.last_notice_ms = now_ms;
        let slots = &self.slots;
        let files = &self.files;
        self.starts.retain(|s| match s.what {
            What::Table(e, v) => slots[e][v].as_ref().map(|x| x.playing).unwrap_or(false),
            What::File(i) => files[i].as_ref().map(|x| x.playing).unwrap_or(false),
        });
        for f in self.files.iter_mut() {
            if f.as_ref().map(|v| !v.playing).unwrap_or(false) {
                *f = None;
            }
        }
    }

    /// The first frame drawn after 100 ms of the host's clock notices finished sounds.
    pub fn frame_drawn(&mut self, now_ms: u32) {
        if now_ms.wrapping_sub(self.last_notice_ms) >= 100 {
            self.notice(now_ms);
        }
    }

    pub fn stop_all(&mut self) {
        let all: Vec<Start> = std::mem::take(&mut self.starts);
        for s in all {
            self.stop_what(s.what);
        }
        self.plain = None;
        self.client.clear();
    }

    /// A sound of a client script, at an amplitude from 0 to 1 under the effects volume: past `CLIENT_VOICES` the oldest is cut.
    pub fn client_play(&mut self, sound: Arc<Sound>, volume: f64, place: Option<(i32, i32)>) {
        self.client.retain(|v| v.playing);
        if self.client.len() >= CLIENT_VOICES {
            self.client.remove(0);
        }
        let lr = place.map_or((1.0, 1.0), |(x, z)| placement(x, z, self.dmin, self.dmax));
        self.client.push(Voice::new(sound, false, volume.clamp(0.0, 1.0), lr));
    }

    pub fn stream_start(&mut self, sound: Arc<Sound>) {
        self.stream = Some(Voice::new(sound, false, 1.0, (1.0, 1.0)));
    }

    pub fn stream_stop(&mut self) {
        self.stream = None;
    }

    pub fn stream_playing(&self) -> bool {
        self.stream.as_ref().map(|v| v.playing).unwrap_or(false)
    }

    /// The plain path's one voice: a new sound replaces the one playing; a looping request leaves a playing sound alone.
    pub fn plain_play(&mut self, sound: Arc<Sound>, looping: bool) {
        if looping && self.plain.as_ref().map(|v| v.playing).unwrap_or(false) {
            return;
        }
        self.plain = Some(Voice::new(sound, looping, 1.0, (1.0, 1.0)));
    }

    /// Whether any sound request voice still plays (used by the checks).
    pub fn voices_playing(&self) -> usize {
        let t = self
            .slots
            .iter()
            .flatten()
            .flatten()
            .filter(|v| v.playing)
            .count();
        t + self.files.iter().flatten().filter(|v| v.playing).count()
    }

    pub fn counted_starts(&self) -> usize {
        self.starts.len()
    }

    /// Mix `frames` frames into `out` (interleaved stereo). Returns true when a music play ended during the call.
    pub fn render(&mut self, out: &mut [i16], frames: usize) -> bool {
        let mut acc = std::mem::take(&mut self.acc);
        acc.clear();
        acc.resize(frames * 2, 0);
        let rate = self.rate;
        let effects = self.effects;
        let mut mix = |v: &mut Voice, gain: f64| {
            if !v.playing {
                return;
            }
            let step = v.sound.rate as f64 / rate as f64;
            let n = v.sound.frames();
            let (gl, gr) = (gain * v.base * v.lr.0, gain * v.base * v.lr.1);
            for f in 0..frames {
                let mut i = v.pos;
                if i >= n as f64 {
                    if v.looping && n > 0 {
                        i %= n as f64;
                        v.pos = i;
                    } else {
                        v.playing = false;
                        return;
                    }
                }
                let (l, r) = if v.sound.rate == rate {
                    let k = i as usize;
                    (v.sound.sample(k, 0) as f64, v.sound.sample(k, 1) as f64)
                } else {
                    let k = i.floor() as usize;
                    let t = i - k as f64;
                    let k2 = if k + 1 < n {
                        k + 1
                    } else if v.looping {
                        0
                    } else {
                        k
                    };
                    let l =
                        v.sound.sample(k, 0) as f64 * (1.0 - t) + v.sound.sample(k2, 0) as f64 * t;
                    let r =
                        v.sound.sample(k, 1) as f64 * (1.0 - t) + v.sound.sample(k2, 1) as f64 * t;
                    (l, r)
                };
                acc[f * 2] = acc[f * 2].saturating_add((l * gl).round() as i32);
                acc[f * 2 + 1] = acc[f * 2 + 1].saturating_add((r * gr).round() as i32);
                v.pos += step;
            }
        };
        for slot in self.slots.iter_mut() {
            for v in slot.iter_mut().flatten() {
                mix(v, effects);
            }
        }
        for v in self.files.iter_mut().flatten() {
            mix(v, effects);
        }
        if let Some(v) = self.stream.as_mut() {
            mix(v, effects);
        }
        if let Some(v) = self.plain.as_mut() {
            mix(v, effects);
        }
        for v in self.client.iter_mut() {
            mix(v, effects);
        }
        if self.stream.as_ref().map(|v| !v.playing).unwrap_or(false) {
            self.stream = None;
        }
        let ended = self.music.render(rate, frames, self.music_master, &mut acc);
        for (o, a) in out.iter_mut().zip(acc.iter()) {
            *o = (*a).clamp(-32768, 32767) as i16;
        }
        self.acc = acc;
        ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::decode_sound;

    #[test]
    fn names_compare_on_their_first_32_characters() {
        let long = "a_very_long_sound_name_of_more_than_32_chars";
        let mut m = Mixer::new(11025);
        m.set_table(vec![TableEntry {
            logical: Some(long.into()),
            file: "f".into(),
            sound: None,
        }]);
        assert_eq!(m.lookup(long), Some(0));
        assert_eq!(m.lookup(&long.to_uppercase()), Some(0));
        assert_eq!(
            m.lookup("A_very_long_sound_name_of_more_than_32_chars_and_more"),
            Some(0)
        );
    }

    fn table(sound: Sound) -> Vec<TableEntry> {
        vec![TableEntry {
            logical: Some("BEEP".into()),
            file: "beep".into(),
            sound: Some(Arc::new(sound)),
        }]
    }

    fn render(m: &mut Mixer, frames: usize) -> Vec<i16> {
        let mut out = vec![0i16; frames * 2];
        m.render(&mut out, frames);
        out
    }

    #[test]
    fn client_sounds_leave_the_games_own_alone() {
        let tone = |v: i16| Arc::new(Sound { rate: 11025, channels: 1, data: vec![v; 4] });
        let game = |m: &mut Mixer| {
            m.set_table(table(Sound { rate: 11025, channels: 1, data: vec![1000; 4] }));
            m.play(0, false, 0, None);
        };
        let (mut m, mut alone) = (Mixer::new(11025), Mixer::new(11025));
        game(&mut m);
        game(&mut alone);
        for i in 0..CLIENT_VOICES as i16 + 1 {
            m.client_play(tone(if i == 0 { 9000 } else { 10 }), 0.5, None);
        }
        assert_eq!((m.counted_starts(), m.voices_playing()), (1, 1));
        assert_eq!(render(&mut m, 1), [1080, 1080], "the oldest is cut, the others are at half their amplitude");
        assert_eq!(render(&mut alone, 1), [1000, 1000]);
        m.effects = 0.0;
        assert_eq!(render(&mut m, 1), [0, 0]);
        m.effects = 1.0;
        m.stop_all();
        assert_eq!(render(&mut m, 1), [0, 0]);
        m.client_play(tone(1000), 1.0, Some((100, 0)));
        assert_eq!(render(&mut m, 1), [0, 1000], "to the right");
    }

    #[test]
    fn the_example_of_section_7_2() {
        let sound = decode_sound(&[0x80, 0xFF, 0x00, 0x90]).unwrap();
        let mut m = Mixer::new(11025);
        m.set_table(table(sound));
        m.play(0, false, -585, None);
        let out = render(&mut m, 4);
        let left: Vec<i16> = out.chunks(2).map(|c| c[0]).collect();
        let right: Vec<i16> = out.chunks(2).map(|c| c[1]).collect();
        assert_eq!(left, vec![0, 16578, -16709, 2089]);
        assert_eq!(left, right);
    }

    #[test]
    fn the_default_effects_master() {
        let sound = decode_sound(&[0x80, 0xFF, 0x00, 0x90]).unwrap();
        let mut m = Mixer::new(11025);
        m.effects = 27648.0 / 65535.0;
        m.set_table(table(sound));
        m.play(0, false, -585, None);
        let out = render(&mut m, 4);
        let left: Vec<i16> = out.chunks(2).map(|c| c[0]).collect();
        assert_eq!(left, vec![0, 6994, -7049, 881]);
    }

    #[test]
    fn two_voices_saturate() {
        let sound = decode_sound(&[0xFF]).unwrap();
        let mut m = Mixer::new(11025);
        m.set_table(table(sound));
        m.play(0, false, 0, None);
        m.play(0, false, 0, None);
        assert_eq!(render(&mut m, 1), vec![32767, 32767]);
    }

    #[test]
    fn the_count_cuts_the_oldest_and_a_fifth_of_an_entry_restarts_one() {
        let sound = decode_sound(&[0xFF; 100]).unwrap();
        let mut m = Mixer::new(11025);
        m.set_table(table(sound));
        for _ in 0..4 {
            m.play(0, false, 0, None);
        }
        assert_eq!(m.voices_playing(), 4);
        m.play(0, false, 0, None);
        assert_eq!(m.voices_playing(), 4);
        m.stop_all();
        assert_eq!(m.voices_playing(), 0);
        m.max_voices = 2;
        m.play(0, false, 0, None);
        m.play(0, false, 0, None);
        m.play(0, false, 0, None);
        assert_eq!(m.counted_starts(), 2);
    }

    #[test]
    fn a_second_loop_is_dropped_and_a_loop_wraps() {
        let sound = decode_sound(&[0xFF, 0x00]).unwrap();
        let mut m = Mixer::new(11025);
        m.set_table(table(sound));
        m.play(0, true, 0, None);
        m.play(0, true, 0, None);
        assert_eq!(m.counted_starts(), 1);
        let out = render(&mut m, 5);
        let left: Vec<i16> = out.chunks(2).map(|c| c[0]).collect();
        assert_eq!(left, vec![32512, -32768, 32512, -32768, 32512]);
    }

    #[test]
    fn placement_gains() {
        let (l, r) = placement(0, 100, 464.0, 5216.0);
        assert!((l - r).abs() < 1e-12 && (l - 0.5f64.sqrt()).abs() < 1e-12);
        let (l, r) = placement(1000, 0, 464.0, 5216.0);
        assert!(l < 1e-12 && (r - 464.0 / 1000.0).abs() < 1e-12);
        assert_eq!(volume_factor(-10000), 0.0);
        assert_eq!(volume_factor(0), 1.0);
    }

    #[test]
    fn a_ninth_file_sound_is_not_heard() {
        let sound = Arc::new(decode_sound(&[0xFF; 100]).unwrap());
        let mut m = Mixer::new(11025);
        m.max_voices = 32;
        for _ in 0..9 {
            m.play_file(Some(sound.clone()), 0, 0);
        }
        assert_eq!(m.voices_playing(), 8);
    }
}
