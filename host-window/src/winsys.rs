//! The window: opening it, pumping the window system's messages into events, and showing the last frame.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

use crate::display::Snapshot;
use crate::gpu::{Ahead, Gpu, Screen, Shown};
use crate::input::{MouseKey, EVENT_DESTROY};
use crate::keys;
use crate::platform::{self, HiddenPointer};
use crate::state::{lock, log_line, now_ms, push_simple, shared};

/// What the window holds. The surface goes before the window in the drop order.
pub struct Win {
    pub screen: Screen,
    pub gpu: Gpu,
    pub window: Arc<Window>,
    cursor_visible: bool,
    /// What the platform hides the pointer with.
    hidden_pointer: HiddenPointer,
    /// The serial of the display state that the textures hold.
    shown_serial: u64,
    /// Where the cursor's origin is in the cursor layer.
    shown_origin: (i32, i32),
    grab_refused_logged: bool,
    /// A frame with effects has come, and the fast adapter was asked for.
    asked_faster: bool,
    /// What the first frame with effects needs, being made (`ready_effects`).
    ahead: Option<std::thread::JoinHandle<Ahead>>,
    /// A `host_cursor_set` is moving the pointer to this frame position: the move it makes is not reported.
    suppress: Option<((i32, i32), Instant)>,
    /// Where the pointer last was in the window, in physical pixels.
    pointer: Option<PhysicalPosition<f64>>,
}

impl Win {
    fn fit(&self) -> keys::Fit {
        let s = self.window.inner_size();
        keys::Fit::new(self.gpu.size(), (s.width, s.height))
    }

    fn snapshot(&self) -> Snapshot {
        let pointer = lock(&shared().input).position();
        lock(&shared().display).snapshot(self.shown_serial, self.shown_origin, pointer)
    }
}

/// The last try to show the frame ended with the surface to be made again: the round of the retry that is due and when. The
/// housekeeper shows the frame again then, with back-off (at most `RETRY_CAP_MS` between tries) and with no limit of rounds: the
/// surface is made again and the frame shown again (section 4.9) however long the window system answers outdated or timed out.
/// It belongs to the window that was open: closing or opening a window clears it.
static AGAIN: Mutex<Option<(u32, Instant)>> = Mutex::new(None);
const RETRY_CAP_MS: u64 = 500;

static WIN: Mutex<Option<Win>> = Mutex::new(None);
static MESSAGES: AtomicU64 = AtomicU64::new(0);
/// The window took a new size from the window system: the confinement is asked for again at the next pointer move inside the
/// window, not at once. While someone drags the window's border the pointer is on the border, outside the inner area, and a
/// confinement asked for then pulls it back inside and shrinks the window; no pointer move reaches the window during the drag.
static REGRAB_DUE: AtomicBool = AtomicBool::new(false);
/// Set by the signal handler, which may not allocate: `pump` turns it into the close event.
static CLOSE_SIGNAL: AtomicBool = AtomicBool::new(false);
static SIGNALS_SET: AtomicBool = AtomicBool::new(false);
static OWNER: Mutex<Option<ThreadId>> = Mutex::new(None);

thread_local! {
    static LOOP: RefCell<Option<EventLoop<()>>> = const { RefCell::new(None) };
}

/// The event loop, which the thread that opens the window pumps: any thread, not only the main one (section 4.3, "Threads").
fn new_event_loop() -> Result<EventLoop<()>, winit::error::EventLoopError> {
    let mut b = EventLoop::builder();
    platform::any_thread(&mut b);
    b.build()
}

pub fn win() -> MutexGuard<'static, Option<Win>> {
    lock(&WIN)
}

extern "C" fn on_signal(_: libc::c_int) {
    CLOSE_SIGNAL.store(true, Ordering::SeqCst);
}

/// `SIGINT` and `SIGTERM` are the player's close request.
pub fn install_signals() {
    if SIGNALS_SET.swap(true, Ordering::SeqCst) {
        return;
    }
    unsafe {
        libc::signal(
            libc::SIGINT,
            on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t,
        );
        libc::signal(
            libc::SIGTERM,
            on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t,
        );
    }
}

pub fn has_window() -> bool {
    win().is_some()
}

/// The inner size of the window in physical pixels.
pub fn inner_size() -> Option<(u32, u32)> {
    win().as_ref().map(|w| {
        let s = w.window.inner_size();
        (s.width, s.height)
    })
}

/// The size of the monitor the window is on, in physical pixels.
pub fn monitor_size() -> Option<(u32, u32)> {
    let g = win();
    let w = &g.as_ref()?.window;
    let m = w
        .current_monitor()
        .or_else(|| w.primary_monitor())
        .or_else(|| w.available_monitors().next())?;
    Some((m.size().width, m.size().height))
}

/// The window covers its monitor, or is a window again.
pub fn set_fullscreen(on: bool) {
    if let Some(w) = win().as_ref() {
        w.window
            .set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
    }
}

/// The window's title, as `host_window_open` first set it. Where the window system shows no title this does nothing.
pub fn set_title(title: &str) {
    if let Some(w) = win().as_ref() {
        w.window.set_title(title);
    }
}

/// The pixel of the frame as the game made it that is seen at a pixel of the frame as it is shown: another one only while the
/// effects of the frame on the screen move its view (`fx::Tilt`).
pub fn picture_position(x: i32, y: i32) -> (i32, i32) {
    let g = win();
    let Some((t, w)) = g.as_ref().and_then(|w| Some((w.gpu.tilt()?, w))) else { return (x, y) };
    let size = w.gpu.size();
    t.pointer((x, y), (size.0 as i32, size.1 as i32))
}

/// Queues the wheel's and the middle button's events too, for the client scripts (`specs/host-window.md`, section 4.6).
pub fn set_scripts(on: bool) {
    lock(&shared().input).set_scripts(on);
}

/// Frames with effects may come: what the first of them needs is made ready on a thread, and the window goes over to the fast adapter once
/// that is done, so that the first frame is shown without a wait. To be called again and again until frames with effects come.
pub fn ready_effects() {
    let mut guard = win();
    let Some(w) = guard.as_mut().filter(|w| !w.asked_faster) else { return };
    match &w.ahead {
        None => w.ahead = std::thread::Builder::new().name("fx-ready".into()).spawn(w.gpu.ahead()).ok(),
        Some(t) if !t.is_finished() => {}
        Some(_) => {
            if go_faster(w) {
                let snap = w.snapshot();
                show(w, snap, false, 0);
            }
        }
    }
}

/// Moves the window to the fast adapter, once. True: the adapter is a new one, which has nothing yet: all is to be sent again.
fn go_faster(w: &mut Win) -> bool {
    w.asked_faster = true;
    let ahead = w.ahead.take().and_then(|t| t.join().ok()).unwrap_or(Ahead::Nothing);
    let went = w.screen.faster(&mut w.gpu, ahead);
    if went {
        (w.shown_serial, w.shown_origin) = (u64::MAX, (0, 0));
    }
    went
}

/// What `set_scripts` last set.
pub fn scripts() -> bool {
    lock(&shared().input).scripts()
}

pub fn toggle_fullscreen() {
    let on = win()
        .as_ref()
        .is_some_and(|w| w.window.fullscreen().is_some());
    set_fullscreen(!on);
}

/// The frame takes another size, blank until the next present; `host_display_mode_set` takes 640 by 480 back. A window smaller than
/// the frame asks to grow to it.
pub fn resize_frame(width: u32, height: u32) {
    lock(&shared().display).resize(width as usize, height as usize);
    if let Some(w) = win().as_mut() {
        let s = w.window.inner_size();
        if w.window.fullscreen().is_none()
            && !keys::scaled()
            && (s.width < width || s.height < height)
        {
            let size = PhysicalSize::new(s.width.max(width), s.height.max(height));
            // Where the size is taken at once, no `Resized` follows; macOS takes it at once and loses the event outside a pump.
            let now = w.window.request_inner_size(size);
            #[cfg(target_os = "macos")]
            let now = now.or_else(|| Some(w.window.inner_size()));
            if let Some(now) = now {
                w.screen.resize(&w.gpu, now.width, now.height);
                regrab(w);
            }
        }
        // A pointer that lies still is over another pixel of the new frame (section 4.5).
        if let Some(p) = w.pointer {
            let s = w.window.inner_size();
            let (x, y) = keys::Fit::new((width, height), (s.width, s.height)).pointer_to_frame(p.x, p.y);
            lock(&shared().input).mouse_move(x, y, now_ms());
        }
    }
    redraw();
}

/// Fail as section 4.9 says: log, write to standard error and end the program with status 1.
fn die(cause: &str) -> ! {
    log_line(cause);
    eprintln!("{cause}");
    crate::slots::end_program(1)
}

/// `host_window_open`. Returns false when a window is open already.
pub fn open(title: &str) -> bool {
    install_signals();
    if win().is_some() {
        return false;
    }
    *lock(&AGAIN) = None;
    if let Some(why) = platform::no_display_server() {
        die(why);
    }
    let created = LOOP.with(|l| {
        let mut l = l.borrow_mut();
        if l.is_none() {
            match new_event_loop() {
                Ok(e) => *l = Some(e),
                Err(e) => die(&format!("no display server: {e}")),
            }
        }
        let el = l.as_ref().unwrap();
        let attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(PhysicalSize::new(640, 480))
            .with_min_inner_size(PhysicalSize::new(640, 480))
            .with_resizable(true);
        #[allow(deprecated)]
        el.create_window(attrs).map(|w| (w, platform::hidden_pointer(el)))
    });
    let (window, hidden_pointer) = match created {
        Ok((w, h)) => (Arc::new(w), h),
        Err(e) => die(&format!("the window could not be opened: {e}")),
    };
    // The largest whole multiple of 640 by 480 that fits the monitor beside the window's frame, and at least that size.
    if let Some(m) = window
        .current_monitor()
        .or_else(|| window.primary_monitor())
    {
        let (fw, fh) = platform::frame_size(&window);
        let room = (m.size().width.saturating_sub(fw), m.size().height.saturating_sub(fh));
        let f = keys::factor((640, 480), room);
        let _ = window.request_inner_size(PhysicalSize::new(640 * f, 480 * f));
        platform::place(&window, &m, (640 * f + fw, 480 * f + fh));
    }
    let size = window.inner_size();
    let (gpu, screen) = match Screen::new(window.clone(), (size.width, size.height)) {
        Ok(x) => x,
        Err(e) => die(&e.to_string()),
    };
    *lock(&OWNER) = Some(std::thread::current().id());
    *win() = Some(Win {
        screen,
        gpu,
        window,
        cursor_visible: true,
        hidden_pointer,
        shown_serial: u64::MAX,
        shown_origin: (0, 0),
        grab_refused_logged: false,
        asked_faster: false,
        ahead: None,
        suppress: None,
        pointer: None,
    });
    // The first frame shown is the one that was last presented (black before any).
    redraw();
    start_housekeeper();
    true
}

static HOUSEKEEPER: AtomicBool = AtomicBool::new(false);

/// A thread that shows a changed palette or a written frame on the screen every 50 ms (section 4.4: within 100 ms), whether
/// or not the game pumps the events. Where only the window's own thread may call on the window, the pump alone does this.
fn start_housekeeper() {
    if !platform::CALLS_FROM_ANY_THREAD || HOUSEKEEPER.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("host-redraw".into())
        .spawn(|| loop {
            std::thread::sleep(Duration::from_millis(50));
            if has_window() {
                // The front frame is the game's to write: it is read only by the game's own pump (see `pump`).
                housekeeping(false);
            }
        });
    if spawned.is_err() {
        HOUSEKEEPER.store(false, Ordering::SeqCst);
    }
}

/// `host_window_close`.
pub fn close() {
    let had = win().take().is_some();
    *lock(&AGAIN) = None;
    if had {
        lock(&shared().input).window_closed();
        push_simple(EVENT_DESTROY, 0);
    }
}

/// Drop the window with no event (the program is ending).
pub fn close_silently() {
    // The program may be ending from inside a redraw, which holds the window.
    if let Ok(mut g) = WIN.try_lock() {
        g.take();
        *lock(&AGAIN) = None;
    }
}

/// Show the last frame again, with the cursor. The display's state is copied out, so that the display lock is not held while
/// the frame is drawn and presented (a present on a vertical-sync surface can wait).
pub fn redraw() {
    redraw_from(false);
}

/// Show what a present just made: the same as `redraw`, and the attempt at the surface is the present's.
pub fn redraw_presented() {
    redraw_from(true);
}

fn redraw_from(from_present: bool) {
    // The snapshot is taken with the window held, so that two threads showing a frame cannot show the older one last.
    let mut guard = win();
    let Some(w) = guard.as_mut() else { return };
    let snap = w.snapshot();
    show(w, snap, from_present, 0);
}

/// Draw a cursor that follows the pointer where the pointer is now.
fn follow_pointer() {
    let pointer = lock(&shared().input).position();
    let moved = win().as_ref().is_some_and(|w| w.shown_origin != pointer);
    if moved && lock(&shared().display).cursor_follows_pointer() {
        redraw();
    }
}

/// The housekeeper's retry of a surface that was to be made again, when its time has come: one try, and the window is not
/// waited for (a present or a pump may hold it).
fn retry_surface() {
    let round = match AGAIN.try_lock().as_deref() {
        Ok(Some((r, at))) if Instant::now() >= *at => *r,
        _ => return,
    };
    let Ok(mut guard) = WIN.try_lock() else {
        return;
    };
    let Some(w) = guard.as_mut() else { return };
    let snap = w.snapshot();
    show(w, snap, false, round);
}

/// `round` is 0 for a first show and the number of the retry for the housekeeper's (one try).
fn show(w: &mut Win, mut snap: Snapshot, from_present: bool, round: u32) {
    if !w.asked_faster && snap.frame.as_ref().is_some_and(|f| f.fx.is_some()) && go_faster(w) {
        snap = w.snapshot();
    }
    if w.cursor_visible != snap.windowed {
        platform::show_pointer(&w.window, &w.hidden_pointer, snap.windowed);
        w.cursor_visible = snap.windowed;
    }
    if let Some(f) = snap.frame {
        w.gpu.resize(f.size);
        w.gpu.upload_palette(&f.palette);
        w.gpu.upload_frame(&f.pixels, f.under.as_deref());
        w.gpu.convert_frame();
        w.gpu.effects(f.fx.as_deref(), false);
        w.shown_serial = snap.serial;
    }
    if let Some(c) = snap.cursor {
        w.gpu.set_cursor(&c);
        w.shown_origin = snap.cursor_origin;
    }
    // A surface made again shows the frame again; when three tries in a row did not (the window system kept answering that the
    // surface is outdated or timed out) the housekeeper tries again with back-off, since the display has no change to make it
    // redraw.
    let tries = if round == 0 { 3 } else { 1 };
    let mut done = false;
    for _ in 0..tries {
        match w.screen.show(&mut w.gpu, true, from_present) {
            Shown::Again => continue,
            Shown::Dead(why) => die(&format!("the graphics adapter is lost: {why}")),
            Shown::Done | Shown::Skipped => {
                done = true;
                break;
            }
        }
    }
    *lock(&AGAIN) = if done {
        None
    } else {
        let wait = (50u64 << round.min(8)).min(RETRY_CAP_MS);
        Some((
            round.saturating_add(1),
            Instant::now() + Duration::from_millis(wait),
        ))
    };
    if let Some(why) = crate::gpu::take_failure() {
        die(&format!("the graphics adapter is lost: {why}"));
    }
}

fn grab(w: &mut Win) {
    if let Err(e) = w.window.set_cursor_grab(CursorGrabMode::Confined) {
        if !w.grab_refused_logged {
            w.grab_refused_logged = true;
            log_line(&format!(
                "the pointer cannot be confined to the window: {e}"
            ));
        }
    }
}

/// The window took a new size: ask again for the confinement while the window has the focus. On Windows the request is a
/// rectangle of the screen, taken when it is made, so a window that grows (the 640 by 480 menus to a larger match) would keep
/// the pointer in its old area until the focus comes back (section 4.5: the host asks again where the window system has
/// dropped the request).
fn regrab(w: &mut Win) {
    if lock(&shared().input).focus() {
        grab(w);
    }
}

fn ungrab(w: &mut Win) {
    let _ = w.window.set_cursor_grab(CursorGrabMode::None);
}

/// `host_cursor_set`: move the pointer to the centre of frame pixel `(x, y)` when the platform lets a program do it.
pub fn warp_pointer(x: i32, y: i32) {
    let mut g = win();
    let Some(w) = g.as_mut() else { return };
    let fit = w.fit();
    let (px, py) = fit.frame_to_pointer(x, y);
    w.suppress = Some((
        fit.clamp_to_frame(x, y),
        Instant::now() + Duration::from_millis(200),
    ));
    if w.window
        .set_cursor_position(PhysicalPosition::new(px, py))
        .is_err()
    {
        w.suppress = None;
    }
}

pub fn has_focus() -> bool {
    lock(&shared().input).focus()
}

struct App;

impl ApplicationHandler for App {
    fn resumed(&mut self, _: &ActiveEventLoop) {}

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        MESSAGES.fetch_add(1, Ordering::SeqCst);
        handle(event);
    }
}

fn handle(event: WindowEvent) {
    let s = shared();
    match event {
        WindowEvent::CloseRequested => crate::state::ask_close(),
        WindowEvent::Focused(gained) => {
            lock(&s.input).set_focus(gained, now_ms());
            let mut g = win();
            if let Some(w) = g.as_mut() {
                if gained {
                    grab(w);
                } else {
                    ungrab(w);
                }
            }
        }
        WindowEvent::Occluded(false) => {
            {
                let mut g = win();
                if let Some(w) = g.as_mut() {
                    if lock(&s.input).focus() {
                        grab(w);
                    }
                }
            }
            redraw();
        }
        WindowEvent::Resized(size) => {
            {
                let mut g = win();
                if let Some(w) = g.as_mut() {
                    w.screen.resize(&w.gpu, size.width, size.height);
                    REGRAB_DUE.store(true, Ordering::SeqCst);
                }
            }
            redraw();
        }
        WindowEvent::RedrawRequested => redraw(),
        WindowEvent::CursorMoved { position, .. } => {
            let (x, y, swallow) = {
                let mut g = win();
                let Some(w) = g.as_mut() else { return };
                if REGRAB_DUE.swap(false, Ordering::SeqCst) {
                    regrab(w);
                }
                w.pointer = Some(position);
                let (x, y) = w.fit().pointer_to_frame(position.x, position.y);
                let swallow = match w.suppress.take() {
                    Some((p, until)) if p == (x, y) && Instant::now() < until => true,
                    Some((p, until)) if Instant::now() < until => {
                        w.suppress = Some((p, until));
                        false
                    }
                    _ => false,
                };
                (x, y, swallow)
            };
            if swallow {
                lock(&s.input).set_position(x, y);
            } else {
                lock(&s.input).mouse_move(x, y, now_ms());
            }
        }
        WindowEvent::MouseInput { state, button, .. } => {
            let key = match button {
                MouseButton::Left => MouseKey::Left,
                MouseButton::Right => MouseKey::Right,
                MouseButton::Middle => MouseKey::Middle,
                _ => return,
            };
            lock(&s.input).mouse_button(key, state == ElementState::Pressed, now_ms());
        }
        WindowEvent::MouseWheel { delta, .. } => {
            /// A touchpad's pixels that count as a wheel's step.
            const PIXELS: f64 = 40.0;
            let steps = match delta {
                MouseScrollDelta::LineDelta(_, y) => y as f64,
                MouseScrollDelta::PixelDelta(p) => p.y / PIXELS,
            };
            lock(&s.input).wheel(steps, now_ms());
        }
        WindowEvent::KeyboardInput {
            event,
            is_synthetic,
            ..
        } => {
            // The events the window system makes for the keys held when the focus goes and comes are dropped.
            if is_synthetic {
                return;
            }
            key(&event);
        }
        _ => {}
    }
}

fn key(ev: &KeyEvent) {
    let code = match ev.physical_key {
        PhysicalKey::Code(c) => Some(c),
        PhysicalKey::Unidentified(_) => None,
    };
    let base = match ev.key_without_modifiers() {
        Key::Character(s) if s.chars().count() == 1 => s.chars().next(),
        _ => None,
    };
    let vk = keys::virtual_key(code, base);
    let altgr = code == Some(KeyCode::AltRight) && ev.logical_key == Key::Named(NamedKey::AltGraph);
    let text = ev.text.as_ref().map(|t| t.as_str());
    lock(&shared().input).key(
        code,
        vk,
        ev.state == ElementState::Pressed,
        text,
        altgr,
        now_ms(),
    );
}

fn take_close_signal() {
    if CLOSE_SIGNAL.swap(false, Ordering::SeqCst) {
        crate::state::ask_close();
    }
}

/// `host_pump_events`.
pub fn pump(wait: bool) -> i32 {
    install_signals();
    let s = shared();
    if s.quit.swap(false, Ordering::SeqCst) {
        return 0;
    }
    take_close_signal();
    let ours = *lock(&OWNER) == Some(std::thread::current().id()) && has_window();
    if !ours {
        // Another thread than the window's: nothing to pump, but a wait still ends on a queued event, a quit or a close.
        if wait && has_window() {
            while !s.quit.load(Ordering::SeqCst) && lock(&s.input).queued() == 0 {
                std::thread::sleep(Duration::from_millis(5));
                take_close_signal();
            }
        }
        if has_window() {
            housekeeping(true);
        }
        return if s.quit.swap(false, Ordering::SeqCst) {
            0
        } else {
            1
        };
    }
    let mut app = App;
    loop {
        let before = MESSAGES.load(Ordering::SeqCst);
        let idle = wait && !s.quit.load(Ordering::SeqCst) && lock(&s.input).queued() == 0;
        let timeout = if idle {
            Duration::from_millis(5)
        } else {
            Duration::ZERO
        };
        LOOP.with(|l| {
            if let Some(el) = l.borrow_mut().as_mut() {
                let _ = el.pump_app_events(Some(timeout), &mut app);
            }
        });
        housekeeping(true);
        follow_pointer();
        take_close_signal();
        if !wait
            || s.quit.load(Ordering::SeqCst)
            || lock(&s.input).queued() > 0
            || MESSAGES.load(Ordering::SeqCst) != before
        {
            break;
        }
    }
    if s.quit.swap(false, Ordering::SeqCst) {
        return 0;
    }
    1
}

/// What the caller wrote into the frame on the screen and a palette that changed are shown within 100 ms.
///
/// The front frame is written through the pointer of `host_frame_lock` with no lock held, so it is copied only by a thread
/// that pumps (`front`), whichever thread that is (section 4.4: while the program pumps), never by the housekeeper.
fn housekeeping(front: bool) {
    let changed = {
        let mut d = lock(&shared().display);
        (front && d.refresh_front()) | d.refresh_palette()
    };
    if changed {
        redraw();
    } else {
        retry_surface();
    }
}

/// Native window and frame hooks for the smoke check.
pub mod hooks {
    use super::*;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// The frame texture as 4 bytes a pixel, before the cursor and before scaling.
    pub fn read_frame_texture() -> Option<Vec<u8>> {
        win().as_ref().map(|w| w.gpu.read_frame_texture())
    }

    /// The frame texture drawn through the scaling pass at factor `f` into an off-screen target, read back.
    pub fn scaled_frame(f: u32) -> Option<Vec<u8>> {
        win().as_mut().map(|w| w.gpu.scaled_frame(f))
    }

    /// The X window id of the window.
    pub fn native_window_id() -> Option<u64> {
        let g = win();
        let w = g.as_ref()?;
        match w.window.window_handle().ok()?.as_raw() {
            RawWindowHandle::Xlib(h) => Some(h.window as u64),
            RawWindowHandle::Xcb(h) => Some(h.window.get() as u64),
            _ => None,
        }
    }

    /// Make the next attempt at the window's surface that a present makes have this outcome (lost, outdated, timed out, or the
    /// adapter lost for good). Only with the cargo feature `fixtures`.
    #[cfg(feature = "fixtures")]
    pub fn arm_surface_outcome(o: crate::gpu::Outcome) {
        crate::gpu::arm(o);
    }

    pub fn adapter_name() -> Option<String> {
        win().as_ref().map(|w| {
            let i = w.gpu.adapter.get_info();
            format!("{} ({:?})", i.name, i.backend)
        })
    }
}
