//! The slots of `interfaces/host.h` that the window host provides, with the C names and signatures of the header.
//!
//! The files, threads, memory, event-object, ini-file and network slots are the rest of the host's (section 2.1) and are not here.

use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::sync::atomic::Ordering;
use std::sync::OnceLock;

use crate::display::FRAME_OK;
use crate::input::HostEvent;
use crate::settings::{Got, TYPE_BLOB, TYPE_INT, TYPE_STRING};
use crate::state::{audio, lock, log_line, now_ms, push_event, shared};
use crate::winsys;

pub const SOUND_NO_DRIVER: c_int = -1;
pub const MIXER_WAVE: c_int = 0;
pub const MIXER_CD: c_int = 1;

static WINDOW_HANDLE: u8 = 0;

unsafe fn text(p: *const c_char) -> Option<String> {
    if p.is_null() {
        None
    } else {
        Some(CStr::from_ptr(p).to_string_lossy().into_owned())
    }
}

/// End the program: stop all sound, end the music, give up the pointer and the window, and exit with `code`.
pub fn end_program(code: i32) -> ! {
    if let Some(a) = shared().audio.get() {
        let mut m = lock(&a.mixer);
        m.stop_all();
        m.stream_stop();
        m.music.close();
    }
    winsys::close_silently();
    std::process::exit(code)
}

// ---- time

#[no_mangle]
pub extern "C" fn host_time_ms() -> c_uint {
    now_ms()
}

#[no_mangle]
pub extern "C" fn host_time_counter() -> u64 {
    shared().epoch.elapsed().as_nanos() as u64
}

#[no_mangle]
pub extern "C" fn host_wall_seconds() -> c_uint {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as c_uint)
        .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn host_sleep_ms(ms: c_uint) {
    std::thread::sleep(std::time::Duration::from_millis(ms as u64));
}

// ---- messages, the program and its settings

#[no_mangle]
pub unsafe extern "C" fn host_message(
    _owner: *mut c_void,
    title: *const c_char,
    body: *const c_char,
    _style: c_uint,
) {
    let line = format!(
        "{}: {}",
        text(title).unwrap_or_default(),
        text(body).unwrap_or_default()
    );
    log_line(&line);
    eprintln!("{line}");
}

#[no_mangle]
pub unsafe extern "C" fn host_fatal(owner: *mut c_void, title: *const c_char, body: *const c_char) {
    if !body.is_null() {
        host_message(owner, title, body, 1);
    }
    end_program(1)
}

#[no_mangle]
pub extern "C" fn host_exit(code: c_int) {
    end_program(code)
}

#[no_mangle]
pub extern "C" fn host_alert() {}

#[no_mangle]
pub unsafe extern "C" fn host_log(line: *const c_char) {
    if let Some(t) = text(line) {
        log_line(&t);
    }
}

#[no_mangle]
pub extern "C" fn host_debug_break() {}

#[no_mangle]
pub extern "C" fn host_crash_install() {}

#[no_mangle]
pub extern "C" fn host_crash_set_cleanup(_cleanup: Option<extern "C" fn()>) {}

#[no_mangle]
pub extern "C" fn host_crash_report(_exception: *mut c_void, _handler: *const c_char) {}

#[no_mangle]
pub extern "C" fn host_debug_helper(value: c_int) -> c_int {
    value
}

#[no_mangle]
pub extern "C" fn host_instance_running(_name: *const c_char) -> c_int {
    0
}

#[no_mangle]
pub unsafe extern "C" fn host_user_name(buf: *mut c_char, size: c_uint) -> c_uint {
    let name = std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .or_else(|_| std::env::var("USERNAME"))
        .ok()
        .filter(|n| !n.is_empty())
        .or_else(|| {
            #[cfg(unix)]
            {
                let pw = libc::getpwuid(libc::getuid());
                if pw.is_null() {
                    None
                } else {
                    Some(CStr::from_ptr((*pw).pw_name).to_string_lossy().into_owned())
                }
            }
            #[cfg(not(unix))]
            None
        });
    let Some(name) = name else { return 0 };
    let need = name.len() + 1;
    if buf.is_null() || need > size as usize {
        return 0;
    }
    std::ptr::copy_nonoverlapping(name.as_ptr(), buf as *mut u8, name.len());
    *buf.add(name.len()) = 0;
    need as c_uint
}

#[no_mangle]
pub extern "C" fn host_media_version_get(_version: *mut c_void) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_image_range(_base: *mut *const c_void, _size: *mut c_uint) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_clipboard_text_get(
    _owner: *mut c_void,
    _buf: *mut c_char,
    _size: c_uint,
) -> c_uint {
    0
}

#[no_mangle]
pub extern "C" fn host_lib_open(_path: *const c_char) -> *mut c_void {
    std::ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn host_lib_symbol(_lib: *mut c_void, _name: *const c_char) -> *mut c_void {
    std::ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn host_lib_close(_lib: *mut c_void) {}

#[no_mangle]
pub extern "C" fn host_command_line() -> *const c_char {
    static CMD: OnceLock<CString> = OnceLock::new();
    CMD.get_or_init(|| {
        CString::new(lock(&shared().command_line).replace('\0', "")).unwrap_or_default()
    })
    .as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn host_setting_get(
    scope: c_int,
    section: *const c_char,
    name: *const c_char,
    kind: c_int,
    buf: *mut c_void,
    size: *mut c_uint,
) -> c_int {
    let Some(section) = text(section) else {
        return 0;
    };
    let name = text(name);
    let capacity = if kind == TYPE_INT || size.is_null() {
        0
    } else {
        *size as usize
    };
    let got = lock(&shared().settings).get(scope, &section, name.as_deref(), kind, capacity);
    match got {
        Got::Missing => 0,
        Got::TooBig(n) => {
            if !size.is_null() {
                *size = n as c_uint;
            }
            0
        }
        Got::Value(v) => {
            if !buf.is_null() {
                std::ptr::copy_nonoverlapping(v.as_ptr(), buf as *mut u8, v.len());
            }
            if kind != TYPE_INT && !size.is_null() {
                *size = v.len() as c_uint;
            }
            1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn host_setting_set(
    scope: c_int,
    section: *const c_char,
    name: *const c_char,
    kind: c_int,
    buf: *const c_void,
    size: c_uint,
) -> c_int {
    let Some(section) = text(section) else {
        return 0;
    };
    let name = text(name);
    let bytes: Vec<u8> = match kind {
        TYPE_INT if !buf.is_null() => std::slice::from_raw_parts(buf as *const u8, 4).to_vec(),
        TYPE_STRING if !buf.is_null() => CStr::from_ptr(buf as *const c_char).to_bytes().to_vec(),
        TYPE_BLOB if !buf.is_null() => {
            std::slice::from_raw_parts(buf as *const u8, size as usize).to_vec()
        }
        _ => return 0,
    };
    lock(&shared().settings).set(scope, &section, name.as_deref(), kind, &bytes);
    1
}

// ---- the window and the events

#[no_mangle]
pub unsafe extern "C" fn host_window_open(
    title: *const c_char,
    _width: c_int,
    _height: c_int,
    _fullscreen: c_int,
) -> *mut c_void {
    let title = text(title).unwrap_or_default();
    winsys::open(&title);
    &WINDOW_HANDLE as *const u8 as *mut c_void
}

#[no_mangle]
pub extern "C" fn host_window_close() {
    winsys::close();
}

#[no_mangle]
pub extern "C" fn host_window_has_focus() -> c_int {
    winsys::has_focus() as c_int
}

#[no_mangle]
pub extern "C" fn host_window_place(_x: c_int, _y: c_int, _width: c_int, _height: c_int) {}

#[no_mangle]
pub extern "C" fn host_window_resize(_width: c_int, _height: c_int) {}

#[no_mangle]
pub extern "C" fn host_window_raise() {}

#[no_mangle]
pub extern "C" fn host_window_set_topmost(_on: c_int) {}

#[no_mangle]
pub extern "C" fn host_window_post(kind: c_uint) {
    push_event(HostEvent {
        kind,
        time_ms: now_ms(),
        ..HostEvent::default()
    });
}

#[no_mangle]
pub unsafe extern "C" fn host_window_client_origin(x: *mut c_int, y: *mut c_int) {
    if !x.is_null() {
        *x = 0;
    }
    if !y.is_null() {
        *y = 0;
    }
}

#[no_mangle]
pub extern "C" fn host_pump_events(wait: c_int) -> c_int {
    winsys::pump(wait != 0)
}

#[no_mangle]
pub extern "C" fn host_post_quit() {
    let s = shared();
    s.quit.store(true, Ordering::SeqCst);
}

#[no_mangle]
pub unsafe extern "C" fn host_event_next(event: *mut HostEvent) -> c_int {
    match lock(&shared().input).pop() {
        Some(e) => {
            if !event.is_null() {
                *event = e;
            }
            1
        }
        None => 0,
    }
}

#[no_mangle]
pub extern "C" fn host_inject_event(_event: *const HostEvent) {}

#[no_mangle]
pub extern "C" fn host_key_state(vk: c_int) -> c_int {
    lock(&shared().input).key_state(vk)
}

#[no_mangle]
pub unsafe extern "C" fn host_cursor_get(x: *mut c_int, y: *mut c_int) {
    let (px, py) = lock(&shared().input).position();
    if !x.is_null() {
        *x = px;
    }
    if !y.is_null() {
        *y = py;
    }
}

#[no_mangle]
pub extern "C" fn host_cursor_set(x: c_int, y: c_int) {
    lock(&shared().input).set_position(x, y);
    winsys::warp_pointer(x, y);
}

// ---- the display

/// `struct host_frame`.
#[repr(C)]
pub struct HostFrame {
    pub pixels: *mut u8,
    pub pitch: c_int,
    pub width: c_int,
    pub height: c_int,
}

/// `struct host_pixel_format`.
#[repr(C)]
pub struct HostPixelFormat {
    pub bits: c_int,
    pub red: c_uint,
    pub green: c_uint,
    pub blue: c_uint,
}

/// `struct host_display_mode`.
#[repr(C)]
pub struct HostDisplayMode {
    pub width: c_int,
    pub height: c_int,
    pub bits: c_int,
    pub refresh: c_int,
}

#[no_mangle]
pub unsafe extern "C" fn host_display_mode_set(
    width: c_int,
    height: c_int,
    flags: c_int,
    palette: *const u8,
) -> c_int {
    let pal = if palette.is_null() {
        None
    } else {
        Some(std::slice::from_raw_parts(palette, 1024))
    };
    let r = lock(&shared().display).mode_set(width, height, flags, pal);
    crate::winsys::redraw();
    r
}

#[no_mangle]
pub extern "C" fn host_display_close() {
    lock(&shared().display).close();
    // What the window shows is blank now, as `host_frame_read` answers.
    crate::winsys::redraw();
}

#[no_mangle]
pub extern "C" fn host_display_is_open() -> c_int {
    lock(&shared().display).is_open() as c_int
}

#[no_mangle]
pub extern "C" fn host_display_has_back_buffer() -> c_int {
    lock(&shared().display).has_back_buffer() as c_int
}

#[no_mangle]
pub unsafe extern "C" fn host_display_mode_list(
    modes: *mut HostDisplayMode,
    max: c_int,
    count: *mut c_int,
) -> c_int {
    let n = if max >= 1 { 1 } else { 0 };
    if n == 1 && !modes.is_null() {
        *modes = HostDisplayMode {
            width: 640,
            height: 480,
            bits: 8,
            refresh: 0,
        };
    }
    if !count.is_null() {
        *count = n;
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn host_display_screen_size(width: *mut c_int, height: *mut c_int) {
    if !width.is_null() {
        *width = 640;
    }
    if !height.is_null() {
        *height = 480;
    }
}

#[no_mangle]
pub unsafe extern "C" fn host_frame_lock(which: c_int, frame: *mut HostFrame) -> c_int {
    let mut d = lock(&shared().display);
    let (w, h) = d.size();
    match d.lock(which) {
        Ok(p) => {
            if !frame.is_null() {
                *frame = HostFrame {
                    pixels: p,
                    pitch: w as c_int,
                    width: w as c_int,
                    height: h as c_int,
                };
            }
            FRAME_OK
        }
        Err(e) => e,
    }
}

#[no_mangle]
pub extern "C" fn host_frame_unlock(which: c_int) -> c_int {
    lock(&shared().display).unlock(which)
}

/// Show what was just presented. The display is not held while the window draws it.
fn shown(d: std::sync::MutexGuard<'_, crate::display::Display>) {
    drop(d);
    winsys::redraw_presented();
    if let Some(a) = shared().audio.get() {
        lock(&a.mixer).frame_drawn(now_ms());
    }
}

#[no_mangle]
pub extern "C" fn host_frame_present(flip: c_int) -> c_int {
    let mut d = lock(&shared().display);
    match d.present(flip != 0) {
        Ok(()) => {
            shown(d);
            FRAME_OK
        }
        Err(e) => e,
    }
}

#[no_mangle]
pub extern "C" fn host_frame_present_rect(
    _x: c_int,
    _y: c_int,
    _width: c_int,
    _height: c_int,
) -> c_int {
    let mut d = lock(&shared().display);
    match d.present_rect() {
        Ok(()) => {
            shown(d);
            FRAME_OK
        }
        Err(e) => e,
    }
}

#[no_mangle]
pub extern "C" fn host_frame_is_lost() -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_frame_restore() -> c_int {
    1
}

#[no_mangle]
pub extern "C" fn host_frame_fill(which: c_int, colour: c_uint) -> c_int {
    lock(&shared().display).fill(which, colour)
}

#[no_mangle]
pub unsafe extern "C" fn host_frame_pixel_format(format: *mut HostPixelFormat) -> c_int {
    if !format.is_null() {
        *format = HostPixelFormat {
            bits: 8,
            red: 0,
            green: 0,
            blue: 0,
        };
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn host_frame_text(
    which: c_int,
    _font: *mut c_void,
    x: c_int,
    y: c_int,
    s: *const c_char,
    length: c_int,
    rgb: c_uint,
) -> c_int {
    if s.is_null() || length < 0 {
        return 0;
    }
    let bytes = std::slice::from_raw_parts(s as *const u8, length as usize);
    lock(&shared().display).text(which, x, y, bytes, rgb)
}

#[no_mangle]
pub unsafe extern "C" fn host_frame_read(pixels: *mut u8, pitch: c_int, palette: *mut u8) -> c_int {
    let d = lock(&shared().display);
    let Some((p, pal)) = d.read() else { return 0 };
    if !pixels.is_null() {
        let (w, h) = d.size();
        for y in 0..h {
            std::ptr::copy_nonoverlapping(
                p.as_ptr().add(y * w),
                pixels.offset(y as isize * pitch as isize),
                w,
            );
        }
    }
    if !palette.is_null() {
        std::ptr::copy_nonoverlapping(pal.as_ptr(), palette, 1024);
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn host_palette_create(entries: *const u8) -> c_int {
    if entries.is_null() {
        return 0;
    }
    lock(&shared().display).palette_create(std::slice::from_raw_parts(entries, 1024))
}

#[no_mangle]
pub unsafe extern "C" fn host_palette_set(start: c_int, count: c_int, entries: *const u8) -> c_int {
    if entries.is_null() || count < 0 {
        return 0;
    }
    // Only the entries that land on 0 to 255 are read, so only those are formed into a slice (spec 4.4).
    let first = (-(start as i64)).clamp(0, count as i64);
    let end = (count as i64).min(256 - start as i64).max(first);
    let taken =
        std::slice::from_raw_parts(entries.add(first as usize * 4), (end - first) as usize * 4);
    lock(&shared().display).palette_set((start as i64 + first) as i32, (end - first) as i32, taken)
}

#[no_mangle]
pub unsafe extern "C" fn host_palette_get(entries: *mut u8) -> c_int {
    let d = lock(&shared().display);
    match d.palette_get() {
        Some(p) if !entries.is_null() => {
            std::ptr::copy_nonoverlapping(p.as_ptr(), entries, 1024);
            1
        }
        _ => 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn host_palette_system(entries: *mut u8) -> c_int {
    if entries.is_null() {
        return 0;
    }
    std::ptr::write_bytes(entries, 0, 1024);
    1
}

#[no_mangle]
pub extern "C" fn host_palette_apply() -> c_int {
    lock(&shared().display).palette_apply()
}

// ---- the sound slots: a missing sound driver

#[no_mangle]
pub unsafe extern "C" fn host_sound_open(
    _window: *mut c_void,
    _rate: c_int,
    _bits: c_int,
    _channels: c_int,
    error: *mut c_int,
) -> *mut c_void {
    if !error.is_null() {
        *error = SOUND_NO_DRIVER;
    }
    std::ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn host_sound_close() {}

#[no_mangle]
pub extern "C" fn host_sound_native() -> *mut c_void {
    std::ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn host_sound_buffer_create(
    _bytes: c_uint,
    _rate: c_int,
    _bits: c_int,
    _channels: c_int,
    _flags: c_uint,
) -> *mut c_void {
    std::ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn host_sound_buffer_duplicate(_buffer: *mut c_void) -> *mut c_void {
    std::ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn host_sound_buffer_free(_buffer: *mut c_void) {}

#[no_mangle]
pub extern "C" fn host_sound_buffer_lock(
    _buffer: *mut c_void,
    _offset: c_uint,
    _bytes: c_uint,
    _data: *mut *mut c_void,
    _size: *mut c_uint,
) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_sound_buffer_unlock(
    _buffer: *mut c_void,
    _data: *mut c_void,
    _size: c_uint,
) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_sound_buffer_play(_buffer: *mut c_void, _looping: c_int) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_sound_buffer_stop(_buffer: *mut c_void) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_sound_buffer_status(_buffer: *mut c_void) -> c_int {
    -1
}

#[no_mangle]
pub extern "C" fn host_sound_buffer_position(
    _buffer: *mut c_void,
    _play: *mut c_uint,
    _write: *mut c_uint,
) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_sound_buffer_set_position(_buffer: *mut c_void, _offset: c_uint) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_sound_buffer_set_volume(_buffer: *mut c_void, _volume: c_int) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_sound_buffer_place(
    _buffer: *mut c_void,
    _xyz: *const f32,
    _min: f32,
    _max: f32,
) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_sound_wav_play(_wav: *const c_void, _flags: c_uint) -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn host_sound_wav_stop() {}

// ---- the mixer lines and the music

#[no_mangle]
pub extern "C" fn host_mixer_wave_count() -> c_int {
    1
}

#[no_mangle]
pub extern "C" fn host_mixer_cd_device() -> c_int {
    0
}

#[no_mangle]
pub unsafe extern "C" fn host_mixer_get(line: c_int, _device: c_int, volume: *mut c_uint) -> c_int {
    if line != MIXER_WAVE && line != MIXER_CD {
        return 0;
    }
    let m = lock(&audio().mixer);
    if !volume.is_null() {
        *volume = m.line_values[line as usize];
    }
    1
}

#[no_mangle]
pub extern "C" fn host_mixer_set(line: c_int, _device: c_int, volume: c_uint) -> c_int {
    if line != MIXER_WAVE && line != MIXER_CD {
        return 0;
    }
    let mut m = lock(&audio().mixer);
    m.line_values[line as usize] = volume;
    let gain = (volume & 0xFFFF) as f64 / 65535.0;
    if line == MIXER_WAVE {
        m.effects = gain;
    } else {
        m.music_master = gain;
    }
    1
}

/// Read the music tracks through the files layer: `music/0.mp3`, `music/1.mp3` ... up to the first that is missing.
fn load_tracks() -> Vec<crate::music::Track> {
    let mut tracks = Vec::new();
    for k in 0..crate::music::MAX_TRACKS {
        let Some(data) = crate::requests::read_game_file(&format!("music/{k}.mp3")) else {
            break;
        };
        let length_ms = crate::music::mp3_length_ms(&data);
        tracks.push(crate::music::Track {
            data: std::sync::Arc::new(data),
            length_ms,
        });
    }
    tracks
}

#[no_mangle]
pub extern "C" fn host_music_open() -> c_int {
    let a = audio();
    if lock(&a.mixer).music.open {
        return 1;
    }
    let tracks = load_tracks();
    if tracks.is_empty() {
        return 0;
    }
    lock(&a.mixer).music.open(tracks);
    1
}

#[no_mangle]
pub extern "C" fn host_music_close() {
    lock(&audio().mixer).music.close();
}

#[no_mangle]
pub extern "C" fn host_music_stop() -> c_int {
    lock(&audio().mixer).music.stop()
}

#[no_mangle]
pub extern "C" fn host_music_pause() -> c_int {
    lock(&audio().mixer).music.pause()
}

#[no_mangle]
pub extern "C" fn host_music_playing() -> c_int {
    lock(&audio().mixer).music.playing()
}

#[no_mangle]
pub extern "C" fn host_music_track_count() -> c_int {
    lock(&audio().mixer).music.track_count()
}

#[no_mangle]
pub extern "C" fn host_music_track_is_audio(track: c_int) -> c_int {
    let m = lock(&audio().mixer);
    let n = m.music.track_count();
    if n >= 0 && track >= 1 && track <= n {
        1
    } else {
        -1
    }
}

#[no_mangle]
pub extern "C" fn host_music_track_length(track: c_int) -> c_int {
    lock(&audio().mixer).music.track_length(track)
}

#[no_mangle]
pub extern "C" fn host_music_track_start(track: c_int) -> c_int {
    lock(&audio().mixer).music.track_start(track)
}

#[no_mangle]
pub extern "C" fn host_music_current_track() -> c_int {
    lock(&audio().mixer).music.current_track()
}

#[no_mangle]
pub extern "C" fn host_music_position() -> c_int {
    lock(&audio().mixer).music.position()
}

/// Start a play of the span the plan gives. The decoder is opened with the mixer released, so that no slot waits for the audio.
fn music_play(plan: impl FnOnce(&crate::music::Device) -> Option<(i64, i64)>) -> c_int {
    let a = audio();
    let (from, to, k, offset, data, epoch) = {
        let m = lock(&a.mixer);
        let Some((from, to)) = plan(&m.music) else {
            return 0;
        };
        let (k, offset, data, epoch) = m.music.prepare(from);
        (from, to, k, offset, data, epoch)
    };
    let Some(src) = crate::music::Source::open(data, offset) else {
        return 0;
    };
    lock(&a.mixer).music.commit(k, src, from, to, epoch) as c_int
}

#[no_mangle]
pub extern "C" fn host_music_play_tracks(first: c_int, last: c_int) -> c_int {
    music_play(|d| d.plan_tracks(first, last))
}

#[no_mangle]
pub extern "C" fn host_music_play_range(from_ms: c_int, to_ms: c_int) -> c_int {
    music_play(|d| d.plan_range(from_ms, to_ms))
}

#[no_mangle]
pub extern "C" fn host_music_disc_serial() -> c_uint {
    0
}

#[no_mangle]
pub extern "C" fn host_music_find_cd_player() -> *mut c_void {
    std::ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn host_music_close_cd_player(_window: *mut c_void) {}

/// Not a slot of `interfaces/host.h`: the engine tells the host the game directory once, before it opens the music device or
/// makes a sound request, so that the host reads the sound and music files through the files layer (spec 2.1).
#[no_mangle]
pub unsafe extern "C" fn host_window_game_dir_set(path: *const std::os::raw::c_char) -> c_int {
    if path.is_null() {
        return 0;
    }
    let p = std::ffi::CStr::from_ptr(path)
        .to_string_lossy()
        .into_owned();
    crate::requests::set_game_dir(std::path::Path::new(&p));
    1
}
