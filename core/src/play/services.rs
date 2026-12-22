//! The `services` imports of the modules (docs/module-abi.md, 9.3).
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::Module;
use crate::wasm::{Caller, Val};

fn refuse<T>(c: &mut Caller<'_, Host>, name: &str, cause: &str) -> Result<T, crate::wasm::Error> {
    fatal(c, format!("import {name}: {cause}"))
}

/// Checks that `n` bytes at `a` are inside the memory.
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

pub fn resolve(name: &str) -> Option<Native> {
    Some(match name {
        "GameRand" => |c, p, r| {
            let s = ai32(p, 0) as i64;
            let v = host(c).rng.game_rand(s).0;
            ret_i32(r, v as i32);
            Ok(())
        },
        "RandomInt" => |c, p, r| {
            let h = host(c);
            let v = h.rng.random_int(ai32(p, 0));
            h.mem.w32(h.sim + L::SimGlobals::g_randomSeed, h.rng.seed);
            ret_i32(r, v as i32);
            Ok(())
        },
        "FatalError" => |c, p, _| {
            let a = au32(p, 0);
            let m = host(c).mem;
            let mut s = m.cstr(a, 699).unwrap_or_default();
            s.truncate(699);
            fatal(c, String::from_utf8_lossy(&s).into_owned())
        },
        "BuildDataPath" => build_data_path,
        "TdfFile_Construct" => |c, p, _| {
            let a = au32(p, 0);
            check(c, "TdfFile_Construct", 0, a, 12)?;
            host(c).mem.fill(a, 12, 0);
            Ok(())
        },
        "TdfFile_Destruct" => |c, p, _| {
            let a = au32(p, 0);
            check(c, "TdfFile_Destruct", 0, a, 12)?;
            host(c).mem.fill(a, 12, 0);
            Ok(())
        },
        "TdfFile_LoadFile" => tdf_load,
        "TdfFile_SelectRecord" => tdf_select,
        "TdfRecord_GetFieldInt" => |c, p, r| {
            let (rec, key, def) = (au32(p, 0), au32(p, 1), ai32(p, 2));
            let key = string(c, "TdfRecord_GetFieldInt", 1, key)?;
            let v = tdf_section(c, "TdfRecord_GetFieldInt", rec)?.map(|s| s.int_value(&key, def)).unwrap_or(def);
            ret_i32(r, v);
            Ok(())
        },
        "TdfRecord_GetFieldDouble" => |c, p, r| {
            let (rec, key, def) = (au32(p, 0), au32(p, 1), af64(p, 2));
            let key = string(c, "TdfRecord_GetFieldDouble", 1, key)?;
            let v = tdf_section(c, "TdfRecord_GetFieldDouble", rec)?.map(|s| s.float_value(&key, def)).unwrap_or(def);
            r[0] = crate::wasm::val_f64(v);
            Ok(())
        },
        "TdfRecord_GetFieldString" => |c, p, r| {
            let (rec, dst, key, size, def) = (au32(p, 0), au32(p, 1), au32(p, 2), ai32(p, 3), au32(p, 4));
            let key = string(c, "TdfRecord_GetFieldString", 2, key)?;
            if size < 1 {
                return refuse(c, "TdfRecord_GetFieldString", "the buffer size is below 1");
            }
            check(c, "TdfRecord_GetFieldString", 1, dst, size as usize)?;
            let defv = string(c, "TdfRecord_GetFieldString", 4, def)?;
            let found = tdf_section(c, "TdfRecord_GetFieldString", rec)?.and_then(|s| s.first_value(&key).map(|v| v.to_vec()));
            let (text, ok) = match found {
                Some(t) => (t, 1),
                None => (defv, 0),
            };
            let n = text.len().min(size as usize - 1);
            let m = host(c).mem;
            m.write(dst, &text[..n]);
            m.w8(dst + n as u32, 0);
            ret_i32(r, ok);
            Ok(())
        },
        "HapiBank_OpenAccount" | "HapiBank_SetIntegerItem" | "HapiBank_GetIntegerItem" => |_, _, r| {
            ret_i32(r, 0);
            Ok(())
        },
        "SimAlloc" => |c, p, r| alloc(c, "SimAlloc", ai32(p, 0) as u32, r),
        "SimAllocTagged" => |c, p, r| alloc(c, "SimAllocTagged", ai32(p, 1) as u32, r),
        "SimFree" => |c, p, _| {
            let a = au32(p, 0);
            if a != 0 {
                host(c).sim_free(a);
            }
            Ok(())
        },
        "SimRealloc" => |c, p, r| {
            let (a, n) = (au32(p, 0), ai32(p, 1) as u32);
            let h = host(c);
            if a == 0 {
                return alloc(c, "SimRealloc", n, r);
            }
            let Some(old) = h.alloc_live.get(&a).copied() else {
                ret_i32(r, 0);
                return Ok(());
            };
            if n == 0 {
                h.sim_free(a);
                ret_i32(r, 0);
                return Ok(());
            }
            let want = n.wrapping_add(7) & !7;
            if want <= old {
                ret_i32(r, a as i32);
                return Ok(());
            }
            match h.sim_alloc(n) {
                Ok(na) => {
                    h.mem.copy(na, a, old as usize);
                    h.sim_free(a);
                    ret_i32(r, na as i32);
                    Ok(())
                }
                Err(m) => fatal(c, m),
            }
        },
        "LoadAlloc" => |c, p, r| {
            let n = ai32(p, 0) as u32;
            let h = host(c);
            if h.load_depth == 0 {
                return fatal(c, "load_data: LoadAlloc outside a load".to_string());
            }
            match h.load_alloc(n) {
                Ok(a) => {
                    ret_i32(r, a as i32);
                    Ok(())
                }
                Err(m) => {
                    // the message is the spec's; what did not fit goes to the standard error
                    let by = h.stack.last().map(|(m, f)| format!("{m:?}.{f}")).unwrap_or_default();
                    eprintln!(
                        "load_data: {by} asked for {n} bytes with {} MiB of the load data's {} MiB in use",
                        h.load_in_use() >> 20,
                        (LOAD_SIZE as u64 + (h.load_end - LOAD_MORE_BASE) as u64) >> 20
                    );
                    fatal(c, m)
                }
            }
        },
        "RecordSimEvent" => record_sim_event,
        "SimCaptureAlloc" => |c, p, r| {
            let (bytes, off) = (ai32(p, 0), au32(p, 1));
            check(c, "SimCaptureAlloc", 1, off, 4)?;
            if off == 0 || bytes < 0 {
                ret_i32(r, 0);
                return Ok(());
            }
            let want = (bytes as u32).wrapping_add(7) & !7;
            let h = host(c);
            if h.arena_top as u64 + want as u64 > h.arena_size as u64 {
                return refuse(c, "SimCaptureAlloc", "the radar arena has no room");
            }
            let at = h.arena_top;
            h.arena_top += want;
            let a = h.arena_base + at;
            h.mem.fill(a, want as usize, 0);
            h.mem.w32(off, at);
            ret_i32(r, a as i32);
            Ok(())
        },
        "GetGafFrame" => |c, p, r| {
            let (t, i) = (au32(p, 0), ai32(p, 1));
            check(c, "GetGafFrame", 0, t, 1)?;
            let m = host(c).mem;
            let v = if t == 0 || i < 0 || i >= m.r16(t) as i32 { 0 } else { m.r32(t + 40 + 8 * i as u32) };
            ret_i32(r, v as i32);
            Ok(())
        },
        "InitGafSequence" => |c, p, _| {
            let (cur, anim, index) = (au32(p, 0), au32(p, 1), ai32(p, 2));
            check(c, "InitGafSequence", 0, cur, 12)?;
            check(c, "InitGafSequence", 1, anim, 1)?;
            if cur == 0 || anim == 0 || index < 0 {
                return Ok(());
            }
            let m = host(c).mem;
            let count = m.r16(anim) as i32;
            let idx = if index < count { index } else { 0 };
            let dur = m.r32(anim + 40 + 8 * idx as u32 + 4) as u16;
            m.w16(cur, idx as u16);
            m.w16(cur + 2, dur);
            m.w8(cur + 4, m.r8(anim + 2));
            m.w32(cur + 8, anim);
            Ok(())
        },
        "StepGafSequence" => |c, p, r| {
            let cur = au32(p, 0);
            check(c, "StepGafSequence", 0, cur, 12)?;
            if cur == 0 {
                ret_i32(r, 0);
                return Ok(());
            }
            let m = host(c).mem;
            let (idx, ticks, anim) = (m.r16(cur), m.r16(cur + 2), m.r32(cur + 8));
            if anim == 0 {
                ret_i32(r, 0);
                return Ok(());
            }
            if ticks >= 2 {
                m.w16(cur + 2, ticks - 1);
                ret_i32(r, 0);
                return Ok(());
            }
            let count = m.r16(anim) as u32;
            let lp = m.r8(anim + 2);
            let next = idx as u32 + 1;
            if next < count {
                m.w16(cur, next as u16);
                m.w16(cur + 2, m.r32(anim + 40 + 8 * next + 4) as u16);
            } else if lp != 0 && count > 0 {
                m.w16(cur, 0);
                m.w16(cur + 2, m.r32(anim + 40 + 4) as u16);
            } else {
                m.w32(cur + 8, 0);
            }
            ret_i32(r, 1);
            Ok(())
        },
        "GetGafSequenceFrame" => |c, p, r| {
            let cur = au32(p, 0);
            check(c, "GetGafSequenceFrame", 0, cur, 12)?;
            let m = host(c).mem;
            let mut v = 0;
            if cur != 0 {
                let (idx, anim) = (m.r16(cur) as u32, m.r32(cur + 8));
                if anim != 0 && idx < m.r16(anim) as u32 {
                    v = m.r32(anim + 40 + 8 * idx);
                }
            }
            ret_i32(r, v as i32);
            Ok(())
        },
        "GetCobChecksum" => |_, _, r| {
            ret_i32(r, 0);
            Ok(())
        },
        "GetSlotDpid" => |c, p, r| {
            ret_i32(r, slot_dpid(host(c), ai32(p, 0)));
            Ok(())
        },
        "FindSlotByDpid" => |c, p, r| {
            let id = ai32(p, 0);
            let h = host(c);
            let v = if id == -1 { 10 } else { (0..10).find(|s| slot_dpid(h, *s) == id).unwrap_or(10) };
            ret_i32(r, v);
            Ok(())
        },
        "SchedPassDeliver" => |c, p, _| {
            let id = ai32(p, 0);
            if (1..=14).contains(&id) {
                let m = Module::INBOX_ORDER[id as usize];
                deliver_inbox(c, m)?;
            }
            Ok(())
        },
        "Emit" => emit,
        _ => return None,
    })
}

fn slot_dpid(h: &Host, slot: i32) -> i32 {
    if !(0..=10).contains(&slot) {
        return -1;
    }
    let p = h.game + L::Game::players + slot as u32 * L::Player::SIZE;
    if h.mem.r8(p + L::Player::type_) == 0 {
        return -1;
    }
    h.mem.r32(p + L::Player::id) as i32
}

fn alloc(c: &mut Caller<'_, Host>, _name: &str, n: u32, r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    match host(c).sim_alloc(n) {
        Ok(a) => {
            ret_i32(r, a as i32);
            Ok(())
        }
        Err(m) => fatal(c, m),
    }
}

fn build_data_path(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (buf, dir, name, ext) = (au32(p, 0), au32(p, 1), au32(p, 2), au32(p, 3));
    let dir = string(c, "BuildDataPath", 1, dir)?;
    let name = string(c, "BuildDataPath", 2, name)?;
    let ext = string(c, "BuildDataPath", 3, ext)?;
    let mut path = dir;
    path.push(b'\\');
    path.extend_from_slice(&name);
    path.push(b'.');
    path.extend_from_slice(&ext);
    check(c, "BuildDataPath", 0, buf, path.len() + 1)?;
    let m = host(c).mem;
    m.write(buf, &path);
    m.w8(buf + path.len() as u32, 0);
    ret_i32(r, buf as i32);
    Ok(())
}

fn tdf_load(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (file, path) = (au32(p, 0), au32(p, 1));
    check(c, "TdfFile_LoadFile", 0, file, 12)?;
    let path = string(c, "TdfFile_LoadFile", 1, path)?;
    let h = host(c);
    let data = match h.files.as_ref().map(|f| f.load(&path)) {
        Some(files::vfs::LoadOutcome::Data(d)) => { super::files_svc::flog("TdfLoad", &path, d.len() as i64); d }
        _ => {
            super::files_svc::flog("TdfLoad", &path, -1);
            ret_i32(r, 0);
            return Ok(());
        }
    };
    match files::tdf::Document::parse(&data) {
        Ok(doc) => {
            h.tdf.push(TdfEntry { doc, records: vec![Vec::new()] });
            let idx = h.tdf.len() - 1;
            // handle: file index in the high half, record number in the low half, plus one
            h.mem.w32(file, ((idx as u32) << 16) | 1);
            h.mem.w32(file + 4, 0);
            ret_i32(r, 1);
            Ok(())
        }
        Err(e) => fatal(c, format!("{}", e)),
    }
}

fn tdf_select(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (file, name) = (au32(p, 0), au32(p, 1));
    check(c, "TdfFile_SelectRecord", 0, file, 12)?;
    let name = string(c, "TdfFile_SelectRecord", 1, name)?;
    let h = host(c);
    let root = h.mem.r32(file);
    let cur = h.mem.r32(file + 4);
    let from = if cur != 0 { cur } else { root };
    let fi = (from >> 16) as usize;
    let rn = (from & 0xffff) as usize;
    if from == 0 || fi >= h.tdf.len() || rn == 0 || rn > h.tdf[fi].records.len() {
        ret_i32(r, 0);
        return Ok(());
    }
    let path = h.tdf[fi].records[rn - 1].clone();
    let mut sec = h.tdf[fi].doc.root();
    for i in &path {
        sec = match sec.sections().nth(*i) {
            Some(s) => s,
            None => {
                ret_i32(r, 0);
                return Ok(());
            }
        };
    }
    let found = sec.sections().position(|s| s.name().eq_ignore_ascii_case(&name));
    match found {
        Some(i) => {
            let mut np = path;
            np.push(i);
            h.tdf[fi].records.push(np);
            let n = h.tdf[fi].records.len() as u32;
            h.mem.w32(file + 4, ((fi as u32) << 16) | n);
            ret_i32(r, 1);
        }
        None => ret_i32(r, 0),
    }
    Ok(())
}

fn tdf_section<'a>(c: &mut Caller<'_, Host>, name: &str, rec: u32) -> Result<Option<&'a files::tdf::Section>, crate::wasm::Error> {
    if rec == 0 {
        return refuse(c, name, "null handle");
    }
    let h = host(c);
    let fi = (rec >> 16) as usize;
    let rn = (rec & 0xffff) as usize;
    if fi >= h.tdf.len() || rn == 0 || rn > h.tdf[fi].records.len() {
        return refuse(c, name, &format!("unknown handle {rec}"));
    }
    let path = &h.tdf[fi].records[rn - 1];
    let mut sec = h.tdf[fi].doc.root();
    for i in path {
        sec = match sec.sections().nth(*i) {
            Some(s) => s,
            None => return Ok(None),
        };
    }
    Ok(Some(sec))
}

fn record_sim_event(c: &mut Caller<'_, Host>, p: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (kind, flags, args, count) = (ai32(p, 0) as u32, ai32(p, 1) as u32, au32(p, 2), ai32(p, 3));
    if !(1..=35).contains(&kind) || (args == 0 && count > 0) || count < 0 {
        return Ok(());
    }
    if count > 6 * 4096 {
        return refuse(c, "RecordSimEvent", "the sim event queue is full");
    }
    check(c, "RecordSimEvent", 2, args, 4 * count as usize)?;
    let h = host(c);
    let mut words = Vec::with_capacity(count as usize);
    for i in 0..count as u32 {
        words.push(h.mem.r32(args + 4 * i));
    }
    h.queue.tick = h.tick;
    if !h.queue.record(kind, flags, &words) {
        return refuse(c, "RecordSimEvent", "the sim event queue is full");
    }
    Ok(())
}

fn emit(c: &mut Caller<'_, Host>, p: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (ptr, size) = (au32(p, 0), ai32(p, 1));
    check(c, "Emit", 0, ptr, 1)?;
    if !(4..=128).contains(&size) {
        return refuse(c, "Emit", "the size is outside an effect");
    }
    if !host(c).mem.ok(ptr, size as usize) {
        return refuse(c, "Emit", "the effect runs past the module memory");
    }
    let h = host(c);
    let caller = h.stack.last().map(|x| x.0).unwrap_or(Module::Engine);
    let effect = h.mem.read(ptr, size as usize);
    let kind = u32::from_le_bytes([effect[0], effect[1], effect[2], effect[3]]);
    match h.mods[caller as usize].publishes.get(&kind) {
        None => return refuse(c, "Emit", "the kind is not in the module's publishes table"),
        Some(n) if *n != size as u32 => return refuse(c, "Emit", "the size is not the payload's size of its kind"),
        _ => {}
    }
    if caller == Module::WindMeteors && kind == 80 {
        // WEAPONS_SPAWN's weapon slot is one of the 256 of the table
        let w = u32::from_le_bytes([effect[4], effect[5], effect[6], effect[7]]);
        let _ = w;
    }
    publish(c, caller, &effect)
}
