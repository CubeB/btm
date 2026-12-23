//! The map: low hills with a lake in the middle, and a start position at each side of it.

use crate::tdf;
use files::write::{encode_tnt, TntWrite};

/// The map's name.
pub const MAP: &str = "Made Field";
/// The start positions, in world units.
pub const STARTS: [(i32, i32); 2] = [(400, 1024), (1648, 1024)];

/// The map's side in cells of 16 units.
const SIDE: i32 = 128;
const SEA: u8 = 50;
const LAND: i32 = 100;
/// The features of the cells, as `weapons::add` defines them.
const FEATURES: [&str; 3] = ["MadeTree", "MadeRock", "MadeMetal"];
const NONE: u16 = 0xffff;

fn squared(x: i32, y: i32) -> i32 {
    x * x + y * y
}

fn height(x: i32, y: i32) -> u8 {
    let start = STARTS.iter().any(|(sx, sz)| squared(x - sx / 16, y - sz / 16) < 14 * 14);
    // hills: a wave of 0 to 6 along each axis
    let wave = |v: i32| (v % 24 - 12).abs() / 2;
    let land = if start { LAND } else { LAND + wave(x) + wave(y) };
    // the lake: a flat bed, and a shore that rises to the land over 24 cells
    let lake = 20 + (squared(x - SIDE / 2, y - SIDE / 2) - 36).max(0) / 8;
    land.min(lake) as u8
}

fn features() -> Vec<u16> {
    let mut cells = vec![NONE; (SIDE * SIDE) as usize];
    let mut put = |x: i32, y: i32, f: u16| cells[(y * SIDE + x) as usize] = f;
    for i in 0..60 {
        let (x, y) = (8 + (i * 37) % (SIDE - 16), 8 + (i * 53) % (SIDE - 16));
        let clear = STARTS.iter().all(|(sx, sz)| squared(x - sx / 16, y - sz / 16) > 20 * 20);
        if clear && height(x, y) > SEA + 20 {
            put(x, y, u16::from(i % 3 == 0));
        }
    }
    // the metal the extractors stand on, around each start position
    for (sx, sz) in STARTS {
        for (dx, dy) in [(-10, 0), (0, -10), (0, 10), (-8, -8), (-8, 8)] {
            put(sx / 16 + dx, sz / 16 + dy, 2);
        }
    }
    cells
}

pub fn add(out: &mut Vec<(String, Vec<u8>)>) {
    let cells = || (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
    let half = (SIDE / 2) as usize;
    let tnt = TntWrite {
        width: SIDE as usize,
        height: SIDE as usize,
        sea_level: SEA,
        tile_indices: vec![0; half * half],
        heights: cells().map(|(x, y)| height(x, y)).collect(),
        features: features(),
        tile_graphics: (0..1024).map(|i| 100 + ((i * 7 + i / 32 * 3) % 40) as u8).collect(),
        feature_names: FEATURES.to_vec(),
        minimap_width: half,
        minimap_height: half,
        minimap: (0..half * half).map(|i| 100 + ((i + i / half) % 40) as u8).collect(),
    };
    out.push((format!("maps/{MAP}.tnt"), encode_tnt(&tnt).expect("the map")));
    let ota = tdf::file(|t| {
        t.section("GlobalHeader", |t| {
            t.key("missionname", MAP);
            t.key("missiondescription", "A map made for btm's tests");
            t.key("planet", "Made Planet");
            t.key("numplayers", 2);
            t.key("size", format!("{0} x {0}", SIDE / 16));
            t.keys("minwindspeed=5 maxwindspeed=20 gravity=112 tidalstrength=20 solarstrength=20 lavaworld=0 killmul=50 timemul=0");
            t.section("Schema 0", |t| {
                t.key("Type", "Network 1");
                t.key("aiprofile", "default");
                t.keys("SurfaceMetal=2 HumanMetal=1000 HumanEnergy=1000 ComputerMetal=1000 ComputerEnergy=1000");
                t.section("specials", |t| {
                    for (i, (x, z)) in STARTS.iter().enumerate() {
                        t.section(format!("special{i}"), |t| {
                            t.key("specialwhat", format!("StartPos{}", i + 1));
                            t.key("XPos", x);
                            t.key("ZPos", z);
                        });
                    }
                });
            });
        });
    });
    out.push((format!("maps/{MAP}.ota"), ota));
}
