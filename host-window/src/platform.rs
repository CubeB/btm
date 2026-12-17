//! What the window systems the host runs on do differently: X11 and Wayland in `unix`, Windows in `windows`. The rest of
//! the crate is the same code on both.

#[cfg(not(windows))]
pub use unix::*;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
mod unix {
    use std::ffi::CStr;

    use winit::event_loop::{EventLoop, EventLoopBuilder};
    use winit::monitor::MonitorHandle;
    use winit::platform::{wayland::EventLoopBuilderExtWayland, x11::EventLoopBuilderExtX11};
    use winit::window::Window;

    /// What hides the pointer: the window system's own request, which needs nothing kept.
    pub struct HiddenPointer;

    /// Lets a thread other than the main one own the event loop.
    pub fn any_thread(b: &mut EventLoopBuilder<()>) {
        EventLoopBuilderExtX11::with_any_thread(b, true);
        EventLoopBuilderExtWayland::with_any_thread(b, true);
    }

    /// Why no window can be opened, when the environment already says so.
    pub fn no_display_server() -> Option<&'static str> {
        let unset = std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none();
        unset.then_some("no display server: neither DISPLAY nor WAYLAND_DISPLAY is set")
    }

    pub fn hidden_pointer(_: &EventLoop<()>) -> HiddenPointer {
        HiddenPointer
    }

    pub fn show_pointer(window: &Window, _: &HiddenPointer, visible: bool) {
        window.set_cursor_visible(visible);
    }

    /// The part of the monitor that the window's frame takes: none, since the window manager fits the window to the screen.
    pub fn frame_size(_: &Window) -> (u32, u32) {
        (0, 0)
    }

    /// The window manager places the window.
    pub fn place(_: &Window, _: &MonitorHandle, _: (u32, u32)) {}

    /// The name of the account the host runs under, when the environment does not give it.
    pub fn account_name() -> Option<String> {
        // SAFETY: `getpwuid` gives NULL or a record whose name is a C string that lives until the next call of its family.
        unsafe {
            let pw = libc::getpwuid(libc::getuid());
            if pw.is_null() {
                None
            } else {
                Some(CStr::from_ptr((*pw).pw_name).to_string_lossy().into_owned())
            }
        }
    }
}

#[cfg(windows)]
mod windows {
    use winit::dpi::PhysicalPosition;
    use winit::event_loop::{EventLoop, EventLoopBuilder};
    use winit::monitor::MonitorHandle;
    use winit::platform::windows::EventLoopBuilderExtWindows;
    use winit::window::{CursorIcon, CustomCursor, Window};

    /// What hides the pointer: a cursor of clear pixels. `winit` holds a pointer that is both hidden and confined at one
    /// pixel, the window's middle, so it would never move; a pointer shown as nothing is confined to the whole inner area.
    pub struct HiddenPointer(Option<CustomCursor>);

    /// Lets a thread other than the main one own the event loop.
    pub fn any_thread(b: &mut EventLoopBuilder<()>) {
        b.with_any_thread(true);
    }

    /// Why no window can be opened, when the environment already says so: it never does here.
    pub fn no_display_server() -> Option<&'static str> {
        None
    }

    pub fn hidden_pointer(el: &EventLoop<()>) -> HiddenPointer {
        const SIDE: u16 = 16;
        let clear = vec![0u8; 4 * SIDE as usize * SIDE as usize];
        #[allow(deprecated)]
        HiddenPointer(CustomCursor::from_rgba(clear, SIDE, SIDE, 0, 0).ok().map(|c| el.create_custom_cursor(c)))
    }

    pub fn show_pointer(window: &Window, hidden: &HiddenPointer, visible: bool) {
        match &hidden.0 {
            Some(_) if visible => window.set_cursor(CursorIcon::Default),
            Some(clear) => window.set_cursor(clear.clone()),
            // No clear cursor could be made: the pointer stays as it is, and moves.
            None => {}
        }
    }

    /// The part of the monitor that the window's frame takes. Nothing shrinks a window to the screen here, so the size the
    /// window opens at leaves room for its title bar and borders.
    pub fn frame_size(window: &Window) -> (u32, u32) {
        let (outer, inner) = (window.outer_size(), window.inner_size());
        (outer.width.saturating_sub(inner.width), outer.height.saturating_sub(inner.height))
    }

    /// Puts the window, frame and all, at the monitor's middle.
    pub fn place(window: &Window, monitor: &MonitorHandle, outer: (u32, u32)) {
        let (size, at) = (monitor.size(), monitor.position());
        let x = size.width.saturating_sub(outer.0) / 2;
        let y = size.height.saturating_sub(outer.1) / 2;
        window.set_outer_position(PhysicalPosition::new(at.x + x as i32, at.y + y as i32));
    }

    /// The name of the account the host runs under, when the environment does not give it: `USERNAME` is the only source.
    pub fn account_name() -> Option<String> {
        None
    }
}
