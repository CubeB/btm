# sim-sched notes

Plans: `load_plan()` has the 27 steps of schedule.md "The load" plus two engine-only steps (`engine.PublishWindMeteorsReset`
before step 14, `engine.GrowStateBlock` after step 21). `tick_plan()` follows "The tick". Run order of the native steps below
is the plan's order; each leaves state that later steps read.

## Native load steps (the work list)
1. `features.LoadFeatureFileList`: read every feature definition file; keep them until step 11.
2. `units.InitUnitCategories`: does nothing.
3. `features.NopAfterFeatureEnum`: does nothing.
4. `weapons.AllocWeaponArray`: allocate the table of projectiles.
5. `weapons.LoadWeaponTypes`: read the weapon definitions (weapon types, found later by name).
6. `los_radar.LoadTntMap`: load, in order, each feature type the map file names, then each mission feature not loaded yet
   (burn weapon looked up in the weapon types). Make the map cells (heights, sea level, feature per cell), map size, mission
   params (wind, gravity, tides, surface metal). Publish from `engine`: `WIND_METEORS_LIMITS` always, and `FEATURES_PLACE`
   for the map's features unless a saved game loads. Load runs outside the tick, so these deliver at once.
7. `units.LoadUnitTypes`: unit types (three weapons + explosion + self-destruct weapons by name), each type's corpse loaded
   as a feature type after the map's, and the movement classes.
8. `units.LoadDownloadMenus`: match build menus to the units' own types.
9. `units.AllocateUnitMemory`: unit slots = 10 x units a player may have, plus one.
10. `features.ResolveFeatureLinks`: for feature types in index order, load the dead/reclaimed/burnt types each names (and
    resolve those in turn); the feature type index follows from steps 6, 7, 10.
11. `features.FreeFeatureFileList`: free the definitions.
12. `units.GetMovementLimits`: return the limits of the movement classes (-> `move_limits`, `move_class_count`).
17. `los_radar.InitRadar`: nothing of another subsystem.
25. `players.InitPlayers`: per player slot in use: ai records (`ai.CreateSquads`, `CreateSquadManager`, `CreatePlayerAI`),
    `units.CreateFactoryIndex`, `los_radar.CreateUnitIndex`; then the mission's AI script runs as commands; ai reads the weight
    scripts of each active computer player.
27. `weapons.InitExplosions`: the three explosion animations; 391,606 draws from the LOAD stream (12 frames of 64 down to 20
    step 4, 15 of 128 down to 30 step 7, 15 of 200 down to 46 step 11, pixel by pixel). The draws move the stream.
Engine-only: `engine.PublishWindMeteorsReset` (publish `WIND_METEORS_RESET` from `engine`, delivered at once);
`engine.GrowStateBlock` (grow the state block by what each of the four RegionSize results needs, then allocate the regions
the `*_region` named args point to). The engine must also fill the four `*_map_info` records (map size, unit slots, player
count, move class count via `PathWorldView.MoveClass`) and, after step 27, shuffle start positions with load-stream draws
(schedule.md "Draws from the load stream", items 3) and run `players.UpdatePlayersOnStream(1)`.

## Native tick steps
`net.ApplyReceivedPackets` and `net.SendQueuedPackets` (network play only), `presentation.CycleFollowedUnit`,
`presentation.CameraFollowUnit`, `presentation.AdvanceParticles`, `sim_events.Drain` (phases 2-7 and tail, 7 times),
`players.UpdateBlink` (engine slot of players). Unknown names are ignored by the engine after one log line.

## Ambiguities and choices
- Two drain orders exist. "Routes" prose: engine, economy, units, orders, players, features, weapons, map, wind_meteors,
  targeting, ai, los_radar, pathfinding, scripts, movement. The tick table / tail steps (the program's order): economy,
  units, players, features, map, weapons, targeting, wind_meteors, los_radar, pathfinding, ai, orders, scripts, movement.
  `tick_plan()` uses the Routes order (minus `engine`, which has no inbox); `tick_plan_program_order()` the other.
  Try the second if a trace diverges where two inboxes interact.
- A Drain means: deliver each inbox in order, repeating from the first while any inbox holds an effect.
- Drains sit where the tick table puts its `Apply (once)` steps: phases 0, 1, 4, 5 have them after the pass; phases 2, 3, 6,
  7 before it (so the pass's effects wait for the next phase's leading drain; the tail's covers phase 7).
- The tail ends with a second Drain after `ExpireEyeballs` and `UpdateResourceSharing`, which the table does not list, because
  Routes says "no inbox holds an effect when the tick ends" and `ECONOMY_EFFECT_SHARE` is queued.
- `economy.UpdateResourceSharing(player)` is listed "once" but takes a player: called once with `local_player`
  (replay-format shows one call per tick in a network game; it returns unless netGameFlags bit 0 is set).
- Streams are `Arg::Const` (0 main, 1 load; module-abi section 7), not named. `economy.Init`'s world-view argument is Const(0)
  (the host keeps the view).
- Overflow: the task said drop; schedule.md says a full inbox "is delivered first when a publish finds it full". Implemented
  the schedule: the 1024 entries are returned as deliveries, then the new effect is queued. A warning is logged.
- A subscriber named twice in a publisher's rows (weapons ATTACKED -> units) gets the effect twice, in row order.
- Per-step "deliver the inbox before each step of the subscriber" (Routes) is engine behaviour before a Call, not a plan step.
- The mission is loaded before step 1 (outside the plan). `pathfinding` has no `Apply`: its Drain entry is native.
