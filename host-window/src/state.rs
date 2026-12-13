//! The state the slots share between threads, and the host's own log and clock.

use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use btm_raster::vfs::Vfs;

use crate::audio::Audio;
use crate::display::Display;
use crate::input::{HostEvent, Input, EVENT_CLOSE, EVENT_MEDIA_NOTIFY};
use crate::settings::Settings;

pub struct Shared {
    pub epoch: Instant,
    pub input: Mutex<Input>,
    pub quit: AtomicBool,
    pub display: Mutex<Display>,
    pub settings: Mutex<Settings>,
    pub vfs: Mutex<Option<Vfs>>,
    pub command_line: Mutex<String>,
    pub log: Mutex<VecDeque<String>>,
    pub audio: OnceLock<Audio>,
}

static SHARED: OnceLock<Shared> = OnceLock::new();

pub fn shared() -> &'static Shared {
    SHARED.get_or_init(|| Shared {
        epoch: Instant::now(),
        input: Mutex::new(Input::new()),
        quit: AtomicBool::new(false),
        display: Mutex::new(Display::default()),
        settings: Mutex::new(Settings::default()),
        vfs: Mutex::new(None),
        command_line: Mutex::new(
            std::env::args_os()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(" "),
        ),
        log: Mutex::new(VecDeque::new()),
        audio: OnceLock::new(),
    })
}

/// Lock, taking the data of a mutex that a panic poisoned.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The host's millisecond clock, wrapping at 2^32.
pub fn now_ms() -> u32 {
    shared().epoch.elapsed().as_millis() as u32
}

/// A line of the host's log. It is kept in memory (the last 1000 lines) and written to the file that `BTM_HOST_LOG` names.
pub fn log_line(text: &str) {
    let s = shared();
    {
        let mut l = lock(&s.log);
        if l.len() >= 1000 {
            l.pop_front();
        }
        l.push_back(text.to_string());
    }
    if let Some(path) = std::env::var_os("BTM_HOST_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "{text}");
        }
    }
}

/// The lines logged so far.
pub fn log_lines() -> Vec<String> {
    lock(&shared().log).iter().cloned().collect()
}

/// Queue an event from any thread (a waiting pump looks again within 5 ms).
pub fn push_event(ev: HostEvent) {
    let s = shared();
    lock(&s.input).push(ev);
}

pub fn push_simple(kind: u32, a: u32) {
    push_event(HostEvent::simple(kind, a, now_ms()));
}

/// The audio, started on first use. The end of a music play queues `MEDIA_NOTIFY` with `a` 1.
pub fn audio() -> &'static Audio {
    let s = shared();
    s.audio.get_or_init(|| {
        let on_end: Arc<dyn Fn() + Send + Sync> = Arc::new(|| push_simple(EVENT_MEDIA_NOTIFY, 1));
        Audio::start(on_end)
    })
}

pub fn ask_close() {
    push_simple(EVENT_CLOSE, 0);
}
