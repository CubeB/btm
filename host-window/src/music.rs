//! The music device of section 4.7: numbered tracks that are the files `music/0.mp3`, `music/1.mp3` ... of the game directory.

use std::io::Cursor;
use std::sync::Arc;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

/// The most tracks: `music/0.mp3` to `music/98.mp3`.
pub const MAX_TRACKS: usize = 99;

/// The bytes of a file that the decoder reads through a cursor.
#[derive(Clone)]
pub struct Shared(pub Arc<Vec<u8>>);

impl AsRef<[u8]> for Shared {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// The length in milliseconds of an MPEG audio layer III file, found by walking its frames (no decoding).
pub fn mp3_length_ms(data: &[u8]) -> i64 {
    let mut pos = 0usize;
    if data.len() >= 10 && &data[0..3] == b"ID3" {
        let size = ((data[6] as usize & 0x7F) << 21)
            | ((data[7] as usize & 0x7F) << 14)
            | ((data[8] as usize & 0x7F) << 7)
            | (data[9] as usize & 0x7F);
        let footer = if data[5] & 0x10 != 0 { 10 } else { 0 };
        pos = 10 + size + footer;
    }
    const RATES: [[u32; 3]; 3] = [
        [44100, 48000, 32000],
        [22050, 24000, 16000],
        [11025, 12000, 8000],
    ];
    const BR1: [u32; 15] = [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    const BR2: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let mut micros = 0f64;
    let mut first = true;
    while pos + 4 <= data.len() {
        let h = &data[pos..pos + 4];
        if h[0] != 0xFF || h[1] & 0xE0 != 0xE0 {
            pos += 1;
            continue;
        }
        let ver = (h[1] >> 3) & 3; // 3 = MPEG 1, 2 = MPEG 2, 0 = MPEG 2.5
        let layer = (h[1] >> 1) & 3; // 1 = layer III
        let bri = (h[2] >> 4) as usize;
        let sri = ((h[2] >> 2) & 3) as usize;
        if ver == 1 || layer != 1 || bri == 0 || bri == 15 || sri == 3 {
            pos += 1;
            continue;
        }
        let (rate, br, spf, coef) = match ver {
            3 => (RATES[0][sri], BR1[bri], 1152u32, 144u32),
            2 => (RATES[1][sri], BR2[bri], 576, 72),
            _ => (RATES[2][sri], BR2[bri], 576, 72),
        };
        let pad = ((h[2] >> 1) & 1) as u32;
        let len = (coef * br * 1000 / rate + pad) as usize;
        if len < 4 {
            pos += 1;
            continue;
        }
        let mono = (h[3] >> 6) & 3 == 3;
        let side = match (ver == 3, mono) {
            (true, false) => 32,
            (true, true) => 17,
            (false, false) => 17,
            (false, true) => 9,
        };
        let tag = data.get(pos + 4 + side..pos + 8 + side);
        let info = first && matches!(tag, Some(b"Xing") | Some(b"Info"));
        first = false;
        if !info {
            micros += spf as f64 * 1_000_000.0 / rate as f64;
        }
        pos += len;
    }
    (micros / 1000.0).round() as i64
}

/// One track: its file and its length.
pub struct Track {
    pub data: Arc<Vec<u8>>,
    pub length_ms: i64,
}

/// A decoder of one file, giving stereo frames at the output rate.
pub struct Source {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    rate: u32,
    buf: Vec<f32>,
    /// The position in `buf`, in source frames.
    at: f64,
    done: bool,
}

impl Source {
    /// Open `data` and move to `start_ms` of it. A file that makes the decoder panic is not a track.
    pub fn open(data: Arc<Vec<u8>>, start_ms: i64) -> Option<Source> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Source::open_inner(data, start_ms)
        }))
        .ok()
        .flatten()
    }

    fn open_inner(data: Arc<Vec<u8>>, start_ms: i64) -> Option<Source> {
        let mss = MediaSourceStream::new(Box::new(Cursor::new(Shared(data))), Default::default());
        let probed = symphonia::default::get_probe()
            .format(
                &Hint::new(),
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .ok()?;
        let format = probed.format;
        let track = format.default_track()?;
        let track_id = track.id;
        let rate = track.codec_params.sample_rate?;
        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .ok()?;
        let mut s = Source {
            format,
            decoder,
            track_id,
            rate,
            buf: Vec::new(),
            at: 0.0,
            done: false,
        };
        // The decoder starts at a packet boundary at or before the position asked: the frames up to it are skipped.
        let mut skip = 0.0;
        if start_ms > 0 {
            let time = Time::from(start_ms as f64 / 1000.0);
            let to = s
                .format
                .seek(
                    SeekMode::Accurate,
                    SeekTo::Time {
                        time,
                        track_id: Some(track_id),
                    },
                )
                .ok()?;
            s.decoder.reset();
            skip = to.required_ts.saturating_sub(to.actual_ts) as f64;
        }
        // A file that holds no decodable frame at all is not a track.
        s.refill();
        if s.done && s.buf.is_empty() {
            return None;
        }
        // `next_frame` carries a position past the packet into the next ones.
        s.at = skip;
        Some(s)
    }

    /// Decode the next packet. A panic of the decoder on a malformed file ends the file, as an error of it does: the thread that
    /// mixes (and the music's end notification) must outlive a bad file.
    fn refill(&mut self) {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.refill_inner())).is_err() {
            self.done = true;
            self.buf.clear();
        }
    }

    fn refill_inner(&mut self) {
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(_) => {
                    self.done = true;
                    self.buf.clear();
                    return;
                }
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let mut sb = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                    sb.copy_interleaved_ref(decoded);
                    let ch = spec.channels.count().max(1);
                    let mut out = Vec::with_capacity(sb.samples().len() / ch * 2);
                    for f in sb.samples().chunks_exact(ch) {
                        out.push(f[0]);
                        out.push(if ch > 1 { f[1] } else { f[0] });
                    }
                    self.buf = out;
                    self.at = 0.0;
                    return;
                }
                Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
                Err(_) => {
                    self.done = true;
                    self.buf.clear();
                    return;
                }
            }
        }
    }

    /// The next stereo frame at `out_rate` (nearest source frame at the position), or `None` at the end of the file.
    pub fn next_frame(&mut self, out_rate: u32) -> Option<[f32; 2]> {
        loop {
            let i = self.at as usize;
            if i * 2 + 1 < self.buf.len() {
                let f = [self.buf[i * 2], self.buf[i * 2 + 1]];
                self.at += self.rate as f64 / out_rate as f64;
                return Some(f);
            }
            if self.done {
                return None;
            }
            let carry = self.at - (self.buf.len() / 2) as f64;
            self.refill();
            if self.done && self.buf.is_empty() {
                return None;
            }
            self.at = carry.max(0.0);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Stopped,
    Playing,
    Paused,
}

/// The music device: the tracks, the play and its position.
pub struct Device {
    pub open: bool,
    tracks: Vec<Track>,
    state: State,
    /// The play position in milliseconds from the start of track 1, kept while paused; `None` after a stop or before a play.
    pos_ms: Option<f64>,
    to_ms: i64,
    /// The track being decoded and its index.
    src: Option<(usize, Source)>,
    /// The track after `src`, opened ahead (by the thread that does it, with the device released) so that the mixer does not
    /// open a file at the boundary; `None` inside is a file that cannot be opened. Cleared with `src`.
    ahead: Option<(usize, Option<Source>)>,
    /// Changes when the device is opened or closed, so that a play prepared before is not started after.
    epoch: u64,
}

impl Default for Device {
    fn default() -> Self {
        Device {
            open: false,
            tracks: Vec::new(),
            state: State::Stopped,
            pos_ms: None,
            to_ms: 0,
            src: None,
            ahead: None,
            epoch: 0,
        }
    }
}

impl Device {
    pub fn open(&mut self, tracks: Vec<Track>) {
        let epoch = self.epoch + 1;
        self.tracks = tracks;
        self.epoch = epoch;
        self.open = true;
        self.state = State::Stopped;
        self.pos_ms = None;
        self.src = None;
        self.ahead = None;
    }

    pub fn close(&mut self) {
        let epoch = self.epoch + 1;
        *self = Device {
            epoch,
            ..Device::default()
        };
    }

    pub fn track_count(&self) -> i32 {
        if self.open {
            self.tracks.len() as i32
        } else {
            -1
        }
    }

    pub fn track_length(&self, k: i32) -> i32 {
        if !self.open || k < 1 || k as usize > self.tracks.len() {
            return -1;
        }
        self.tracks[k as usize - 1].length_ms as i32
    }

    fn total(&self) -> i64 {
        self.tracks.iter().map(|t| t.length_ms).sum()
    }

    pub fn track_start(&self, k: i32) -> i32 {
        if !self.open || k < 1 || k as usize > self.tracks.len() + 1 {
            return -1;
        }
        self.tracks[..k as usize - 1]
            .iter()
            .map(|t| t.length_ms)
            .sum::<i64>() as i32
    }

    /// The track at a position: the one whose start is the largest not above it, the last one at or past the end.
    fn track_at(&self, ms: i64) -> usize {
        let mut start = 0;
        let mut found = 0;
        for (i, t) in self.tracks.iter().enumerate() {
            if start <= ms {
                found = i;
            }
            start = start.saturating_add(t.length_ms);
        }
        found
    }

    pub fn playing(&self) -> i32 {
        if !self.open {
            -1
        } else {
            (self.state == State::Playing) as i32
        }
    }

    pub fn current_track(&self) -> i32 {
        match (self.open, self.pos_ms) {
            (true, Some(p)) => self.track_at(p as i64) as i32 + 1,
            _ => -1,
        }
    }

    pub fn position(&self) -> i32 {
        match (self.open, self.pos_ms) {
            (true, Some(p)) => p as i32,
            _ => -1,
        }
    }

    pub fn pause(&mut self) -> i32 {
        if !self.open {
            return 0;
        }
        if self.state == State::Playing {
            self.state = State::Paused;
        }
        1
    }

    pub fn stop(&mut self) -> i32 {
        if !self.open {
            return 0;
        }
        self.state = State::Stopped;
        self.pos_ms = None;
        self.src = None;
        self.ahead = None;
        1
    }

    /// The span `(from, to)` in milliseconds that `host_music_play_tracks(first, last)` plays, or `None` when it starts nothing.
    pub fn plan_tracks(&self, first: i32, last: i32) -> Option<(i64, i64)> {
        let count = self.tracks.len() as i32;
        if !self.open || first < 1 || first > count || (last != 0 && last <= first) {
            return None;
        }
        let to = if last == 0 || last > count {
            self.total()
        } else {
            self.track_start(last) as i64
        };
        Some((self.track_start(first) as i64, to))
    }

    /// The span that `host_music_play_range(from_ms, to_ms)` plays, or `None` when it starts nothing.
    pub fn plan_range(&self, from_ms: i32, to_ms: i32) -> Option<(i64, i64)> {
        if !self.open {
            return None;
        }
        let total = self.total();
        let from = if from_ms == -1 {
            self.pos_ms.map(|p| p as i64).unwrap_or(0)
        } else {
            from_ms as i64
        };
        if from >= total {
            return None;
        }
        let to = if to_ms == -1 {
            total
        } else {
            (to_ms as i64).min(total)
        };
        (to > from).then_some((from, to))
    }

    /// The file that holds position `from`, how far into it the position is, and its number from 0: what a decoder is
    /// opened from. Opening it takes a while, so the caller does it with the device released.
    pub fn prepare(&self, from: i64) -> (usize, i64, Arc<Vec<u8>>, u64) {
        let k = self.track_at(from);
        let before: i64 = self.tracks[..k].iter().map(|t| t.length_ms).sum();
        (k, from - before, self.tracks[k].data.clone(), self.epoch)
    }

    /// Start a play with the decoder `prepare` led to; a play in progress is replaced and queues nothing. Returns false
    /// (and starts nothing) when the device was closed or opened again since `prepare`.
    pub fn commit(&mut self, k: usize, src: Source, from: i64, to: i64, epoch: u64) -> bool {
        if !self.open || self.epoch != epoch {
            return false;
        }
        self.src = Some((k, src));
        self.ahead = None;
        self.pos_ms = Some(from as f64);
        self.to_ms = to;
        self.state = State::Playing;
        true
    }

    /// The next track to open ahead while a play is in progress: its number from 0, its file and the epoch to give back.
    pub fn wants_ahead(&self) -> Option<(usize, Arc<Vec<u8>>, u64)> {
        let (k, _) = self.src.as_ref()?;
        let next = k + 1;
        (self.state == State::Playing && self.ahead.is_none() && next < self.tracks.len())
            .then(|| (next, self.tracks[next].data.clone(), self.epoch))
    }

    /// The file opened for `wants_ahead` (`None` when it cannot be opened). Dropped when the play changed meanwhile.
    pub fn put_ahead(&mut self, k: usize, src: Option<Source>, epoch: u64) {
        if self.open
            && self.epoch == epoch
            && self.src.as_ref().is_some_and(|(cur, _)| cur + 1 == k)
            && self.ahead.is_none()
        {
            self.ahead = Some((k, src));
        }
    }

    /// Mix up to `frames` frames of music at `rate` into `acc` (interleaved stereo, scaled by `gain`); returns true when
    /// the play reached its end during the call.
    pub fn render(&mut self, rate: u32, frames: usize, gain: f64, acc: &mut [i32]) -> bool {
        if self.state != State::Playing {
            return false;
        }
        let step = 1000.0 / rate as f64;
        for n in 0..frames {
            let pos = self.pos_ms.unwrap_or(0.0);
            if pos >= self.to_ms as f64 {
                return self.finish();
            }
            let frame = loop {
                let Some((k, src)) = self.src.as_mut() else {
                    break None;
                };
                match src.next_frame(rate) {
                    Some(f) => break Some(f),
                    None => {
                        // The file ended: go on with the next track, or end.
                        let next = *k + 1;
                        if next >= self.tracks.len() {
                            self.src = None;
                        } else {
                            // The file opened ahead; when none was (the play is short, or the mixer is quicker than the
                            // thread that opens it) it is opened here, once.
                            let opened = match self.ahead.take() {
                                Some((k, s)) if k == next => s,
                                _ => Source::open(self.tracks[next].data.clone(), 0),
                            };
                            self.src = opened.map(|s| (next, s));
                            if self.src.is_some() {
                                self.pos_ms = Some(self.track_start(next as i32 + 1) as f64);
                            }
                        }
                    }
                }
            };
            let Some(f) = frame else {
                return self.finish();
            };
            for c in 0..2 {
                acc[n * 2 + c] = acc[n * 2 + c].saturating_add(
                    (f[c] as f64 * 32768.0 * gain)
                        .round()
                        .clamp(-32768.0, 32767.0) as i32,
                );
            }
            self.pos_ms = Some(self.pos_ms.unwrap_or(0.0) + step);
        }
        false
    }

    fn finish(&mut self) -> bool {
        self.state = State::Stopped;
        self.src = None;
        // A play that ends by itself ends at the position of its end, whatever the decoder gave (a file may decode a little short,
        // by less than `SHORT_DECODE_MS`); one that ends because a file failed or ran dry keeps the position it reached.
        if self
            .pos_ms
            .is_some_and(|p| p + SHORT_DECODE_MS >= self.to_ms as f64)
        {
            self.pos_ms = Some(self.to_ms as f64);
        }
        true
    }
}

/// How much shorter than its end a decoded play may be and still have ended by itself.
const SHORT_DECODE_MS: f64 = 100.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn silent_device(lengths: &[i64]) -> Device {
        let mut d = Device::default();
        d.open(
            lengths
                .iter()
                .map(|&l| Track {
                    data: Arc::new(Vec::new()),
                    length_ms: l,
                })
                .collect(),
        );
        d
    }

    #[test]
    fn a_play_that_ran_dry_keeps_its_position_and_one_that_ended_short_ends_at_its_end() {
        let mut acc = [0i32; 2];
        let mut d = silent_device(&[1000]);
        (d.state, d.pos_ms, d.to_ms) = (State::Playing, Some(100.0), 1000);
        assert!(d.render(44100, 1, 1.0, &mut acc));
        assert_eq!(d.pos_ms, Some(100.0));
        (d.state, d.pos_ms, d.to_ms) = (State::Playing, Some(950.0), 1000);
        assert!(d.render(44100, 1, 1.0, &mut acc));
        assert_eq!(d.pos_ms, Some(1000.0));
    }

    #[test]
    fn a_file_that_is_not_music_is_not_a_track_and_nothing_is_wanted_ahead_without_a_play() {
        assert!(Source::open(Arc::new(vec![0xFF, 0xFB, 0x90, 0x64, 1, 2, 3]), 0).is_none());
        assert!(
            Source::open(Arc::new((0..5000u32).map(|i| (i * 7) as u8).collect()), 500).is_none()
        );
        let mut d = silent_device(&[1000, 2000]);
        assert!(d.wants_ahead().is_none());
        d.put_ahead(1, None, d.epoch);
        assert!(d.ahead.is_none());
    }

    #[test]
    fn starts_lengths_and_the_end() {
        let d = silent_device(&[1000, 2000, 500]);
        assert_eq!(d.track_count(), 3);
        assert_eq!(d.track_start(1), 0);
        assert_eq!(d.track_start(3), 3000);
        assert_eq!(d.track_start(4), 3500);
        assert_eq!(d.track_start(5), -1);
        assert_eq!(d.track_length(2), 2000);
        assert_eq!(d.track_length(0), -1);
        assert_eq!(d.current_track(), -1);
        assert_eq!(d.track_at(999), 0);
        assert_eq!(d.track_at(1000), 1);
        assert_eq!(d.track_at(9999), 2);
    }

    #[test]
    fn refused_plays() {
        let mut d = silent_device(&[1000, 2000]);
        assert_eq!(d.plan_tracks(0, 0), None);
        assert_eq!(d.plan_tracks(3, 0), None);
        assert_eq!(d.plan_tracks(2, 2), None);
        assert_eq!(d.plan_tracks(1, 0), Some((0, 3000)));
        assert_eq!(d.plan_tracks(1, 2), Some((0, 1000)));
        assert_eq!(d.plan_tracks(2, 9), Some((1000, 3000)));
        assert_eq!(d.plan_range(3000, -1), None);
        assert_eq!(d.plan_range(500, 500), None);
        assert_eq!(d.plan_range(500, 9000), Some((500, 3000)));
        assert_eq!(
            d.plan_range(-1, -1),
            Some((0, 3000)),
            "no position yet is position 0"
        );
        assert_eq!(d.pause(), 1);
        assert_eq!(d.stop(), 1);
        let mut closed = Device::default();
        assert_eq!(
            (
                closed.plan_range(0, 10),
                closed.pause(),
                closed.stop(),
                closed.playing()
            ),
            (None, 0, 0, -1)
        );
    }

    #[test]
    fn a_header_scan_gives_the_length() {
        // 100 frames of MPEG 1 layer III, 128 kbit/s, 44100 Hz, stereo: 417 bytes each.
        let mut f = vec![0xFF, 0xFB, 0x90, 0x00];
        f.resize(417, 0);
        let data: Vec<u8> = f.iter().cycle().take(417 * 100).copied().collect();
        // 100 * 1152 / 44100 s = 2612.2 ms
        assert_eq!(mp3_length_ms(&data), 2612);
    }
}
