//! `core prestest NAME [maxframes]`: drives the presentation module from a recording (docs/presentation-recordings.md) and compares what it
//! drew, played and sent with the stored logs (docs/presentation-gate.md). A development tool; the lead's runs do not use it.
//!
//! The recording is decompressed with python3's lzma (there is no xz binary). The view of each frame is rebuilt from the whole, delta and same
//! records and laid out in the view region with the layout of `interfaces/view.h` (read through `/data/tools/viewblock.py`).
//! Environment: `PRESTEST_REF` (default `/data/reference`), `PRESTEST_GAME` (a game directory to mount, default none: every file is missing),
//! `PRESTEST_DUMP` (a directory: the run's five logs, the scopes and the display list are written there).
use super::*;
use crate::play::host::{VIEW_BASE};
use crate::play::machine::Machine;
use std::collections::HashMap;
use std::process::Command;

const PY_UNXZ: &str = "import lzma,sys\nsys.stdout.buffer.write(lzma.decompress(open(sys.argv[1],'rb').read()))\n";
const PY_LAYOUT: &str = r#"
import sys, json
sys.path.insert(0, '/data/tools')
import viewblock as v
L = v.layouts(); pv = L['PlayerView']
out = {'size': pv.size, 'header': v.header_size(), 'tail': v.tail_size(), 'trailer': v.trailer_size(),
       'fields': {f.name: [f.offset, f.count if f.count is not None else 1] for f in pv.fields},
       'tables': [[t, c, v.capacity(t), v.element_size(t)] for t, c in v.TABLES],
       'after': [[t, c, v.capacity(t), v.element_size(t)] for t, c in v.AFTER_TABLES],
       'players': [v.capacity('players'), v.element_size('players')], 'sight': v.capacity('sight')}
print(json.dumps(out))
"#;

fn py(code: &str, arg: Option<&str>) -> Result<Vec<u8>, String> {
    let mut c = Command::new("python3");
    c.arg("-I").arg("-c").arg(code);
    if let Some(a) = arg {
        c.arg(a);
    }
    let o = c.output().map_err(|e| format!("python3: {e}"))?;
    if !o.status.success() {
        return Err(format!("python3: {}", String::from_utf8_lossy(&o.stderr)));
    }
    Ok(o.stdout)
}

fn r32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}
fn ri32(b: &[u8], at: usize) -> i32 {
    r32(b, at) as i32
}

struct Layout {
    header: usize,
    tail: usize,
    trailer: usize,
    off: HashMap<String, usize>,
    tables: Vec<(String, String, usize, usize)>,
    after: Vec<(String, String, usize, usize)>,
    players: (usize, usize),
    sight: usize,
}

impl Layout {
    fn load() -> Result<Layout, String> {
        let t = py(PY_LAYOUT, None)?;
        let j: serde_json::Value = serde_json::from_slice(&t).map_err(|e| e.to_string())?;
        let u = |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize;
        let tabs = |k: &str| -> Vec<(String, String, usize, usize)> {
            j[k].as_array().map(|a| a.iter().map(|r| (r[0].as_str().unwrap_or("").to_string(), r[1].as_str().unwrap_or("").to_string(), u(&r[2]), u(&r[3]))).collect()).unwrap_or_default()
        };
        let mut off = HashMap::new();
        if let Some(o) = j["fields"].as_object() {
            for (k, v) in o {
                off.insert(k.clone(), u(&v[0]));
            }
        }
        Ok(Layout {
            header: u(&j["header"]),
            tail: u(&j["tail"]),
            trailer: u(&j["trailer"]),
            off,
            tables: tabs("tables"),
            after: tabs("after"),
            players: (u(&j["players"][0]), u(&j["players"][1])),
            sight: u(&j["sight"]),
        })
    }

    /// Lays the serialisation S out in the view region.
    fn lay_out(&self, mem: crate::play::mem::Mem, s: &[u8]) -> Result<(), String> {
        let base = VIEW_BASE;
        let o = |n: &str| -> usize { self.off.get(n).copied().unwrap_or(0) };
        if s.len() < self.header {
            return Err("the view is shorter than its header".into());
        }
        mem.write(base, &s[..self.header]);
        let mut at = self.header;
        let cnt = |name: &str| -> usize { r32(s, o(name)) as usize };
        let (pc, pe) = self.players;
        mem.write(base + o("players") as u32, &s[at..at + pc * pe]);
        at += pc * pe;
        let copy = |at: &mut usize, table: &str, n: usize, e: usize| -> Result<(), String> {
            if *at + n * e > s.len() {
                return Err(format!("the view is cut inside {table}"));
            }
            mem.write(base + o(table) as u32, &s[*at..*at + n * e]);
            *at += n * e;
            Ok(())
        };
        for (t, c, cap, e) in &self.tables {
            copy(&mut at, t, cnt(c).min(*cap), *e)?;
        }
        let grid = (cnt("gridWidth") * cnt("gridHeight")).min(self.sight);
        copy(&mut at, "sight", grid, 1)?;
        if at + self.tail > s.len() {
            return Err("the view is cut inside the tail header".into());
        }
        mem.write(base + o("baseWidth") as u32, &s[at..at + self.tail]);
        let cell_count = r32(s, at + o("cellCount") - o("baseWidth")) as usize;
        at += self.tail;
        for (t, c, cap, e) in &self.after {
            let n = if c == "cellCount" { cell_count } else { cnt(c) };
            copy(&mut at, t, n.min(*cap), *e)?;
        }
        if at + self.trailer > s.len() {
            return Err("the view is cut inside the trailer".into());
        }
        mem.write(base + o("chatNames") as u32, &s[at..at + self.trailer]);
        at += self.trailer;
        if at != s.len() {
            return Err(format!("the view has {} bytes and its tables take {at}", s.len()));
        }
        Ok(())
    }
}

struct Rec {
    load: LoadRecord,
    frames: Vec<RecFrame>,
}

struct RecFrame {
    input: FrameInput,
    mode: u8,
    /// the whole S of this frame (for mode 1 and 2), applied to the running view when the frame is played
    delta: Vec<u8>,
}

fn parse_rec(d: &[u8]) -> Result<Rec, String> {
    if d.len() < 20300 || &d[..4] != b"BTPR" {
        return Err("not a presentation recording".into());
    }
    let ver = u16::from_le_bytes([d[4], d[5]]);
    if ver != 4 {
        return Err(format!("version {ver}, not 4"));
    }
    let mut map = d[32..288].to_vec();
    if let Some(p) = map.iter().position(|b| *b == 0) {
        map.truncate(p);
    }
    let count = r32(d, 292) as usize;
    let mut page_bits = Vec::new();
    for i in 0..count.min(5001) {
        let e = r32(d, 296 + 4 * i);
        page_bits.push(((e & 0xffff) as i32, (e >> 16) as i32));
    }
    let load = LoadRecord {
        view_seed: ri32(d, 8),
        width: u16::from_le_bytes([d[12], d[13]]) as i32,
        height: u16::from_le_bytes([d[14], d[15]]) as i32,
        crt_seed: ri32(d, 16),
        from_save: ri32(d, 20),
        camera_x: ri32(d, 24),
        camera_z: ri32(d, 28),
        map,
        interface_type: d[288] as i32,
        page_bits,
        difficulty: d[6] as i32,
        side: d[7] as i32,
        debug_keys: d[289] as i32,
    };
    let mut at = 20300usize;
    let mut frames = Vec::new();
    while at < d.len() {
        if d.len() - at < 32 || d[at] != b'F' {
            return Err(format!("offset {at}: not a frame record"));
        }
        let match_event = d[at + 1] as i32;
        let mode = d[at + 2];
        let number = r32(d, at + 4);
        let tick = r32(d, at + 8);
        let steps = r32(d, at + 12);
        let (n, m, k, p) = (r32(d, at + 16) as usize, r32(d, at + 20) as usize, r32(d, at + 24) as usize, r32(d, at + 28) as usize);
        at += 32;
        let mut inp = FrameInput { frame: number, tick, steps, view: mode != 0, match_event, frame_time: 0, ..Default::default() };
        for i in 0..n {
            inp.inputs.push(FInput { kind: ri32(d, at + 12 * i), a: ri32(d, at + 12 * i + 4), b: ri32(d, at + 12 * i + 8) });
        }
        at += 12 * n;
        for i in 0..m {
            let mut msg = [0u8; 28];
            msg.copy_from_slice(&d[at + 32 * i + 4..at + 32 * i + 32]);
            inp.parts.events.push(FEvent { tick: ri32(d, at + 32 * i), msg });
        }
        at += 32 * m;
        for _ in 0..k {
            let sz = r32(d, at + 8) as usize;
            inp.parts.radar.push(FRadar { tick: ri32(d, at), kind: u16::from_le_bytes([d[at + 4], d[at + 5]]) as i32, bytes: d[at + 12..at + 12 + sz].to_vec() });
            at += 12 + sz;
        }
        for i in 0..p {
            let a = at + 16 * i;
            inp.parts.poses.push(FPose {
                tick: ri32(d, a),
                unit: ri32(d, a + 4),
                bank: i16::from_le_bytes([d[a + 8], d[a + 9]]),
                heading: i16::from_le_bytes([d[a + 10], d[a + 11]]),
                pitch: i16::from_le_bytes([d[a + 12], d[a + 13]]),
                dropped: i16::from_le_bytes([d[a + 14], d[a + 15]]),
            });
        }
        at += 16 * p;
        let start = at;
        match mode {
            0 | 3 => {}
            1 => {
                let size = r32(d, at) as usize;
                at += 4 + size;
            }
            2 => {
                let runs = r32(d, at + 4) as usize;
                at += 8;
                for _ in 0..runs {
                    let len = r32(d, at + 4) as usize;
                    at += 8 + len;
                }
            }
            _ => return Err(format!("frame {number}: view mode {mode}")),
        }
        if at > d.len() {
            return Err(format!("frame {number}: the record runs past the end of the file"));
        }
        frames.push(RecFrame { input: inp, mode, delta: d[start..at].to_vec() });
    }
    Ok(Rec { load, frames })
}

/// Applies a view record to the running S.
fn apply_view(s: &mut Vec<u8>, mode: u8, rec: &[u8]) -> Result<(), String> {
    match mode {
        1 => {
            let size = r32(rec, 0) as usize;
            *s = rec[4..4 + size].to_vec();
        }
        2 => {
            let size = r32(rec, 0) as usize;
            let runs = r32(rec, 4) as usize;
            s.resize(size, 0);
            let mut at = 8;
            for _ in 0..runs {
                let (off, len) = (r32(rec, at) as usize, r32(rec, at + 4) as usize);
                at += 8;
                if off + len > size {
                    return Err("a run lies outside the view".into());
                }
                s[off..off + len].copy_from_slice(&rec[at..at + len]);
                at += len;
            }
        }
        _ => {}
    }
    Ok(())
}

fn read_ref(dir: &str, kind: &str, name: &str) -> Option<String> {
    std::fs::read(format!("{dir}/{kind}/{name}.txt")).ok().map(|b| b.iter().map(|c| *c as char).collect())
}

fn first_diff_lines(label: &str, want: &[String], got: &[String]) -> String {
    for (i, (a, b)) in want.iter().zip(got.iter()).enumerate() {
        if a != b {
            return format!("{label}: differs at line {}: stored `{a}`, got `{b}`", i + 1);
        }
    }
    if want.len() != got.len() {
        let (which, l) = if want.len() > got.len() { ("only the stored has", &want[got.len()]) } else { ("only the run has", &got[want.len()]) };
        return format!("{label}: differs at line {}: {which} `{l}` ({} stored lines, {} got)", want.len().min(got.len()) + 1, want.len(), got.len());
    }
    format!("{label}: equal ({} lines)", want.len())
}

fn lines(t: &str) -> Vec<String> {
    t.lines().map(|s| s.to_string()).collect()
}

fn compare_display(want: &str, got: &str, frames_run: usize, report: &mut Vec<String>) -> bool {
    let w = lines(want);
    let g = lines(got);
    let mut equal = 0;
    let mut first: Option<String> = None;
    let mut first_set: Option<String> = None;
    for i in 2..g.len() {
        match w.get(i) {
            Some(l) if *l == g[i] => equal += 1,
            Some(l) => {
                let (a, b): (Vec<&str>, Vec<&str>) = (l.split(' ').collect(), g[i].split(' ').collect());
                if first.is_none() {
                    first = Some(format!("frame {} tick {}: stored `{l}`, got `{}`", b[0], b[1], g[i]));
                }
                if first_set.is_none() && a.len() == 5 && b.len() == 5 && (a[2] != b[2] || a[4] != b[4]) {
                    first_set = Some(format!("frame {} tick {} (count/set): stored `{l}`, got `{}`", b[0], b[1], g[i]));
                }
            }
            None => {}
        }
    }
    let _ = frames_run;
    report.push(format!("display: {equal}/{} frames equal digest lines (stored has {} frames)", g.len().saturating_sub(2), w.len().saturating_sub(2)));
    if let Some(f) = &first {
        report.push(format!("display: first difference: {f}"));
    }
    if let Some(f) = &first_set {
        report.push(format!("display: first difference in count or set: {f}"));
    }
    first.is_none() && w.len() >= g.len()
}

fn compare_scopes(want: &str, got: &[String], report: &mut Vec<String>) {
    let w: Vec<Vec<String>> = want.lines().skip(1).filter(|l| !l.starts_with("tail")).map(|l| l.split(' ').map(|s| s.to_string()).collect()).collect();
    let names = ["battle", "interface", "frontend"];
    let mut eq = [0usize; 3];
    let mut first: [Option<String>; 3] = [None, None, None];
    let (mut sound_eq, mut sound_first) = (0usize, None::<String>);
    let n = got.len().min(w.len());
    for i in 0..n {
        let g: Vec<&str> = got[i].split(' ').collect();
        let s = &w[i];
        for k in 0..3 {
            let (a, b) = (2 + 3 * k, 2 + 3 * k + 3);
            if g[a..b] == s[a..b].iter().map(|x| x.as_str()).collect::<Vec<_>>()[..] {
                eq[k] += 1;
            } else if first[k].is_none() {
                first[k] = Some(format!("frame {} tick {}: stored `{}`, got `{}`", g[0], g[1], s[a..b].join(" "), g[a..b].join(" ")));
            }
        }
        if g[11] == s[11] {
            sound_eq += 1;
        } else if sound_first.is_none() {
            sound_first = Some(format!("frame {} tick {}: stored {} requests, got {}", g[0], g[1], s[11], g[11]));
        }
    }
    for k in 0..3 {
        report.push(format!("scope {}: {}/{n} frames equal (count, ordered, set){}", names[k], eq[k], first[k].as_ref().map(|f| format!("; first difference {f}")).unwrap_or_default()));
    }
    report.push(format!("scope sound (count per frame): {sound_eq}/{n} frames equal{}", sound_first.map(|f| format!("; first difference {f}")).unwrap_or_default()));
}

fn compare_sound(want: &str, got: &[String], frame_ticks: &[u32], scenario: Option<&str>, report: &mut Vec<String>) {
    let last = frame_ticks.last().copied().unwrap_or(0);
    let mut w: Vec<String> = lines(want).into_iter().skip(1).collect();
    // the scripted build-queue requests are left out of the stored log (best effort: every `play ADDBUILD` at the tick of a qbuild order)
    let mut dropped = 0;
    if let Some(sc) = scenario {
        let mut at: HashMap<u32, usize> = HashMap::new();
        for l in sc.lines() {
            let t: Vec<&str> = l.split_whitespace().collect();
            if t.len() > 2 && t[0] == "order" && l.contains("qbuild") {
                if let Ok(tk) = t[1].parse::<u32>() {
                    *at.entry(tk).or_default() += 1;
                }
            }
        }
        w.retain(|l| {
            let f: Vec<&str> = l.splitn(3, ' ').collect();
            if f.len() == 3 && f[1] == "play" && f[2].starts_with("ADDBUILD ") {
                if let Some(n) = f[0].parse::<u32>().ok().and_then(|t| at.get_mut(&t)) {
                    if *n > 0 {
                        *n -= 1;
                        dropped += 1;
                        return false;
                    }
                }
            }
            true
        });
    }
    let tail_cut = w.iter().filter(|l| l.split(' ').next().and_then(|t| t.parse::<u32>().ok()).is_some_and(|t| t > last)).count();
    w.retain(|l| !l.split(' ').next().and_then(|t| t.parse::<u32>().ok()).is_some_and(|t| t > last));
    let stamp_ok = |s: u32, g: u32| -> bool {
        if s == g || s + 1 == g || g + 1 == s {
            return true;
        }
        // the tick of the first frame at or after the stored stamp, or strictly after it
        let ge = frame_ticks.iter().copied().find(|t| *t >= s);
        let gt = frame_ticks.iter().copied().find(|t| *t > s);
        ge == Some(g) || gt == Some(g)
    };
    let body = |l: &str| l.splitn(2, ' ').nth(1).unwrap_or("").to_string();
    let mut first = None;
    for (i, (a, b)) in w.iter().zip(got.iter()).enumerate() {
        let (ta, tb) = (a.split(' ').next().and_then(|t| t.parse::<u32>().ok()).unwrap_or(0), b.split(' ').next().and_then(|t| t.parse::<u32>().ok()).unwrap_or(0));
        if body(a) != body(b) || !stamp_ok(ta, tb) {
            first = Some(format!("line {}: stored `{a}`, got `{b}`", i + 2));
            break;
        }
    }
    if first.is_none() && w.len() != got.len() {
        let l = if w.len() > got.len() { format!("only the stored has `{}`", w[got.len()]) } else { format!("only the run has `{}`", got[w.len()]) };
        first = Some(format!("line {}: {l}", w.len().min(got.len()) + 2));
    }
    report.push(match first {
        None => format!("sound: equal ({} lines; left out: {tail_cut} tail, {dropped} qbuild)", got.len()),
        Some(f) => format!("sound: differs at {f} (left out: {tail_cut} tail, {dropped} qbuild; stored {} lines, got {})", w.len(), got.len()),
    });
}

fn compare_ui(want: &str, got: &[String], frame_ticks: &[u32], report: &mut Vec<String>) {
    let last = frame_ticks.last().copied().unwrap_or(0);
    let mut w: Vec<String> = lines(want).into_iter().skip(1).collect();
    w.retain(|l| l.split(' ').next().and_then(|t| t.parse::<u32>().ok()).is_some_and(|t| t <= last));
    let tick = |l: &str| l.split(' ').next().and_then(|t| t.parse::<u32>().ok()).unwrap_or(0);
    let kind = |l: &str| l.split(' ').nth(1).unwrap_or("").to_string();
    let body = |l: &str| l.splitn(2, ' ').nth(1).unwrap_or("").to_string();
    let mut first = None;
    for (i, (a, b)) in w.iter().zip(got.iter()).enumerate() {
        let k = kind(a);
        let ok = body(a) == body(b)
            && match k.as_str() {
                "input" => tick(b) == tick(a) || tick(b) == tick(a) + 1,
                "select" | "group" | "groupsel" | "speed" => frame_ticks.iter().copied().find(|t| *t >= tick(a)) == Some(tick(b)) || tick(a) == tick(b),
                _ => tick(a) == tick(b),
            };
        if !ok {
            first = Some(format!("line {}: stored `{a}`, got `{b}`", i + 2));
            break;
        }
    }
    if first.is_none() && w.len() != got.len() {
        let l = if w.len() > got.len() { format!("only the stored has `{}`", w[got.len()]) } else { format!("only the run has `{}`", got[w.len()]) };
        first = Some(format!("line {}: {l}", w.len().min(got.len()) + 2));
    }
    report.push(match first {
        None => format!("ui: equal ({} lines)", got.len()),
        Some(f) => format!("ui: differs at {f} (stored {} lines, got {})", w.len(), got.len()),
    });
}

fn decode_commands(commands: &[String], schema: &serde_json::Value) -> Vec<String> {
    let mut kinds: HashMap<String, Vec<(String, usize, String)>> = HashMap::new();
    if let Some(o) = schema.as_object() {
        for (k, v) in o {
            if k.ends_with("Events") {
                if let Some(ks) = v["kinds"].as_object() {
                    for (_, e) in ks {
                        let name = e["name"].as_str().unwrap_or("").to_string();
                        let f = e["fields"].as_array().map(|a| a.iter().map(|f| (f["name"].as_str().unwrap_or("").to_string(), f["size"].as_u64().unwrap_or(0) as usize, f["kind"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
                        kinds.insert(name, f);
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    for l in commands {
        let w: Vec<&str> = l.split(' ').collect();
        if w.len() < 6 || w[1] != "interface" {
            continue;
        }
        let name = w[4];
        let hex = w[5];
        let bytes: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap_or(0)).collect();
        let mut s = format!("{} {name}", w[0]);
        let mut at = 0usize;
        if let Some(fs) = kinds.get(name) {
            for (fname, size, kind) in fs {
                if at + size > bytes.len() {
                    break;
                }
                let raw = &bytes[at..at + size];
                at += size;
                if fname == "kind" || fname == "outcome" {
                    continue;
                }
                let v = match kind.as_str() {
                    "bytes" => raw.iter().map(|b| format!("{b:02x}")).collect::<String>(),
                    "ref" => {
                        let r = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
                        if r == 0 {
                            "-".to_string()
                        } else if let Some(id) = unit_id_of_ref(r) {
                            id.to_string()
                        } else {
                            "heap".to_string()
                        }
                    }
                    _ => {
                        let mut v: i64 = 0;
                        for (i, b) in raw.iter().enumerate() {
                            v |= (*b as i64) << (8 * i);
                        }
                        let bits = 8 * raw.len() as u32;
                        if bits < 64 && v & (1 << (bits - 1)) != 0 {
                            v -= 1 << bits;
                        }
                        v.to_string()
                    }
                };
                s.push_str(&format!(" {fname} {v}"));
            }
        } else {
            s = format!("{} KIND payload {hex}", w[0]);
        }
        out.push(s);
    }
    out
}

pub fn prestest(args: &[String]) -> i32 {
    let a = args.to_vec();
    let child = std::thread::Builder::new().stack_size(1 << 30).spawn(move || prestest_inner(&a));
    match child {
        Ok(h) => h.join().unwrap_or(2),
        Err(_) => 2,
    }
}

fn prestest_inner(args: &[String]) -> i32 {
    match run(args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("prestest: {e}");
            2
        }
    }
}

fn run(args: &[String]) -> Result<i32, String> {
    let name = args.first().ok_or("usage: core prestest NAME [maxframes]")?.clone();
    let maxframes: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
    let refd = std::env::var("PRESTEST_REF").unwrap_or_else(|_| "/data/reference".to_string());
    let bin = py(PY_UNXZ, Some(&format!("{refd}/presentation/{name}/presentation.bin.xz")))?;
    let rec = parse_rec(&bin)?;
    drop(bin);
    let layout = Layout::load()?;
    let mut m = Machine::new_with(true)?;
    let store = &mut m.store;
    let mem = host(store).mem;
    if let Ok(g) = std::env::var("PRESTEST_GAME") {
        let mut f = files::vfs::GameFiles::new(&g);
        f.mount();
        host(store).files = Some(f);
    }
    let mut ps = PresentState::new();
    if std::env::var_os("PRESTEST_DUMP").is_some() {
        ps.keep_display_list();
    }
    let stored_setup = read_ref(&refd, "setup", &name);
    if let Some(want) = stored_setup.clone() {
        let mut done = false;
        ps.start_match_hook = Some(Box::new(move |r: &MatchRecord| {
            if !done && r.setup == want {
                done = true;
                true
            } else {
                false
            }
        }));
    } else {
        ps.start_match_hook = Some(Box::new(|_| false));
    }
    host(store).present = Some(Box::new(ps));
    let t0 = std::time::Instant::now();
    load(store, &rec.load)?;
    let mut s: Vec<u8> = Vec::new();
    let mut ran = 0usize;
    let mut frame_ticks = Vec::new();
    let mut requests: HashMap<&'static str, usize> = HashMap::new();
    for rf in rec.frames.iter().take(maxframes) {
        if rf.mode == 1 || rf.mode == 2 {
            apply_view(&mut s, rf.mode, &rf.delta)?;
            layout.lay_out(mem, &s)?;
        }
        let out = frame(store, &rf.input)?;
        for r in &out.requests {
            let k = match r {
                Request::Pause(_) => "Pause",
                Request::Speed(_) => "Speed",
                Request::RestoreSpeed(_) => "RestoreSpeed",
                Request::Console(_) => "Console",
                Request::Send { .. } => "Send",
                Request::StartMatch(_) => "StartMatch",
                Request::LeaveMatch => "LeaveMatch",
                Request::Scroll { .. } => "Scroll",
                Request::View { .. } => "View",
                Request::Select(_) => "Select",
                Request::Group { .. } => "Group",
                Request::Groupsel { .. } => "Groupsel",
            };
            *requests.entry(k).or_default() += 1;
        }
        frame_ticks.push(rf.input.tick);
        ran += 1;
        if out.ret == 1 {
            break;
        }
    }
    let last_tick = frame_ticks.last().copied().unwrap_or(0);
    let st = host(store).present.as_mut().unwrap();
    st.set_end(last_tick);
    let logs = texts(st);
    let mut report = Vec::new();
    report.push(format!("{name}: {ran} of {} frames run in {:.1}s; requests {:?}", rec.frames.len(), t0.elapsed().as_secs_f64(), requests));
    let mut all_equal = true;
    let complete = ran == rec.frames.len();
    if let Ok(dir) = std::env::var("PRESTEST_DUMP") {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(format!("{dir}/display.txt"), &logs.display);
        let _ = std::fs::write(format!("{dir}/sound.txt"), &logs.sound);
        let _ = std::fs::write(format!("{dir}/ui.txt"), &logs.ui);
        let _ = std::fs::write(format!("{dir}/commands.txt"), &logs.commands);
        let _ = std::fs::write(format!("{dir}/scopes.txt"), format!("bt-presentation-scopes 1\n{}\n", st.scopes.join("\n")));
        let _ = std::fs::write(format!("{dir}/displaylist.txt"), st.display_list());
        if let Some(s) = &logs.setup {
            let _ = std::fs::write(format!("{dir}/setup.txt"), s);
        }
    }
    // display
    match read_ref(&refd, "display", &name) {
        Some(w) => {
            let ok = compare_display(&w, &logs.display, ran, &mut report);
            all_equal &= ok;
        }
        None => report.push("display: no stored digest".into()),
    }
    // scopes
    let scopes_path = format!("{refd}/presentation/{name}/scopes.txt.xz");
    match py(PY_UNXZ, Some(&scopes_path)) {
        Ok(b) => {
            let t: String = b.iter().map(|c| *c as char).collect();
            compare_scopes(&t, &st.scopes, &mut report);
        }
        Err(e) => report.push(format!("scopes: {e}")),
    }
    // sound
    let scen = std::fs::read_to_string(format!("{refd}/scenarios/{name}.txt")).ok();
    match read_ref(&refd, "sounds", &name) {
        Some(w) => compare_sound(&w, &st.sound, &frame_ticks, scen.as_deref(), &mut report),
        None => report.push("sound: no stored log".into()),
    }
    match read_ref(&refd, "ui", &name) {
        Some(w) => compare_ui(&w, &st.ui, &frame_ticks, &mut report),
        None => report.push("ui: no stored log".into()),
    }
    // commands
    let schema: serde_json::Value = std::fs::read("/data/data/trace_schema.json").ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(serde_json::Value::Null);
    let mine = decode_commands(&st.commands, &schema);
    match read_ref(&refd, "commands", &name) {
        Some(w) => {
            let mut want: Vec<String> = lines(&w).into_iter().skip(1).collect();
            want.retain(|l| l.split(' ').next().and_then(|t| t.parse::<u32>().ok()).is_some_and(|t| t <= last_tick + 1));
            report.push(first_diff_lines("commands (decoded)", &want, &mine));
        }
        None => report.push(format!("commands: no stored file; the run made {} interface records", mine.len())),
    }
    // setup
    match (&stored_setup, &logs.setup) {
        (Some(w), Some(g)) => report.push(if w == g { "setup: equal".into() } else { first_diff_lines("setup", &lines(w), &lines(g)) }),
        (Some(_), None) => report.push("setup: stored, but the run wrote none".into()),
        (None, Some(_)) => report.push("setup: the run wrote one, none stored".into()),
        (None, None) => {}
    }
    let _ = complete;
    for l in &report {
        println!("{l}");
    }
    let bad = report.iter().any(|l| l.contains("differs") || l.contains("first difference"));
    Ok(if bad || !all_equal { 1 } else { 0 })
}
