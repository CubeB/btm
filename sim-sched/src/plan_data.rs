use sim::plan::{Arg, Step};

/// Every `Arg::Named` the plans use, with its meaning. The engine must resolve each when it runs the step.
pub const NAMED_ARGS: &[(&str, &str)] = &[
    ("local_player", "slot (0 to 9) of the player whose machine this is (the viewing player); economy.UpdateResourceSharing returns unless the game is a network game"),
    ("econ_map_info", "linear address of an EconMapInfo (unitSlots, playerCount) the engine filled"),
    ("economy_region", "block address of the region the engine allocated for economy, of the size economy.RegionSize returned"),
    ("economy_region_size", "the byte size economy.RegionSize returned"),
    ("path_map_info", "linear address of a PathMapInfo (width, height, unitSlots, moveClassCount) the engine filled"),
    ("pathfinding_region", "block address of the region allocated for pathfinding, of the size pathfinding.RegionSize returned"),
    ("pathfinding_region_size", "the byte size pathfinding.RegionSize returned"),
    ("los_map_info", "linear address of a LosRadarMapInfo (unitSlots) the engine filled"),
    ("los_radar_region", "block address of the region allocated for los_radar, of the size los_radar.RegionSize returned"),
    ("los_radar_region_size", "the byte size los_radar.RegionSize returned"),
    ("players_map_info", "linear address of a PlayersMapInfo (playerCount) the engine filled"),
    ("players_region", "block address of the region allocated for players, of the size players.RegionSize returned"),
    ("players_region_size", "the byte size players.RegionSize returned"),
    ("move_limits", "linear address of the MapMoveLimits array units.GetMovementLimits returned"),
    ("move_class_count", "the number of movement classes units.LoadUnitTypes loaded (the count of move_limits)"),
];

/// Random streams are plain ints (module-abi 7): 0 is the main stream, 1 the load stream.
const STREAM_MAIN: i32 = 0;
const STREAM_LOAD: i32 = 1;

/// The order the inboxes are delivered at the end of each phase, from schedule.md "Routes" ("engine" has no inbox
/// of its own to deliver, so it is left out). Pathfinding has no `Apply` export; the engine handles it natively.
pub const DRAIN_ORDER: &[&str] = &[
    "economy", "units", "orders", "players", "features", "weapons", "map", "wind_meteors", "targeting", "ai",
    "los_radar", "pathfinding", "scripts", "movement",
];

/// The order of the `Apply (once)` steps in the tick table and the tail steps of "After the phases" (the order of
/// 3.1c's program), which differs from `DRAIN_ORDER`.
pub const DRAIN_ORDER_PROGRAM: &[&str] = &[
    "economy", "units", "players", "features", "map", "weapons", "targeting", "wind_meteors", "los_radar",
    "pathfinding", "ai", "orders", "scripts", "movement",
];

fn optional_module(m: &str) -> bool {
    matches!(m, "ai" | "mission" | "wind_meteors")
}

fn call(module: &'static str, slot: &'static str, args: Vec<Arg>) -> Step {
    Step::Call { module, slot, args, optional: optional_module(module) }
}

fn native(name: &'static str) -> Step {
    Step::Native { name }
}

fn phase(name: &'static str) -> Step {
    Step::Phase { name }
}

fn drain(order: &[&'static str]) -> Step {
    Step::Drain { subscribers: order.to_vec() }
}

/// The tick (schedule.md "The tick"), with the inbox order of "Routes".
pub fn tick_plan() -> Vec<Step> {
    build_tick(DRAIN_ORDER)
}

/// The tick with the order of the program's `Apply (once)` steps for the drains instead of the Routes order.
pub fn tick_plan_program_order() -> Vec<Step> {
    build_tick(DRAIN_ORDER_PROGRAM)
}

fn build_tick(d: &[&'static str]) -> Vec<Step> {
    vec![
        phase("0 net"),
        native("net.ApplyReceivedPackets"),
        drain(d),
        phase("1 units"),
        call("units", "UpdateAllUnits", vec![]),
        native("presentation.CycleFollowedUnit"),
        drain(d),
        phase("2 projectiles"),
        native("sim_events.Drain"),
        drain(d),
        call("weapons", "UpdateProjectiles", vec![]),
        phase("3 explosions"),
        native("sim_events.Drain"),
        drain(d),
        call("weapons", "UpdateExplosions", vec![]),
        phase("4 players"),
        native("sim_events.Drain"),
        call("players", "UpdatePlayers", vec![]),
        drain(d),
        phase("5 features"),
        native("sim_events.Drain"),
        call("features", "UpdateFeatures", vec![]),
        drain(d),
        phase("6 wind"),
        native("sim_events.Drain"),
        drain(d),
        call("wind_meteors", "UpdateWind", vec![Arg::Const(STREAM_MAIN)]),
        phase("7 meteors"),
        native("sim_events.Drain"),
        drain(d),
        call("wind_meteors", "UpdateMeteors", vec![]),
        phase("tail"),
        native("sim_events.Drain"),
        native("presentation.CameraFollowUnit"),
        native("presentation.AdvanceParticles"),
        native("players.UpdateBlink"),
        drain(d),
        call("los_radar", "ExpireEyeballs", vec![]),
        call("economy", "UpdateResourceSharing", vec![Arg::Named("local_player")]),
        // "No inbox holds an effect when the tick ends": the two calls above may queue effects.
        drain(d),
        native("net.SendQueuedPackets"),
    ]
}

/// The load (schedule.md "The load"): the 27 steps in order. Two engine-only steps are added where the schedule
/// says the engine does something around them: `engine.PublishWindMeteorsReset` just before step 14 and
/// `engine.GrowStateBlock` after step 21.
pub fn load_plan() -> Vec<Step> {
    let n = |s| native(s);
    vec![
        n("features.LoadFeatureFileList"),
        n("units.InitUnitCategories"),
        n("features.NopAfterFeatureEnum"),
        n("weapons.AllocWeaponArray"),
        n("weapons.LoadWeaponTypes"),
        n("los_radar.LoadTntMap"),
        n("units.LoadUnitTypes"),
        n("units.LoadDownloadMenus"),
        n("units.AllocateUnitMemory"),
        n("features.ResolveFeatureLinks"),
        n("features.FreeFeatureFileList"),
        n("units.GetMovementLimits"),
        call("map", "BuildAllPassMaps", vec![Arg::Named("move_limits"), Arg::Named("move_class_count")]),
        n("engine.PublishWindMeteorsReset"),
        call("wind_meteors", "UpdateWind", vec![Arg::Const(STREAM_LOAD)]),
        call("mission", "GetGameType", vec![]),
        call("wind_meteors", "InitMeteors", vec![]),
        n("los_radar.InitRadar"),
        call("pathfinding", "RegionSize", vec![Arg::Named("path_map_info")]),
        call("economy", "RegionSize", vec![Arg::Named("econ_map_info")]),
        call("players", "RegionSize", vec![Arg::Named("players_map_info")]),
        call("los_radar", "RegionSize", vec![Arg::Named("los_map_info")]),
        n("engine.GrowStateBlock"),
        // economy.Init(map, world, region, size): the world view is kept by the host, so 0.
        call("economy", "Init", vec![Arg::Named("econ_map_info"), Arg::Const(0), Arg::Named("economy_region"), Arg::Named("economy_region_size")]),
        call("los_radar", "Init", vec![Arg::Named("los_map_info"), Arg::Named("los_radar_region"), Arg::Named("los_radar_region_size")]),
        call("players", "Init", vec![Arg::Named("players_map_info"), Arg::Named("players_region"), Arg::Named("players_region_size")]),
        n("players.InitPlayers"),
        call("pathfinding", "Init", vec![Arg::Named("path_map_info"), Arg::Named("pathfinding_region"), Arg::Named("pathfinding_region_size")]),
        n("weapons.InitExplosions"),
    ]
}

/// A readable dump, one line per step.
pub fn describe(plan: &[Step]) -> String {
    let mut s = String::new();
    for st in plan {
        match st {
            Step::Phase { name } => s.push_str(&format!("== phase {name}\n")),
            Step::Call { module, slot, args, optional } => {
                let a: Vec<String> = args
                    .iter()
                    .map(|a| match a {
                        Arg::Const(v) => v.to_string(),
                        Arg::Named(n) => format!("${n}"),
                    })
                    .collect();
                s.push_str(&format!("  call {module}.{slot}({}){}\n", a.join(", "), if *optional { " [optional]" } else { "" }));
            }
            Step::Native { name } => s.push_str(&format!("  native {name}\n")),
            Step::Drain { subscribers } => s.push_str(&format!("  drain {}\n", subscribers.join(" > "))),
        }
    }
    s
}
