use std::collections::HashMap;
use std::io::Write;

use btm_raster::run::{advance, frame_file, make_renderer, pixels_of, Run};
use btm_raster::{raster, util};
#[cfg(feature = "testhooks")]
use btm_raster::{tables, vfs};

fn main() {
    if cfg!(not(feature = "testhooks")) || std::env::var_os("RASTER_PANIC").is_none() {
        std::panic::set_hook(Box::new(|_| {}));
    }
    let args: Vec<String> = std::env::args().collect();
    #[cfg(feature = "testhooks")]
    {
    if args.len() >= 4 && args[1] == "cat" {
        let mut v = vfs::Vfs::mount(std::path::Path::new(&args[2]));
        match v.read(&args[3]) {
            Some(d) => {
                std::io::stdout().write_all(&d).ok();
            }
            None => std::process::exit(3),
        }
        return;
    }
    if args.len() >= 3 && args[1] == "tables" {
        let d = std::fs::read(&args[2]).unwrap();
        let t = tables::Tables::new(d[16..1040].to_vec());
        for (n, v) in [("blend", &t.blend), ("shade", &t.shade), ("light", &t.light), ("gray", &t.gray), ("tint", &t.tint)] {
            println!("{} {}", n, util::hex(&util::sha256(v)));
        }
        return;
    }
    }
    if args.len() < 2 || args[1] != "raster" && args[1] != "raster-made" {
        return;
    }
    // CORE raster --game DIR CALLS OUT
    let mut game = String::new();
    let mut rest = Vec::new();
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--game" && i + 1 < args.len() {
            game = args[i + 1].clone();
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    if rest.len() < 2 {
        return;
    }
    let calls = std::fs::read_to_string(&rest[0]).unwrap_or_default();
    let mut out = std::fs::File::create(&rest[1]).expect("out");

    let mut cur_list = String::new();
    let mut text = String::new();
    let mut run: Option<Run> = None;
    for line in calls.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 3 {
            continue;
        }
        let (name, list, tick) = (f[0], f[1], raster::pnum(f[2]));
        if list != cur_list {
            text = std::fs::read(list).map(|b| b.iter().map(|&c| c as char).collect::<String>()).unwrap_or_default();
            cur_list = list.to_string();
            run = None;
        }
        let lines: Vec<&str> = text.lines().collect();
        let value: String = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match name {
            "draw" => {
                if run.is_none() {
                    run = make_renderer(&game).map(|r| Run { r, pos: 0, done: HashMap::new(), trace: -1 });
                }
                match run.as_mut() {
                    None => "null".to_string(),
                    Some(run) => {
                        if let Some((a, b)) = run.done.get(&tick) {
                            format!("[\"{}\",\"{}\"]", a, b)
                        } else {
                            advance(run, &lines, tick);
                            let a = util::hex(&util::sha256(&run.r.tab.pal));
                            let b = util::hex(&util::sha256(&pixels_of(&run.r)));
                            run.done.insert(tick, (a.clone(), b.clone()));
                            format!("[\"{}\",\"{}\"]", a, b)
                        }
                    }
                }
            }
            "frame-dump" => match make_renderer(&game) {
                None => "null".to_string(),
                Some(r) => {
                    let mut fresh = Run { r, pos: 0, done: HashMap::new(), trace: -1 };
                    advance(&mut fresh, &lines, tick);
                    format!("\"{}\"", util::hex(&frame_file(&fresh.r, tick)))
                }
            },
            _ => String::new(),
        })) {
            Ok(v) if v.is_empty() => continue,
            Ok(v) => v,
            Err(_) => {
                run = None;
                "null".to_string()
            }
        };
        writeln!(out, "{}\t{}", name, value).ok();
        out.flush().ok();
    }
}
