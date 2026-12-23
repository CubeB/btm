//! The play-test's own frame-rate counter (F9, or `--fps` to start with it shown). The game's `FRATE` debug text cannot stand
//! for it, as it counts in the game's own frames of 33 ms.
//!
//! The frames shown a second are capped at 30 by the game's pacing, so the time each frame's work takes is shown too, without
//! the wait: the game's (its ticks and the modules' frame) and the drawing's (rasterising and presenting). They run on
//! threads of their own, so a frame is dropped only when one of them passes the 33 ms of a frame.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How long one reading counts frames for.
const EVERY: Duration = Duration::from_millis(500);
/// The readings that the lows, averages and highs are over: the last 5 s, so that a dip stays long enough to read.
const KEPT: usize = 10;
/// A longer gap is the game standing still (the window lost the focus), not a slow frame.
const PAUSE: Duration = Duration::from_secs(1);
/// The least contrast of the text against its box: WCAG's for body text.
const CONTRAST: f64 = 4.5;

/// How close a line is to dropping frames: green, yellow, red.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Level {
    Fine,
    Near,
    Over,
}

impl Level {
    /// By the lowest frames a second: 29 and up has dropped none, under 25 drops one frame in six.
    fn of_fps(low: Option<f64>) -> Level {
        match low {
            Some(v) if v < 25.0 => Level::Over,
            Some(v) if v < 29.0 => Level::Near,
            _ => Level::Fine,
        }
    }

    /// By the most a frame's work took, against the 33 ms of a frame.
    fn of_ms(max: Option<f64>) -> Level {
        match max {
            Some(v) if v >= 30.0 => Level::Over,
            Some(v) if v >= 20.0 => Level::Near,
            _ => Level::Fine,
        }
    }

    fn rgb(self) -> [u8; 3] {
        match self {
            Level::Fine => [0, 255, 0],
            Level::Near => [255, 255, 0],
            Level::Over => [255, 0, 0],
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Work {
    sum: Duration,
    max: Duration,
}

impl Work {
    fn add(&mut self, d: Duration) {
        self.sum += d;
        self.max = self.max.max(d);
    }
}

#[derive(Clone, Copy, Default)]
struct Reading {
    /// Gaps between frames shown, and their length.
    gaps: u32,
    time: Duration,
    /// Frames whose work is counted.
    frames: u32,
    game: Work,
    draw: Work,
}

impl Reading {
    fn fps(&self) -> f64 {
        self.gaps as f64 / self.time.as_secs_f64()
    }
}

pub struct Fps {
    pub shown: bool,
    /// F9 is down: its auto-repeat toggles nothing.
    pub held: bool,
    last: Option<Instant>,
    since: Instant,
    current: Reading,
    readings: VecDeque<Reading>,
}

impl Fps {
    pub fn new(shown: bool) -> Fps {
        Fps { shown, held: false, last: None, since: Instant::now(), current: Reading::default(), readings: VecDeque::new() }
    }

    pub fn toggle(&mut self) {
        // Readings from before it was hidden would be stale.
        *self = Fps { held: self.held, ..Fps::new(!self.shown) };
    }

    /// A frame shown at `now`, with the time the game's work and the drawing took on it.
    pub fn frame(&mut self, now: Instant, game: Duration, draw: Duration) {
        let r = &mut self.current;
        r.frames += 1;
        r.game.add(game);
        r.draw.add(draw);
        match self.last.replace(now).map(|l| now.duration_since(l)) {
            Some(gap) if gap <= PAUSE => r.gaps += 1,
            _ => {
                (self.since, r.gaps) = (now, 0);
                return;
            }
        }
        r.time = now.duration_since(self.since);
        if r.time >= EVERY {
            if self.readings.len() == KEPT {
                self.readings.pop_front();
            }
            self.readings.push_back(std::mem::take(r));
            self.since = now;
        }
    }

    /// The text: the frames shown a second in the last reading and the lowest reading of the last 5 s; the game's and the
    /// drawing's time a frame, on average and at most, over the last 5 s.
    fn lines(&self) -> Vec<(String, Level)> {
        let rs = &self.readings;
        let num = |v: Option<f64>| v.map_or("   --".into(), |v| format!("{v:5.1}"));
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let frames: u32 = rs.iter().map(|r| r.frames).sum();
        let work = |name: &str, w: fn(&Reading) -> Work| {
            let avg = (frames > 0).then(|| ms(rs.iter().map(|r| w(r).sum).sum()) / frames as f64);
            let max = rs.iter().map(|r| w(r).max).max().map(ms);
            (format!("{name:5}{} max {} ms", num(avg), num(max)), Level::of_ms(max))
        };
        let low = rs.iter().map(Reading::fps).reduce(f64::min);
        vec![
            (format!("FPS  {} low {}", num(rs.back().map(Reading::fps)), num(low)), Level::of_fps(low)),
            work("game", |r| r.game),
            work("draw", |r| r.draw),
        ]
    }

    /// Draws the text at the frame's top right, on a dark box, in whole steps of the 8 by 8 font as the frame is larger than
    /// 640x480, so that it reads the same at any match size. Gives the size of the box, when it drew one.
    pub fn draw(&self, pix: &mut [u8], (w, h): (u32, u32), palette: &[u8]) -> Option<(usize, usize)> {
        if !self.shown {
            return None;
        }
        let lines = self.lines();
        let (w, h) = (w as usize, h as usize);
        let s = (w / 640).min(h / 480).max(1);
        let (pad, step) = (2 * s, 9 * s);
        let len = lines.iter().map(|(t, _)| t.len()).max().unwrap_or(0);
        let (bw, bh) = (len * 8 * s + 2 * pad, lines.len() * step - s + 2 * pad);
        if bw > w || bh > h || pix.len() < w * h {
            return None;
        }
        let (x0, back) = (w - bw, nearest(palette, [0, 0, 0], |_| true));
        let shade = |i: u8| &palette[i as usize * 4..i as usize * 4 + 3];
        let ink = |l: Level| nearest(palette, l.rgb(), |e| contrast(e, shade(back)) >= CONTRAST);
        for y in 0..bh {
            pix[y * w + x0..y * w + w].fill(back);
        }
        for (l, (line, level)) in lines.iter().enumerate() {
            let ink = ink(*level);
            for (n, &ch) in line.as_bytes().iter().enumerate() {
                for (row, bits) in host_window::font::glyph(ch).iter().enumerate() {
                    for col in (0..8).filter(|c| bits >> c & 1 == 1) {
                        let (gx, gy) = (x0 + pad + (n * 8 + col) * s, pad + l * step + row * s);
                        for y in gy..gy + s {
                            pix[y * w + gx..y * w + gx + s].fill(ink);
                        }
                    }
                }
            }
        }
        Some((bw, bh))
    }
}

/// The palette entry (4 bytes each) nearest to `rgb` of those that `ok` takes, or of all when it takes none: a menu's palette
/// may have no bright red.
fn nearest(palette: &[u8], rgb: [u8; 3], ok: impl Fn(&[u8]) -> bool) -> u8 {
    let d = |e: &[u8]| (0..3).map(|i| (e[i] as i32 - rgb[i] as i32).pow(2)).sum::<i32>();
    let entries = || palette.chunks_exact(4).take(256).enumerate();
    let best = |it: &mut dyn Iterator<Item = (usize, &[u8])>| it.min_by_key(|(_, e)| d(e)).map(|(i, _)| i as u8);
    best(&mut entries().filter(|(_, e)| ok(e))).or_else(|| best(&mut entries())).unwrap_or(0)
}

/// WCAG's contrast ratio of two colours.
fn contrast(a: &[u8], b: &[u8]) -> f64 {
    let lum = |e: &[u8]| {
        let c = |v: u8| (v as f64 / 255.0).powf(2.2);
        0.2126 * c(e[0]) + 0.7152 * c(e[1]) + 0.0722 * c(e[2])
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    fn palette() -> Vec<u8> {
        let mut p = vec![128u8; 1024];
        p[4 * 6..4 * 6 + 3].copy_from_slice(&[10, 250, 10]);
        p[4 * 9..4 * 9 + 3].copy_from_slice(&[5, 5, 5]);
        p
    }

    fn text(f: &Fps) -> Vec<String> {
        f.lines().into_iter().map(|(t, _)| t).collect()
    }

    fn levels(f: &Fps) -> Vec<Level> {
        f.lines().into_iter().map(|(_, l)| l).collect()
    }

    /// `n` frames shown `gap` ms apart after the one at `t`, each with `game` and `draw` ms of work; the time of the last.
    fn play(f: &mut Fps, mut t: Instant, n: u32, gap: u32, game: u32, draw: u32) -> Instant {
        for _ in 0..n {
            t += gap * MS;
            f.frame(t, game * MS, draw * MS);
        }
        t
    }

    #[test]
    fn it_reads_the_frames_shown_a_second_and_the_work_a_frame_without_the_wait() {
        let (mut f, t) = (Fps::new(true), Instant::now());
        f.frame(t, 4 * MS, MS);
        let t = play(&mut f, t, 16, 33, 4, 1);
        assert_eq!(text(&f), ["FPS   30.3 low  30.3", "game   4.0 max   4.0 ms", "draw   1.0 max   1.0 ms"]);
        // A slow frame of the game, which drops one, then a slower pace.
        let t = play(&mut f, t, 1, 66, 50, 1);
        let t = play(&mut f, t, 14, 33, 4, 2);
        assert_eq!(text(&f), ["FPS   28.4 low  28.4", "game   5.4 max  50.0 ms", "draw   1.4 max   2.0 ms"]);
        assert_eq!(levels(&f), [Level::Near, Level::Over, Level::Fine]);
        // 5 s later the slow frame has gone.
        play(&mut f, t, 160, 33, 4, 2);
        assert_eq!(text(&f), ["FPS   30.3 low  30.3", "game   4.0 max   4.0 ms", "draw   2.0 max   2.0 ms"]);
        assert_eq!(levels(&f), [Level::Fine; 3]);
    }

    #[test]
    fn it_goes_yellow_then_red_as_a_line_nears_the_limit() {
        assert_eq!([None, Some(29.0), Some(28.9), Some(25.0), Some(24.9)].map(Level::of_fps), [Level::Fine, Level::Fine, Level::Near, Level::Near, Level::Over]);
        assert_eq!([None, Some(19.9), Some(20.0), Some(29.9), Some(30.0)].map(Level::of_ms), [Level::Fine, Level::Fine, Level::Near, Level::Near, Level::Over]);
    }

    #[test]
    fn a_colour_too_dark_to_read_on_the_box_is_passed_over() {
        let mut p = vec![0u8; 1024];
        p[4..7].copy_from_slice(&[120, 0, 0]);
        p[8..11].copy_from_slice(&[255, 110, 110]);
        let back = [0, 0, 0];
        assert_eq!(nearest(&p, [255, 0, 0], |_| true), 1);
        assert_eq!(nearest(&p, [255, 0, 0], |e| contrast(e, &back) >= CONTRAST), 2);
        // None is readable: the nearest of all.
        assert_eq!(nearest(&p, [255, 0, 0], |_| false), 1);
        assert!(contrast(&[255, 0, 0], &back) > CONTRAST);
    }

    #[test]
    fn the_game_standing_still_is_not_a_slow_frame() {
        let (mut f, t) = (Fps::new(true), Instant::now());
        f.frame(t, MS, MS);
        let t = play(&mut f, t, 5, 33, 1, 1);
        let t = play(&mut f, t, 1, 3000, 1, 1);
        play(&mut f, t, 16, 33, 1, 1);
        assert_eq!(text(&f)[0], "FPS   30.3 low  30.3");
    }

    #[test]
    fn it_shows_no_numbers_before_a_reading_and_none_from_before_it_was_hidden() {
        let mut f = Fps::new(true);
        let none = ["FPS     -- low    --", "game    -- max    -- ms", "draw    -- max    -- ms"];
        assert_eq!(text(&f), none);
        let t = Instant::now();
        f.frame(t, MS, MS);
        play(&mut f, t, 20, 33, 1, 1);
        f.toggle();
        f.toggle();
        assert!(f.shown);
        assert_eq!(text(&f), none);
    }

    #[test]
    fn it_draws_only_in_its_box_at_the_top_right_and_only_when_shown() {
        let (w, h) = (640usize, 480usize);
        let mut pix = vec![1u8; w * h];
        let mut f = Fps::new(false);
        f.draw(&mut pix, (w as u32, h as u32), &palette());
        assert!(pix.iter().all(|&c| c == 1));
        f.toggle();
        f.draw(&mut pix, (w as u32, h as u32), &palette());
        let (bw, bh) = (23 * 8 + 4, 3 * 9 - 1 + 4);
        for y in 0..h {
            for x in 0..w {
                let c = pix[y * w + x];
                if x >= w - bw && y < bh {
                    assert!(c == 6 || c == 9, "{x},{y}: {c}");
                } else {
                    assert_eq!(c, 1, "{x},{y}");
                }
            }
        }
        assert!(pix.contains(&6));
    }

    #[test]
    fn a_larger_frame_draws_it_in_whole_steps() {
        let (w, h) = (1920usize, 1080usize);
        let mut pix = vec![1u8; w * h];
        let f = Fps::new(true);
        f.draw(&mut pix, (w as u32, h as u32), &palette());
        let (bw, bh) = (23 * 8 * 2 + 8, (3 * 9 - 1) * 2 + 8);
        assert_eq!(pix[w - bw], 9);
        assert_eq!(pix[w - bw - 1], 1);
        assert_eq!(pix[bh * w + w - 1], 1);
        assert_eq!(pix[(bh - 1) * w + w - 1], 9);
    }
}
