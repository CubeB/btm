//! The system's clipboard as text, for the multiplayer menus' invite and reply codes (docs/multiplayer-implementation.md, section 10.6).
//!
//! Windows: the Win32 clipboard (`CF_UNICODETEXT`). Elsewhere the system's clipboard programs (Wayland: `wl-paste`/`wl-copy`; X11:
//! `xclip` or `xsel`; macOS: `pbpaste`/`pbcopy`), since winit has no clipboard; with none of them `get` gives None and `set` false,
//! and the menus show the code to be typed. A test knob makes a file stand for the clipboard: with `BTM_CLIPBOARD_FILE` set, `get` reads that file and
//! `set` writes it, and the system's clipboard is not touched.

/// The file that stands for the clipboard, when the test knob names one.
fn knob() -> Option<String> {
    std::env::var("BTM_CLIPBOARD_FILE").ok().filter(|v| !v.is_empty())
}

/// The clipboard's text, or None when it holds none (or there is no clipboard).
pub fn get() -> Option<String> {
    if let Some(f) = knob() {
        return std::fs::read_to_string(f).ok();
    }
    sys::get()
}

/// Puts `text` on the clipboard; false when it could not.
pub fn set(text: &str) -> bool {
    if let Some(f) = knob() {
        return std::fs::write(f, text).is_ok();
    }
    sys::set(text)
}

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 2;

    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalFree(mem: *mut c_void) -> *mut c_void;
        fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
        fn GlobalSize(mem: *mut c_void) -> usize;
    }

    /// Opens the clipboard, trying a few times: another program may hold it for a moment.
    fn open() -> bool {
        for _ in 0..10 {
            if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    }

    pub fn get() -> Option<String> {
        if !open() {
            return None;
        }
        let mut out = None;
        unsafe {
            let h = GetClipboardData(CF_UNICODETEXT);
            if !h.is_null() {
                let p = GlobalLock(h) as *const u16;
                if !p.is_null() {
                    // at most what the block holds, up to its NUL
                    let max = GlobalSize(h) / 2;
                    let mut n = 0;
                    while n < max && *p.add(n) != 0 {
                        n += 1;
                    }
                    out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
                    GlobalUnlock(h);
                }
            }
            CloseClipboard();
        }
        out
    }

    pub fn set(text: &str) -> bool {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        if !open() {
            return false;
        }
        let mut ok = false;
        unsafe {
            EmptyClipboard();
            let h = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
            if !h.is_null() {
                let p = GlobalLock(h) as *mut u16;
                if !p.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                    GlobalUnlock(h);
                    // the clipboard owns the block once it is set
                    ok = !SetClipboardData(CF_UNICODETEXT, h).is_null();
                }
                if !ok {
                    GlobalFree(h);
                }
            }
            CloseClipboard();
        }
        ok
    }
}

#[cfg(not(windows))]
mod sys {
    use std::io::{Read, Write};
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    // Called from the game's frame: a program that hangs (a clipboard owner that never answers) must not freeze it.
    const WAIT: Duration = Duration::from_millis(1500);

    fn on(var: &str) -> bool {
        std::env::var_os(var).is_some_and(|v| !v.is_empty())
    }

    /// The programs to try, in order: each is (paste, copy).
    fn programs() -> Vec<(&'static [&'static str], &'static [&'static str])> {
        let mut v: Vec<(&[&str], &[&str])> = Vec::new();
        if cfg!(target_os = "macos") {
            v.push((&["pbpaste"], &["pbcopy"]));
        }
        if on("WAYLAND_DISPLAY") {
            v.push((&["wl-paste", "--no-newline", "--type", "text"], &["wl-copy", "--type", "text/plain;charset=utf-8"]));
        }
        if on("DISPLAY") {
            v.push((&["xclip", "-selection", "clipboard", "-o"], &["xclip", "-selection", "clipboard", "-i"]));
            v.push((&["xsel", "--clipboard", "--output"], &["xsel", "--clipboard", "--input"]));
        }
        v
    }

    /// Waits for `child` up to `WAIT`; kills it past that. Its exit status, or None.
    fn wait(child: &mut Child) -> Option<std::process::ExitStatus> {
        let end = Instant::now() + WAIT;
        loop {
            match child.try_wait() {
                Ok(Some(st)) => return Some(st),
                Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        }
    }

    fn paste(cmd: &[&str]) -> Option<String> {
        let mut child = Command::new(cmd[0])
            .args(&cmd[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        // read on a thread: a full pipe would otherwise keep the program from exiting
        let mut out = child.stdout.take()?;
        let reader = std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = out.read_to_end(&mut b);
            b
        });
        let st = wait(&mut child)?;
        let bytes = reader.join().ok()?;
        st.success().then(|| String::from_utf8_lossy(&bytes).into_owned())
    }

    fn copy(cmd: &[&str], text: &str) -> bool {
        // stdout and stderr null: wl-copy, xclip and xsel leave a process behind that owns the selection, and it must not hold our pipes
        let Ok(mut child) = Command::new(cmd[0])
            .args(&cmd[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let wrote = child.stdin.take().is_some_and(|mut i| i.write_all(text.as_bytes()).is_ok());
        wait(&mut child).is_some_and(|st| st.success()) && wrote
    }

    pub fn get() -> Option<String> {
        programs().into_iter().find_map(|(p, _)| paste(p))
    }

    pub fn set(text: &str) -> bool {
        programs().into_iter().any(|(_, c)| copy(c, text))
    }
}
