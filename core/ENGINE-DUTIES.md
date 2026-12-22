# ENGINE-DUTIES: what the engine core must provide that no module provides

Checklist for the engine (core) engineer. Built by reading all 15 module specs plus `specs/engine-play.md` (EP),
`specs/engine-core.md` (EC), `specs/engine-core-transition.md` (ECT), `docs/schedule.md` (SCH), `docs/module-abi.md` (ABI),
`docs/scenario-format.md` (SF), `docs/commands.md` (CMD), `/data/wasm/modules.json`, `/data/layout.json`, `/data/interfaces/*.h`.
Read-only research; nothing was built or run. Field names are `layout.json` `Record.field` (Game offsets in parentheses).

Legend. **[S]** stated clearly. **[A]** stated unclearly / ambiguous / only evidenced by a recording. **[M]** missing from
every spec (engine must choose; a trace may judge it). **[H]** the value is hashed (a wrong value changes a `tick` row).
**(inferred)** my reading, not a quote. A "slot call" always means the wasm export called with the kinds of `modules.json` `slots`.

Module ids of `SchedPassDeliver` (ABI 9.3, SCH): engine 0, economy 1, units 2, orders 3, players 4, features 5, weapons 6, map 7,
wind_meteors 8, targeting 9, ai 10, los_radar 11, pathfinding 12, scripts 13, movement 14. Inbox delivery order (SCH Routes):
engine, economy, units, orders, players, features, weapons, map, wind_meteors, targeting, ai, los_radar, pathfinding, scripts, movement.

---------------------------------------------------------------------------------------------------------------------------------
## 0. Who owns what (one screen)

* The engine owns: the state block and its allocator, the load region, the three random words (main, load streams; `rng.seed` of
  `RandomInt` is `SimGlobals.g_randomSeed` (48172)), `Game.ticks`, the sim event queue + radar arena, the route table and inboxes,
  the whole **mission loader** (22 engine slots of `mission`), the **player setup** (`SetupPlayerSlot`, `NewConditions`,
  `RegisterConditions`, `InitPlayerResources`, `RebuildAIFeatureCells`), the **table of unit files** (`Game.defs`), `Game.sideDefs`,
  `ai.LoadProfiles` and its three siblings, `map.AllocateBuckets`/`FreeBuckets`/`FreePassMaps`, `units.FindMissionUnit`,
  `units.UnitTypeSetAddTypeOrCategory`, the unit-type reload, the handler of `PATHFINDING_SET_SEARCH`, the world views
  (`econworld`, `pathworld`), the `network` seam, the services of `services.h`, `players.UpdateBlink`, the viewed player's `displayTimer`,
  the loop/frames/files of EP, and the presentation module's host side.
* Modules own (do NOT do in the engine): everything in `Game`/`SimGlobals` named in their "Owned" sections, including
  `Game.cells`/`width`/`height`/`baseX`/`baseY`/`mapWidth`/`mapHeight`/`seaLevel`/`gravity`/`tidal` (los_radar `LoadTntMap`, los_radar.md 290-315),
  wind fields (wind_meteors), `Game.units`/`poolCount`/`unitsPerPlayer`/`Game.types`/`g_movementClasses` (units load), `Game.weapons`
  (weapons load), `Game.features`/`featureCount`/`pool` (features), `Game.pathfinder` (pathfinding `Init`/`Shutdown`),
  `Game.maxUnitsSetting` ONLY for game type 1 (mission load, see A5), `g_losTables`, `g_passMaps`, `g_factoryIndex`, `g_losUnitIndex`,
  `g_playerAI`, `g_aiCommandsEnabled`, `g_missionOrderTableVec`, condition objects once registered, `endGameFlags` bit 2/5/6 and
  `endGameVictory` (players module: PLAYERS_END_GAME, LEAVE_GAME, countdown; players.md 583-586, 345-351).
* Presentation owns (engine must NOT fill, but must not clobber): `Game.soundCount`(211471)/`sounds`/`soundNames`/`soundFiles`,
  `Game.entry_count` and the sound-category table (228883/228887), `Game.paletteRgba`, cursors/GAF handles
  (`Game.cursor*`, `fxGaf`(84211), `cursorsGaf`, `vismasks`(84219), `fog`...), `uiOptionFlags` bits other than 3 and 7-10 (masked from the hash),
  `Game.scrollSpeed` etc. `schedule.md` "Four inputs have no step of their own": sound tables and `Game.soundCount/soundFiles/soundNames`
  are presentation's view and no load step reads them [S, SCH 165-169]. EXCEPTION: sim reads GAF tables, see A12.

---------------------------------------------------------------------------------------------------------------------------------
## 1. PROCESS START (once per process, before any match)

| # | Duty | Detail / values | Source |
|---|------|-----------------|--------|
| P1 | Seed the **main stream** | `crt_seed` (live: wall-clock seconds). Never reseeded for later matches. LCG `w = w*214013+2531011`, draw = `(w>>16)&0x7fff` | EC 4.1, 5; EP 4.1 step 1, 4.11 "Seeds" [S] |
| P2 | Mount game data (files service) | "mount sequence" of files-gate; `--game DIR` read-only | EP 4.1 step 1; files-gate [S] |
| P3 | Create the one linear memory + table | `memory_pages` 6426 (421,134,336 B), `table_size` 560, window 32768 each from `0x30000 + i*0x8000`, scratch 327,680 B at 0xB0000, block at `block_base` 1,048,576 (32 MiB..256 MiB, `block_size`/`block_max`), load data 64 MiB at 0x10100000, view 266 pages at 0x14100000, presentation memory 64 MiB at 0x151a0000 | ABI 2.1-2.3; modules.json [S] |
| P4 | Load/validate manifest + 16 modules in manifest order (wind_meteors first ... presentation last); zero each window; define every import group (`services` 4.8, interface imports, `econworld`, `pathworld`, `network`, `files`, presentation's 5 groups) | refusal classes: core-gate "loader and fuel" | ABI 5, 9, 13; ECT 2 [S] |
| P5 | Write the **class word table** (49 entries of `layout.json class_words`) at load-data base 0x10100000, before the first slot runs; entry i at `0x10100000+4i` | modules copy entries into goals/targets/conditions/timers; table is hashed with the seal | ABI 7.1 "class word table", 18.4 [S]; values are opaque but must be 32-bit distinct non-zero per live entry [M: any value legal] |
| P6 | Write the **data words** before every slot call (`g_game`, `g_simGlobals`, `g_extTdf` = bytes `tdf\0`, `g_blockBase` = 1048576, `g_region`) | `g_region` = address of the module's region = the record last given to a slot with a `region` argument (0 before) | ABI 8.2 [S] |
| P7 | Quirk flags | fill `SimGlobals.g_quirks` (49212, 9 ints in `quirks.h` order: ignoreNullDeathRecord, patrolNullEnemySkip, skipEmptyYardmap, boundLanguageCopy, renderPoseReads, hoverBobWallClock, boundLogoSelect, rankCompactionPerTick, initialOrderMissingFieldZero) from `quirks` key (preset `3.1c` = all 0, `recommended` = all 1, then `+flag`/`-flag`); check frozen before every tick (EP 4.4 step 2) | SF 6; EP 4.4; players.md 318, map.md 249, units.md [S] |
| P8 | **`orders.RegisterAllOrderTypes()`** | once; inside its own load bracket (ABI 18.4); no args, draws nothing, publishes nothing; builds `SimGlobals.g_missionOrderTableVec` (652): 68 entries x 25 B in one `SimAlloc` (the 7 imports in order: `SimAlloc 25`, `SimAlloc 575`, `SimFree` #1, `SimAlloc 1125`, `SimFree` #2, `SimAlloc 1700` (the table), `SimFree` #3). The host then takes the load-region **mark** (end of used region incl. class table + this load's allocations) | orders.md 855-905; ABI 18.2, 18.4 [S]. Block must already exist (SimGlobals) when it runs [A: see A1] |
| P9 | Live only: settings store | game speed 10, interface type 0, debug keys 0; window + `host_display_mode_set`; presentation `Load` with empty map | EP 4.11 [S] |
| P10 | Presentation `Load(PresentationLoad*)` | once, before frame 1: `viewSeed`, `crtSeed`, `width` 640, `height` 480, `fromSave` 0, `cameraX/Z` 0, `map` (256 B, as scenario spells it), `interfaceType`, `pageBitCount` 0, `debugKeys`, `difficulty`, `side` = index in side data of the viewed player's side (game type 1: side the mission file gives). Returns 0 else run fails | EP 4.6 "load record" [S]. Because `side`/`difficulty` need the setup, the setup of section 2 (incl. mission file for type 1) is read BEFORE frame 1 |

---------------------------------------------------------------------------------------------------------------------------------
## 2. MATCH SETUP (before the load rows; EP 4.2 + mission.md)

New match = zeroed state block (every allocation zero fill, EC 3, SF 2 "Memory"), load region back at mark, sim event queue empty
(head=tail=dropped=0), radar arena empty. [S: ABI 18.4, EC 5 "sim event queue"]. Allocate (engine, zeroed): `Game` and `SimGlobals`
records, **11 `PlayerInfo` records** (185 B) linked from `Player.info`/`Game.infos` (6719) [A: allocation point not stated, EP 4.2 item 5
says "cleared except its `info` link"]. Items in dependency order:

| # | Duty | Exact values / rules | Source |
|---|------|----------------------|--------|
| S1 | **Side data**: fill `Game.sideDefs` (229181, `SideDef[5]` x 562 B) and `Game.sides` (229177) from `gamedata/sidedata.tdf` sections `[SIDE0]`.. up to the first missing | sim needs `SideDef.name`(30 B), `nameprefix`(4 B), `commander`(32 B, key `commander` of `[SIDE<n>]`). The other keys (rects, `intgaf`, colours) are presentation's reads of the file; may be left 0 [A: which SideDef keys the sim reads is only implied: units.md 477, players.md 482, EP 4.2 item 1 "a side of the game's side data"] | units.md 416, presentation-interface.md 2104-2140 |
| S2 | **Unit definition table `Game.defs`** (82843) + `unitDefCount` (82831) from the unit files | `unitDefCount` = number of unit files + 1; record 0 = type `None` (`unitname` "None", `flags1` 0x00800000, all else 0); record i>=1 (file order = listing order of `units\`): `name`, `unitname`, `objectname`, `side` (30 B), `aiWeight` (64 B), `aiLimit` (64 B) texts, `id` = i, `maxThisUnit` = -1, `flags1` = 0x00800000, `flags2` with `norestrict` (bit 15) and `wacky` (bit 16) as file says, all other fields 0. 585 B/record, `SimAlloc`'d. Must exist before row 2 filtering and before step 6 (`InitFeatureAnimPool` copies `Game.defs` into the pseudo-unit) | units.md 425-433, 1024-1031 [S]; which FBI keys/dirs feed the texts [M]; whether `unitDefEnumDirty`/`loadPctUnits` are touched [A] |
| S3 | **Slots/counts** (items 1-2 of EP 4.2) | player count = `player_slots` or highest named slot + 1 -> `Game.playerCount` (232833) and `EconMapInfo/PlayersMapInfo.playerCount`; `Game.numPlayers` (10812, u16, [H]) = slots whose controller is not open; per slot: controller human=1 / computer=2 / open=0; side = `side` key else `slot mod 2`, 0 if not a side of the data; ally group `team` (5 = none); `metal`,`energy` default 1000, `color` default slot number; slot >= count: untouched (0) | EP 4.2 1-2 [S] |
| S4 | **Player records** (all 11, incl. slot 10) [H] | clear except `info`; `name`="Player i First", `fullName`="Player i Second" (30-byte fields hashed whole incl. tail bytes, Q4); `allied`/`alliedBy` hold only self; `id` -1; `index` 10; `alliance` 5. Then per slot < count, in order: zero the 5 per-slot 11-byte arrays (`allied`, `alliedBy`, `shareLos`, `shareVision`, `shareMapping`), `type` (1 human/2 computer/0 open), `allied[i]=alliedBy[i]=1`, `ai` 0, `index`=`rank`=`startPos`=i, `active` 1, `alliance` 5, `id` i, `lobbyDataSynced`=`rejectReason` 0; type 1/2 in game types 1,2: `name`=`fullName`="Player" (human) / "Arm" (side 0) / "Core" (other side) terminated, tail bytes untouched; human/computer slot: `allied[k]=1` for each non-open slot k < count with the same group (group != 5), `alliedBy` NOT set (types 1,2); human slot makes `playerIndex`/`localPlayer` = slot (last wins) | EP 4.2 5 [S] |
| S5 | **Local player** | `localPlayer`(10818) = `local_player` else lowest human slot not remote else 0; `playerIndex`(10819) same; remote slot (`player<N>.remote 1`, test only) gets `type` 3 after setup, no commander | EP 4.2 6 [S] |
| S6 | **Game type 3** extras | host's/slots' settings "as the network lobby would"; `alliedBy[k]` of slot i = `allied[i]` of slot k for every pair (1 set, never cleared); names stay "Player i First/Second"; host record of each named slot (`PlayerInfo`: `map` name, host flag (local slot), `mapping`,`los`,`losType`,`commander`,`cheating` 0, `fixedloc`, `maxUnits` field (165), slot's `metal`/`energy` (161/163 u16, in hundreds)); `watching` bit never set by a scenario | EP 4.2 7 [S]; exact PlayerInfo bit assignment (`host`,`started`,...) [A]; hundreds scaling [A] |
| S7 | **Campaign (type 1)** | `numPlayers` 2; slot 0 type 1, slot 1 type 2 (AI) whatever the scenario says; `team` ignored; side/colour keys as given (default slot mod 2, slot number); names per S4; slots >= 2 type 0 inactive `index` 10 `id` -1 -> mission unit of player >= 3 = fatal `Player number <n> invalid for unit <name>` | EP 4.2 8 [S] |
| S8 | `campaignMissionStatus` (233935) | 25 bytes 0x55 + 0 terminator, any game type | EP 4.2 9 [S] |
| S9 | Settings storage | `Game.difficulty` (229102; default 1; read by mission `SelectSchema`, economy `Difficulty`, ai PLAN), `commander_death` (`Game.commanderDeath` 229110, int 0/1/2; read by players and units; not itself in the `game_scalars` hash), `mapping`/`line_of_sight`/`los_type`/start-position rule stored | EP 4.2 3 [S] |
| S10 | **Mission load** (engine slots of `mission`, spec'd in mission.md 204-523) | In order: `SetMissionType(type)` (allocate zeroed `Mission` 3780 B in block -> `Game.net` (233961); engine allocates it BEFORE any mission module slot runs, mission.md 138-141) ; type 1: `LoadCampaign(campaign)` (`camps\<name>.TDF`) then `LoadMissionByName(map)` (matches localised `missionname`, sets `missionIndex`; `SelectMission(index)` is the index form); types 2/3: `LoadMissionByName(map)`. The load: `players.DeleteConditions(Game.list_391ed)`; `Game.list_391ed` = `players.NewConditions()`; resets figures (-1 / 0); reads `Maps\<name>.OTA`, `GlobalHeader`, schema (`SelectSchema`, uses `Game.difficulty`, `Game.numPlayers`, `Game.table_2c28` (11304, int[10]), `Game.options` (10656)); writes `Game.singleMapping`/`singleLineOfSight`/`singleLOSType`/`singleCommanderDeath`, `Game.skip`, `Game.maxUnitsSetting` (type 1: header `maxunits`, default 200, low 16 bits), `Mission` fields (type, names[9], exists, missionName, text_b14, briefing, params, startMetal/Energy[0,1], units/rules/features tables); calls **`players.RegisterConditions(Game.list_391ed, map file header)`**; publishes from the engine outbox `WIND_METEORS_ENABLE`(64)/`DISABLE`(65) then `WIND_METEORS_PARAMS`(66, 52 B) after calling **`wind_meteors.LoadMeteorDefaults(MeteorShowerParams* 48 B)`** when MeteorWeapon/radius/density/duration/interval missing or 0 (always for empty weapon, Q2). Each delivered at once to wind_meteors `Apply`. Failure messages and the 9 file-name slots: mission.md 303-420 | mission.md 38-113, 204-523 [S]; `RegisterConditions` TDF format/keys [M] (see A4); `Game.options` table layout [M, mission.md 112]; messages boxes -> run fails exit 2 in test mode [A] |
| S11 | Errors | unknown map/mission/campaign/side, map with fewer start positions than non-open slots (game type != 1) -> run error exit 2 | EP 4.2 4, 4.13 [S] |
| S12 | `Game.pendingSaveStore` (232811) | leave 0 (no saved game branch) | SCH 153-160 [S] |

---------------------------------------------------------------------------------------------------------------------------------
## 3. THE LOAD (EP 4.3 rows 1-21; SCH "The load" steps 1-27). Outside any tick: `Game.ticks` = 0, every publish delivered at once.

Everything marked *engine* is NOT a module slot. Module steps are slot calls with the kinds in section 8.

| Row | Step | What | Engine's concrete duty |
|-----|------|------|------------------------|
| 1 | - | seeds | `RandomInt` generator seed = `game_seed`: `g = (s XOR 0x66e29572) OR 1` (RandomInt: `q=g div 127773; t=g*16807-q*2147483647 mod 2^32; if (int)t<=0 t+=2147483647; value t mod range`; range<2 -> 0, no draw). Load stream word = `crt_seed`. `Game.ticks`=0 [S: EC 5; EP row 1]. Live: seeds from clock (EP 4.11) |
| 2 | - | *engine* game-type settings | type 1: mission's option flags (from `Game.singleMapping`... written by mission load) -> `Game.mapFlags` (82561, u16, [H] mask 0xfff7) bit0=mapping, bit1=line of sight, bit2=true los type; `Game.commanderDeath` (int). Types 2,3: `maxUnits` from the options -> **`Game.maxUnitsSetting`** (229094, u16; stored recordings 250 => pool 2501) [A: default 250 not stated in any spec/scenario key; field name `maxUnitsSetting` vs `maxUnits`(229098)/`maxUnits_37eec`(229100) not stated: A5], + options' mission flags (commander death, mapping, los, los type -> same words; scenario defaults give `mapFlags` = 7 at LoadTntMap, see los_radar.md 289). Type 1: the mission's use-only list (`names[6]`, `camps\useonly\*.TDF`) -> clear bit **0x00800000 of `UnitDef.flags1`** for every type NOT in the list so `units.LoadUnitTypes` drops it (units.md 1024-1031) [A: list format/matching not specified anywhere, see A6]. Type 3: find host slot (lowest slot 0-9 with `type`!=0 and `info.host`), use host's map and settings |
| 3 | - | *engine* sizes | state block size (`block_bytes`: 0 = size from modules, 32 MiB; else multiple of 65536 in 33554432..268435456); `search_steps` -> `pathworld.SearchStepLimit` value (0 = module default 1333) [S: EP row 3, SF 3.1] |
| 4 | - | *engine* | clear sim event queue + radar arena; open load region at the mark (`LoadAlloc` legal from here) [S] |
| 5 | 1-5 | module calls | `features.LoadFeatureFileList()`, `units.InitUnitCategories()`, `features.NopAfterFeatureEnum()`, `weapons.AllocWeaponArray()`, `weapons.LoadWeaponTypes()` |
| 6 | 6 | `los_radar.LoadTntMap()` | no args. Engine answers its imports by running the slot AT THAT PLACE: `features.InitFeatureAnimPool(TntInfo*)` (68-byte record in los_radar's memory, word at byte 28 = feature-name count), `features.LoadFeatureType(name)` x F, `features.PlaceMissionFeatures()` (map file v0x2000 only), **`map.AllocateBuckets()` (ENGINE native, map.md 988-1024)**, `features.StampFeatureMetal()`; delivers its `Emit`s at once: `WIND_METEORS_LIMITS`(68) -> wind_meteors, `FEATURES_PLACE`(32) -> features. `mission.GetMissionParams`/`GetNameSlot(1)` are module reads |
| 7 | 7-13 | module calls | `units.LoadUnitTypes()`, `LoadDownloadMenus()`, `AllocateUnitMemory()`, `features.ResolveFeatureLinks()`, `FreeFeatureFileList()`, then **`units.GetMovementLimits(out, capacity)`** with `out` = a 16*32-byte buffer in shared memory (module-visible; scratch area OK) and `capacity` 32 -> count (15 in recordings); then **`map.BuildAllPassMaps(limits, count)`** passing that same buffer and the returned count [S: SCH step 12-13; capacity value 32 inferred] |
| 8 | 14 | *engine* then `wind_meteors.UpdateWind(1)` | publish `WIND_METEORS_RESET` (kind 69, 4-byte header) -> `Game.windSpeedDenominator`=5000, `Game.windCounter`=0; deliver wind_meteors inbox first; then `UpdateWind(1)` (stream = load stream 1); it draws nothing here (counter 0 not < tick 0) [S] |
| 9 | - | *engine* | `Game.ticks` 0, owed-tick remainder 0 (`Game.carry` 232003? [A]), pass streak 0 (`Game.streak` 232015), type 3: `gameSpeed`(232011)=`effectiveGameSpeed`(232013)=10. Both speeds default 10 [S] |
| 10 | 15-17 | module calls | `mission.GetGameType()`, `wind_meteors.InitMeteors()`, `los_radar.InitRadar()` |
| 11 | 18-21 | **RegionSize x4** | engine builds the arg struct, calls the slot, **allocates a zeroed block region of the returned size** (grow the block if needed), remembers it. Order and structs in section 7 |
| 12 | 22-27 | module calls | `economy.Init(map*, world, region, size)`, `los_radar.Init(map*, region, size)`, `players.Init(info*, region, size)`, `players.InitPlayers()` (engine answers its imports incl. native `ai.LoadProfiles()`, section 6), `pathfinding.Init(map*, region, size)`, `weapons.InitExplosions()` (391,606 draws of `GameRand(1)`) |
| 13 | - | *engine* | "the command tables are registered" [A: which tables? presumably console command table/classes of CMD 3-4 and the order of `docs/commands.md`; nothing else in any spec]; `Player.unitsCreated` (320) = 0 for slots 0-9 [H]; end-of-game state cleared: `Game.endGameVictory` (234061)=0, `Game.endGameFlags` (234043) = 0 (hash masks bits 0,1) |
| 14 | - | *engine* **start units** | section 4 below |
| 15 | - | *engine* | publish `LOS_RADAR_RECALCULATE` (kind 133, `reset` 1, 8 B) from the engine outbox -> los_radar fills `visibilityMask` (0 if `mapFlags` bit0 else 0xFF), `explored` (0 if bit1 else 1), places sights, records `RADAR_MAPPED`/`RADAR_UNITS` (sim events 34/35, tick 0). This is "los_radar recalculates visibility for the engine's publisher" [S: EP row 15; los_radar.md 560-570] |
| 16 | - | *engine* game type 1 | mission units + initial missions (section 4). Camera centred on the start position (presentation reads view) |
| 17 | - | `players.UpdatePlayersOnStream(1)` | stream arg 1 (load); players pass once on the load stream (no draw) |
| 18 | - | host seal | hash class word table + load region (ABI 18.5); check after every tick in test mode |
| 19 | - | *engine* `players.InitPlayerResources` (2nd call) | see section 4 |
| 20 | - | *engine* `players.RebuildAIFeatureCells` | for each slot 0..9 with `Player.ai` != 0, in order: `ai.RebuildFeatureCells(slot int)` |
| 21 | - | hand over the load's sim events | line of tick 0 of `events.txt`; frames: EP 4.6 table |

### 3.1 Start units (row 14) and mission units (row 16) in detail [S unless marked, EP 4.3 223-286]

* Eligible slot: `active`, `type` 1/2/3, `index` != 10 (skip type 0).
* **Game type 2, fixed:** for each eligible slot in order: commander at start position number = slot (`mission.GetStartPosition(Vec3*out, id)`; absent -> fatal `Error: Could not find start position number <n> on the map!`).
* **Game type 2, random:** list `order` = slot numbers of eligible slots (n of them). n>2: Fisher-Yates style shuffle with n-1 load-stream `shuffle` draws (range d=1..n-1, swap entry d with entry j; EC 5: one `GameRand(1)` draw r, widen `m=0x7fff; while m<d && m!=0xffffffff {m=(m<<15)|0x7fff; r=(r<<15)|0x7fff}`, value `r mod d`). n<=2: draw one 15-bit v first (always), shuffle only if `(v*2)/0x8000` != 0. k-th eligible slot gets start position `order[k]`. Then commanders.
* After the commanders (type 2 only): **`players.InitPlayerResources()` first call**.
* **Game type 3:** per active slot type 1/2 in order: `x = RandomInt(baseX-160)+80`, `z = RandomInt(baseY-160)+80` (generator, NOT a stream) BOTH before the watching-slot skip (Q5); mission start position (if any) replaces the draw; every non-skipped type-1 slot sets the camera position (last wins); commander made; slot marked `started` (`PlayerInfo`); storage bonuses = host slot `energy*100`, `metal*100` each >= 200. Camera = whole part (>>16) minus half view w/h, or half w/h when the local player's record is a watcher's, with `mapFlags` bits 0,1 cleared. No shuffle.
* **A commander:** side/colour from options; `started` set; `Player.energyStorageBonus`/`metalStorageBonus` (220/224) = options' energy/metal **each at least 200** as floats [H]; `units.CreateUnit(player int, typeId int, pos Vec3*, finished 1, mode 1, id 0)` -> `block` (full health), type id = `units.FindUnitTypeId(Game.sideDefs[side].commander)` [S via players.md 482-498 respawn call `CreateUnit(L,t,P,1,1,0)`; the start-unit call's `mode`/`pos.y`/`id` args are not stated: A7]. Camera onto the unit when owner = local player.
* **Game type 1 (row 16, after steps/row 15):** for each mission unit in order: skip when type unknown (`units.FindUnitType`); player number minus 1 must name an eligible slot else fatal `Player number <n> invalid for unit <name>`; `map.SnapWorldPosToFootprint(UnitDef block, Vec3*)` then `mission.SetMissionUnitPosition(index, pos)` (**engine slot**, mission.md 268-271); `units.CreateUnit` finished, full health; flags: bit 15 cleared, OR `(file value with low 7 bits cleared) << 8`; `health` = `maxHealth * percentage / 100`; heading = mission's. After ALL units: each unit with an initial-mission text runs it in mission order (grammar in EP 4.3 258-286: letters O,M,U,G,P,A,B,Bw,Wa,W,D,S,I; publishes `ORDERS_ADD` from the *units* outbox with `queue` 1, `orders.MissionTypeFromName(name linear)`, `orders.GetOrderType(mode, unit, target, pos)`, `UNITS_ATTACH_TO_PIECE` from the engine outbox for `I`; carry (cx,cz) across units unless quirk `initialOrderMissingFieldZero`). Needs **`units.FindMissionUnit(name)` (engine slot)**: "finds a unit of that name among the mission's units" [A: matches `MissionUnit.ident`? `name`? case rule? not stated: A8]. No units listed -> `players.DeactivateConditions(Game.list_391ed)`.
* **`players.InitPlayerResources()`** [S: EP 4.3 304-311, Q2, Q3] gives slots 0-9 (ALL ten, any controller, open included for type 2 "whatever the controller" Q3): type 1: `Player.metal`/`energy` = mission `startMetal/startEnergy[slot]` (0 for slots 2-9), storage bonuses = those values each >= 200, `storage` bit set; type 2: `energy`/`metal` = options' per-slot values (floats; open slot below count 1000 default; slot >= count 0); type 3: host slot's `info` values x 100. Runs TWICE in type 2 (after commanders, after seal), once otherwise (after seal). The second call restores what the players phase of row 17 changed.
* After the load: `netGameFlags` (10820, [H]) = 0x0008 (type 1/2 from a scenario), 0 (type 3 from a scenario), 0x000C (match started by the menus); `displayTimer` of every slot of type != 0 = tick counter when set up = 0 (players `InitPlayers` writes it); `explored` size per active slot `(w/2*h/2+7)&~7`.

---------------------------------------------------------------------------------------------------------------------------------
## 4. EVERY TICK (EP 4.4, EC 4.2, SCH "The tick"; test mode never runs phase 0 `net`)

Order inside one tick; each bullet is engine work or an engine-made slot call.

1. `Game.ticks` += 1 (232007, int). [S]
2. **Before the step** (settings + scripted commands), in this order [S, EP 4.4 336-344]:
   a. if the match is over -> run fails (exit 2, `a tick ran after the match ended`);
   b. game type 3: every `Player.progress` (32) of slots 0-9 (named or not) = 100, **before every tick**;
   c. tick 1 only: `player<N>.metal_storage` -> `Player.metalCapacity` (168, float), `energy_storage` -> `energyCapacity` (164, float); `share_metal` -> info share-metal bit + `Player.shareMetal` (228, float); `share_energy` likewise (`shareEnergy` 232); `share_mapping` -> mapping bit; applied slot 0..9 in order for each key present; `debug_keys 1` -> `Game.uiOptionFlags` (229167) bit 1 (0x2) (masked from hash);
   d. quirk flag check; e. scripted commands whose tick = this tick: all `spawn` lines, then all `order` lines, then all `console` lines, then `input` lines without frame part; each delivered to the end of its effects (events delivered at once; publisher = engine outbox; mechanics CMD 1-6). Interface commands the presentation sent after the previous tick come FIRST, with `Game.ticks` still at the previous tick (CMD 1). **This happens before EVERY tick of a pass** (Q6).
3. **Logic** (SCH 44-54, engine calls only these slots):
   * phase 1 units: `units.UpdateAllUnits()`; presentation auto-follow cycle; deliver every inbox.
   * phase 2: drain sim events; deliver weapons' inbox only; `weapons.UpdateProjectiles()`; deliver every inbox.
   * phase 3: drain; deliver weapons' inbox only; `weapons.UpdateExplosions()`; deliver every inbox.
   * phase 4: drain; `players.UpdatePlayers()`; deliver every inbox. (the players module is the phase driver: it calls `pathfinding.Step`, loops `pathfinding.Poll(out*28B,28,points*,64)` + `movement.ApplyPathEvent(event,min(n,28),points)`, per-player head/ai/los/body/economy/tail, uses `SchedPassDeliver(4,10,11,2,1)`).
   * phase 5: drain; `features.UpdateFeatures()` (module drives its sub-slots itself [A: see A9]); deliver every inbox.
   * phase 6: drain; deliver wind_meteors' inbox only; `wind_meteors.UpdateWind(0)` (main stream); deliver every inbox.
   * phase 7: drain; deliver wind_meteors' inbox only; `wind_meteors.UpdateMeteors()`; deliver every inbox.
   * tail: drain; presentation camera follow; particles advance; **`players.UpdateBlink()`** (engine-native; steps the player-marker blink, no hashed write found [A]); **engine's `displayTimer` write (item 4)**; deliver los_radar's inbox only; `los_radar.ExpireEyeballs()`; **only in network play or a test-mode scenario with a remote slot:** deliver economy's inbox, `economy.UpdateResourceSharing(player int)` (player = local player [A: A10]), deliver every inbox, send queued packets; always: deliver every inbox once more -- **no inbox may hold an effect when the tick ends** (reference aborts). Inbox size 1024 (delivered first when a publish finds it full).
4. **Engine's write** [S, EP 4.4 353-355, Q1][H]: after particles + blink step and BEFORE the los_radar inbox delivery, `Player[playerIndex].displayTimer` (248, int32, signed compare) += 30 when `displayTimer < Game.ticks`. At most one add per tick; the viewed slot after a `view` change follows the same rule from its old value.
5. Tick's end: drain sim events (tick counter as is). [S]
6. After the step: `tick` row (hash EC 3 over judged state), `view` row, roundtrip (`roundtrip` key: copy block, fill, restore), hidden-state hash of every module's statics (ABI 12), load-region seal check, UI log, end test (EP 4.5). Fuel: set each module's fuel to `fuel_budget` through `__fuel_set` once, before its first outermost slot call of a tick (ABI 11.2).

Engine rule for every sync call (SCH Routes): synchronous publish = deliver subscriber inbox first then the effect, before `Emit` returns;
queued inside the tick = copy to inbox; outside tick = at once. `RequestGranted` does NOT deliver economy's inbox first; `Spend`,
`UpdateMetalExtraction`, `map.CanBuildAt`/`CanPlaceUnitFootprint`/`PickRandomReclaimable...`/`RefreshMovedUnits`/`RefreshUnitIfStale`,
`features.Place`, targeting finders, `economy.Spend` DO (headers' "inbox is delivered first"). Special routes: `PATHFINDING_SET_SEARCH` ->
engine handler (section 6); `ORDERS_GROUP_COMMAND`/`GROUP_BUILD` -> `orders.ExpandGroupCommand` instead of `Apply` (SCH 1695-1697);
`ECONOMY_EFFECT_SHARE` -> players `PLAYERS_TRANSFER` event (routes.csv mapping, announce 1).

---------------------------------------------------------------------------------------------------------------------------------
## 5. BETWEEN TICKS / AROUND THE PASS (engine duties outside the step)

| # | Duty | Source |
|---|------|--------|
| B1 | The pass: `steps_per_frame` ticks (test) or the pacer (live: `n = floor(d*speed*0.1 + remainder)`, cap 5, streak rules, remainder = 32-bit float); events raised outside a tick drained at the start of a pass; frame after the pass (last pass of a run draws none) | EP 4.4, 4.5, 4.11 [S] |
| B2 | Interface commands: presentation `Send(event,size)` publishes at once to the engine outbox, applied with `Game.ticks` unchanged, before scripted lines of the next tick; PLAYERS_LEAVE_GAME ends the run | EP 4.9; CMD 1-2 [S] |
| B3 | `Speed(n)` clamp 1..20 sets `gameSpeed` and `effectiveGameSpeed`; `RestoreSpeed(n)` sets both; `Pause(0/1)`; `Console(line)` (+ prefix, <=79 chars, <=20 words, classes always/skirmish/cheat/ai) | EP 4.9; CMD 3-4 [S] |
| B4 | **`UNITS_RELOAD_TYPE`** (console `reload`): units' `Apply` kills the units of the type, then "the type's reload, which is the engine's" (engine slots `units.ReloadUnitType`/`RefreshUnitInfo`/`KillUnitsOfType`): re-read the unit file into `Game.defs[type]` as `LoadUnitTypes` does for one type, reload its script/model, call `features.FindOrLoadFeatureType`, `scripts.LoadScript`; applied whole (ABI 18.6 bracket: `LoadAlloc` legal, host reseals after) | units.md 282-283, 772; ABI 18.6 [A/M: no behaviour spec, K8] |
| B5 | **`AI_RELOAD_PROFILES`**: ai's `Apply` resets unit tables of active computer players; the engine then calls `ai.LoadProfiles()` between the same two ticks (a load bracket) | ABI 18.6; ai.md 291-293, 306-309 [S] |
| B6 | **`PATHFINDING_SET_SEARCH`** (448; payload `steps` unsigned, `hasScale`, `scale` 16.16): nonzero `steps` sets the match's search step limit returned by `pathworld.SearchStepLimit()`; when `hasScale` and the module has the slot, call `pathfinding.SetSearchScale(scale)` (engine slot: writes region `baseScale`) | SCH 1696-1698; pathfinding.md 610-626 [S; SetSearchScale is native: A11] |
| B7 | Sim event drain points; radar arena emptied by every drain and at match start | EC 4.5, 5 |
| B8 | Network phase / packets: never in test mode; modules' `network.*` imports must exist (section 7) | EP 4.4 |
| B9 | `Game.interfaceType` (229114; 0 default; `+iface n` console line sets it; read by orders) | CMD 4.1, orders.md 469 [A: owner not stated beyond presentation host event 9] |

---------------------------------------------------------------------------------------------------------------------------------
## 6. ENGINE-NATIVE SLOTS (the manifest `engine` lists) the engine must implement because no module exports them

Only those that can run in a played match are detailed; save/dump ones are marked out of scope.

| Slot | Called when | What it must do | Spec |
|------|-------------|-----------------|------|
| `map.AllocateBuckets()` | row 6, imported by `LoadTntMap`, after the height ranges | `GW=(baseX*65536+0x7fffff)>>23`, `GH` likewise with `baseY`, `N = GW*GH` rounded up to a multiple of 8. Imports in order: SimAlloc(10) (off-map bucket), SimFree(old grid) iff `Game.cells_1429f`!=0, SimAlloc(N*10) iff N!=0. Writes: `Game.overflowBucket` (82615) = block offset, 10 bytes zero except `flags`(bytes 2-5)=0x1f; `spatialGrid` (82591..): width GW, height GH, count N, cells, `widthFixed`=`baseX<<16`, `heightFixed`=`baseY<<16`; each bucket (x,z): flags edge bits (1 top, 2 bottom, 4 left, 8 right, ORed), *a* = max(`seaLevel`, `Cell.high` of its 8x8 cells), *b* = max *a* of itself and 8 neighbours (0 if GW==1 or GH==1), head 0; padding buckets a=`seaLevel`,b=0,flags 0 | map.md 988-1024 [S] |
| `map.FreeBuckets` / `FreePassMaps` | match end (live) | free grid, off-map bucket, pass map words; zero widths/cells/`defined` (limits and `lastTick` stay) | map.md 815-821, 1026-1034 [S] |
| `ai.LoadProfiles()` | called by `players.InitPlayers` (its import, last call, even with no slot set up) and after `AI_RELOAD_PROFILES` | read `names[7]` (`ai\...txt`, else `ai\default.txt`) below data dir; run profile lines (`plan`,`weight`,`limit`; `#` comments, <=20 tokens, 126 chars) via the same logic as `AI_PLAN/WEIGHT/LIMIT`; then for each active type-2 slot 0-9 run `ParseDownloadableAiWeightScripts(p)` and `ReparseAiWeightScriptsIfLimitNotSticky(p)` (set `g_aiCommandsEnabled`=1, parse each downloadable type's `aiWeight` text as profile lines when `vec_bd`/`locked` entry != 1). Needs a name->type-set lookup | ai.md 311-348 [S]; category-name table K10: A13 |
| `units.UnitTypeSetAddTypeOrCategory(...)` | `ai.LoadProfiles`, console `weight`/`limit` | name -> set of type ids (exact type name, or category name; console also `*`/`?` wildcards); `fix` = number of types matched | units.md 76-77, 286-290, CMD 4.2 [A: category names are not published (K10)] |
| `units.FindMissionUnit(name)` | row 16 | see 3.1 | units.md 81 [A] |
| `mission.*` engine slots (22) | setup / end | section 2 S10; `mission.AdvanceMission` not called in a match | mission.md 38-52 |
| `players.SetupPlayerSlot`, `NewConditions`, `RegisterConditions`, `DeleteConditions`/`FreeConditions`, `InitPlayerResources`, `RebuildAIFeatureCells`, `UpdateBlink`; (`LoadDefaultAIScript` never called) | setup / row 13-20 / tail | EP 4.2 5, 4.3; conditions layout players.md 270-309: `MissionConditions` 140 B (victory[16], defeat[16] refs, counts, `active`), conditions with class word + `satisfied`(4) + `celebrated`(8) + class fields; `RegisterConditions` also adds a default condition to an empty list ("so a list is never empty when a tick checks it", replay-format 1955) | A4 |
| `pathworld` / `econworld` | whole match | section 7 | |
| `pathfinding.SetSearchScale`, `DebugCell` | B6 / debug | native | pathfinding.md 610-629 |
| `scripts.*` save/WriteState; `movement.GetMotionState/ReadNetState/WriteNetState/LoadTarget/SaveTarget`; `orders.LoadOrders/SaveOrders`; `weapons.LoadState/SaveState`; `features.SaveFeatures/LoadFeatures`; `los_radar.LoadMappingData/SaveMappingData/SightCache`; `economy`/all `WriteState` | saved games, network, dump | out of scope for judged scenarios (save/dump class) [S: ABI 18.1, replay-format 1923-1995] |
| `orders.ClearOrderTypeTable`, `features.FreeFeaturePool`, `weapons.FreeWeaponArray/FreeWeaponTypes/FreeExplosions`, `units.Free*`, `los_radar.FreeRadar/FreeMapResources`, `players.FreePlayers`, `ai` destroy/free | match end (live) | free what the load made; ABI 18.2: "no trace row sees the Free slots" | [S] |

---------------------------------------------------------------------------------------------------------------------------------
## 7. ARGUMENT STRUCTS, REGIONS AND WORLD VIEWS (where each engine-built argument comes from)

### 7.1 Region sizing (load rows 11-12). Structs are little-endian 32-bit ints in the CALLER's memory (`linear`).

| Module | RegionSize(struct) | Struct fields (header) | Values the engine fills | RegionSize result | Init call |
|--------|--------------------|------------------------|-------------------------|-------------------|-----------|
| pathfinding (step 18; init 26) | `PathMapInfo` 16 B | `width`, `height`, `unitSlots`, `moveClassCount` | `Game.width`, `Game.height`, `Game.poolCount` (2501), number of defined movement classes (15 in the recordings; "counted through `MoveClass` of `PathWorldView`", SCH 100) [A: counting rule: classes with `name`!=0 or distinct classes used?] | module-computed (head 208 + settings 200 + pool 20N + items 4N + cells 4C + dirty + requests 56P + 2 buckets 4B + events 284x512; w=224,h=102,s=2501 -> 959,664) | `Init(PathMapInfo*, region block, size)`; module sets `Game.pathfinder`=region offset |
| economy (19; init 22) | `EconMapInfo` 8 B | `unitSlots`, `playerCount` | `Game.poolCount`, `Game.playerCount` (3 for slots 0..2 named; recordings `(2501,2)`/`(2501,3)`) [A: playerCount vs numPlayers] | `unitSlots*48` (120,048) | `Init(map*, world linear, region, size)`: `world` not read by module [M: pass 0 or a table; all `econworld.*` are imports, not a struct] |
| players (20; init 24) | `PlayersMapInfo` 4 B | `playerCount` | `Game.playerCount` | 84 | `Init(info*, region, size)`: sets countdown -1 only |
| los_radar (21; init 23) | `LosRadarMapInfo` 4 B | `unitSlots` | `Game.poolCount` | `unitSlots*5` (12,505) | `Init(map*, region, size)` |

Region = zeroed block allocation of exactly the returned size; `g_region` of that module = its address (ABI 8.2); `Shutdown()` returns
it at match end and the engine frees it. The block grows "by what each region needs beyond the one 3.1c's module asks for" (SCH 103).

### 7.2 `EconomyWorldView` (module import group `econworld`; kinds in modules.json `signatures.econworld`)

| Import | Returns / semantics (from `economy.h`, `economy.md` 87-110) | Clear? |
|--------|------------------------------------------------------------|--------|
| `Tick() -> u32` | `Game.ticks` | S |
| `Difficulty() -> int` | `Game.difficulty` (0 -> handicap 0.5, 1 -> 0.7, else none, computer players only) | S |
| `SharingEnabled() -> int` | "a network game that shares resources between allies"; the module reads no `Game` field. Recorded 1 only in `share-all`. Test mode: 1 when network play OR scenario has a remote slot (EP 4.4 step 5, SF 3.4); `netGameFlags` bit0 is 0 in test mode so it cannot be derived from it | A (A14) |
| `Wind() -> f32`, `Tide() -> f32` | "wind's strength in units windGenerator multiplies"; candidates `Game.windStrength` (229086) / `Game.tidal` (82535). Every recording returns 0.0, incl. `load-midgame` tick 900 where wind has normally changed | A (A15) |
| `PlayerInfo(p, EconPlayerInfo*36B)` | `active`,`controller` (1 local, 2 computer, 3 remote), `index`, `human` ("setup says human"), `shareMetal/shareEnergy/shareMapping` (`PlayerInfo.flags_97_wide` bits), `inGame` (has units or never had any: `unitCount`!=0 \|\| `unitsCreated`==0), `storage` ("storage bonus counts") | A: field mapping not given; `storage` = `PlayerInfo.started`? (inferred) |
| `Allied(from,to)` | `Player[from].allied[to]` (inferred) | A |
| `FirstUnit(p)`, `LastUnit(p)`, `NextUnit(u)` | block offsets `Player.unitsBegin`/`unitsEnd`; `NextUnit(u)=u+280` (units are 280 B) | S (economy.md 477-480) |
| `UnitSlot(u)` | `(u - Game.units)/280` (slot index 0..unitSlots-1; recording: slot 251 at region byte 12048) | S |
| `UnitInfo(u, EconUnitInfo*60B)` -> int | returns 0 if the unit is not in play (settlement skips); fills `player`, `type` (`unitDefIndex`), `structure` (`flags` bit29), `active` (`activateFlags` bit0), `cloakOn` (`flags` bit11), `cloakBlocked` ("may not cloak now"), `moving` ("moved this tick"), `workTime`, `buildLeft`, `extraction` (`Unit.extraction` byte 88, float), `cellX/Y`, `footprintX/Y` (`Unit.cell`, `Unit.footprint` signed 16), `hasScript` (`Unit.script`!=0). Stub fills the struct whatever the result | A (A16: in-play test, `cloakBlocked`, `moving`) |
| `TypeInfo(type, EconTypeInfo*44B)` | `UnitDef.energymake, energyuse, metalmake, extractsMetal, windgenerator, tidalgenerator, cloakcost, cloakcostmoving, energystorage, metalstorage, makesMetal` | S |
| `CellMetal(x,y)` | `Cell.metal` of (x,y), -1 off the map | S |
| `Emit(effect*, size)` | publish to economy's outbox (CLOAK 16, EXTRACTOR 17, SHARE 18; sync routes to units/scripts, queued to players) | S |

### 7.3 `PathWorldView` (import group `pathworld`; `pathfinding.md` 72-93, `pathfinding.h`)

| Import | Semantics | Clear? |
|--------|-----------|--------|
| `Tick()` | `Game.ticks` | S |
| `SearchStepLimit() -> u32` | match's search step limit (0 = none; module then uses 1333): scenario `search_steps` at load, `SET_SEARCH` later | S |
| `PlayerCount()` | "number of players in the match" (recording 2; used as divisor of the per-tick budget share) | A (A17: `Game.playerCount` vs `numPlayers`) |
| `IsPlaying(p)` | player p in 0..9 "plays": `active`!=0, `type` 1-3, `index`!=10 | A (inferred from players.md "plays") |
| `UnitsPerPlayer()` | `Game.unitsPerPlayer` (82767) (= `maxUnitsSetting`, 250) | S |
| `FirstUnit/LastUnit/NextUnit` | as econ (block offsets of `unitsBegin/unitsEnd`, +280) | S |
| `UnitState(u, PathUnitState*24B) -> int` | 0 when slot empty or unit has no movement class; else `player`, `cell` (`Unit.cell`), `heading` (u16), `moveClass`, `footprintX/Y` ("size of the footprint of its movement class, in half cells"; recorded 2,2) | A (A18: class id = index 0..31 vs pointer; half-cell scaling) |
| `MoveClass(i)`, `LineOfSight`, `TerrainPass` | never called | S |
| `InBounds(class,x,y)`, `Pass(class,x,y)` | `map.PassMapInBounds` / `map.PassMapGet` (0 blocked, 1 passable at cost, >=2 open) | S (inferred identical) |
| `SeenSize(int*w,int*h)`, `Seen(player,x,y)` | visibility grid of 2x2 cells = `exploredWidth/Height` (112,51 on The Pass); bit `player` of `visibilityMask`, whatever `mapFlags` (pathfinding.md, *S* step 3) | S (A19 answered) |
| `BeginSearch(unit)` / `EndSearch(unit)` | `map.RefreshMovedUnits(classIdx,unit)` / `map.RefreshUnitIfStale(classIdx,unit)` (map delivers its inbox first) | inferred from map.md 36-37, 1067-1101 |

### 7.4 `network` seam (imports of units, players, orders, features, weapons, los_radar, economy)

The engine defines all 22 `network.*` functions of `network.h` (BroadcastPlayerInfo, SendNewUnit, SendBuilderLink, SendUnitKilled,
SendUnitDamage, SendAttach, SendOwnershipTransfer, SendActivateFlags, SendWeaponFire, SendWeaponFireAt, SendProjectileDetonated,
SendFeatureHit/Killed/Burning/Reclaimed, SendScriptCall, SendScriptCallByName, SendShareMetal, SendShareEnergy, SendShareMapInfo,
BroadcastPlayerEconomy, SendUnitStates). Test mode: no packets; `SendScriptCall`/`ByName` must return 0 ("nothing sent") so
orders/scripts run locally [S: network.h]. In a scenario with a remote slot the packets "are written to the dump" only (trace-format 8.23).

### 7.5 Services the engine must answer exactly (ABI 9.3, ECT 2)

`GameRand(stream)`, `RandomInt`, `FatalError`, `BuildDataPath`, `TdfFile_*`, `TdfRecord_*` (handles, 32 per outermost call), `HapiBank_*`
(unused), `SimAlloc/Tagged/Free/Realloc` (zeroed, 8-aligned), `LoadAlloc` (legal only in a load bracket), `RecordSimEvent` (records of 6 args, 2 records if >6, queue 4096, full = fatal in test mode), `SimCaptureAlloc` (radar arena 2 MiB),
`GetGafFrame` (table: u16 count at 0, loop flag byte at 2, frame address + 16-bit duration + 16-bit 0 from byte 40), `InitGafSequence`/`StepGafSequence`/`GetGafSequenceFrame` (12-byte cursor), `GetCobChecksum`, `GetSlotDpid(slot)` (-1 for slot >10 or `type` 0; header says "10 or holds no player"; else `Player.id`), `FindSlotByDpid(id)` (lowest slot 0-9 with that id, else 10; -1 -> 10), `SchedPassDeliver(m)`, `Emit` (checks in order: pointer, size 4..128, runs past memory, kind not in `publishes`, size != kind's; hook: wind_meteors SPAWN `weapon` in -1..255), plus the five `files.*` calls modules import.

---------------------------------------------------------------------------------------------------------------------------------
## 8. SLOT CALL SHEET: every slot the ENGINE itself calls (not module-to-module imports). Kinds from `modules.json slots`.

| Module | Slot (kinds) | When | Args from |
|--------|--------------|------|-----------|
| **units** | `UpdateAllUnits()` | phase 1 | - |
| | `InitUnitCategories()` / `LoadUnitTypes()` / `LoadDownloadMenus()` / `AllocateUnitMemory()` | load steps 2 / 7 / 8 / 9 | - |
| | `GetMovementLimits(linear out, int capacity)->int` | step 12 | out: 16 B x 32 buffer; capacity 32 |
| | `Apply(linear,int)` | inbox deliveries | event + size |
| | `KillUnit(block, int)` | match end: kill type 8 per live unit in table order (or event `UNITS_KILL_ALL`, same effect) | EP 4.8 |
| | `CreateUnit(int player,int type,linear pos,int finished,int mode,int id)->block` | start units, mission units | S3.1 |
| | `FindUnitType(linear name)->block`, `FindUnitTypeId(linear)->int` | row 16, console unit names, commander lookup | |
| | `CreateFactoryIndex/FreeFactoryIndex/RefreshFactoryIndex(int)` | called by players/ai, not the engine | |
| **weapons** | `AllocWeaponArray()`, `LoadWeaponTypes()`, `InitExplosions()` | steps 4, 5, 27 | - |
| | `UpdateProjectiles()` / `UpdateExplosions()` | phases 2 / 3 | - |
| | `Apply` | inbox; engine publishes `WEAPONS_REMOTE_DAMAGE` (network only) | |
| **features** | `LoadFeatureFileList()`, `NopAfterFeatureEnum()`, `ResolveFeatureLinks()`, `FreeFeatureFileList()` | steps 1, 3, 10, 11 | - |
| | `InitFeatureAnimPool(linear)`, `LoadFeatureType(linear)->int`, `PlaceMissionFeatures()`, `StampFeatureMetal()` | step 6 inside LoadTntMap | host runs them where `LoadTntMap` imports them |
| | `UpdateFeatures()` | phase 5 | - |
| | `FindOrLoadFeatureType(linear)` | units' import / reload | |
| | `Apply` (engine publishes `FEATURES_PLACE/REMOVE/REMOVE_ALL`) | console `feature`/`burnone`/`burnall` | CMD 4.2 |
| **los_radar** | `LoadTntMap()` / `InitRadar()` | steps 6 / 17 | - |
| | `RegionSize(linear)`, `Init(linear,block,int)`, `Shutdown()->block` | steps 21 / 23 / end | 7.1 |
| | `ExpireEyeballs()` | tail, once | - |
| | `ClampWorldPosToTerrain(int,int,linear)`, `GetMapCell(int,int)`, `GetMapCellAtPosition(linear)` | engine uses for console cursor / camera (CMD 3 "cursor" = world 640,260, ground height >= sea level) | |
| | `SoundHeardMask(linear)->int` | engine/presentation sound calls (arg 4 of sound events computed by modules) | |
| | engine publishes `LOS_RADAR_RECALCULATE(133)`, `SET_MODE(139)`, `SHARE_MAPPING/RADAR/SHARE_MAP` | row 15; console `los/lostype/mapping/nowisee` | |
| **map** | `BuildAllPassMaps(linear limits,int count)` | step 13 | step 12 output |
| | `SnapWorldPosToFootprint(block UnitDef, linear pos)` | mission units; console unit-name create; `spawn` | CMD 5 |
| | `GetGroundHeight(linear)` | `spawn`/`order` positions, cursor | |
| | `GetStartPosition` is mission's. Engine publishes `MAP_SET_SEA_LEVEL`(170), `MAP_SET_EDGE`(171) | console `sealevel`/`edge` | |
| **mission** (module exports 12) | `GetGameType()`, `GetNameSlot(int)`, `GetStartPosition(linear,int)`, `CountStartPositions()`, `GetMissionParams(linear)`, `CountMissionUnits()`, `GetMissionUnit(int,linear)`... | engine reads for setup/start units/`SelectSchema` (engine's own) | |
| **players** | `RegionSize/Init/InitPlayers/Shutdown`, `UpdatePlayersOnStream(int)` | steps 20, 24, 25; row 17 `(1)`; tick phase 4 uses `UpdatePlayers()` | |
| | `DeactivateConditions(block)` | no mission units (row 16), console `kill` -> event | |
| | `UpdatePlayerHead/Body/Tail/Finish` | called by the module's own driver; engine does NOT | |
| **economy** | `RegionSize(linear)`, `Init(linear,linear,block,int)`, `Shutdown()` | steps 19, 22, end | 7.1 |
| | `UpdateResourceSharing(int)` | tail (network/remote only) | local player [A10] |
| | `GetEnergyUse(int)->f64`, `UnitAccount(int,linear)` | engine only for display/save | |
| **pathfinding** | `RegionSize(linear)`, `Init(linear,block,int)`, `Shutdown()` | steps 18, 26, end | 7.1 |
| | `Step()`, `Poll(...)`, `Cancel`, `Submit`, `CellsChanged` | called by players/movement/map, not the engine | |
| **wind_meteors** | `UpdateWind(int stream)` | step 14 `(1)`; phase 6 `(0)` | |
| | `UpdateMeteors()`, `InitMeteors()` | phase 7; step 16 | |
| | `LoadMeteorDefaults(linear MeteorShowerParams 48 B)` | mission load (S10), fills weapon[32], radius, density/duration/interval floats | |
| | `EmptyShutdownPreCleanup()` | match shutdown (does nothing) | |
| | `Apply(linear,int)` -> void | inbox: engine publishes `ENABLE`(64), `DISABLE`(65), `PARAMS`(66), `START`(67), `LIMITS`(68), `RESET`(69) | |
| **orders** | `RegisterAllOrderTypes()` | P8 | - |
| | `ExpandGroupCommand(linear,int)->int` | for each `ORDERS_GROUP_COMMAND`(297)/`GROUP_BUILD`(298) published by engine/presentation/`order` lines; result = COMMAND count | CMD 6.2 |
| | `GetOrderType(int mode,block unit,block target,linear pos)->int` | initial missions (modes by number) | EP 4.3 |
| | `MissionTypeFromName(linear)->int` | initial missions, console `assign` | |
| **ai** | `CreatePlayerAI/CreateSquads/CreateSquadManager` | called by `players.InitPlayers` | |
| | `RebuildFeatureCells(int)` | row 20 | slot |
| | engine slots `LoadProfiles`, ... | section 6 | |
| **scripts / targeting / movement** | none called by the engine in a test match (`scripts.QueryScript/GetPiece*` etc. only from imports and presentation poses; `movement.HasNetState/WriteNetState` are network step 2 of `UpdateAllUnits`, inactive when `netGameFlags` bit 0 clear) | | |
| **presentation** | `Load(linear)->int`, `Frame(linear)->int`, `Shutdown()` | EP 4.1, 4.6 | |

---------------------------------------------------------------------------------------------------------------------------------
## 9. MATCH END (EP 4.5, 4.8)

* Over = bit 2 of `endGameFlags` (unmasked) OR `endGameVictory` != 0, tested after every tick. [S] Setting them is the PLAYERS module's job
  (`PLAYERS_END_GAME` events: bits 2 + 5 victory / 6 defeat and `endGameVictory`; `PLAYERS_LEAVE_GAME`: bit 2; countdown 4 steps via `UpdatePlayerBody`). The engine only clears (row 13) and tests.
* Test mode without `after_end`: the ending tick is played/hashed fully, no frame for that pass, no shutdown, exit 0 (`testmode: reached tick N` / `game over at tick N`).
* With `after_end` or live: frame of ending tick with `matchEvent` ENDED; then removal: clear game-in-progress bit of `netGameFlags` (type 3: after view state is sent and one more pass), **collect end-of-game statistics** (kills, losses, `unitsCreated`, produced/wasted metal+energy, won/lost, campaign `campaignMissionStatus` W/L) -> `Game.slots_38dd9` (`EndGamePlayerSlot` 58 B x10) [A: no consumer in sim; presentation reads view, A20]; **kill every live unit with kill type 8 in table order** (events in EP 4.8 step 2); drain sim events once (tick = ending tick, phase `outside`); drop the match. Nothing after is hashed.
* Live: free regions (`Shutdown` of economy, los_radar, players, pathfinding return the region), call the engine `Free*` slots (section 6), drop the block, load region back to mark; `endGameFlags` etc. cleared at next load.

---------------------------------------------------------------------------------------------------------------------------------
## 10. FIELD-BY-FIELD OWNERSHIP OF THE ENGINE-SIDE STATE (records of layout.json)

### 10.1 `Game` fields the engine writes or must leave initialised

| Field (offset) | Value / rule | When | Hashed | Clear? |
|----------------|--------------|------|--------|--------|
| `ticks` (232007) | 0 at load, +1 at tick start | tick | H (tick counter in row) | S |
| `numPlayers` (10812 u16) | non-open slots (campaign 2) | S3 | H | S |
| `localPlayer` (10818), `playerIndex` (10819) | S5 | S5; changed by `control`/`view` (players module) | H | S |
| `netGameFlags` (10820 u8/u16) | 0x0008 scenario type 1/2; 0 type 3; 0x000C menu-started (bit2 = Start click, bit3 = not a network game); bit0 net game, bit1 unused; nothing clears a bit during load/tick | S/L | H | S |
| `options` (10656), `table_2c28` (11304) | skirmish options table / per-slot id table read by `SelectSchema` (types 3: `!= -1 && != 0`; type 2: per-slot controller != 0) | before S10 | no | M (A3) |
| `playerCount` (232833) | player count incl. open | S3 | no | S/A |
| `difficulty` (229102) | `difficulty` key (default 1) | S9 | no | S |
| `commanderDeath` (229110) | 0/1/2 | row 2 | read by players/units | S |
| `mapFlags` (82561) | bits 0-2 from setting; bit 3 module-owned | row 2 | H mask 0xfff7 | S |
| `maxUnitsSetting` (229094) | types 2/3: options' unit limit (250 in recordings); type 1: mission header (mission load) | row 2 | no (drives pool size 10*n+1) | A5 |
| `uiOptionFlags` (229167 u16) | initial value must be **0x000C** (bits 2,3) -- recordings read 12 before any console toggle; bit 3 (0x8, "features can be damaged") MUST be set; bit 10 (shootall) and 7/8/9 toggled by console via players module; debug_keys sets bit 1 at tick 1 | process/match start | H mask 0x788 (bits 3,7-10) | A21 (value only from recordings) |
| `sideDefs` (229181), `sides` (229177) | S1 | S1 | no | A |
| `defs` (82843), `unitDefCount` (82831) | S2; `LoadUnitTypes` then sorts/renumbers | S2 | H tick 1 (section 29) | S/M |
| `gameSpeed` (232011), `effectiveGameSpeed` (232013), `streak` (232015), `carry` (232003?) | 10, 10, 0, 0 | load | view only | A |
| `net` (233961), `list_391ed` (233965) | `Mission` record (3780 B) / conditions object | S10 | H tick 1 section 31 | S |
| `campaignMissionStatus` (233935) | 25 x 0x55 + 0 | S8 | no | S |
| `endGameFlags` (234043), `endGameVictory` (234061) | 0 at load (row 13) | row 13 | H (mask 0xfffc) | S |
| `pendingSaveStore` (232811) | 0 | always | - | S |
| `unusedEndGameCountdown` (234041) | "set by the engine at set-up, unused" | setup | dump only | M (value) |
| `progress`(232815), `loadProgress`(232816) | no module writes; loading-screen words | - | no | M (leave 0) |
| `Game.src1/src2/sources[0..5]/losTable` (83947/83951/83959/84059) | GAF frame-table / sequence addresses in the load region; see A12 | before step 6/first tick | read by sim | A12 |
| `scrollSpeed`, `soundCount`, cursors... | presentation | - | no | S (not engine) |

### 10.2 `Player`/`PlayerInfo` fields written by the engine (rest: modules)

`active`, `id`, `joinTime`(8), `lobbyDataSynced`, `messages`, `ping`, `syncTick`(24; units writes in net play), `lastHeard`, `progress` (type 3 = 100 every tick),
`rejectReason`, `type`, `name`, `fullName`, `index`, `rank`, `startPos`, `alliance` (5), `allied`/`alliedBy`/`shareLos`/`shareVision`/`shareMapping` (11 B arrays),
`info` link, `energyStorageBonus`/`metalStorageBonus` (commander), `energy`/`metal` (InitPlayerResources), `shareMetal`/`shareEnergy` + `metalCapacity`/`energyCapacity`
(tick-1 test keys), `displayTimer` (248; `InitPlayers` sets all slots to `Game.ticks`=0; engine adds 30 per tick to the viewed slot), `unitsCreated` (320; row 13). Every
Player field is in the hash (`Player` table, section 6 of the trace). Fields **no spec says anything about** and so stay 0: `joinTime`, `messages`, `ping`, `lastHeard`, `keepaliveFlags`, `shareLos`/`shareVision`/`shareMapping` beyond the zeroing, `flags` bits other than 0 (players), `unusedUpdateTime`/`unusedWinLoseTime`.
`PlayerInfo`: `kind` (1 human / 2 computer; also set by `PLAYERS_SET_TYPE`), `side`, `color`, `id`, host/share/started/watching/`mapping`/`los`/`losType`/`commander`/`cheating`/`fixedloc`/`closed` flag bits, `energy`/`metal` (u16 hundreds), `maxUnits`(165), `map`(128 B) [A: exact bit use only implied by EP 4.2 item 7 and players.md "host", "bit6", "watching", "f9d_1"].

### 10.3 `SimGlobals` fields the engine initialises

`g_quirks` (P7), `g_randomSeed` (seed at load, row 1), `g_packetHandlers/Sizes/Modes/g_packetManager` (network; not hashed -> may stay zero in test mode [A]), `g_missionOrderTableVec` (P8 by orders), `g_debrisMemCache` (weapons `InitExplosions`), `g_passMaps` (map), `g_movementClasses` (units load), `g_aiCommandsEnabled` (ai; engine's `LoadProfiles` sets 1 via `ParseDownloadable...`), `g_economyPacketTick` (players), `g_lastPlace*` (map), `g_losTables`/`g_losUnitIndex` (los_radar), `g_factoryIndex` (units). The engine writes none of them directly except via the native slots in section 6.

---------------------------------------------------------------------------------------------------------------------------------
## 11. WHAT THE ENGINE DOES NOT DO (explicit non-duties found in the specs)

* Sound tables, `Game.soundCount/sounds/soundNames/soundFiles`: presentation's; `weapons.LoadWeaponTypes` and `units.LoadUnitTypes` read `allsound.tdf`/`sound.tdf` themselves (SCH 160-181).
* Unit death bookkeeping (kills, wrecks, ranks, `unitCount`, `kills`, `losses`, commander death, `SIM_EVENT_*`): units/players modules; the engine only provides `GetSlotDpid/FindSlotByDpid` and `network.SendUnitKilled`.
* `endGameFlags` bit 2/5/6 and `endGameVictory`: players module (players.md 345-351, 583-586).
* `Game.pathfinder`: set by `pathfinding.Init`, zeroed by `Shutdown`. `Game.cells` and the grid: `LoadTntMap`/`AllocateBuckets`. `Game.net` (233961, the `Mission` record, there is no `Game.mission`): allocated by the engine's `SetMissionType` and filled by the engine's mission loader; the mission module only reads it.
* Wind: `UpdateWind` etc.; engine only publishes `RESET` (row 8) and runs the first call; `WIND_METEORS_LIMITS` is published by los_radar (an engine outbox publish in the native game).
* AI profile semantics beyond `LoadProfiles`: ai module.
* Network phase (0), lobby, saved games, movies, music, CD: host/out of scope (EP 4.11 "Left to the host").

---------------------------------------------------------------------------------------------------------------------------------
## 12. AMBIGUITY / MISSING-SPEC REGISTER (decide, then record the decision in IMPLEMENTATION-NOTES)

| Id | Item | What is unclear | Evidence / suggested default |
|----|------|-----------------|------------------------------|
| A1 | Block lifetime vs process-start `RegisterAllOrderTypes` | It writes `SimGlobals.g_missionOrderTableVec` and a 1700-byte `SimAlloc` in the block at process start, but 18.4/EP 4.8 say each match load "drops the state block". A second match (live) would lose the table. | Test mode: one match, harmless if block persists from process start. Live: keep `g_missionOrderTableVec` + its storage across the drop, or re-run P8 after `ClearOrderTypeTable` |
| A2 | When/where `Game`, `SimGlobals`, 11 `PlayerInfo` records are allocated and sized | EP 4.2 item 5 clears records "except `info` link" but nowhere says who creates `info` | allocate at block creation; `Game.infos[11]` (6719) |
| A3 | `Game.options` (SkirmishOptionsTable) and `Game.table_2c28` layout | `SelectSchema` (engine) reads them to compute *P*; layout not in `layout.json` | internal engine tables; *P* = `numPlayers`, or highest non-open slot+1 (type 2), or highest id != -1,0 +1 (type 3) |
| A4 | `players.RegisterConditions` / `NewConditions` format | No spec gives the OTA keys of victory/defeat conditions or the list-order rules; only the object layout (players.md 270-309) and the trace record 46 classes (trace-format 917-945). Replay-format: `RegisterConditions` also adds default `VictoryDestroyAllUnits`/`DefeatAllUnitsKilled` to an empty list | **highest risk of wrong campaign (type 1) traces**; derive from mission files + trace dumps |
| A5 | Unit limit | `Game.maxUnitsSetting` (229094) vs `maxUnits` (229098/229100); default for scenario skirmish = 250 only from recordings (`r Game.maxUnitsSetting 250`, pool 2501); type 1 reads the OTA `maxunits` (default 200) | write `maxUnitsSetting` (and `maxUnits`) = 250 for types 2/3 |
| A6 | Use-only unit list (type 1) | file `camps\useonly\<name>.TDF` (names slot 6) format and name matching not specified; removal mechanism = clear `flags1` bit 0x00800000 (inferred from units.md 1024-1031) | presentation-battle B-Q10 confirms the unit table holds only the mission's use-only units in type 1 |
| A7 | Start-unit `CreateUnit` args | `mode`, `id`, `pos.y` for commanders and mission units not stated (respawn uses `(L,t,P,1,1,0)` with y 0) | same as respawn; mission units: y from mission x65536 after `SnapWorldPosToFootprint` |
| A8 | `units.FindMissionUnit(name)` | which MissionUnit field (`name` Unitname vs `ident`), case rule, and which unit instance if several | EP says "mission unit of that name"; likely `ident`, case-insensitive [guess] |
| A9 | Features phase driver | engine calls `features.UpdateFeatures()` only (replay-format "phase driver" lists FeatureTypeCount/AnimateFeatureType/ScanFeatureCell/FirstFeatureSpot/UpdateFeatureSpot as called inside it); `features.h` says engine delivers features' inbox before type loop, scan and each spot -- the module has no `SchedPassDeliver` import | call only `UpdateFeatures`; inbox of features is empty in-tick except routes delivered by phase boundaries |
| A10 | `economy.UpdateResourceSharing` argument | "once a tick in the tail, for the local player" (economy.md 33) vs `Game.playerIndex`; only in network/remote scenarios | `Game.localPlayer` |
| A11 | `SetSearchScale`, `search` handler details | `steps` unsigned; `scale` 16.16 from `atof*65536`; applies at next budget refresh | CMD 4.2 `search` |
| A12 | **GAF tables read by the sim** | `Game.losTable` (sight masks, 10 frames), `Game.src1`, `src2`, `Game.sources[0..5]` (explosion animation sources; weapons.md 865-895: src2 when `lavaWorld` else src1; `sources[0]`= `src3`) are pointers to load-data frame tables/entries that NO module loads and that no step creates | engine must make them in the load region before step 6 / first tick: per presentation-battle 4.D.6.1 the fx.gaf entries are H2oBoom2 (src1), lavasplash (src2), flamestream, then sources[0..5] = Explosion, Explode2..5, Nuke1 (inferred from field order 83947..83979 + that table); `losTable` source GAF unnamed [M] (fields `vismasks` 84219 vs `losTable` 84059). `GetGafFrame(losTable,i)` must return `width,height,xOffset,yOffset,transparency,pixels` (los_radar.md 322-337) |
| A13 | Category names | after `LoadUnitTypes` the names table is the units module's private statics (K10); engine `UnitTypeSetAddTypeOrCategory` has none | rebuild from FBI `category` words (units.md 1132-1146: includes the "extra word" quirk) |
| A14 | `econworld.SharingEnabled` | see 7.2 | remote-slot scenario or net game |
| A15 | `econworld.Wind/Tide` source | see 7.2 | Wind: `Game.windStrength`?; Tide: `Game.tidal` |
| A16 | `UnitInfo` in-play / `moving` / `cloakBlocked` | not defined | in play = `unitDefIndex`!=0; `moving` = `flags` bit 16 or `lastMoveTick==ticks`; `cloakBlocked` = `flags` 0x1000 (inferred, weak) |
| A17 | `PlayerCount` meaning | `playerCount` vs `numPlayers` differ when open slots are below the count or `player_slots` given | recordings 2 (2 named) and 3 (3 named) both agree with both |
| A18 | `pathworld.UnitState.moveClass`, footprint scale | PathClass "block offset or number"; footprint "in half cells" recorded 2,2 | class index 0..31; footprint = `MovementClass.footprint` x ? (check against recordings) |
| A19 | `pathworld.Seen` source array | explored (`mapFlags` bit1 set) vs `visibilityMask`; grid 2x2 cells | answered (btm#206): always `visibilityMask`, not the `SoundHeardMask` rule; with line of sight on, `explored` made cells that left sight open again and units shuttled |
| A20 | End-of-game statistics | what to store and where is only named in EP 4.8; presentation reads the view | fill `Game.slots_38dd9` from `Player` totals; low risk |
| A21 | Initial `uiOptionFlags` | only recordings (value 12 = 0xC) | 0x000C at match start; hashed bit 3 = 8 |
| A22 | Game-type-specific option words | `single*` vs `multi*` words (234009/234025) for types 2/3; mapFlags/commanderDeath are what the sim reads | write mapFlags/commanderDeath directly |
| A23 | "Command tables registered" (row 13) | unspecified | console command table + class table of CMD 3-4 |
| A24 | `GetSlotDpid` for slot 10 | abi: "-1 when slot below 0 or above 10 or type 0"; header: "-1 when slot is 10 or holds no player" | return -1 for 10 and for type 0 |
| A25 | `Player.progress` for types 1/2 | only type 3 sets 100 | leave 0 |
| A26 | `weapons` / `units` read `Game.gravity`, `Game.wind` (Vec3 at 229068) | set by modules (los_radar, wind_meteors); no engine duty | none |
| A27 | Sim `Game.f14353`, `flags_37ebe` bit 4, `Game.focusUnitId`, `autoFollowFlags` | written by units; presentation reads them | none |
| A28 | `players.UpdateBlink` | engine-native, "not recorded"; only in-game dialogs call it; schedule lists it once per tick | no-op (nothing hashed found) |
| A29 | `RegisterAllOrderTypes` `notify` words | stored as entry number+1 (code table), module-owned | none |
| A30 | End-game flag clear at row 13 | "the end bits" - which bits besides `endGameVictory`, bit 2, 5, 6 | clear `endGameFlags` fully |

---------------------------------------------------------------------------------------------------------------------------------
## 13. PRESENTATION-HOST AND OUTPUT DUTIES OF THE ENGINE (EP 4.6-4.12; condensed, EP is the contract)

| # | Duty | Key numbers / rules | Source |
|---|------|---------------------|--------|
| H1 | `Load` before frame 1; `Frame(PresentationFrameInput*)` after every pass; `Shutdown` once after the last frame; `Frame` returning 1 ends the run after that frame | frame record <= 327,680 B, <= 256 inputs; `Load` != 0 -> run fails | EP 4.1, 4.6; ABI 17 |
| H2 | Frame layout: `frame` (from 1, never restarts), `tick` (counter after pass), `steps`, `view`, `events`, `radar`, `poses`, `inputs`, `matchEvent` (NONE / LOADED on first frame with a view / ENDED), `frameTime` (0 in `CORE play`; live: clock units since last `Frame`) | frames before the first pass: F (tick 0, no view), F+1 (load events + radar), F+2, F+3 first view (LOADED) | EP 4.6 table [S] |
| H3 | **Fill `PlayerView`** (`interfaces/view.h` 3.2, `sizeof` 17,393,816 B at 0x14100000) at the end of EVERY tick (the `view` row of the trace) and for the frame; messages-kind event filtering (kinds 1,2,12,13,14,21,22,23,25,26,30,31,33; table in EP 4.6) judged at the END of the tick | `docs/view.md` is the field-by-field contract | EP 4.6; view.md [S] |
| H4 | Poses baseline per unit slot (bank/heading/pitch signed 16, kept-picture flag) compared at each tick end and again after each frame | | EP 4.6 "poses" |
| H5 | Frame clock: module timers read `33*(f-1)` ms; 30ths = `floor(33*(f-1)*30/1000)` u32; pointer starts 320,240; host pointer events never reach the module | | EP 4.6 |
| H6 | `StartMatch(PresentationMatch*)->int` accept/refuse rules (0 accept; refuse while loaded/pending, bad bytes, `playerSlots` outside 0..10, missing map/mission/campaign/side, too few start positions); write `setup.txt` before any load work (key order SF 3.6); load runs right after the `Frame` call that made the call returns; campaign: one frame later | 4.7 [S]; game type 3 after StartMatch [M, EP: Unrecorded] | |
| H7 | Logs: `trace.txt` (`bt-trace 10`, `commit`, `scenario`, seeds, `fpu_control_word`; row `<tick> tick <16 hex>`; judged only `tick` rows), `events.txt` (`bt-event-digest 2`, `log bt-events 1`, `tick` lines; loads at tick 0, removal at ending tick), `display.txt`, `sound.txt`, `ui.txt` (`bt-ui 2`), `commands.txt` (`bt-commands 3`, `units 3315584 280`, `end <n>`), `setup.txt` (`# bt-setup 1`) | file limits 64 MiB / 4 M lines; exit status 0 on a normal end, 2 on any failure | EP 4.10, 4.13 |
| H8 | End-of-run rules and guards: `testmode: reached tick`, `game over at tick`, `after_end` counting, 300-frame guard, `a tick ran after the match ended` | | EP 4.5 |
| H9 | Live loop: no pass without window focus (non-network); pacer `n = floor(d*r + remainder)` with `r = effectiveGameSpeed*0.1`, remainder stored as 32-bit float, cap 5, `streak` rules (>10 lower `effectiveGameSpeed`, < -100 raise); pause keeps the pacing clock; clock unit = `floor(ms*30/1000)` in 64 bit | | EP 4.11 |
| H10 | Sound/display/host path in live mode: draw list with the rasteriser (`specs/host-display.md`), `host_palette_set`, back-frame lock/present; sound requests as logged | | EP 4.12 |

---------------------------------------------------------------------------------------------------------------------------------
## 14. RECORD SIZES THE ENGINE ALLOCATES OR WALKS (`layout.json`)

`Game` 234,062 B; `SimGlobals` 49,248; `Player` 331 (array of 11 at `Game`+7011, `Game.players_1b63`; first 10 = `Game.players`); `PlayerInfo` 185;
`SideDef` 562 (x5); `Mission` 3,780; `MissionUnit` 36; `MissionRule` 12; `MissionFeature` 136; `Unit` 280 (pool `poolCount = maxUnitsSetting*10+1`, slice i of 10
players = record `maxUnitsSetting*i+1` ...); `UnitDef` 585; `WeaponDef` 277 (x256 inline in `Game` at 11507); `Projectile` 107 (x300); `Debris` 84 (x300);
`Cell` 13; `Feature` 256; `Spot` 48 (x2048); `Eye` 36 (x20); `MovementClass` 16 (x32 in `g_movementClasses`); `PassMap` 32 (x32); `OrderTableEntry` 25 (x68);
`EndGamePlayerSlot` 58 (x10); `SimEvent` ring 4096 records (6 args each) + 2 MiB radar arena.

---------------------------------------------------------------------------------------------------------------------------------
## 15. CHRONOLOGICAL CALL SCRIPT (the load, as one list; ENGINE = not a module slot)

```
process:  seed main stream; mount files; build memory/table; load 16 modules; class words; quirks;
          orders.RegisterAllOrderTypes(); (host takes load-region mark)
setup:    zero block; Game/SimGlobals/PlayerInfo; sideDefs; Game.defs (unit files); slots/players/counts/local player;
          mission: SetMissionType, [LoadCampaign], LoadMissionByName|SelectMission -> NewConditions, RegisterConditions,
                   wind_meteors.LoadMeteorDefaults?, publish WIND_METEORS_ENABLE|DISABLE, PARAMS
          presentation.Load(...)   (frame 1 drawn: tick 0)
load:     seed RandomInt(game_seed) and load stream(crt_seed); apply game-type settings (mapFlags, commanderDeath,
          maxUnitsSetting, use-only filter on defs); block/search sizes; clear event queue; open load region
  1 features.LoadFeatureFileList        2 units.InitUnitCategories       3 features.NopAfterFeatureEnum
  4 weapons.AllocWeaponArray            5 weapons.LoadWeaponTypes
  6 los_radar.LoadTntMap  {features.InitFeatureAnimPool, features.LoadFeatureType*F, [features.PlaceMissionFeatures],
                           ENGINE map.AllocateBuckets, features.StampFeatureMetal; Emit WIND_METEORS_LIMITS, FEATURES_PLACE*}
  7 units.LoadUnitTypes     8 units.LoadDownloadMenus   9 units.AllocateUnitMemory
 10 features.ResolveFeatureLinks   11 features.FreeFeatureFileList
 12 units.GetMovementLimits(buf,32)->n          13 map.BuildAllPassMaps(buf,n)
    ENGINE: publish WIND_METEORS_RESET
 14 wind_meteors.UpdateWind(1)
    ENGINE: ticks=0, remainder=0, streak=0 (type 3: speeds=10)
 15 mission.GetGameType    16 wind_meteors.InitMeteors    17 los_radar.InitRadar
 18 pathfinding.RegionSize(PathMapInfo*)  19 economy.RegionSize(EconMapInfo*)  20 players.RegionSize(PlayersMapInfo*)
 21 los_radar.RegionSize(LosRadarMapInfo*)   ENGINE: allocate four zeroed regions
 22 economy.Init   23 los_radar.Init   24 players.Init
 25 players.InitPlayers {ai.CreateSquads/CreateSquadManager/CreatePlayerAI, los_radar.CreateUnitIndex, units.CreateFactoryIndex;
                         ENGINE ai.LoadProfiles last}
    ENGINE: allocate pathfinding region
 26 pathfinding.Init    27 weapons.InitExplosions
    ENGINE: command tables; unitsCreated=0 (0..9); endGame state clear
    ENGINE: start units (type 2/3 commanders [type 2: players.InitPlayerResources #1]); 
    ENGINE: publish LOS_RADAR_RECALCULATE(reset=1)
    ENGINE: type 1 mission units + initial missions (or players.DeactivateConditions(conditions) if no units)
    players.UpdatePlayersOnStream(1)
    host seal
    ENGINE: players.InitPlayerResources (#2 for type 2, #1 for others)
    ENGINE: for p in 0..9 with Player.ai != 0: ai.RebuildFeatureCells(p)
    hand over load events (tick 0)    frames F+1, F+2 ...
tick n:   ticks++; [type 3: Player.progress=100]; [tick 1: storage/share keys, debug_keys]; commands; 
          units.UpdateAllUnits; weapons.UpdateProjectiles; weapons.UpdateExplosions; players.UpdatePlayers;
          features.UpdateFeatures; wind_meteors.UpdateWind(0); wind_meteors.UpdateMeteors;
          players.UpdateBlink; displayTimer rule; los_radar.ExpireEyeballs;
          [net/remote only: economy.UpdateResourceSharing(local)]; deliver all; drain events; hash.
```

---------------------------------------------------------------------------------------------------------------------------------
## 16. MORE ITEMS WORTH A DECISION (second tier; lower risk than section 12 unless a scenario exercises them)

| Id | Item | Note |
|----|------|------|
| A31 | `players.InitPlayerResources` for open slots below the count | Q3 (EP 4.3/6): open slot gets the key defaults 1000/1000 in type 2; SF 3.2 text ("0") is a documented kit error; stored traces of `view-acid-plants` and the `frontend-*` scenarios hash it |
| A32 | `Player.name/fullName` tails (Q4) | judged whole: tail bytes of "Player i First"/"Player i Second" survive after the shorter text; implement as overwrite-prefix-and-terminator, not clear |
| A33 | `StartMatch` game type 3 and `netGameFlags` after it | EP: Unrecorded |
| A34 | Mission message boxes (`Error` caption) | engine shows/fails; test mode: fail with exit 2 (no spec for text beyond mission.md 303-420) |
| A35 | `mission.ComputeMapChecksum`, `GetTerrainSizeTier`, `RefreshMapList` | menu-only; needed only by the frontend (`frontend 1` scenarios): spec'd in mission.md 358-364, 506-523, GetTerrainSizeTier table 234 |
| A36 | `ai.DumpPlayerAI`, console `printweights` | writes a file in the run dir; not judged |
| A37 | `GetMovementLimits` buffer location | any linear (module-readable) address; 15 entries recorded |
| A38 | `Game.cells` border value 0xfffd and `Cell` fields written by los_radar | module-owned; engine must not pre-fill |
| A39 | Block growth for the four regions | SCH 103: "the engine then grows the state block by what each region of these four steps needs"; `block_bytes` 0 = size from modules |
| A40 | `Game.sides` (229177) vs presentation `side` indexing | engine-play 4.6 `PresentationLoad.side` = position in side data of the viewed slot's side (game type 1: mission file's side) |
| A41 | `scripts.StartScriptWithArgsByIndex`, `weapons.LoadState/SaveState`, etc. | network/saved-game only |
| A42 | `economy.Init` second argument | recordings show only `map`, `region`, `size`; the `world` slot of the manifest is a world-view struct of the C header that WASM modules reach through imports; pass 0 |
| A43 | Kill type 8 per unit vs `UNITS_KILL_ALL` event at match end | both route to units; EP 4.8 says "killed with kill kind 8 in unit-table order": use `units.KillUnit(unit, 8)` per live unit record in table order from the first record (slot 0 holds no unit) |
| A44 | `SetMissionUnitPosition` | written back to the mission record before `CreateUnit` (trace hashes mission units at tick 1, section 31) |
| A45 | Seals | host checks load-region hash after every tick (test mode only); `LoadAlloc` outside a load bracket is fatal |
