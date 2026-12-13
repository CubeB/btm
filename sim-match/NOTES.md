# sim-match notes (local play-hack)

Run (from PowerShell, through the throttled runner; the map name is any TNT in the game data, "Show Down" works):
`wsl -d Ubuntu -- bash -l /mnt/c/BTM/tools/hack/wsl-run.sh bash sim-match/go.sh "Show Down" 450 --move 1 400 944 10 [--verbose]`
(go.sh builds, then runs `runmatch --modules modules --game <TA dir> --map NAME --ticks N ...` with a 240 s timeout; `TMO=` overrides.)

## Skipped or stubbed
- Modules skipped with `set_skip`: `ai`, `mission`, `wind_meteors` (plan calls and deliveries are dropped; their imports from other modules still run).
  Un-skip: ai needs `CreateSquads`/`CreateSquadManager`/`CreatePlayerAI` in `InitPlayers` and its weight scripts; wind needs the
  `WIND_METEORS_LIMITS`/`RESET` publishes (`engine.PublishWindMeteorsReset` is a no-op here); mission needs `Game.mission` filled.
- No-op natives: features.LoadFeatureFileList (does the feature pool instead), units.InitUnitCategories, features.NopAfterFeatureEnum,
  weapons.LoadWeaponTypes (Game.weapons stays the zero shell: units have no weapons), units.LoadDownloadMenus, features.ResolveFeatureLinks,
  features.FreeFeatureFileList, los_radar.InitRadar, engine.PublishWindMeteorsReset, net.*, presentation.*, players.UpdateBlink.
  `sim_events.Drain` just empties the sim event queue.
- No map features (sim-map loads none), no feature types, no start-position shuffle, no load-stream draws of InitExplosions.
- `network.*` imports are stubbed by the engine (SendNewUnit, SendActivateFlags are called).
- Unit models: `Game.types` is zeroed, so Height/Align puts a unit at its cell's `Cell.height` (y = 50 on Show Down) with no tilt.

## Fields written by this crate (beyond sim-defs / sim-map)
- Unit table at absolute 0x329780 (heap starts at block offset 0x380000 via `Options.heap_off`, block 64 MiB): 5001 records,
  slot 0 is "no unit" (scripts spec), player p owns slots p*500+1 ..= (p+1)*500 (NOT p*500). `Unit.id`, `Unit.player`, `Unit.playerIndex`,
  `Player.unitsBegin/unitsEnd`, `Game.unitsPerPlayer`, `poolCount` 5001, `units`, `unitTable`, `unitsEnd`, `maxUnitsSetting`, `maxUnits`, `maxUnits37eec` (500).
- Players (10 + record 10): `active`, `type` (1 human, 2 other), `index`, `id` (0x2000+p), `info` (new PlayerInfo: `kind`, `side`, `color`, `id`, `energy`/`metal` 10 (hundreds),
  `maxUnits`, host flag), `name`, `fullName`, energy/metal 1000.0 and capacities 1000.0, `allied`/`alliedBy`/`shareLos`/`shareVision`/`shareMapping` set for self only,
  `Game.numPlayers`, `localPlayer`, `playerIndex`. `units.CreateFactoryIndex(p)` and `los_radar.CreateUnitIndex(p)` per player.
- `Game.projectiles` (0x7d64 bytes) and `projectileCount`; debris piece pool (`Game.slots/vertices/frames`, state -1, 8 vertices, 6 faces), `shade` 20, `count_1491b` 0.
- Feature pool (`Game.pool`: 2048 spots on the free list, usedHead/restHead -1, a pseudo-unit). Without it `features.UpdateFeatures` loops forever on usedHead 0.
- Order type table (`SimGlobals.g_missionOrderTableVec`, 68 entries, names/values as text in load data at +0x20000, `notify` = the orderNotify index).
- Movement limits array (`move_limits`, `move_class_count`) for `map.BuildAllPassMaps`; the four map info records; the four regions (`set_region`, heap allocated).
- `Game.ticks` is incremented by `Match::tick` before the plan (engine-core 4.2).
- Sight-mask table of sim-map goes to load data +0x10000 (its default would overwrite the class word table).

## Engine-side gaps worked around
- Effect kinds: movement effects (337-346) and orders effects (304-317) reach `units.Apply` under their own kinds, which it rejects (it takes 352-367, 384-398).
  `SharedSched` in lib.rs translates them to the units kinds (TURN 365, MOVE 366, CHANGE_CELL 367, SET_POSITION 356, MOVED 384, MOVE_RATE -> SET_FLAGS, TILT/ANGLES -> SET_ANGLES, ...).
  Not translated (no weapons/ai live): weapons effects 272-283, players effects 208-210, economy CLOAK 16 to units.
- `ORDERS_GROUP_COMMAND`/`GROUP_BUILD` (297/298) are run through `orders.ExpandGroupCommand`, not `Apply` (specs/orders.md); other commands go through the router and `Apply`.
- `pathfinding` has no `Apply`: the engine logs "delivery to pathfinding dropped" (MAP_EFFECT_CELLS_CHANGED, SET_SEARCH); pass-map changes never reach pathfinding.

## Economy and construction (second pass)
- Root cause of 0/0 resources: `Player.econ` (UnitResources, 52 bytes) was never allocated, and the commander FBI has no storage;
  economy zeroes both capacities each settlement and re-sums them from finished units' storage + `Player.energy/metalStorageBonus`
  (220/224), then clamps the stock. `init_players` now allocates `Player.econ`, sends ECONOMY_RESET via `economy.Apply`, and writes
  both bonuses = 1000.0 (players.md "the start": max(setup hundreds*100, 200)). Stock still starts at 1000 (the real start is an INCOME
  event of 1000; not sent, to avoid wasting the double).
- runmatch: per-30-tick `res pN metal stock/capacity (+income -usage) energy ...` line (fields viewbuild.rs reads); `def` lines at start;
  `--fbi NAME` prints units/NAME.fbi; `--build SLOT UNITNAME X Z AT_TICK` (Match::group_build, kind 298, site snapped as commands.md).
- Engine: `BTM_TRACE=units.CreateUnit,map,*` env var prints cross-module calls with args/results (go.sh passes env through
  `wsl-run.sh env BTM_TRACE=... bash sim-match/go.sh ...`); `scripts.FindScript(0, ..)` returns -1 (unit with no script).
- Translations added: to orders: movement 336->292 (STATUS_FLAGS), ai 240/241/243->288/289/290, weapons 272->293, 277->294.
  To units: BUSY 312->355, CLEAR_NET_DIRTY 314->354 (16 bytes), SET_ANGLES 316->363 (24 bytes).
  Build-stance shim (`BUILD_STANCE_SHIM`): orders' START_SCRIPT 311 form 2 also sends UNITS_SCRIPT_VALUE 386 (which 5, value = count)
  to units, since no script sets cobStateFlags bit 0. Switch it off when real scripts load.
- pathfinding needs nothing for blocked cells (reads pathworld.Pass -> map.PassMapGet); the "delivery to pathfinding dropped" log is harmless.
- Construction result (ARMSOLAR at 200,944 by the Arm commander): order accepted, commander walks into range, unit slot 2 appears (player 0,
  under construction, health rises), metal/energy spent, completes ~tick 200 and energy income 25 -> 45 (+20).

## Scripts (sim-loaddata) - ON by default
- `units.LoadUnitTypes` native calls `sim_loaddata::load_unit_data` (first_free = load_data + 0x40000). `--noscripts` turns it off (then the build-stance
  shim is on); `sim_match::set_scripts(bool)` is a static, not a MatchConfig field (linuxhost builds MatchConfig literally).
- Needed translation: orders' START_SCRIPT 311 / movement's 347 -> scripts START 416 (same 76 bytes). With scripts the script sends the build-stance value itself.
- Verified with scripts on: move test (commander reaches 394.55,943.98) and the ARMSOLAR build (income 25 -> 45).

## Round 3 (construction, factories, wind, mission, events, weapons, features, AI)
Test commands (through wsl-run.sh, `bash sim-match/go.sh "Show Down" TICKS ...`); free sites are needed now that features block building
(`--findsite NAME X Z` searches outward; `--cells X Z` shows Cell.feature; `--metal` lists cells with metal > 10):
- `--build 1 ARMMEX 200 976 5` (income +0.04), `--build 1 ARMWIN 200 976 5` (energy +25 -> +47 from wind), `--build 1 ARMLAB 248 896 5`,
  `--queue 2 ARMPW 850 --move 3 400 944 1450` (unit made at ~tick 900-1400, leaves the yard by itself, then obeys the move),
  `--spawn 0 ARMPW 4800 960 --attack 2 501 5` (shots, damage, deaths), `--events` (sim event kind counts), `--aidbg`, `--watch SLOT`.
- Cell.metal: every cell = SurfaceMetal of the schema (presentation-battle 4.A.4 mode 3), then sim-features stamps metal rocks.
- Game.net (Mission record, 3780 bytes): type 2, wind/gravity/tide, start resources, start-position rules. `mission` is un-skipped.
- Wind: `engine.PublishWindMeteorsReset` native applies LIMITS 68 (map wind range), RESET 69, DISABLE 65, PARAMS 66 to wind_meteors;
  `wind_meteors` un-skipped. Meteors stay off.
- `Match::take_sim_events()`: 32-byte records accumulated by the `sim_events.Drain` native (capped at 262144). Radar kinds 34/35
  reference the radar arena, which is emptied at each drain, so those records are useless to the caller (drop them).
- Weapons: `sim_weapons::load_weapons` after `load_defs` in the `units.LoadUnitTypes` native (`set_weapons(false)` / `--noweapons`);
  Game.gravity default 112 when the map has none; `Game.uiOptionFlags` bit 10 set so human units auto-target.
  Translations (`translate_misc`): weapons 272/274/275/276/281, 278->scripts START (name table), 279, targeting 112, features 48/49/50/51,
  wind spawn 80, ai 241 (rebuilt with the unit name from `TYPE_NAMES`), 245, 246, 272->ai 224, players 208-210. 273/280/282/283 to units are dropped (no kind).
  Not translated: economy 16/17/18.
- Features: `features.ResolveFeatureLinks` native calls `sim_features::load_features` (`set_features(false)` / `--nofeatures`), writes
  `UnitDef.corpse` (0xffff when not found). Placement of buildings on trees/rocks is refused by `CanBuildAt` (verified).
- AI: `ai.CreateSquads/CreateSquadManager` take the Player record ADDRESS (not the offset), `CreatePlayerAI(p)`, `RebuildFeatureCells(p)`
  in `init_players`; `ai` un-skipped (`set_ai(false)` / `--noai`). `RandomInt` was stuck at a fixed point (seed 0): the engine rng is now
  seeded at `Match::new` (`BTM_SEED=n` for a fixed seed, else the clock). After this the computer builds metal extractors and more in 3000 ticks.
- Not done: feature wreck/ reclaim check, explosion animations (pools not measured), shot sounds need the presentation module.

## Round 4 (explosion art, seeds)
- Art: `weapons.InitExplosions` native builds `Game.lists[0..3]` (shadow animations, 391,606 load-stream draws, asserted), `Game.src1/src2/flamestream/sources[0..6]`
  from `anims/fx.gaf`, and every weapon's `explosionSeq`/`splash` from its TDF gaf+art keys (splash = lava pair when the .ota has `lavaworld`), as GAF frame tables in
  load data after the unit scripts (sim-weapons/src/art.rs; layout in sim-engine/src/gaf.rs, which also holds the service code and its tests). VIEW-NOTES.md says where to read them.
  `WeaponDef.model` stays 0 (the module never reads it). `Game.shade` ends at 100 (20, 50, 100 around the three lists). Frame duration = the GAF frame's authored word (1 to 5 seen).
  sim-map's `Game.losTable` (entries behind a pointer) is rebuilt in the ABI layout at load data +0x28000 (`fix_los_table`).
- Pools (`runmatch --pools`, `BTM_EXPL=1` also lists entries): null animations never leaked (an entry with no animation is removed in the tick it is made, so no explosion was ever
  visible); with real animations an explosion lives 10-30 ticks and all pools (projectiles, 300 explosion/debris, 300 pieces, 100 exploded pieces) are empty again after the fight (exploded pieces ~900 ticks).
- Seeds: `set_seeds(game, crt)` / `BTM_SEED=n` / clock; main stream <- crt at engine creation, RandomInt <- game and load stream <- crt at the match load (engine-core 4.1: the load stream takes
  crt_seed, not game_seed). `set_random_starts(true)` / `--randstart` shuffles start positions per schedule.md (load stream). `runmatch --seeds G C --digest` prints state hashes every 500 ticks.
