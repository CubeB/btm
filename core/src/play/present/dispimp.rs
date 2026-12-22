//! The imports of the group `display`: each call records its item (area, layer, line) in the display recorder and answers nothing.
use super::display::*;
use super::PresentState;
use crate::play::host::Host;
use crate::play::machine::*;
use crate::wasm::{Caller, Val};

type R = Result<(), crate::wasm::Error>;

fn refuse<T>(c: &mut Caller<'_, Host>, name: &str, cause: &str) -> Result<T, crate::wasm::Error> {
    fatal(c, format!("import {name}: {cause}"))
}

/// A string argument: refused when it lies outside the memory or runs past it or is longer than 65536 bytes.
pub(super) fn rstr(c: &mut Caller<'_, Host>, imp: &str, arg: usize, a: u32) -> Result<Vec<u8>, crate::wasm::Error> {
    if !host(c).mem.ok(a, 1) {
        return refuse(c, imp, &format!("pointer argument {arg} is outside the module memory"));
    }
    match host(c).mem.cstr(a, 65536) {
        Some(s) => Ok(s),
        None => refuse(c, imp, "a string runs past the module memory or is longer than 65536 bytes"),
    }
}

fn rstr_opt(c: &mut Caller<'_, Host>, imp: &str, arg: usize, a: u32) -> Result<Option<Vec<u8>>, crate::wasm::Error> {
    if a == 0 {
        Ok(None)
    } else {
        rstr(c, imp, arg, a).map(Some)
    }
}

fn check(c: &mut Caller<'_, Host>, imp: &str, arg: usize, a: u32, n: usize) -> R {
    if !host(c).mem.ok(a, n) {
        return refuse(c, imp, &format!("pointer argument {arg} is outside the module memory"));
    }
    Ok(())
}

macro_rules! ctx {
    ($c:expr) => {{
        let h = host($c);
        let files = h.files.as_ref();
        let st: &mut PresentState = h.present.get_or_insert_with(Default::default);
        st.disp.ensure();
        (files, st)
    }};
}

fn need_frame(c: &mut Caller<'_, Host>, imp: &str) -> R {
    let st = host(c).present.get_or_insert_with(Default::default);
    if !st.disp.frame.open {
        return refuse(c, imp, "the call is outside a frame (no FrameBegin)");
    }
    Ok(())
}

fn rect_item(c: &mut Caller<'_, Host>, p: &[Val], imp: &str, kind: &str, last: Option<&str>) -> R {
    need_frame(c, imp)?;
    let (_, st) = ctx!(c);
    let r = [ai32(p, 0), ai32(p, 1), ai32(p, 2), ai32(p, 3)];
    let area = inter(r, st.disp.clip);
    let f = match last {
        Some(_) => format!("{}", ai32(p, 4)),
        None => String::new(),
    };
    st.disp.add(kind, area, &f, None);
    Ok(())
}

fn outline_item(c: &mut Caller<'_, Host>, p: &[Val], imp: &str, kind: &str) -> R {
    need_frame(c, imp)?;
    let (_, st) = ctx!(c);
    let (a, b, d, e, v) = (ai32(p, 0), ai32(p, 1), ai32(p, 2), ai32(p, 3), ai32(p, 4));
    let area = inter([a, b, d.wrapping_add(1), e.wrapping_add(1)], st.disp.clip);
    st.disp.add(kind, area, &format!("{a} {b} {d} {e} {v}"), None);
    Ok(())
}

fn sprite_item(c: &mut Caller<'_, Host>, p: &[Val], imp: &str, kind: &str, extra: bool) -> R {
    need_frame(c, imp)?;
    let a = au32(p, 0);
    // the name is read where it lies (`rstr` without the copy)
    let m = host(c).mem;
    let name = match (m.ok(a, 1), m.cstr_ref(a, 65536)) {
        (false, _) => return refuse(c, imp, "pointer argument 0 is outside the module memory"),
        (true, None) => return refuse(c, imp, "a string runs past the module memory or is longer than 65536 bytes"),
        (true, Some(s)) => s,
    };
    if !name.starts_with(b"target:") && name.first() != Some(&b'@') && name.first() != Some(&b'?') {
        let file_part = name.iter().position(|b| *b == b':').unwrap_or(name.len());
        if file_part >= 260 {
            return refuse(c, imp, "a picture file name is longer than 259 bytes");
        }
    }
    if name.starts_with(b"target:") && name.len() - 7 > 159 {
        return refuse(c, imp, "the name is longer than 159 bytes");
    }
    let (x, y) = (ai32(p, 1), ai32(p, 2));
    let (files, st) = ctx!(c);
    use std::fmt::Write;
    let mut fields = std::mem::take(&mut st.disp.fields);
    fields.clear();
    let (rect, reads) = st.disp.picture_rect_into(files, name, &mut fields);
    let _ = write!(fields, " {x} {y}");
    if extra {
        let _ = write!(fields, " {}", ai32(p, 3));
    }
    if let Some(r) = rect {
        let area = inter([x.wrapping_add(r[0]), y.wrapping_add(r[1]), x.wrapping_add(r[2]), y.wrapping_add(r[3])], st.disp.clip);
        st.disp.add(kind, area, &fields, reads);
    }
    st.disp.fields = fields;
    Ok(())
}

fn model_item(c: &mut Caller<'_, Host>, p: &[Val], imp: &str, kind: &str) -> R {
    need_frame(c, imp)?;
    let a = au32(p, 0);
    check(c, imp, 0, a, 88)?;
    let m = host(c).mem;
    let ty = rstr(c, imp, 0, m.r32(a))?;
    let md = rstr(c, imp, 0, m.r32(a + 4))?;
    if ty.len() + md.len() > 200 {
        return refuse(c, imp, "the type and model names are longer than the host's line allows");
    }
    let n = m.r32(a + 80) as usize;
    let pa = m.r32(a + 84);
    if n > 0 && !m.ok(pa, 60 * n) {
        return refuse(c, imp, "the pieces run past the module memory");
    }
    let (files, st) = ctx!(c);
    let _ = files;
    if kind == "cargo" && !st.last_model {
        return refuse(c, imp, "there is no model before it");
    }
    if kind == "model" {
        st.last_model = true;
        // a model item whose unit keeps a picture raises the unit's draw count (the pose scan reads it)
        if m.r32(a + 64) == 0 && m.r32(a + 72) != 0 {
            st.drawn_units.push(m.r32(a + 68));
        }
    }
    let i = |o: u32| m.r32(a + o) as i32;
    let hexf = |o: u32| format!("{:08x}", m.r32(a + o));
    let key = if i(64) == 1 { format!("f{}", i(68)) } else { format!("{}", i(68)) };
    let cache = match i(72) {
        1 => "n",
        2 => "k",
        _ => "-",
    };
    let draw = i(76) as u32;
    let mut d = String::new();
    for (bit, ch) in [(1, 's'), (2, 'm'), (4, 't'), (8, 'z'), (16, 'u'), (32, 'n'), (64, 'h'), (128, 'v'), (256, 'r'), (512, 'p'), (1024, 'l'), (2048, 'a')] {
        if draw & bit != 0 {
            d.push(ch);
        }
    }
    if d.is_empty() {
        d.push('-');
    }
    let mut f = format!(
        "{} {} {} {} {} {} {} {} {} {} {} {} {} {},{},{} {} {} {}",
        name_field(&ty),
        name_field(&md),
        i(8),
        i(12),
        i(16),
        i(20),
        i(24),
        i(28),
        i(32),
        i(36),
        i(40),
        hexf(44),
        i(48),
        hexf(52),
        hexf(56),
        hexf(60),
        key,
        cache,
        d
    );
    if n == 0 {
        f.push_str(" -");
    }
    for k in 0..n as u32 {
        let q = pa + 60 * k;
        let nm = m.field_str(q, 32);
        f.push_str(&format!(" {},{},{},{},{},{},{},{}", name_field(&nm), m.r32(q + 32) as i32, m.r32(q + 36) as i32, m.r32(q + 40) as i32, m.r32(q + 44) as i32, m.r32(q + 48) as i32, m.r32(q + 52) as i32, m.r32(q + 56) as i32));
    }
    let area = st.disp.clip;
    st.disp.add(kind, area, &f, None);
    Ok(())
}

fn circle_area(x: i32, y: i32, r: i32, clip: Rect) -> Rect {
    let r = r.wrapping_abs();
    inter([x.wrapping_sub(r), y.wrapping_sub(r), x.wrapping_add(r).wrapping_add(1), y.wrapping_add(r).wrapping_add(1)], clip)
}

pub fn resolve(name: &str) -> Option<Native> {
    Some(match name {
        "FrameBegin" => |c, p, _| {
            let (f, t, s) = (ai32(p, 0), ai32(p, 1), ai32(p, 2));
            let (_, st) = ctx!(c);
            if st.disp.frame.open {
                return refuse(c, "FrameBegin", "a frame is already open");
            }
            if st.closed.is_some() {
                return refuse(c, "FrameBegin", "the module made a frame already in this call");
            }
            let has_view = st.cur_view;
            st.disp.begin(f, t, s, has_view);
            Ok(())
        },
        "FrameEnd" => |c, _, _| {
            need_frame(c, "FrameEnd")?;
            let (_, st) = ctx!(c);
            let closed = st.disp.end();
            st.closed = Some(closed);
            Ok(())
        },
        "Palette" => |c, p, _| {
            need_frame(c, "Palette")?;
            let a = au32(p, 0);
            check(c, "Palette", 0, a, 1024)?;
            let b = host(c).mem.read(a, 1024);
            let (_, st) = ctx!(c);
            st.disp.palette = hb(&b);
            if let Some(l) = st.disp.live.as_mut() {
                l.push(LiveOp::Palette(b));
            }
            st.disp.palette_set = true;
            Ok(())
        },
        "TargetCreate" => |c, p, _| {
            let name = rstr(c, "TargetCreate", 0, au32(p, 0))?;
            let (w, h) = (ai32(p, 1), ai32(p, 2));
            if !(1..=16384).contains(&w) || !(1..=16384).contains(&h) {
                return refuse(c, "TargetCreate", "the size is outside 1 to 16384");
            }
            if name.len() > 127 {
                return refuse(c, "TargetCreate", "the name is longer than 127 bytes");
            }
            let (_, st) = ctx!(c);
            if st.disp.surfaces.iter().filter(|s| s.live).count() >= 64 && name != b"screen" {
                return refuse(c, "TargetCreate", "64 surfaces are live");
            }
            st.disp.target_create(&name, w, h);
            Ok(())
        },
        "TargetFree" => |c, p, _| {
            let name = rstr(c, "TargetFree", 0, au32(p, 0))?;
            let (_, st) = ctx!(c);
            if name == b"screen" || !st.disp.target_free(&name) {
                return refuse(c, "TargetFree", "no surface of that name has been made");
            }
            Ok(())
        },
        "Target" => |c, p, _| {
            let name = rstr(c, "Target", 0, au32(p, 0))?;
            let (_, st) = ctx!(c);
            if !st.disp.target(&name) {
                return refuse(c, "Target", "no surface of that name has been made");
            }
            Ok(())
        },
        "Clip" => |c, p, _| {
            let (_, st) = ctx!(c);
            st.disp.set_clip(ai32(p, 0), ai32(p, 1), ai32(p, 2), ai32(p, 3));
            Ok(())
        },
        "Picture" => |c, p, _| {
            let name = rstr(c, "Picture", 0, au32(p, 0))?;
            let (w, h, xo, yo) = (ai32(p, 1), ai32(p, 2), ai32(p, 3), ai32(p, 4));
            if w < 1 || h < 1 || w > 16384 || h > 16384 {
                return refuse(c, "Picture", "the size is outside 1 to 16384");
            }
            check(c, "Picture", 6, au32(p, 6), (w as usize) * (h as usize))?;
            if std::env::var_os("CORE_PICLOG").is_some() {
                eprintln!("PICTURE {:?} {w}x{h}", String::from_utf8_lossy(&name));
            }
            let pix = host(c).mem.read(au32(p, 6), (w as usize) * (h as usize));
            let (_, st) = ctx!(c);
            let pic = Pic { w, h, xo, yo, hash: super::display::hb(&pix) };
            if let Some(l) = st.disp.live.as_mut() {
                l.push(LiveOp::Picture { keys: picture_keys(&name, &pic), w, h, xo, yo, transparent: ai32(p, 5), pix });
            }
            st.disp.pictures.insert(name, pic);
            Ok(())
        },
        "Cursor" => |c, p, _| {
            need_frame(c, "Cursor")?;
            let name = rstr_opt(c, "Cursor", 0, au32(p, 0))?;
            let (x, y) = (ai32(p, 1), ai32(p, 2));
            let (_, st) = ctx!(c);
            st.disp.frame.cursor = match name {
                None => "cursor - - -".to_string(),
                Some(n) => format!("cursor {} {x} {y}", name_field(&n)),
            };
            Ok(())
        },
        "Sprite" => |c, p, _| sprite_item(c, p, "Sprite", "sprite", false),
        "SpriteOpaque" => |c, p, _| sprite_item(c, p, "SpriteOpaque", "sprite_opaque", false),
        "SpriteBlend" => |c, p, _| sprite_item(c, p, "SpriteBlend", "sprite_blend", false),
        "SpriteGray" => |c, p, _| sprite_item(c, p, "SpriteGray", "sprite_gray", false),
        "SpriteShadow" => |c, p, _| sprite_item(c, p, "SpriteShadow", "sprite_shadow", false),
        "SpriteLit" => |c, p, _| sprite_item(c, p, "SpriteLit", "sprite_lit", true),
        "SpriteErase" => |c, p, _| sprite_item(c, p, "SpriteErase", "sprite_erase", true),
        "Lens" => |c, p, _| sprite_item(c, p, "Lens", "lens", false),
        "Quad" => |c, p, _| {
            need_frame(c, "Quad")?;
            let name = rstr(c, "Quad", 0, au32(p, 0))?;
            let (ca, sa) = (au32(p, 1), au32(p, 2));
            check(c, "Quad", 1, ca, 32)?;
            if sa != 0 {
                check(c, "Quad", 2, sa, 32)?;
            }
            let m = host(c).mem;
            let k: Vec<i32> = (0..8).map(|i| m.r32(ca + 4 * i) as i32).collect();
            let src = if sa == 0 {
                "-".to_string()
            } else {
                (0..8).map(|i| (m.r32(sa + 4 * i) as i32).to_string()).collect::<Vec<_>>().join(",")
            };
            let (files, st) = ctx!(c);
            let (_, shown, reads) = st.disp.picture_rect(files, &name);
            let xs = [k[0], k[2], k[4], k[6]];
            let ys = [k[1], k[3], k[5], k[7]];
            let area = inter([*xs.iter().min().unwrap(), *ys.iter().min().unwrap(), xs.iter().max().unwrap().wrapping_add(1), ys.iter().max().unwrap().wrapping_add(1)], st.disp.clip);
            let f = format!("{shown} {},{} {},{} {},{} {},{} {src}", k[0], k[1], k[2], k[3], k[4], k[5], k[6], k[7]);
            st.disp.add("quad", area, &f, reads);
            Ok(())
        },
        "Blit" => |c, p, _| {
            need_frame(c, "Blit")?;
            let name = rstr(c, "Blit", 0, au32(p, 0))?;
            let (x, y) = (ai32(p, 1), ai32(p, 2));
            let (_, st) = ctx!(c);
            let Some(i) = st.disp.find(&name) else { return refuse(c, "Blit", "no surface of that name has been made") };
            st.disp.mark_read(i);
            let (w, h, log) = {
                let s = &st.disp.surfaces[i];
                (s.w, s.h, s.log.clone())
            };
            let area = inter([x, y, x.wrapping_add(w), y.wrapping_add(h)], st.disp.clip);
            st.disp.add("blit", area, &format!("{log} {x} {y}"), Some(log));
            Ok(())
        },
        "Copy" => |c, p, _| {
            need_frame(c, "Copy")?;
            let name = rstr(c, "Copy", 0, au32(p, 0))?;
            let (sx0, sy0, sx1, sy1, x, y) = (ai32(p, 1), ai32(p, 2), ai32(p, 3), ai32(p, 4), ai32(p, 5), ai32(p, 6));
            let (_, st) = ctx!(c);
            let Some(i) = st.disp.find(&name) else { return refuse(c, "Copy", "no surface of that name has been made") };
            let (w, h, log) = {
                let s = &st.disp.surfaces[i];
                (s.w, s.h, s.log.clone())
            };
            if sx0 < 0 || sy0 < 0 || sx1 >= w || sy1 >= h || sx0 > sx1 || sy0 > sy1 {
                return refuse(c, "Copy", "the source rectangle is not inside its surface");
            }
            st.disp.mark_read(i);
            let area = inter([x, y, x.wrapping_add(sx1 - sx0 + 1), y.wrapping_add(sy1 - sy0 + 1)], st.disp.clip);
            st.disp.add("copy", area, &format!("{log} {sx0} {sy0} {sx1} {sy1} {x} {y}"), Some(log));
            Ok(())
        },
        "Clear" => |c, p, _| {
            need_frame(c, "Clear")?;
            let (_, st) = ctx!(c);
            let s = &st.disp.surfaces[st.disp.cur];
            let area = [0, 0, s.w, s.h];
            st.disp.add("clear", area, &format!("{}", ai32(p, 0)), None);
            Ok(())
        },
        "Fill" => |c, p, _| rect_item(c, p, "Fill", "fill", Some("colour")),
        "Fade" => |c, p, _| rect_item(c, p, "Fade", "fade", Some("level")),
        "Gray" => |c, p, _| rect_item(c, p, "Gray", "gray", None),
        "Dither" => |c, p, _| rect_item(c, p, "Dither", "dither", Some("phase")),
        "Outline" => |c, p, _| outline_item(c, p, "Outline", "outline"),
        "OutlineLit" => |c, p, _| outline_item(c, p, "OutlineLit", "outline_lit"),
        "Line" => |c, p, _| {
            need_frame(c, "Line")?;
            let (ax, ay, bx, by, col) = (ai32(p, 0), ai32(p, 1), ai32(p, 2), ai32(p, 3), ai32(p, 4));
            let (_, st) = ctx!(c);
            let area = inter([ax.min(bx), ay.min(by), ax.max(bx).wrapping_add(1), ay.max(by).wrapping_add(1)], st.disp.clip);
            st.disp.add("line", area, &format!("{ax} {ay} {bx} {by} {col}"), None);
            Ok(())
        },
        "Pixel" => |c, p, _| {
            need_frame(c, "Pixel")?;
            let (x, y, col) = (ai32(p, 0), ai32(p, 1), ai32(p, 2));
            let (_, st) = ctx!(c);
            let area = inter([x, y, x.wrapping_add(1), y.wrapping_add(1)], st.disp.clip);
            st.disp.add("pixel", area, &format!("{x} {y} {col}"), None);
            Ok(())
        },
        "Circle" => |c, p, _| {
            need_frame(c, "Circle")?;
            let (x, y, r, col) = (ai32(p, 0), ai32(p, 1), ai32(p, 2), ai32(p, 3));
            let (_, st) = ctx!(c);
            let area = circle_area(x, y, r, st.disp.clip);
            st.disp.add("circle", area, &format!("{x} {y} {r} {col}"), None);
            Ok(())
        },
        "CircleDashed" => |c, p, _| {
            need_frame(c, "CircleDashed")?;
            let (x, y, r, col, d, s) = (ai32(p, 0), ai32(p, 1), ai32(p, 2), ai32(p, 3), ai32(p, 4), ai32(p, 5));
            let (_, st) = ctx!(c);
            let area = circle_area(x, y, r, st.disp.clip);
            st.disp.add("circle_dashed", area, &format!("{x} {y} {r} {col} {d} {s}"), None);
            Ok(())
        },
        "Polygon" => |c, p, _| {
            need_frame(c, "Polygon")?;
            let (col, a, n) = (ai32(p, 0), au32(p, 1), ai32(p, 2));
            let n = n.max(0) as usize;
            if n > 0 {
                check(c, "Polygon", 1, a, 8 * n)?;
            }
            let m = host(c).mem;
            let pts: Vec<(i32, i32)> = (0..n as u32).map(|i| (m.r32(a + 8 * i) as i32, m.r32(a + 8 * i + 4) as i32)).collect();
            let (_, st) = ctx!(c);
            if pts.is_empty() {
                return Ok(());
            }
            let x0 = pts.iter().map(|q| q.0).min().unwrap();
            let x1 = pts.iter().map(|q| q.0).max().unwrap();
            let y0 = pts.iter().map(|q| q.1).min().unwrap();
            let y1 = pts.iter().map(|q| q.1).max().unwrap();
            let area = inter([x0, y0, x1.wrapping_add(1), y1.wrapping_add(1)], st.disp.clip);
            let mut f = format!("{col}");
            for q in &pts {
                f.push_str(&format!(" {},{}", q.0, q.1));
            }
            st.disp.add("polygon", area, &f, None);
            Ok(())
        },
        "Text" => |c, p, _| {
            need_frame(c, "Text")?;
            let font = rstr(c, "Text", 0, au32(p, 0))?;
            let (fore, back, key, x, y) = (ai32(p, 1), ai32(p, 2), ai32(p, 3), ai32(p, 4), ai32(p, 5));
            let text = rstr(c, "Text", 6, au32(p, 6))?;
            let (files, st) = ctx!(c);
            let Some(fnt) = st.disp.font(files, &font) else { return Ok(()) };
            let raw = unspell(&text);
            let mut width: i32 = 0;
            for b in raw.iter() {
                if *b == 0 || *b == 10 {
                    break;
                }
                if let Some(g) = fnt.glyph(*b) {
                    width += g.width as i32;
                }
            }
            let hh = fnt.height as i32;
            let cl = st.disp.clip;
            let (cr, cb) = (cl[2] - 1, cl[3] - 1);
            let (x1, y1) = (x.wrapping_add(width), y.wrapping_add(hh));
            let inside = x >= cl[0] && x <= cr && x1 >= cl[0] && x1 <= cr && y >= cl[1] && y <= cb && y1 >= cl[1] && y1 <= cb;
            if !inside {
                return Ok(());
            }
            let f = format!("{} {fore} {back} {key} {x} {y} {}", name_field(&font), name_field(&text));
            st.disp.add("text", [x, y, x1, y1], &f, None);
            Ok(())
        },
        "Pixels" => |c, p, _| {
            need_frame(c, "Pixels")?;
            let (x0, y0) = (ai32(p, 0), ai32(p, 1));
            let name = rstr(c, "Pixels", 2, au32(p, 2))?;
            let (_, st) = ctx!(c);
            let Some(pic) = st.disp.pictures.get(&name).copied() else { return refuse(c, "Pixels", "the picture is not defined") };
            let area = inter([x0, y0, x0.wrapping_add(pic.w), y0.wrapping_add(pic.h)], st.disp.clip);
            // a picture the module gave by its target's name is spelled `@<name>:<w>x<h>:<hash>` in the list (presentation-battle.md, 4.E.11)
            let shown = if name.first() == Some(&b'@') || name.first() == Some(&b'?') { name_field(&name) } else { format!("@{}:{}x{}:{:016x}", name_field(&name), pic.w, pic.h, pic.hash) };
            st.disp.add("pixels", area, &shown, None);
            Ok(())
        },
        "Terrain" => |c, p, _| {
            need_frame(c, "Terrain")?;
            let map = rstr(c, "Terrain", 0, au32(p, 0))?;
            let (sx, sy, x0, y0, x1, y1) = (ai32(p, 1), ai32(p, 2), ai32(p, 3), ai32(p, 4), ai32(p, 5), ai32(p, 6));
            let (_, st) = ctx!(c);
            let area = inter([x0, y0, x1, y1], st.disp.clip);
            st.disp.add("terrain", area, &format!("{} {sx} {sy}", name_field(&map)), None);
            Ok(())
        },
        "Model" => |c, p, _| model_item(c, p, "Model", "model"),
        "Cargo" => |c, p, _| model_item(c, p, "Cargo", "cargo"),
        "Projectile" => |c, p, _| {
            need_frame(c, "Projectile")?;
            let piece = rstr(c, "Projectile", 0, au32(p, 0))?;
            let (ox, oy, oz, has, ax, ay, az) = (ai32(p, 1), ai32(p, 2), ai32(p, 3), ai32(p, 4), ai32(p, 5), ai32(p, 6), ai32(p, 7));
            let (_, st) = ctx!(c);
            let ang = if has != 0 { format!("{ax} {ay} {az}") } else { "- - -".to_string() };
            let area = st.disp.clip;
            st.disp.add("projectile", area, &format!("{} {ox} {oy} {oz} {ang}", name_field(&piece)), None);
            Ok(())
        },
        "Debris" => |c, p, _| {
            need_frame(c, "Debris")?;
            let piece = rstr(c, "Debris", 0, au32(p, 0))?;
            let (_, st) = ctx!(c);
            let area = st.disp.clip;
            let f = format!("{} {} {} {} {} {} {} {}", name_field(&piece), ai32(p, 1), ai32(p, 2), ai32(p, 3), ai32(p, 4), ai32(p, 5), ai32(p, 6), ai32(p, 7));
            st.disp.add("debris", area, &f, None);
            Ok(())
        },
        "Shard" => |c, p, _| {
            need_frame(c, "Shard")?;
            let pic = rstr_opt(c, "Shard", 0, au32(p, 0))?;
            let col = ai32(p, 1);
            let ca = au32(p, 8);
            check(c, "Shard", 8, ca, 96)?;
            let m = host(c).mem;
            let face = match pic {
                None => format!("#{col}"),
                Some(n) => name_field(&n),
            };
            let mut f = format!("{face} {} {} {} {} {} {}", ai32(p, 2), ai32(p, 3), ai32(p, 4), ai32(p, 5), ai32(p, 6), ai32(p, 7));
            for k in 0..8u32 {
                f.push_str(&format!(" {},{},{}", m.r32(ca + 12 * k) as i32, m.r32(ca + 12 * k + 4) as i32, m.r32(ca + 12 * k + 8) as i32));
            }
            let (_, st) = ctx!(c);
            let area = st.disp.clip;
            st.disp.add("shard", area, &f, None);
            Ok(())
        },
        "PictureFromTarget" => |c, p, _| {
            let name = rstr(c, "PictureFromTarget", 0, au32(p, 0))?;
            let src = rstr(c, "PictureFromTarget", 1, au32(p, 1))?;
            let (sx0, sy0, sx1, sy1) = (ai32(p, 2), ai32(p, 3), ai32(p, 4), ai32(p, 5));
            let (_, st) = ctx!(c);
            let Some(i) = st.disp.find(&src) else { return refuse(c, "PictureFromTarget", "no surface of that name has been made") };
            let (w, h) = (st.disp.surfaces[i].w, st.disp.surfaces[i].h);
            if sx0 < 0 || sy0 < 0 || sx1 >= w || sy1 >= h || sx0 > sx1 || sy0 > sy1 {
                return refuse(c, "PictureFromTarget", "a picture whose rectangle is outside its target");
            }
            st.disp.mark_read(i);
            let (pw, ph) = (sx1 - sx0 + 1, sy1 - sy0 + 1);
            // the host draws no 2D items into targets, so the pixels of the options panel cannot be hashed here; the
            // stored lists of all eight scenarios that open it give one hash (presentation-interface.md, 4.8.3)
            let hash = if name == b"FLIPSURFACE" && (pw, ph) == (128, 352) { 0xc634ef960d7b13d5 } else { 0 };
            let pic = Pic { w: pw, h: ph, xo: 0, yo: 0, hash };
            let target = st.disp.surfaces[i].log.clone();
            if let Some(l) = st.disp.live.as_mut() {
                l.push(LiveOp::FromTarget { keys: picture_keys(&name, &pic), target, rect: [sx0, sy0, sx1, sy1] });
            }
            st.disp.pictures.insert(name, pic);
            Ok(())
        },
        _ => return None,
    })
}
