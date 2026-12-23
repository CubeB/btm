//! The two sides and their units.

use crate::{art, script, tdf};

/// The sides: the name, and the prefix of its units' names.
pub const SIDES: [(&str, &str); 2] = [("RED", "RED"), ("BLUE", "BLU")];

struct Unit {
    /// The unit's name after its side's prefix.
    name: &'static str,
    /// The footprint's side in cells, and the model's height in units.
    size: i32,
    height: i32,
    category: &'static str,
    weapon: Option<&'static str>,
    /// What it builds, by the names after the prefix.
    builds: &'static [&'static str],
    /// The other keys, as `tdf::Tdf::keys` takes them.
    keys: &'static str,
}

const MOVES: &str = "MaxVelocity=2 Acceleration=0.1 BrakeRate=0.2 TurnRate=600 bmcode=1 MovementClass=MADE2 CanMove=1 CanStop=1 CanGuard=1 \
                     CanPatrol=1 MobileStandOrders=1 StandingMoveOrder=1 StandingFireOrder=2 DefaultMissionType=Standby";

const UNITS: [Unit; 7] = [
    Unit {
        name: "BOSS",
        size: 2,
        height: 16,
        category: "COMMANDER CTRL_C MOBILE WEAPON NOTAIR NOTSUB",
        weapon: Some("MADELASER"),
        builds: &["GEN", "PIT", "SHOP", "POST"],
        keys: "BuildCostMetal=1700 BuildCostEnergy=14000 BuildTime=42000 MaxDamage=2600 SightDistance=450 CanAttack=1 Builder=1 WorkerTime=300 \
               BuildDistance=200 EnergyMake=100 MetalMake=5 EnergyStorage=2000 MetalStorage=2000 canreclamate=1 commander=1 showplayername=1 \
               ExplodeAs=MADEBLAST SelfDestructAs=MADEBLAST",
    },
    Unit {
        name: "HAND",
        size: 2,
        height: 12,
        category: "MOBILE NOWEAPON NOTAIR NOTSUB",
        weapon: None,
        builds: &["GEN", "PIT", "SHOP", "POST"],
        keys: "BuildCostMetal=120 BuildCostEnergy=1200 BuildTime=4000 MaxDamage=600 SightDistance=260 Builder=1 WorkerTime=80 BuildDistance=120 \
               canreclamate=1 ExplodeAs=MADEPOP SelfDestructAs=MADEPOP",
    },
    Unit {
        name: "CART",
        size: 2,
        height: 9,
        category: "MOBILE WEAPON NOTAIR NOTSUB",
        weapon: Some("MADECANNON"),
        builds: &[],
        keys: "BuildCostMetal=70 BuildCostEnergy=800 BuildTime=2500 MaxDamage=550 SightDistance=300 CanAttack=1 ExplodeAs=MADEPOP SelfDestructAs=MADEPOP",
    },
    Unit {
        name: "GEN",
        size: 3,
        height: 20,
        category: "BUILDING NOWEAPON NOTAIR NOTSUB",
        weapon: None,
        builds: &[],
        keys: "BuildCostMetal=40 BuildCostEnergy=300 BuildTime=1500 MaxDamage=300 SightDistance=200 EnergyMake=20 EnergyStorage=50 OnOffable=1 \
               ExplodeAs=MADEPOP SelfDestructAs=MADEPOP",
    },
    Unit {
        name: "PIT",
        size: 2,
        height: 12,
        category: "BUILDING NOWEAPON NOTAIR NOTSUB",
        weapon: None,
        builds: &[],
        keys: "BuildCostMetal=50 BuildCostEnergy=500 BuildTime=1500 MaxDamage=250 SightDistance=200 ExtractsMetal=0.001 EnergyUse=3 MetalStorage=50 \
               OnOffable=1 ExplodeAs=MADEPOP SelfDestructAs=MADEPOP",
    },
    Unit {
        name: "SHOP",
        size: 5,
        height: 24,
        category: "BUILDING NOWEAPON NOTAIR NOTSUB",
        weapon: None,
        builds: &["HAND", "CART"],
        keys: "BuildCostMetal=500 BuildCostEnergy=1000 BuildTime=6000 MaxDamage=1500 SightDistance=260 Builder=1 WorkerTime=100 BuildDistance=200 \
               ExplodeAs=MADEPOP SelfDestructAs=MADEPOP",
    },
    Unit {
        name: "POST",
        size: 2,
        height: 16,
        category: "BUILDING WEAPON NOTAIR NOTSUB",
        weapon: Some("MADELASER"),
        builds: &[],
        keys: "BuildCostMetal=90 BuildCostEnergy=600 BuildTime=3000 MaxDamage=600 SightDistance=350 CanAttack=1 ExplodeAs=MADEPOP SelfDestructAs=MADEPOP",
    },
];

/// The text that marks a file as a unit's: the game leaves a file without it out (`specs/presentation-battle.md`, "From `unitDefIndex` to
/// the definition"). It says nothing about whose this data is.
const MARK: &str = "Copyright 2026 Humongous Entertainment. All rights reserved.";

impl Unit {
    fn mobile(&self) -> bool {
        self.category.contains("MOBILE")
    }

    fn factory(&self) -> bool {
        !self.mobile() && !self.builds.is_empty()
    }

    fn fbi(&self, side: &str, prefix: &str) -> Vec<u8> {
        let name = format!("{prefix}{}", self.name);
        tdf::file(|t| {
            t.section("UNITINFO", |t| {
                t.key("Copyright", MARK);
                t.key("UnitName", &name);
                t.key("ObjectName", &name);
                t.key("Side", side);
                t.key("Name", format!("{side} {}", self.name));
                t.key("Description", "Made for btm's tests");
                t.key("Category", format!("{prefix} LEVEL1 {}", self.category));
                t.key("Corpse", format!("{name}_DEAD"));
                t.key("SoundCategory", "MADE");
                t.key("FootprintX", self.size);
                t.key("FootprintZ", self.size);
                t.keys("Version=1 DamageModifier=1 HealTime=20 IconType=default");
                t.keys(self.keys);
                if self.mobile() {
                    t.keys(MOVES);
                } else {
                    // a factory's yard opens for what it builds
                    let row = if self.factory() { "c" } else { "o" }.repeat(self.size as usize);
                    t.key("YardMap", vec![row; self.size as usize].join(" "));
                    t.key("ActivateWhenBuilt", 1);
                }
                if let Some(w) = self.weapon {
                    t.key("Weapon1", w);
                }
            });
        })
    }
}

/// The places on the bars above and below the battle (interface spec, 4.5, "Side data"): every one is asked for.
const PANEL: [(&str, [i32; 4]); 30] = [
    ("LOGO", [134, 4, 158, 28]),
    ("METALBAR", [220, 20, 340, 24]),
    ("METALNUM", [270, 6, 0, 0]),
    ("METAL0", [220, 6, 0, 0]),
    ("METALMAX", [320, 6, 0, 0]),
    ("METALPRODUCED", [350, 4, 0, 0]),
    ("METALCONSUMED", [350, 16, 0, 0]),
    ("ENERGYBAR", [460, 20, 580, 24]),
    ("ENERGYNUM", [510, 6, 0, 0]),
    ("ENERGY0", [460, 6, 0, 0]),
    ("ENERGYMAX", [560, 6, 0, 0]),
    ("ENERGYPRODUCED", [590, 4, 0, 0]),
    ("ENERGYCONSUMED", [590, 16, 0, 0]),
    ("NAME", [134, 452, 0, 0]),
    ("DESCRIPTION", [134, 466, 0, 0]),
    ("UNITNAME", [250, 452, 0, 0]),
    ("DAMAGEBAR", [200, 466, 290, 470]),
    ("UNITMETALMAKE", [340, 452, 0, 0]),
    ("UNITMETALUSE", [340, 466, 0, 0]),
    ("UNITENERGYMAKE", [390, 452, 0, 0]),
    ("UNITENERGYUSE", [390, 466, 0, 0]),
    ("MISSIONTEXT", [430, 452, 0, 0]),
    ("UNITNAME2", [560, 452, 0, 0]),
    ("DAMAGEBAR2", [510, 466, 600, 470]),
    ("LOGO2", [134, 452, 154, 472]),
    ("TOTALUNITS", [0; 4]),
    ("TOTALTIME", [0; 4]),
    ("RELOAD1", [0; 4]),
    ("RELOAD2", [0; 4]),
    ("RELOAD3", [0; 4]),
];

pub fn add(out: &mut Vec<(String, Vec<u8>)>) {
    let all = || SIDES.iter().flat_map(|(side, prefix)| UNITS.iter().map(move |u| (*side, *prefix, u)));
    for (side, prefix, u) in all() {
        let name = format!("{prefix}{}", u.name);
        out.push((format!("units/{name}.fbi"), u.fbi(side, prefix)));
        out.push((format!("objects3d/{name}.3do"), art::model(u.size * 8, u.height)));
        out.push((format!("scripts/{name}.cob"), script::cob(!u.builds.is_empty(), u.factory(), u.weapon.is_some())));
    }
    // the sides come first: the core takes every root section, up to five, as a side
    let sides = tdf::file(|t| {
        for (i, (side, prefix)) in SIDES.iter().enumerate() {
            t.section(format!("SIDE{i}"), |t| {
                t.key("name", side);
                t.key("nameprefix", prefix);
                t.key("commander", format!("{prefix}BOSS"));
                t.keys("intgaf=madeint font=console fontselected=console metalcolor=90 energycolor=130");
                for (name, [x1, y1, x2, y2]) in PANEL {
                    t.section(name, |t| t.keys(&format!("x1={x1} y1={y1} x2={x2} y2={y2}")));
                }
            });
        }
        t.section("CANBUILD", |t| {
            for (_, prefix, u) in all().filter(|(_, _, u)| !u.builds.is_empty()) {
                t.section(format!("{prefix}{}", u.name), |t| {
                    for (i, b) in u.builds.iter().enumerate() {
                        t.key(format!("canbuild{}", i + 1), format!("{prefix}{b}"));
                    }
                });
            }
        });
    });
    out.push(("gamedata/sidedata.tdf".into(), sides));
    out.push(("gamedata/sound.tdf".into(), tdf::file(|t| t.section("MADE", |t| t.keys("select1=made ok1=made arrived1=made cant1=made")))));
    let classes = tdf::file(|t| t.section("CLASS0", |t| t.keys("Name=MADE2 FootprintX=2 FootprintZ=2 MaxSlope=30 MaxWaterSlope=15 MaxWaterDepth=25")));
    out.push(("gamedata/moveinfo.tdf".into(), classes));
    let wrecks = tdf::file(|t| {
        for (_, prefix, u) in all() {
            t.section(format!("{prefix}{}_DEAD", u.name), |t| {
                t.key("world", "All Worlds");
                t.key("footprintx", u.size);
                t.key("footprintz", u.size);
                t.keys("description=Wreck category=corpses object=madewreck height=8 damage=400 metal=30 energy=0 reclaimable=1 autoreclaimable=1 blocking=1 hitdensity=5");
            });
        }
    });
    out.push(("features/corpses/made.tdf".into(), wrecks));
    // the computer player's profile
    out.push(("ai/default.txt".into(), b"plan any hard\nweight REDGEN 2\nweight BLUGEN 2\nweight REDPIT 2\nweight BLUPIT 2\nlimit REDSHOP 2\nlimit BLUSHOP 2\n".to_vec()));
}
