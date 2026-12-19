//! The `files` imports of the modules: the read half of `interfaces/files.h` over the files crate's namespace.
use super::host::*;
use super::machine::*;
use files::vfs::{LoadOutcome as _L, ReadAtOutcome, ReadOutcome};
use crate::wasm::{Caller, Val};

fn refuse<T>(c: &mut Caller<'_, Host>, name: &str, cause: &str) -> Result<T, crate::wasm::Error> {
    fatal(c, format!("import files.{name}: {cause}"))
}

thread_local! {
    static RECENT: std::cell::RefCell<std::collections::VecDeque<(String, Vec<u8>, i64)>> = Default::default();
}

/// The last file lookups of the modules (diagnostic: they go into the message of a failed run).
pub fn recent() -> String {
    RECENT.with(|r| r.borrow().iter().rev().take(7).map(|(w, n, v)| format!("{w} {} {v}", String::from_utf8_lossy(n))).collect::<Vec<_>>().join("; "))
}

/// `CORE_FILELOG=1`: every name a module looks up, with the result, on stderr.
pub fn flog(what: &str, name: &[u8], res: i64) {
    RECENT.with(|r| {
        let mut r = r.borrow_mut();
        if r.len() >= 48 {
            r.pop_front();
        }
        r.push_back((what.to_string(), name.to_vec(), res));
    });
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("CORE_FILELOG").is_some()) {
        eprintln!("FILELOG {what} {} -> {res}", String::from_utf8_lossy(name));
    }
}

fn check(c: &mut Caller<'_, Host>, name: &str, arg: usize, a: u32, n: usize) -> Result<(), crate::wasm::Error> {
    if !host(c).mem.ok(a, n) {
        return refuse(c, name, &format!("pointer argument {arg} is outside the module memory"));
    }
    Ok(())
}

fn string(c: &mut Caller<'_, Host>, name: &str, arg: usize, a: u32) -> Result<Vec<u8>, crate::wasm::Error> {
    check(c, name, arg, a, 1)?;
    match host(c).mem.cstr(a, 65536) {
        Some(s) => Ok(s),
        None => refuse(c, name, "a string runs past the module memory"),
    }
}

fn fill_record(h: &Host, fd: u32, e: &files::vfs::FindEntry) {
    let m = h.mem;
    let from_archive = matches!(e.source, files::vfs::FindSource::Archive(_));
    let attrs = if from_archive { if e.is_dir() { 0x11 } else { 0x01 } } else { e.attributes };
    m.w32(fd, attrs);
    m.w32(fd + 4, 0);
    m.w32(fd + 8, 0);
    // a disk entry has the file system's write time, which the weapons module tells a loose file by: it is nonzero
    m.w32(fd + 12, if from_archive { 0 } else { 1_000_000_000 });
    m.w32(fd + 16, if e.is_dir() { 0 } else { e.size as u32 });
    let n = e.name.len().min(259);
    m.write(fd + 20, &e.name[..n]);
    m.w8(fd + 20 + n as u32, 0);
}

pub fn resolve(name: &str) -> Option<Native> {
    Some(match name {
        "LengthByName" => |c, p, r| {
            let n = string(c, "LengthByName", 0, au32(p, 0))?;
            let v = host(c).files.as_ref().map(|f| f.length_by_name(&n)).unwrap_or(0);
            flog("LengthByName", &n, v as i64);
            ret_i32(r, v as i32);
            Ok(())
        },
        "ReadAt" => |c, p, r| {
            let (nm, buf, pos, size) = (au32(p, 0), au32(p, 1), ai32(p, 2), ai32(p, 3));
            let n = string(c, "ReadAt", 0, nm)?;
            if size < 1 {
                return refuse(c, "ReadAt", "the buffer size is below 1");
            }
            check(c, "ReadAt", 1, buf, size as usize)?;
            let out = host(c).files.as_ref().map(|f| f.read_at(&n, pos as i64, size as i64));
            flog("ReadAt", &n, size as i64);
            match out {
                Some(ReadAtOutcome::Buffer(b)) => {
                    host(c).mem.write(buf, &b);
                    ret_i32(r, buf as i32);
                }
                Some(ReadAtOutcome::Fatal) => return fatal(c, "an archived chunk could not be unpacked".to_string()),
                _ => ret_i32(r, 0),
            }
            Ok(())
        },
        "FindFirst" => |c, p, r| {
            let (path, fd, state, rec) = (au32(p, 0), au32(p, 1), ai32(p, 2), ai32(p, 3));
            let path = string(c, "FindFirst", 0, path)?;
            if path.len() > 255 {
                return refuse(c, "FindFirst", "a string is longer than 255 bytes");
            }
            check(c, "FindFirst", 1, fd, 280)?;
            if fd == 0 {
                return refuse(c, "FindFirst", "pointer argument 1 is outside the module memory");
            }
            let h = host(c);
            let entries = h.files.as_ref().map(|f| f.find(&path, state as i64, rec as i64)).unwrap_or_default();
            flog("FindFirst", &path, entries.len() as i64);
            if entries.is_empty() {
                ret_i32(r, -1);
                return Ok(());
            }
            let Some(slot) = h.searches.iter().position(|s| s.is_none()) else {
                return refuse(c, "FindFirst", "16 searches are open");
            };
            fill_record(h, fd, &entries[0]);
            h.searches[slot] = Some(Search { entries, next: 1 });
            ret_i32(r, slot as i32 + 1);
            Ok(())
        },
        "FindNext" => |c, p, r| {
            let (hd, fd) = (ai32(p, 0), au32(p, 1));
            check(c, "FindNext", 1, fd, 280)?;
            let h = host(c);
            let slot = (hd - 1) as usize;
            if hd < 1 || slot >= 16 || h.searches[slot].is_none() {
                return refuse(c, "FindNext", &format!("unknown handle {hd}"));
            }
            let s = h.searches[slot].as_mut().unwrap();
            if s.next < s.entries.len() {
                let e = s.entries[s.next].clone();
                s.next += 1;
                fill_record(h, fd, &e);
                ret_i32(r, 0);
            } else {
                ret_i32(r, -1);
            }
            Ok(())
        },
        "FindClose" => |c, p, r| {
            let hd = ai32(p, 0);
            let h = host(c);
            let slot = (hd - 1) as usize;
            if hd < 1 || slot >= 16 || h.searches[slot].is_none() {
                return refuse(c, "FindClose", &format!("unknown handle {hd}"));
            }
            h.searches[slot] = None;
            ret_i32(r, 0);
            Ok(())
        },
        "OpenRead" => |c, p, r| {
            let n = string(c, "OpenRead", 0, au32(p, 0))?;
            let mut v = host(c).files.as_mut().and_then(|f| f.open(&n)).unwrap_or(0);
            if v == 0 && FRONTEND.load(std::sync::atomic::Ordering::Relaxed) && n.len() > 4 && n[n.len() - 4..].eq_ignore_ascii_case(b".OTA") {
                // the campaign menu reads the missions' files before the engine has mounted the archives that hold them: it mounts the rest
                if let Some(f) = host(c).files.as_mut() {
                    super::session::live::mount_all(f);
                    v = f.open(&n).unwrap_or(0);
                }
            }
            flog("OpenRead", &n, v as i64);
            ret_i32(r, v as i32);
            Ok(())
        },
        "Close" => |c, p, r| {
            let hd = ai32(p, 0) as i64;
            let v = host(c).files.as_mut().map(|f| f.close(hd)).unwrap_or(0);
            ret_i32(r, v as i32);
            Ok(())
        },
        "Seek" => |c, p, r| {
            let (hd, pos) = (ai32(p, 0) as i64, ai32(p, 1) as i64);
            let v = host(c).files.as_mut().map(|f| f.seek(hd, pos)).unwrap_or(-1);
            ret_i32(r, v as i32);
            Ok(())
        },
        "Tell" => |c, p, r| {
            let hd = ai32(p, 0) as i64;
            let v = host(c).files.as_ref().map(|f| f.tell(hd)).unwrap_or(0);
            ret_i32(r, v as i32);
            Ok(())
        },
        "Read" => |c, p, r| {
            let (hd, buf, n) = (ai32(p, 0) as i64, au32(p, 1), ai32(p, 2));
            if n > 0 {
                check(c, "Read", 1, buf, n as usize)?;
            }
            let out = host(c).files.as_mut().map(|f| f.read(hd, n as i64));
            match out {
                Some(ReadOutcome::Bytes(b)) => {
                    host(c).mem.write(buf, &b);
                    ret_i32(r, b.len() as i32);
                }
                Some(ReadOutcome::Fatal) => return fatal(c, "an archived chunk could not be unpacked".to_string()),
                _ => ret_i32(r, -1),
            }
            Ok(())
        },
        "Length" => |c, p, r| {
            let hd = ai32(p, 0) as i64;
            let v = host(c).files.as_ref().map(|f| f.length(hd)).unwrap_or(0);
            ret_i32(r, v as i32);
            Ok(())
        },
        "MatchWildcard" => |c, p, r| {
            let s = string(c, "MatchWildcard", 0, au32(p, 0))?;
            let pat = string(c, "MatchWildcard", 1, au32(p, 1))?;
            ret_i32(r, files::vfs::match_wildcard(&s, &pat) as i32);
            Ok(())
        },
        "CountDirectoryEntries" => |c, p, r| {
            let n = string(c, "CountDirectoryEntries", 0, au32(p, 0))?;
            let dirs = ai32(p, 1) != 0;
            let v = host(c).files.as_ref().map(|f| f.count(&n, dirs)).unwrap_or(0);
            ret_i32(r, v as i32);
            Ok(())
        },
        _ => return None,
    })
}

#[allow(dead_code)]
fn _unused(_: _L, _: Val) {}

/// A session that starts at the menus (`play_frontend`).
pub static FRONTEND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
