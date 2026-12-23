//! The weapons, the map's features, and the tables of sounds, meteors and lines of sight.

use crate::tdf;

/// The weapons: the name, the damage, and the keys. The two without a range are what a unit leaves when it blows up.
const WEAPONS: [(&str, i32, &str); 5] = [
    ("MADELASER", 25, "range=300 reloadtime=1 weaponvelocity=400 areaofeffect=16 lineofsight=1 turret=1 rendertype=0 color=1"),
    ("MADECANNON", 60, "range=360 reloadtime=1.5 weaponvelocity=450 areaofeffect=24 ballistic=1 turret=1 rendertype=1"),
    ("MADEPOP", 40, "range=1 areaofeffect=32"),
    ("MADEBLAST", 300, "range=1 areaofeffect=200"),
    ("MADEMETEOR", 100, "range=1 areaofeffect=64 meteor=1 ballistic=1 weaponvelocity=900"),
];

/// The largest table of the lines of sight.
const TABLES: i32 = 36;

pub fn add(out: &mut Vec<(String, Vec<u8>)>) {
    let weapons = tdf::file(|t| {
        for (i, (name, damage, keys)) in WEAPONS.iter().enumerate() {
            t.section(name, |t| {
                t.key("ID", i + 1);
                t.key("name", name);
                t.keys("tolerance=3000 edgeeffectiveness=0.5 explosiongaf=madefx explosionart=madeboom waterexplosiongaf=madefx");
                t.keys("waterexplosionart=madeboom lavaexplosiongaf=madefx lavaexplosionart=madeboom soundstart=made soundhit=made");
                t.keys(keys);
                t.section("DAMAGE", |t| t.key("default", damage));
            });
        }
    });
    out.push(("weapons/made.tdf".into(), weapons));
    out.push(("gamedata/allsound.tdf".into(), tdf::file(|t| t.section("MADE", |t| t.key("sound", "made")))));
    let meteor = "MeteorWeapon=MADEMETEOR MeteorRadius=64 MeteorDensity=0.01 MeteorDuration=20 MeteorInterval=10";
    out.push(("gamedata/meteor.tdf".into(), tdf::file(|t| t.section("Default", |t| t.keys(meteor)))));
    let features = tdf::file(|t| {
        for (name, keys) in [
            ("MadeTree", "seqname=tree height=24 damage=50 metal=0 energy=25 reclaimable=1 autoreclaimable=1 blocking=1 footprintx=1 footprintz=1"),
            ("MadeRock", "seqname=rock height=20 damage=500 metal=20 energy=0 reclaimable=1 autoreclaimable=1 blocking=1 footprintx=2 footprintz=2"),
            ("MadeMetal", "seqname=rock height=1 damage=100000 metal=80 energy=0 indestructible=1 blocking=0 footprintx=2 footprintz=2 nodisplayinfo=1"),
        ] {
            t.section(name, |t| {
                t.key("world", "All Worlds");
                t.key("description", name);
                t.keys("category=made filename=madeland");
                t.keys(keys);
            });
        }
    });
    out.push(("features/all worlds/made.tdf".into(), features));
    out.push(("gamedata/los.tdf".into(), sight()));
}

/// The lines of sight (`specs/los_radar.md`, "The line of sight tables"): table `k` has a line to each cell of a quarter of the edge of
/// a square of radius `k`, and the module turns each for the other quarters.
fn sight() -> Vec<u8> {
    let near = |j: i32, e: i32, k: i32| (2 * j * e + k) / (2 * k);
    tdf::file(|t| {
        t.section("TABLEINFO", |t| t.key("numtables", TABLES));
        for k in 1..=TABLES {
            let down = (0..=k).map(|e| (1..=k).map(|j| (j, near(j, e, k))).collect::<Vec<_>>());
            let right = (0..k).map(|e| (1..=k).map(|j| (near(j, e, k), j)).collect::<Vec<_>>());
            let lines: Vec<Vec<(i32, i32)>> = down.chain(right).collect();
            t.section(format!("TABLE{k}"), |t| {
                t.key("numlines", lines.len());
                for (i, line) in lines.iter().enumerate() {
                    let cells: Vec<String> = line.iter().map(|(p, q)| format!("{p}, {q}")).collect();
                    t.key(format!("line{}", i + 1), format!("{k}, {}", cells.join(", ")));
                }
            });
        }
    })
}
