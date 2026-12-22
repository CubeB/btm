//! The audio output: the mixer behind a device of the system (through `cpal`), or behind a clock when there is none.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::mixer::Mixer;

/// The rate the mixer runs at when there is no device.
const SILENT_RATE: u32 = 44100;

pub struct Audio {
    pub mixer: Arc<Mutex<Mixer>>,
    stop: Arc<AtomicBool>,
}

/// Called after a render in which a music play ended; the host queues `MEDIA_NOTIFY` from it.
pub type OnMusicEnd = Arc<dyn Fn() + Send + Sync>;

fn render_into(mixer: &Mutex<Mixer>, out: &mut [i16], on_end: &OnMusicEnd) {
    let ended = {
        let mut m = mixer.lock().unwrap_or_else(|e| e.into_inner());
        let frames = out.len() / 2;
        m.render(out, frames)
    };
    if ended {
        on_end();
    }
}

impl Audio {
    /// Start the mixer thread. The device is the system's default output; with none (or one that fails) a clock runs the mixer
    /// and its output is discarded.
    pub fn start(on_end: OnMusicEnd) -> Audio {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<Arc<Mutex<Mixer>>>();
        let stop2 = stop.clone();
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || audio_thread(tx, stop2, on_end))
            .expect("audio thread");
        let mixer = rx.recv().expect("the audio thread makes the mixer");
        Audio { mixer, stop }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

struct Device {
    /// The stream plays while this is held.
    _stream: cpal::Stream,
    rate: u32,
    failed: Arc<AtomicBool>,
}

fn open_device(mixer: &Arc<Mutex<Mixer>>, on_end: &OnMusicEnd) -> Result<Device, String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no audio output device")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let rate = supported.sample_rate();
    let channels = supported.channels() as usize;
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    mixer.lock().unwrap_or_else(|e| e.into_inner()).rate = rate;
    let failed = Arc::new(AtomicBool::new(false));
    let f2 = failed.clone();
    let err_fn = move |e: cpal::Error| {
        crate::state::log_line(&format!("audio device error: {e}"));
        f2.store(true, Ordering::SeqCst);
    };
    let (m, e) = (mixer.clone(), on_end.clone());
    let mut scratch: Vec<i16> = Vec::new();
    // The first two channels of the device carry the sound; a device with one takes the mix of both.
    let fill = move |frames: usize, scratch: &mut Vec<i16>| {
        scratch.resize(frames * 2, 0);
        render_into(&m, scratch, &e);
    };
    let stream = match format {
        cpal::SampleFormat::F32 => device.build_output_stream(
            config,
            move |data: &mut [f32], _| {
                let frames = data.len() / channels;
                fill(frames, &mut scratch);
                for (i, f) in data.chunks_exact_mut(channels).enumerate() {
                    let (l, r) = (
                        scratch[i * 2] as f32 / 32768.0,
                        scratch[i * 2 + 1] as f32 / 32768.0,
                    );
                    write_frame(f, l, r);
                }
            },
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_output_stream(
            config,
            move |data: &mut [i16], _| {
                let frames = data.len() / channels;
                fill(frames, &mut scratch);
                for (i, f) in data.chunks_exact_mut(channels).enumerate() {
                    write_frame(f, scratch[i * 2], scratch[i * 2 + 1]);
                }
            },
            err_fn,
            None,
        ),
        other => return Err(format!("the device's sample format {other} is not taken")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Device {
        _stream: stream,
        rate,
        failed,
    })
}

fn write_frame<T: Copy + Default + MixMono>(f: &mut [T], l: T, r: T) {
    if f.len() == 1 {
        f[0] = T::mono(l, r);
        return;
    }
    f[0] = l;
    f[1] = r;
    for x in f.iter_mut().skip(2) {
        *x = T::default();
    }
}

trait MixMono {
    fn mono(l: Self, r: Self) -> Self;
}

impl MixMono for f32 {
    fn mono(l: f32, r: f32) -> f32 {
        (l + r) * 0.5
    }
}

impl MixMono for i16 {
    fn mono(l: i16, r: i16) -> i16 {
        ((l as i32 + r as i32) / 2) as i16
    }
}

/// The frames the clock renders in one step when `due` are owed: after a stall it catches up, in steps of 50 ms at most so that
/// the mixer is not held for long (the music clock runs as if the sound were heard).
fn pass_frames(due: u64, rate: u32) -> usize {
    due.min((rate as u64 / 20).max(1)) as usize
}

fn audio_thread(tx: mpsc::Sender<Arc<Mutex<Mixer>>>, stop: Arc<AtomicBool>, on_end: OnMusicEnd) {
    let mixer = Arc::new(Mutex::new(Mixer::new(SILENT_RATE)));
    let _ = tx.send(mixer.clone());
    spawn_ahead(mixer.clone(), stop.clone());
    let device = match open_device(&mixer, &on_end) {
        Ok(d) => Some(d),
        Err(e) => {
            crate::state::log_line(&format!("no sound: {e}"));
            mixer.lock().unwrap_or_else(|e| e.into_inner()).rate = SILENT_RATE;
            None
        }
    };
    if let Some(d) = &device {
        while !stop.load(Ordering::SeqCst) && !d.failed.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(20));
        }
        if stop.load(Ordering::SeqCst) {
            drop(device);
            return;
        }
        crate::state::log_line("the audio device failed: the sound goes on with no device");
    }
    let rate = if let Some(d) = &device {
        d.rate
    } else {
        SILENT_RATE
    };
    drop(device);
    mixer.lock().unwrap_or_else(|e| e.into_inner()).rate = rate;
    // The clock: the mixer runs and its output is discarded.
    let started = Instant::now();
    let mut done = 0u64;
    let mut scratch: Vec<i16> = Vec::new();
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(10));
        let due = (started.elapsed().as_secs_f64() * rate as f64) as u64;
        while done < due && !stop.load(Ordering::SeqCst) {
            let frames = pass_frames(due - done, rate);
            done += frames as u64;
            scratch.resize(frames * 2, 0);
            render_into(&mixer, &mut scratch, &on_end);
            // The mixer lock is not fair: a long catch-up leaves it between passes, so that the slots that take it get in.
            if done < due {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

/// Opens the next track of a music play before the mixer reaches it, with the mixer released while it opens.
fn spawn_ahead(mixer: Arc<Mutex<Mixer>>, stop: Arc<AtomicBool>) {
    let _ = std::thread::Builder::new()
        .name("music-ahead".into())
        .spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(20));
                let want = mixer
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .music
                    .wants_ahead();
                if let Some((k, data, epoch)) = want {
                    let src = crate::music::Source::open(data, 0);
                    mixer
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .music
                        .put_ahead(k, src, epoch);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_stall_is_rendered_in_steps_and_none_of_it_is_dropped() {
        assert_eq!(pass_frames(441, 44100), 441);
        assert_eq!(pass_frames(0, 44100), 0);
        assert_eq!(pass_frames(u64::MAX / 2, 44100), 2205);
        let (mut owed, mut rendered) = (44100u64 * 3, 0u64);
        while owed > 0 {
            let n = pass_frames(owed, 44100) as u64;
            owed -= n;
            rendered += n;
        }
        assert_eq!(rendered, 44100 * 3);
    }
}
