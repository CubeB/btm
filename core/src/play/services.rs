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
        // the services the engine module answers (docs/module-abi.md, 9.3 "Who answers a service", and section 19): a call of its slot of the
        // same name, after the host's own checks of the arguments
        "GameRand" => |c, p, r| engine_slot(c, "GameRand", p, r),
        "RandomInt" => |c, p, r| engine_slot(c, "RandomInt", p, r),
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
        "SimAlloc" => |c, p, r| engine_slot(c, "SimAlloc", p, r),
        "SimAllocTagged" => |c, p, r| engine_slot(c, "SimAlloc", &p[1.min(p.len())..], r),
        "SimFree" => |c, p, r| {
            let a = au32(p, 0);
            check(c, "SimFree", 0, a, 1)?;
            engine_slot(c, "SimFree", p, r)
        },
        "SimRealloc" => |c, p, r| {
            let a = au32(p, 0);
            check(c, "SimRealloc", 0, a, 1)?;
            engine_slot(c, "SimRealloc", p, r)
        },
        "LoadAlloc" => |c, p, r| engine_slot(c, "LoadAlloc", p, r),
        "RecordSimEvent" => record_sim_event,
        "SimCaptureAlloc" => |c, p, r| {
            let off = au32(p, 1);
            check(c, "SimCaptureAlloc", 1, off, 4)?;
            engine_slot(c, "SimCaptureAlloc", p, r)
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

fn tdf_section<'a>(c: &'a mut Caller<'_, Host>, name: &str, rec: u32) -> Result<Option<&'a files::tdf::Section>, crate::wasm::Error> {
    if rec == 0 {
        return refuse(c, name, "null handle");
    }
    let h = host(c);
    let fi = (rec >> 16) as usize;
    let rn = (rec & 0xffff) as usize;
    if fi >= h.tdf.len() || rn == 0 || rn > h.tdf[fi].records.len() {
        return refuse(c, name, &format!("unknown handle {rec}"));
    }
    let h = host(c);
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

/// The slot of the engine module with the import's own arguments.
fn engine_slot(c: &mut Caller<'_, Host>, slot: &str, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    invoke_raw(c, Module::Engine, slot, p, r)
}

fn record_sim_event(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (args, count) = (au32(p, 2), au32(p, 3));
    check(c, "RecordSimEvent", 2, args, 1)?;
    // the buffer is checked before the call (docs/module-abi.md, section 13)
    if count != 0 && !host(c).mem.ok(args, 4 * count as usize) {
        return refuse(c, "RecordSimEvent", "the buffer runs past the module memory");
    }
    engine_slot(c, "RecordSimEvent", p, r)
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
    if kind == 80 && effect.len() >= 8 {
        // WEAPONS_SPAWN's weapon slot is one of the 256 of the table
        let w = i32::from_le_bytes([effect[4], effect[5], effect[6], effect[7]]);
        if !(0..256).contains(&w) {
            return refuse(c, "Emit", "the weapon slot is outside the table of weapons");
        }
    }
    publish(c, caller, &effect)
}

/// The calls of the `network` group (`interfaces/network.h`), each answered by the engine module's slot of the same name: outside a net
/// game they send nothing and write nothing, and the two script calls return 0.
pub fn resolve_network(name: &str) -> Option<Native> {
    macro_rules! slots {
        ($($n:literal),*) => {
            match name {
                $($n => Some(|c, p, r| engine_slot(c, $n, p, r)),)*
                _ => None,
            }
        };
    }
    slots!(
        "BroadcastPlayerInfo", "SendNewUnit", "SendBuilderLink", "SendUnitKilled", "SendUnitDamage", "SendAttach", "SendOwnershipTransfer",
        "SendActivateFlags", "SendWeaponFire", "SendWeaponFireAt", "SendProjectileDetonated", "SendFeatureHit", "SendFeatureKilled",
        "SendFeatureBurning", "SendFeatureReclaimed", "SendScriptCall", "SendScriptCallByName", "SendShareMetal", "SendShareEnergy",
        "SendShareMapInfo", "BroadcastPlayerEconomy", "SendUnitStates"
    )
}

/// The imports of the engine module (`docs/module-abi.md`, section 19, "What it imports").
pub fn resolve_engine_host(name: &str) -> Option<Native> {
    Some(match name {
        "Fail" => |c, p, _| {
            let (at, len) = (au32(p, 0), au32(p, 1));
            let h = host(c);
            let msg = String::from_utf8_lossy(&h.mem.read(at, len.min(4096) as usize)).into_owned();
            // the end of the sim block (section 13): the text on the error output, then an abort; no log line, no dialog, not exit 2
            if msg.starts_with("sim block: ") {
                eprintln!("{msg}");
                std::process::abort();
            }
            // an import's refusal is a trap of the module that made the import; any other text ends the run as it stands
            let text = match (msg.starts_with("import "), h.stack.len().checked_sub(2).and_then(|i| h.stack.get(i))) {
                (true, Some((m, _))) => format!("{} trapped at tick {}: {}", m.name(), h.tick, msg),
                _ => msg,
            };
            fatal(c, text)
        },
        "Log" => |c, p, _| {
            let (at, len) = (au32(p, 0), au32(p, 1));
            let msg = String::from_utf8_lossy(&host(c).mem.read(at, len.min(4096) as usize)).into_owned();
            if !msg.starts_with("sim block: ") {
                eprintln!("engine: {msg}");
            }
            Ok(())
        },
        "TestMode" => |c, _, r| {
            ret_i32(r, host(c).test_mode as i32);
            Ok(())
        },
        _ => return None,
    })
}
