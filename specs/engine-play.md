# engine-play

This is the contract of what the engine core does around the ticks: the match load, the loop that runs the ticks and draws
the frames, the frontend and the setup log, the live loop, and the files that `CORE play` writes. What a tick judges, the
seeds and the commands of a tick are in `specs/engine-core.md`, and this spec adds to it without repeating it. What a core
also does while it runs the kit's modules beside its own is scaffolding, in `specs/engine-core-transition.md`.

## 1. Role

The engine core is the program that plays a match from the first thing a player or a scenario gives it to the last frame it
draws. It reads a setup, loads the match, runs the ticks of each pass, hands the presentation module a frame after each
pass, takes the module's requests and commands, ends the match and writes what a gate compares. Four things belong to it
alone:

- the **match load**: the calls of the load's steps in order (`kit:docs/schedule.md`, "The load"), the engine's own work between
  them, and the load slots that no module runs (4.3);
- the **loop**: how many ticks each pass runs, what runs before and after each tick, and what ends a run (4.4, 4.5);
- the **frame**: what a presentation module is given after a pass and in what order its calls are taken (4.6);
- the **frontend**: a session that starts at the menus, the module's `StartMatch` and the end of a match (4.7, 4.8).

The live loop (4.11) is the same loop paced by a clock instead of by a scenario. The game types (1 for a campaign mission, 2 for a
skirmish, 3 for the multiplayer rules) are those of `kit:docs/sim-events.md`, Terms.

## 2. Interface

### Inputs

| Input | Where the kit states it |
| --- | --- |
| The scenario | `CORE play --game DIR SCENARIO --out DIR`: `SCENARIO` is one of the kit's scenarios, `kit:reference/scenarios/<name>.txt` (`kit:docs/scenario-format.md`), `--game` is the retail game directory (read-only), `--out` is an empty directory the core writes into (`kit:docs/core-gate.md`, "The scenario mode") |
| The game data | the files service, `kit:interfaces/files.h`, version 3.0; its behaviour is `kit:docs/files-gate.md` |
| The presentation module | a module of `kit:interfaces/presentation.h`, version 1.20, loaded by the core when it has one (`kit:docs/module-abi.md`, section 17). A core with none writes `trace.txt` and `events.txt` only |
| The modules | the core carries every module it runs, the presentation module included, inside its executable: the gate gives a core nothing but the executable, the game directory and one module for its `host` group (`kit:docs/core-gate.md`, "Running a core the gate doesn't trust"), and a live session is given the game directory alone |
| The module's calls | `StartMatch`, `Pause`, `Speed`, `RestoreSpeed`, `Console`, `Send` and the others of `InterfaceCalls`, `CommandCalls`, `DisplayCalls` and `SoundCalls` |
| In a live session: a clock, the player's input and the settings | 4.11 |

### Outputs

`trace.txt` and `events.txt` always. With the presentation module also `display.txt`, `sound.txt`, `ui.txt`, `commands.txt`
and `setup.txt`. The kit page that states each file's format, and the section of this spec that says what makes it, are:

| File | Format | Made by |
| --- | --- | --- |
| `trace.txt` | `kit:docs/trace-format.md`, section 2 | 4.10: a header and one `tick` row for each tick played; every later row is free |
| `events.txt` | `kit:docs/events-log.md`, "The digest"; the first line is `bt-event-digest 2` and the second `log bt-events 1` | 4.10: one `tick` line for each tick that has records, tick 0 included |
| `display.txt` | `kit:docs/display-log.md` | the frames (4.6) and the module's display calls, `specs/host-display.md` |
| `sound.txt` | `kit:docs/sound-log.md` | the module's sound calls and, since interface 1.18, its music requests, 4.10 |
| `ui.txt` | `kit:docs/ui-log.md`; the first line is `bt-ui 2` | the delivered input and the module's interface calls, 4.10 |
| `commands.txt` | `kit:docs/commands.md`, section 2 | the commands of the scenario and of the module, 4.10 |
| `setup.txt` | `kit:docs/scenario-format.md`, section 3.6; the first line is `# bt-setup 1` | the `StartMatch` record of a session that starts at the menus, 4.7 |

The limits are those of the gate: a file larger than 64 MiB or longer than 4 million lines is `failed`, a run is
limited to 900 seconds, and the gate stops the group after 3 runs have timed out (`kit:docs/core-gate.md`, "The scenario
mode"). The largest `trace.txt` of the kit is 15.6 MiB and 0.54 million lines. A run that exits with a status other than 0
is `failed` for its whole scenario and its directory is not read, so a played run that ends as 4.5 says exits 0.

### The interfaces it names

`kit:interfaces/presentation.h`, version 1.20: `PresentationLoad`, `PresentationFrameInput`, `PresentationMatch`,
`PresentationEntries` and the four call tables. `kit:interfaces/view.h`, version 3.2: the view the frame carries.
`kit:interfaces/sim_events.h`, version 1.0. `kit:interfaces/players.h`, version 5.5, `kit:interfaces/features.h`, version 5.2,
`kit:interfaces/mission.h`, version 2.0 and `kit:interfaces/los_radar.h`, version 5.1: the load slots of 4.3. `kit:interfaces/host.h`,
version 3.2: the clocks of 4.11.

### Events

None. The core records no sim event kind of its own. The load's records and the removal's (4.8) are the logic's, and
their kinds, arguments and order are `kit:docs/sim-events.md`.

### How it is judged

- **The scenario mode:** `kit:docs/core-gate.md`, "The scenario mode". `trace` against the `state` column of
  `kit:reference/traces/`, `events` against `kit:reference/events/`, and, when the core writes them, `display`, `sound`, `ui`,
  `commands` and `setup` against the stored files. A kind a core does not write is `not_judged`. The scenarios played are
  those `kit:docs/commands.md`, section 7, marks `judged`; a core with the presentation module is also played on the ones
  left out only for their `input` lines.
- **A load** is judged by tick 1 and every later row (`kit:docs/core-gate.md`, "What judges a load").
- **The live loop** is judged by nothing stored. Where this spec states a rule for it, the rule is a contract between the
  core and the module, and a stored scenario is its evidence only where it says so.

## 3. State

The judged state, the load stream's word and the sim event queue are `specs/engine-core.md`, section 3. The core also
keeps, between two calls of the module:

- **The tick counter.** 0 until the first tick of the match; never above `ticks`.
- **The frame counter.** The number of frames drawn in the session, from 1; it does not restart when a match starts or ends.
- **The match state:** none, loading, loaded, over. A start accepted by `StartMatch` is pending until its load runs.
- **The paused request**, 0 or 1, as the module last asked; and the **dialog request**, which the module's `Pause` also
  covers (4.9).
- **The game speed and the effective game speed** (the view's `gameSpeed` and `effectiveGameSpeed`, 1 to 20), the
  **owed-tick remainder** (a 32-bit float, 0 at each load) and the **pass streak** (a signed 16-bit count, 0 at each load).
- **The pacing clock:** the last clock reading a live pass used, in units of 1/30 second.
- **The previous view**, which the next frame's view is a delta of (`kit:docs/presentation-recordings.md`, "The view"), and
  the per-unit baseline of the poses (4.6, "The poses").
- **The frame clock:** the milliseconds the module's own timers read, 33 for each frame drawn (4.6).
- **The queue of scripted inputs** and of the events raised between two frames, in order.
- **The match-over flag** and the count of frames drawn since the match ended.
- **The record of the last accepted `StartMatch`**, until the match ends.

The viewed player is the `playerIndex` of the judged state; the controller is `localPlayer`. They are equal until a
`view` console line or a view-change effect moves the first.

## 4. Behaviour

Within one tick or one frame only the order of the calls to the modules and the host, and the files written, are observable;
*Unrecorded* below marks behaviour that no stored recording shows, which a core may choose.

### 4.1 The run

A `CORE play` run does these, in this order, and a live session does the same with 4.11's clock and a player's input in
place of the scenario's lines:

1. The scenario is read; a scenario that the format refuses is an error (4.13). The main stream is seeded with
   `crt_seed` (`specs/engine-core.md`, 4.1). The game data is mounted by the files service's sequence
   (`kit:docs/files-gate.md`, "The mount sequence").
2. A scenario that starts in a match (no `frontend 1`) has its setup decided (4.2). The module's `Load` is called once,
   with a `PresentationLoad` whose `map`, `difficulty` and `side` the setup decides (4.6, "The load record"). A `frontend 1`
   scenario calls `Load` with `map` empty, `difficulty` 0 and `side` 0 (4.7). A core with no module goes to step 4.
3. Frame 1 is drawn: tick 0, no view, nothing else.
4. The match loads (4.3), for a scenario that starts in a match. For a session that starts at the menus the frames of the
   menus come first, until the module calls `StartMatch` and the core accepts it (4.7); the load follows that call.
5. The passes (4.4) run until the run ends (4.5). After each pass a frame is drawn if a module is loaded.
6. The module's `Shutdown` is called once, after the last frame, outside any tick, and the files are closed. In `sound.txt` the
   `music_stop` of a leave with the desktop intent comes before the three sounds of the removal that the leave raises
   (`ui-dialogs`: `music_stop`, `MessageArrived`, `xplomed2`, `MessageArrived`, all after the last frame), so the core writes
   the lines of `Shutdown` before the removal's sounds of that leave; the gate leaves the four out (4.10, "the tail"), so the order is the reference's and no check judges it.

`CORE play` is this program in test mode. The same executable also answers `CORE live --game DIR` (4.11), which runs the loop of
4.4 to 4.9 with a clock and a player's input instead of a scenario.

A run plays one match. The match a scenario starts is loaded once and a tick that runs after the match is over is an error
(4.5). Section 4.8 says what a live session does after a match.

### 4.2 The setup of a match

A scenario's setup becomes the game's options and player records before the load. This is the whole of it; a key not named
keeps the default of `kit:docs/scenario-format.md`, sections 3.1 and 3.2. A name value (`campaign`, `map` or a slot's `side`, not a
player's `name`, which a match between people writes as the player typed it) that starts and ends with a double quote is the text between the two, exactly: the quotes are not part of it and the
spaces inside them are, so `campaign "Core Campaign - Core Contingency "` names a campaign whose name ends in a space.

1. **Slots.** The player count is `player_slots`, or the highest slot the scenario names plus one. For each slot below the
   count: its controller is human (1) or computer (2) when the scenario names the slot, else open (0); its side is the
   slot's `side`, or by default the slot number modulo 2, and 0 when that is not a side of the game's side data; its ally
   group is `team` (5 is none); its `metal`, `energy` and `color` are the keys' (defaults 1000, 1000 and the slot number).
   A slot at or above the count is not set up: its options stay 0.
2. **Counts.** `playerCount` is the player count; `numPlayers` is the number of slots whose controller is not open.
3. **The map.** The mission type is the game type. The map or mission named by `map` is loaded as the mission loads
   (`specs/mission.md`): for game type 1 the campaign named by `campaign` first, after the data archives are mounted a
   second time (the files service's mount sequence of `kit:docs/files-gate.md` runs again just before the campaign is read; the first
   run is the start-up one of 4.1). A file name the game builds from a map's, a mission's or a campaign's name (the `.OTA` and `.TNT` names of the `map` of a
   game type 2 or 3 scenario, a mission's `missionfile`, a campaign's `.TDF`) has its last extension, from the last `.` to the
   end, cut off before the fixed extension is added, so a `missionfile` that already ends in `.ota` (any case) names the same
   `Maps\<name>.OTA` file as one that does not, and any other extension is replaced. The settings `difficulty`,
   `commander_death`, `mapping`, `line_of_sight`, `los_type` and the start-position rule (fixed unless `start_positions` is
   `random`) are stored.
4. **Errors.** A map or mission the data lacks, a campaign it lacks, a side it lacks, and, for a game type other than 1, a
   map with fewer start positions than there are non-open slots are errors of the scenario (4.13). The count is of non-open
   slots, not of `playerSlots`.
5. **The player records.** Every record of the 11 (slot 10 included) is first cleared except its `info` link; its two name
   fields hold the texts `Player <i> First` and `Player <i> Second` (*i* the slot number), its `allied` and `alliedBy`
   arrays hold only itself, `id` is -1, `index` is 10 and `alliance` is 5. Then, for each slot below the count in order:
   - a human slot takes its color and side from the options and is set up as a slot of type 1; a computer slot the same,
     as type 2; an open slot is set up as type 0, with no color or side taken;
   - setting a slot up also sets the `kind` of the slot's `info` record (`PlayerInfo`, the record the economy's `human` reads) to
     1 for a human slot and 2 for a computer slot; an open slot below the count and every slot at or above it have `kind` 0, and a
     slot the scenario marks remote keeps its 1 (its `type` becomes 3 after, item 6);
   - setting a slot up zeroes its five per-slot arrays of 11 bytes, sets `type`, sets `allied[i]` and `alliedBy[i]` to 1, `ai` to 0,
     `index`, `rank` and `startPos` to *i*, `active` to 1, `alliance` to 5, `id` to *i*, `lobbyDataSynced` and
     `rejectReason` to 0, and, for a type of 1 or 2 in game types 1 and 2, `name` to `Player` for a human or `Arm` (side 0)
     or `Core` (any other side) for a computer. Each text is written over the start of its field, with its terminator, and no
     other byte of the field changes: the bytes after the terminator are those the field held before, which for a record
     cleared as above are those of `Player <i> First` past `name`'s text and of `Player <i> Second` past `fullName`'s (Q4),
     and for a slot set up twice are those the first set-up left (item 8). In game types 1 and 2, whatever the slot's
     type, the set-up leaves `fullName` holding the text of `name` and its terminator, and then the bytes it held before. A
     human or computer slot has just had its `name` set, so both fields hold that text. An open slot below the player count
     (type 0) keeps its `name`, `Player <i> First`, so its `fullName` becomes `Player <i> First` too: 14 characters and a
     terminator over `Player <i> Second`, whose next byte was already that text's terminator, and the rest is zero, so the
     two 30-byte fields of such a slot are equal byte for byte. A slot at or above the count is not set up and keeps
     `Player <i> Second`. Game type 3 makes no such step, and every slot keeps both texts (item 7). In the kit's manifest the
     per-slot set-up is the slot `players.SetupPlayerSlot` (`kit:docs/module-abi.md`, section 18.9); what it leaves in the
     record is as this item states. The 30-byte fields are judged whole;
   - for a human or computer slot, `allied[k]` is set to 1 for each slot *k* below the count that is not open and has the
     same ally group, when the group is not 5. `alliedBy` is not set here (game types 1 and 2);
   - a slot of a human controller makes `playerIndex` and `localPlayer` that slot, and the last one wins until the next
     item.
6. **The local player** is the scenario's `local_player`, or else the lowest-numbered human slot that is not remote, or
   else 0; `playerIndex` is the same. A slot the scenario marks remote has `type` 3 (`kit:docs/scenario-format.md`, 3.3).
7. **Game type 3** also takes the host's and each slot's settings from the options, as the network lobby would have; the
   slot table names the slots `i + 1` for the named and -1 for the others, and the host slot is the local player's
   (`kit:docs/scenario-format.md`, 3.3). After the named slots are set up, `alliedBy[k]` of slot *i* is set to `allied[i]` of slot
   *k* for every pair, so that the two arrays mirror each other (a 1 is set, never cleared). In game type 3 `name` and `fullName` of every
   slot keep `Player <i> First` and `Player <i> Second`, and `lobbyDataSynced` and `rejectReason` are 0. A slot the scenario
   marks remote gets `type` 3 after the set-up, and the load makes no commander for it. The host record of each named slot (the
   slot's `info` record, `PlayerInfo`; the slot table above is only the lobby's list of slot ids) holds
   the map name, the host flag (set for the local player's slot only), the scenario's `mapping`, `line_of_sight`, `los_type`,
   `commander_death` and start-position setting, `cheating` 0, the unit limit (the game's unit-limit setting, 250 when
   nothing sets it, kept in 16 bits; a mod can raise it, 4.14), and the slot's `metal` and `energy` (the scenario's values, 1000 by default, kept in 16
   bits, not times 100). The host slot that the start resources read is the first slot from 0 to 9 whose type is not 0 and
   whose host flag is set, or the slot itself when none has it. A **watching**
   slot is one whose record has its watching bit set; no scenario key sets it, and the load skips such a slot after its two draws
   (4.3). The tick sets the bit on a loser when the host's watching option is on or an AI player is alive. The start resources and the storage bonuses of every slot come from the host slot's settings (4.3).
8. **A campaign mission (game type 1)** has two players: after the scenario's own slots are set up, `numPlayers` is 2, slot 0 is
   set up again as type 1 and slot 1 as type 2, whatever a scenario's `player0.controller` and `player1.controller` say (slot 1
   is a computer slot with an AI even when the scenario calls it `human`), and `team` keys have no effect: the two slots'
   `allied` and `alliedBy` hold only the slot itself. Each slot's side and color are those of its `side` and `color` keys, or
   slot number modulo 2 for the side and the slot number for the color. The names follow the side (item 5's rule for game
   types 1 and 2: `Player` for slot 0, `Arm` or `Core` for slot 1). The local player is the scenario's `local_player`, or the
   lowest named human slot, or 0, as item 6 says (slot 0 in every stored mission). With a count of 2, a slot of 2 or above is not set up (it keeps `Player <i> First` and
   `Player <i> Second`): type 0,
   inactive, `index` 10, `id` -1, so a mission unit of player 3 or above ends the load with `Player number <n> invalid for
   unit <name>` (`kit:docs/scenario-format.md`, 3.3, has a scenario name a slot for every owner its mission uses; no stored scenario
   names slot 2 or above). The mission's own file gives every unit and start value.

   **A slot set up twice.** A scenario's own set-up of slots 0 and 1 and this one are each a set-up of item 5, with no
   clearing between them, so the bytes after each text are those the first left. When both are of the same type and side
   nothing differs from one set-up. When slot 1 is set up as a human and then as a computer of side 1 (a scenario with
   `player1.controller human`, as `mission-kill-mobile` has), `name` of slot 1 holds `Core`, a terminator, `r`, a terminator
   and `1 First` with a terminator, and `fullName` holds `Core`, a terminator, `r`, a terminator and `1 Second` with a
   terminator: `Player` leaves a terminator at byte 6 of each field, and `Core` then overwrites the first five bytes
   (example 9b).

   **A mission the menus start** (4.7: `StartMatch` with game type 1, every slot of its record open, so no `side` or `color`
   key exists) is set up the same way, each of slots 0 and 1 once, from the cleared record and with no earlier set-up as an open slot, so
   their name fields are those of one set-up (example 9 for a computer of side 0; for a computer of side 1, `name` of slot 1
   holds `Core`, a terminator, then from the byte at offset 5 `r 1 First` and a terminator, and `fullName` the same with `r 1 Second`); the core takes the two slots' sides and colours from the campaign: slot 0 is the human
   and has the side the player chose, slot 1 is the computer and has the other side, and the colours are the slot numbers, 0
   for slot 0 and 1 for slot 1. The side the player chose is one of the two buttons of the new game screen, side 0 (Arm) or side 1 (Core), so the computer's side is 1 minus the human's. The `StartMatch` record carries the choice nowhere (every slot is open), so a core takes it from the campaign file: the key `campaignside` of the section `HEADER` of the file `campaign` names, as the position of that name in the game's side data, the name compared exactly, case included. The screen lists a campaign only when that key equals the chosen side's name or is `ALL`; a campaign whose file has no such key, or a name that is no side's, is never listed, so the menus start none: a core may refuse it or take side 0, and no stored run reaches either. The key and the choice agree for every campaign the menus can start that names a side, and in every stock campaign. A campaign marked `ALL` names no side: for a core that has no choice to read, the human has side 0 (Arm) and the computer side 1 (Core), Unrecorded (no stored run starts such a campaign; the game itself gives the human the side last chosen on the screen, which a core has no way to read; ozgb/btm#218). The colour is the slot number whichever side is chosen. The values are seen in the
   view's players (`ViewPlayer.side` and `color`, `kit:docs/view.md`), by the presentation's drawing of the interface and of the
   units' team colour, and in no hashed byte (the player info is a `heap` link, section 5 of the trace format): in the
   reference view of tick 1 of a mission of `Core Campaign - Core Contingency` started from the menus, `players[0]` has
   `side` 1 (Core), `color` 0, `type` 1 and `players[1]` has `side` 0 (Arm), `color` 1, `type` 2. A core that leaves both
   slots at side 0 and colour 0 shows the computer in the human's colour and the human on the wrong side.
9. **The mission status** of a campaign is the 25 bytes 0x55 and a terminating 0, whatever the game type.

The setup of a session that starts at the menus is the one the module's `StartMatch` record makes (4.7); its result equals a
scenario's, which `kit:docs/presentation-gate.md`, "The match the menus start", checks through the setup log.

### 4.3 The match load

The load runs outside any tick: the tick counter is 0, every event it publishes is delivered at once
(`kit:docs/schedule.md`, "The load"), and the sim events it records carry tick 0. The sequence is this. The module slots of the
steps are `kit:docs/schedule.md`, "The load", steps 1 to 27, called in that order; the core's own work between them is in
the table's rows marked *engine*.

| # | What runs | Notes |
| --- | --- | --- |
| 1 | The generator of `RandomInt` is seeded with `game_seed`, the load stream with `crt_seed` (`specs/engine-core.md`, 4.1); the tick counter is 0 | in a live session 4.11 |
| 2 | *engine:* the game type's settings are applied: for type 1, the mission's option flags; for types 2 and 3, `maxUnits` from the options and the options' mission flags (commander death, mapping, line of sight, line-of-sight type); for type 1, the mission's list of the unit types it allows removes the others from the unit definitions (`units.LoadUnitTypes` then keeps only the allowed ones); for type 3, the host slot is found and the host's map and settings used | the flags are `mapFlags` bits 0 to 2 and `commanderDeath` |
| 3 | *engine:* the sizes of the block and of the search are applied | `kit:docs/module-abi.md`, section 18 |
| 4 | The sim event queue and the radar arena are cleared; the load region opens at its mark | |
| 5 | Steps 1 to 5 of the schedule: `features.LoadFeatureFileList`, `units.InitUnitCategories`, `features.NopAfterFeatureEnum`, `weapons.AllocWeaponArray`, `weapons.LoadWeaponTypes` | |
| 6 | Step 6, `los_radar.LoadTntMap`, makes in its own order: the mission's parameters, the map file, the wind limits (`WIND_METEORS_LIMITS`), the cells, **`features.InitFeatureAnimPool`**, the feature types of the map's list, the features of the map, **`features.PlaceMissionFeatures`** (a map file of the newer version only), the tiles, the line-of-sight tables, the derived layers, **`features.StampFeatureMetal`** | the three bold slots are slots of features' own entry (`kit:interfaces/features.h` 5.2), which `LoadTntMap`'s calls reach (below) |
| 7 | Steps 7 to 13: `units.LoadUnitTypes`, `units.LoadDownloadMenus`, `units.AllocateUnitMemory`, `features.ResolveFeatureLinks`, `features.FreeFeatureFileList`, `units.GetMovementLimits`, `map.BuildAllPassMaps` | |
| 8 | *engine:* `WIND_METEORS_RESET` is published; step 14, `wind_meteors.UpdateWind`, runs on the load stream | |
| 9 | *engine:* the tick counter is 0, the owed-tick remainder 0 and, for type 3, both game speeds 10 | |
| 10 | Steps 15 to 17: `mission.GetGameType`, `wind_meteors.InitMeteors`, `los_radar.InitRadar` | |
| 11 | steps 18 to 21, the four `RegionSize` slots, run; the block has room for each region they ask for (economy, los_radar and players) | |
| 12 | Steps 22 to 25: the three `Init` slots and `players.InitPlayers`; the region of the search; step 26, `pathfinding.Init`; step 27, `weapons.InitExplosions` | |
| 13 | *engine:* the command tables are registered, each player's `unitsCreated` is 0 for slots 0 to 9, and the end-of-game state is cleared (`endGameVictory`, the end bits) | |
| 14 | *engine:* the start units (below) | |
| 15 | *engine:* `los_radar` recalculates visibility for the engine's publisher | |
| 16 | game type 1: the mission's units are created; the camera is centred on the start position | |
| 17 | `players.UpdatePlayersOnStream` on the load stream: the players phase once | `kit:docs/schedule.md`, "The load" |
| 18 | the load region is sealed | `kit:docs/module-abi.md`, section 18.4 |
| 19 | **`players.InitPlayerResources`**, the second call | below |
| 20 | `players.RebuildAIFeatureCells`: for each slot 0 to 9 whose `ai` is not 0, in slot order, `ai.RebuildFeatureCells` with the slot | |
| 21 | the sim events the load recorded are handed over | the line of tick 0 of `events.txt` |

**The start units** (row 14):

- *Game type 2 with fixed start positions.* For each slot in order that is active, of type 1, 2 or 3 and whose `index` is not
  10, the slot's commander is made at the start position whose number is the slot's (a start position the map lacks is
  the fatal error `Error: Could not find start position number <n> on the map!`).
- *Game type 2 with random start positions.* The slots as above are listed in slot order, *n* of them: the list *order* holds their slot
  numbers, which are also the numbers of the start positions. When *n* is above 2 the list is shuffled and no other draw is
  made first. When *n* is 2 or less one value *v* is drawn first from the load stream (a 15-bit draw, always made), and the
  list is shuffled only when `(v * 2) / 0x8000` is not 0, that is, *v* is 0x4000 or more. The shuffle is the one of `specs/engine-core.md`, section 5, "The random streams":
  for *d* from 1 to *n* - 1, one `shuffle` draw for the range *d* on the load stream and a swap of entry *d* with the entry
  it names (*n* - 1 draws; entry 1 always swaps with entry 0, and still draws). Then the commanders are made: the *k*th of the slots, in slot order, at the start position
  numbered *order*[*k*].
- *After the commanders of game type 2,* fixed or random, **`players.InitPlayerResources`** runs, the first call; it is called
  here for game type 2 only.
- *Game type 3.* For each active slot, in order, whose `type` is 1 or 2: two `RandomInt` draws are made (the generator, not
  a stream), `RandomInt(baseX - 160) + 80` for x and `RandomInt(baseY - 160) + 80` for z, both before the slot is
  tested for being a watching slot (which skips it); then the slot's start position, when the mission has
  one, replaces the draw; every slot of type 1 that is not skipped sets, in turn, the position the camera will take, so the last such slot gives
  it; the commander is made; the slot is marked
  started, and its two storage bonuses are the host slot's `energy * 100` and `metal * 100`, each at least 200. No
  shuffle is made. After the slots, the camera is put at the whole-number part of that position (the position without its 16 fractional bits) less half the view's width and height, or, when the
  local player's record is a watcher's, at half the view's width and height, with bits 0 and 1 of `mapFlags` cleared.
- *The commander of a start.* The slot's side and color are taken from the options, `started` is set, `energyStorageBonus`
  and `metalStorageBonus` are the options' energy and metal each at least 200, and `units.CreateUnit` makes the unit of the
  slot's side's commander type at the start position, as a built unit with full health. The camera is put on the unit when
  its owner is the local player.
- *Game type 1* has no start units of this kind: the mission's units are made at row 16, in the mission's order. Each is
  skipped when its type is unknown; its player number, less one, must name a slot that is active, of type 1, 2 or 3 and whose
  index is not 10, or the load ends with the fatal error `Player number <n> invalid for unit <name>`. For each unit made: its
  position is snapped to the unit type's footprint (`map.SnapWorldPosToFootprint`) and written back to the mission
  (`mission.SetMissionUnitPosition`); `units.CreateUnit` makes it as a built unit with full health; its flags are what `units.CreateUnit` gave it, with bit 15
  cleared and the mission's flag bits ORed in (the file's value with its low 7 bits cleared, shifted left by 8); its health is the type's maximum health times the mission's
  percentage, divided by 100; its heading is the mission's. After every unit is made, each unit that was made and has an initial mission text runs it, in the mission's order (below). When the mission lists no unit, `players.DeactivateConditions` is called with the mission's
  conditions.

**Initial missions** (row 16). One pair of numbers, the *carry*, starts at 0 and 0 for the whole pass. For a unit's text the
numbers *cx* and *cz* start at the carry, or at 0 and 0 when the quirk flag `units.initial-order-missing-field-zero`
(`kit:interfaces/quirks.h`) is on. The text is read item by item: blanks are skipped, an item runs to the next comma, and a comma
after it is skipped. The first letter of an item, case ignored, picks what it does; numbers are read as C's `scanf` reads
them (`%d` an integer, `%f` a float), and a number the item lacks keeps its default. A position is *cx* x 65536 for x, 0 for y
and *cz* x 65536 for z, each product truncated to an integer. Every order an item makes is `ORDERS_ADD`
(`kit:interfaces/orders.h`) for the unit, with `queue` 1, published from the units subsystem, and its `type`, `target`, position
and two `params` as the item says; the order types named below are `orders.MissionTypeFromName` of the name, and those
given by a number are `orders.GetOrderType` of that number as mode, the unit, the target and the position:

| Letter | Reads | Does |
| --- | --- | --- |
| `O` | the move state and the fire state (two integers, defaulting to the unit's current ones, bits 18 to 19 and 20 to 21 of its flags) | sets those two fields of the unit's flags to the low 2 bits of each; no order |
| `M` | *cx*, *cz* | order of mode 2 at the position; processed |
| `U` | *cx*, *cz* | order of mode 5 at the position; processed |
| `G` | a name: letters, digits, `_` and `.`, read after blanks, as every name of an item below except `Wa`'s | when `units.FindMissionUnit` finds a unit of that name among the mission's units, an order of mode 7 against it; processed |
| `P` | *cx*, *cz* and a number of seconds (default 0) | order of mode 9 at the position, `params[0]` the seconds times 30 truncated; processed and selectable |
| `A` | two numbers (when only one is read, *cx* is still overwritten by it and the item takes the name form) | when both are read, *cx*, *cz*: order of mode 3 at the position, processed and selectable. Otherwise a name is read, and when `units.FindUnitTypeId` finds a type of it, the order `ATTACKUTYPE` with `params[0]` the type's id, processed |
| `B` followed by `w` | a count (default 1) | order `BUILDWEAPON`, `params[1]` the count; not processed |
| `B` | a name (as `G`'s), a count (default 1), *cx*, *cz* | when the name is a unit type with id *id*: for a unit that moves, order `MOBILEBUILD` at the position with `params` (*id*, count); otherwise order `BUILDINGBUILD` with no position and the same `params`; processed |
| `Wa` | an optional name of letters, digits and `.` only (it stops at an underscore, so `foo_bar` looks up `foo`) | order `WAITFORATTACK` against the mission's unit of that name, or against the unit itself when none is named or found; processed. The name is read after blanks (spaces or tabs). The lookup is made only when at least one name character is read: a `Wa` followed by the end of the text, a comma, an underscore or any other character that is no letter, digit or `.` makes no lookup, and its target is the unit itself, even when a mission unit has an empty identifier or name (example 11). When a name is read, the lookup is that of `G` (`units.FindMissionUnit`): the name matches a mission unit's identifier or its name exactly (all of it, not a prefix) without regard to case; the units are taken in the mission's table order, comparing a unit's identifier and then its name, and a mission unit that has no unit in the table is skipped; the first match is the target. A name that is read and matches nothing targets the unit itself |
| `W` | seconds (default 0) and an integer (default 0) | order `WAIT`, `params` the seconds times 30 truncated and the integer; processed |
| `D` | nothing | order `SELFDESTRUCTFG`, `params` (1, 0); processed and selectable |
| `S` | nothing | order `MAKESELECTABLE`; processed and selectable |
| `I` | a name (as `G`'s) | when a mission unit of that name is found, `UNITS_ATTACH_TO_PIECE` published from the engine, the unit attached to it at piece -1 with 0 |

The second letter of `Bw` and of `Wa` is case-blind and follows the first directly. An item whose first letter is none of these does nothing. An order that names no position carries none (`hasPos` 0). *cx* and *cz* are read by `M`, `U`, `P`, `A` (position form) and `B`, each overwriting them; at the end of the text the carry becomes
their values. When any item was processed, bit 5 of the unit's flags is cleared, and, unless an item was selectable, an order
`MAKESELECTABLE` (`params` 0, 0) is published last.

**The load slots no module runs.** The slots of the `engine load` class of `kit:docs/replay-format.md` are the engine's, and the
core runs these inside the match load where the table puts them; the class's other slots (`players.SetupPlayerSlot`,
`players.NewConditions`, `players.RegisterConditions` and the `mission` loaders) run before the load, in the setup of 4.2 and the
mission's own loading, `players.LoadDefaultAIScript` is never called in a match (the AI profiles load inside `players.InitPlayers`), `units.UnitTypeSetAddTypeOrCategory` is
called by the AI's profile load and by console commands, `map.AllocateBuckets` is the first step of the derived layers inside the map load (row 6),
and `mission.AdvanceMission` is not called in a match. Three slots of features' own entry are not in that class: `LoadTntMap`
calls them at the places row 6 gives (they are imports of that load module), and the host answers each by running features' slot there,
the module's when features has one. What those three do, and `players.InitPlayerResources`, which the engine runs:

- `features.InitFeatureAnimPool(info)` makes the pool of 2048 feature animation spots and its pseudo-unit, as `specs/features.md`, the
  engine's slots, says, after the map's size is known and before the first feature type of the map's list loads.
- `features.PlaceMissionFeatures()` places the features the mission's file lists, as `specs/features.md`, section 4, D9,
  with no position or rotation and owner 10. It is called only for a map file of version 0x2000, and it calls
  `features.FindOrLoadFeatureType` itself for each feature type of the mission that is not loaded yet, in the mission's
  order.
- `features.StampFeatureMetal()` writes `Cell.metal` of the footprint of each indestructible feature that has metal, after
  the cells and the features are placed.
- `players.InitPlayerResources()` gives every slot 0 to 9 its resources, by the game type, when no saved game is pending
  (none is, in any scenario this spec judges). Game type 1: the slot's `metal` and `energy` are the mission's start values
  for the slot (`startMetal` and `startEnergy`, 0 for slots 2 to 9), and the slot's two storage bonuses are those values,
  each at least 200, with the `storage` bit set. Game type 2: `energy` and `metal` are the options' values of the slot,
  as floats, for all ten slots, whatever the controller (Q3). Game type 3: the host slot's `info` values times 100, for
  each slot. The call runs **twice** in a game type 2 load (after the commanders, and after the seal) and once in the
  others (after the seal); the second call restores what the players phase of row 17 changed (Q2).

**Data the load reads that no step names.**

- **The sight masks.** `Game.losTable` is the address of the frame table of the entry `vismask` of the animation file
  `anims\vismasks.gaf`, found through the files service like any data file (a frame table is load data, `kit:docs/module-abi.md`,
  section 7.1). The core sets it before the steps of the load, as it loads the game's other animation files at program start; los_radar's
  `GetGafFrame` calls read the masks from it. A file the core cannot find ends the run with a fatal error. An entry the file lacks is not
  an error of its own: the address stays 0 (`GetGafFrame` of a null table answers 0).
- **The unit table, made before the match.** `units.LoadUnitTypes` takes the table of unit types as input (`specs/units.md`, "Read":
  `Game.defs`, `Game.unitDefCount`); it is not a step of the load. The core makes it at every menu frame that finds it empty or out of date, so at the first menu frame, before any match (a
  scenario run goes through that frame too). `units.LoadUnitTypes` marks the table out of date when it ends, so a run that returns to the
  menus after a match (the `frontend-*` scenarios) makes it again at the next menu frame. It lists each directory with
  `files.FindFirst` and `files.FindNext` (state -1, recursive 1, `.` and `..` left out), keeps the order of the listing, and does not sort
  or filter the names (the load sorts the types by name afterwards, `specs/units.md`, "Filter, sort and number"):
  - `Weapons\*.tdf` is listed and each file is parsed that comes from an archive (the game always uses archives: a loose file is
    left out, `specs/weapons.md`, "Read"), in the order of the listing.
  - `units\*.FBI` is listed. `unitDefCount` is the number of files plus 1, and the table is that many 585-byte records, all zero.
    Record 0 has `unitname` `None` and `flags1` 0x00800000.
  - Record *i*, for the *i*-th file of the listing, from 1: `id` is *i*; `fbiChecksum` is the checksum of every byte of the file (four
    running bytes over the bytes *b*[0..*n*-1]: *A* the sum of *b*[k], *B* the xor of *b*[k], *C* the sum of *k* xor *b*[k], *D* the xor of
    *k* + *b*[k], each modulo 256, and the checksum is *D* \<\< 24 | *C* \<\< 16 | *B* \<\< 8 | *A*); then the record `UNITINFO` of the file
    (a TDF file, read as the files service reads it) gives `name` (the game first tries the key `name` with its language name in front, `english` when the settings
    name none, and falls back to `name`; no unit file has an `englishname` key, so the value of `name` is read), `unitname`, `side`, `ai_weight`, `ai_limit` and `objectname`, each cut to the field's size less one byte
    (32, 32, 30, 64, 64 and 32; an `objectname` the file lacks is `unitname`; the others default to the empty text), `energyCost` and
    `metalCost` (the integers `buildcostenergy` and `buildcostmetal`, default 0, as floats), `norestrict` and `wacky` (integers, default 0, in
    the record as `specs/units.md` says), and `weaponHashXor`; `maxThisUnit` is -1. A number is read as the leading decimal integer of its
    value (12.5 gives 12). The values of `energyCost` and `metalCost` matter only until `units.LoadUnitTypes`, which rewrites them from the
    same keys for every type. A file with no `UNITINFO` record is outside the contract (every unit file of the game directories judged has one).
  - `weaponHashXor` is the xor of five checksums, one for each of the values of the keys of the `UNITINFO` record that name the type's first, second and third weapon (the key
    `weapon` and the digit 1, 2 or 3), `explodeas` and `selfdestructas`: the checksum of the first record, in the weapon files in their order, whose name equals the value
    (case-blind); 0 for an empty or absent value or a record not found. A record's checksum is the checksum above over the bytes of the
    record's text that follow its opening `{`, up to but not including the last two bytes before its closing `}` (0 when the record's text is shorter),
    taken on the file with its comments blanked: before the file is parsed, every byte of a `//` comment up to the end of its line, and of a
    `/* */` comment, is a space (a file's own `fbiChecksum` is over the bytes as stored).
  - `flags1` has bit 0x00800000 set when the file's `Version` (a decimal number, default 0) has an integer part below 3, or equal to 3
    with the tenth digit (the integer part of the fraction times 10) at most 1; the bit is cleared when the file does not come from an
    archive, or when its `Copyright` text (default `Run to the Village!  Warn your brother!`), with the four bytes at offset 10 replaced by
    `0000`, is not `Copyright 0000 Humongous Entertainment. All rights reserved.`. No unit file of the game directories judged has a bit
    cleared; a core need not reproduce what 3.1c does with such a record (it drops it, with a message).
  - The checksum a `.OVR` file beside a unit file may replace is outside the contract: no judged game directory has one.

**The conditions a mission file lists** (`players.RegisterConditions`, the engine's slot that `specs/mission.md` calls with the
mission file's header record, `GlobalHeader`, as the file's current record; it runs for every map or mission the load reads,
whatever the game type, after the header's own keys and before the schema's). It fills the 140-byte conditions object that
`players.NewConditions` made (`specs/players.md`, section 3). Keys are matched ignoring case. An integer key is read as C's
`atoi` does (an absent key gives the default); a text key is **present** when the header has the key at all, even with an
empty value, and is then read into 256 bytes. Each condition is a new zeroed allocation of its class's size in sim memory
(`kit:layout.json`), appended to its list in the order of the table: the victory keys in the table's order, then the defeat keys.

| Key (type) | Class | Made when | Its fields |
| --- | --- | --- | --- |
| `KillEnemyCommander` (int) | `VictoryKillEnemyCommander` | the value is not 0 | none |
| `DestroyAllUnits` (int) | `VictoryDestroyAllUnits` | the value is not 0 | none |
| `KillAllMobileUnits` (int) | `VictoryKillAllMobileUnits` | the value is not 0 | none set |
| `BuildUnitType` (text) | `VictoryBuildUnitType` | the key is present | `name` is the whole text |
| `CaptureUnitType` (text) | `VictoryCaptureUnitType` | the key is present | `name` is the whole text |
| `KillAllOfType` (text) | `VictoryKillAllOfType` | the key is present | `name` is the whole text |
| `KillUnitType` (text `NAME,n`) | `VictoryKillUnitType` | the key is present | `name` is `NAME`, `numLeftToKill` is `n` |
| `MoveUnitToRadius` (text `NAME,x,z,r`) | `VictoryMoveUnitToRadius` | the key is present | `name` is `NAME`, empty when `NAME` is `ANYTYPE` in any case; `pos.x` is `x`, `pos.z` is `z`, `pos.y` is 0x12345678; `radius` is `r` shifted left by 16 |
| `UnitTypePassesX` (text `NAME,n`) | `VictoryUnitTypePassesX` | the key is present | `name` as for the radius; `x` is `n` shifted right by 4, arithmetically |
| `UnitTypePassesZ` (text `NAME,n`) | `VictoryUnitTypePassesZ` | the key is present | `name` as for the radius; `z` is `n` shifted right by 4 |
| `VictoryTimerRunsOut` (int) | `VictoryTimerRunsOut` | the value is above 0 | `endTick` is the value times 30 |
| `CommanderKilled` (int) | `DefeatCommanderKilled` | the value is not 0 | none |
| `AllUnitsKilled` (int) | `DefeatAllUnitsKilled` | the value is not 0 | none |
| `AllUnitsKilledOfType` (text) | `DefeatAllUnitsKilledOfType` | the key is present | `name` is the whole text |
| `UnitTypeKilled` (text `NAME,n`) | `DefeatUnitTypeKilled` | the key is present | `name` is `NAME`, `numLeftToKill` is `n` |
| `DeathTimerRunsOut` (int) | `DefeatDeathTimerRunsOut` | the value is above 0 | `endTick` is the value times 30 |
| `AnyUnitPassesX` (int, default -1) | `DefeatAnyUnitPassesX` | the value is 0 or more | `x` is the value shifted right by 4 |
| `AnyUnitPassesZ` (int, default -1) | `DefeatAnyUnitPassesZ` | the value is 0 or more | `z` is the value shifted right by 4 |

A field that the table does not name stays 0 (`numUnits`, `id`, `count`), and the conditions object's `active` stays 1. In a
`NAME,n` text, `NAME` is the leading run of the letters `a` to `z` and `A` to `Z`, a comma follows at once, and each integer is
read as C's `%i` does, after any blanks that precede it (the stored texts have a blank after each comma, as in `ANYTYPE, 992, 656, 64`):
decimal, `0x` hex, or octal by a leading 0, with a sign; a text that does not fit this, and a name of more than 31 characters (the
`name` field holds 32 bytes), are outside the contract (no stored mission has one). A text key whose
whole text is the name (`BuildUnitType`, `CaptureUnitType`, `KillAllOfType`, `AllUnitsKilledOfType`) gives the name with no
`ANYTYPE` rule. The first word of a condition is the class word table's entry of its class, and for a class that has a second
entry (`base`) that entry's word is at byte 12 (`specs/players.md`, section 3); `satisfied` and `celebrated` are 0. When the
victory list is still empty after the keys, one `VictoryDestroyAllUnits` is appended, and when the defeat list is still empty,
one `DefeatAllUnitsKilled` (sizes and class words as in `specs/players.md`, section 4, "Read"), so a skirmish map's lists hold
that pair too.

**State at the end of the load.** Besides the records of 4.2 and what the steps left, tick 1's row hashes:

- `numPlayers` and `localPlayer` and `playerIndex` of 4.2; `netGameFlags` of 0x000C (bits 2 and 3) for game types 1 and 2, whether the match is made by a scenario or started by the
  module's menus (the five `frontend-*` scenarios, of game types 1 and 2), and of 0x0004 (bit 2) for a game type 3 made by a
  scenario (`kit:docs/scenario-format.md`, "What the menus leave in `Game.netGameFlags`"). Bit 3 marks a game that is not a network game: a scenario's setup sets it for types 1 and 2 only, and the menus'
  Single Player choice sets it for the matches they start. Bit 2 is the game in progress: a scenario's setup puts the front end
  into the state of a skirmish being loaded, and that state sets bit 2 exactly as the Start click of the menus does, before the
  load runs.
  Nothing clears a bit during the load or a tick, except the removal of 4.8; bit 0 and bit 1 stay 0;
- `fogGrid` is not 0: the load of the map's tiles (the `LoadTntMap` of features' own entry, at row 6's place) makes the fog
  grid's record outside sim memory, with no import, and clears bit 3 of `mapFlags`; the trace hashes the field only as set
  or not set, and no judged state reads the record behind it;
- the trace's record of a **movement class** *c* is made of two tables: its first 16 bytes are the entry *c* of the movement
  class table (`units.md`; the name stays a pointer, hashed as one) and its last 16 are the width, height, cells and last-tick words
  of the pass map *c* (`map.md`); the pass map's limit bytes and its `defined` word are not in it (`kit:docs/trace-format.md`, "The class record" and "The
  class reference": a core that keeps the two tables apart as `kit:layout.json` has them builds the record from the two entries of one index and uses
  the stride of 16). A unit definition's
  `movementclass` is the block offset of the first table's entry that its `movementclass` text names, 0 when there is none, so
  the class index a trace resolves is that entry's distance from the table's start divided by 16;
- `mapFlags` bits 0 to 2 from the setting, `commanderDeath`, `endGameFlags` 0 (its debug bits 0 and 1 are masked);
- `displayTimer` of every player slot of type other than 0 is the tick counter when its record was set up, that is 0
  (4.4, Q1);
- each active slot of type other than 0 has `explored` of `(w/2 * h/2 + 7) & ~7` bytes for a map of *w* by *h* cells, its
  `econ` link, and its squads and per-player indexes (`players.InitPlayers`).

### 4.4 The pass and the tick

A **pass** is one iteration of the loop: it runs some ticks, then, with a module, draws one frame (4.6). In a test-mode run
every pass runs `steps_per_frame` ticks (1 to 8, default 1), whatever the game speed, and no clock is read. The pass
runs its ticks only while the paused request is 0 and no dialog that stops ticks is open (a pass that does not still draws
its frame); a run without `input` lines never has either (4.9).

At the start of a pass the events raised since the last drain, outside any tick, are drained once; they carry the tick
counter as it stands. Then for each tick of the pass:

1. the tick counter is incremented;
2. **before the step** (the settings and the scripted commands): when the match is over, the run fails (4.13);
   for game type 3 every player slot 0 to 9, named or not, has `progress` set to 100, before every tick; at tick 1 the
   storage and sharing keys are applied, slot 0 to 9 in order, each key that is present (`metal_storage` sets
   `metalCapacity` as a float, `energy_storage` `energyCapacity`; `share_metal` sets the slot's metal share bit and
   `shareMetal` to the value as a float, `share_energy` likewise, `share_mapping` the mapping bit), and with
   `debug_keys 1` bit 1 of `uiOptionFlags` is set (the bit is masked from the hash); the quirk flags' check
   (`specs/engine-core-transition.md`); then the scripted lines whose tick is this tick, as `specs/engine-core.md`, 4.3,
   says: all `spawn` lines, then all `order` lines, then all `console` lines, then the `input` lines with no frame part,
   each in file order, each delivered to the end of its effects before the tick's logic;
3. the logic of the tick (`specs/engine-core.md`, 4.2, step 4; the phases, their order and the deliveries between them are
   `kit:docs/schedule.md`, "The tick" and "Routes"). The sim events are handed to the presentation's handlers at the places
   the schedule gives. The inboxes are delivered as the schedule states, one order stated once: every phase ends with a
   delivery of every inbox (phase 0, when it runs, after the packets it applies); before the pass of phases 2 and 3 the
   inbox of weapons alone is delivered, and before that of phases 6 and 7 the inbox of wind_meteors alone; no other inbox
   is delivered there. A delivery hands the subscriber the event its route's row builds (`subscriber_kind` and `mapping` of
   `kit:data/routes.csv`, with the rules `kit:docs/schedule.md`, "Routes", names), or the effect itself on a row that says
   `as published`; an effect with two rows to one subscriber is delivered twice, each time as its row's event;
4. **the engine's write.** In the tail, after the particles and the players' blink step and before the delivery of the
   los_radar inbox that precedes `los_radar.ExpireEyeballs`, whether or not a presentation module is present, the core adds 30 to the `displayTimer` of the viewed player's record (`playerIndex`) when that field, as a signed 32-bit
   value, is less than the tick counter. At most one add is made in a tick (Q1);
5. the tick's end: the tail's last step delivers every inbox, after `economy.UpdateResourceSharing` and the sending of the
   queued packets, and no inbox holds an effect when it returns (the reference stops with an error if one does). The tail's delivery of the
   economy inbox, `economy.UpdateResourceSharing`, the delivery of every inbox that follows it and the sending of the packets run
   only when the game exchanges packets (network play) or in a test-mode run of a scenario with a remote slot
   (`kit:docs/scenario-format.md`, 3.4); an effect `economy.UpdateResourceSharing` publishes to players is delivered before the packets go.
   Then the sim events of the tick are drained;
6. **after the step:** the tick's `tick` row is written and, when the core fills the view, the `view` row; the roundtrip, the
   hidden-state checks and the seal check of `kit:docs/module-abi.md`, sections 12 and 18.5, run; the UI log's records of the
   tick are written (4.10); then the end test of 4.5.

After the last tick of the pass one oldest chat message of the heads-up display may expire; it is presentation state and
not judged. Everything the tick does with the module's views, the camera and the selection is the presentation's.

The scripted commands run before **every** tick of a pass, not the first one only: with `steps_per_frame` 4 a `console` line
of tick 3 runs when tick 3 starts, between the second and the fourth tick of the pass. The frame is drawn once, after the
pass.

**What the engine answers of the economy's world view.** Two fields of what `econworld.PlayerInfo` and `econworld.UnitInfo` give are
the engine's own reading of its records: `human` is 1 exactly when the slot's `info.kind` is 1 (4.2, item 5), and a unit's `moving`
is 1 exactly when bits 2 and 3 of its `flags` (its move rate, `specs/movement.md`) are not both 0, which is the state the last
move-rate step left, not a speed read at that moment.

The `net` phase is never run in test mode (`kit:docs/trace-format.md`, section 2), and no network packet is made.

### 4.5 The end of a run

In a test-mode run the end test runs after each tick (4.4, step 6), including a tick in the middle of a pass (a live session
tests after the whole pass, 4.11):

- the match is **over** when bit 2 of `endGameFlags` is set (read unmasked) or `endGameVictory` is not 0;
- a run with the tick counter below `ticks` and the match not over goes on;
- with the match over and an `after_end` line, whatever the counter, the run does not end: the match-over flag is set, the frame this pass draws
  is the match's last (4.6, `matchEvent` `PRESENTATION_MATCH_ENDED`), and the run goes on drawing frames with no tick
  (4.8); this is tested before the two endings below. It ends, status 0, when the number of frames drawn since the match ended reaches `after_end`; the frame of the ending
  tick is the first of that count. The message is `testmode: game over at tick <n>, <m> frames after it`.
- otherwise, with the counter equal to `ticks` the run ends with status 0, and the message `testmode: reached tick <ticks>`,
  the match over or not;
- otherwise, with the match over and the counter below `ticks`, the run ends with status 0, and the message
  `testmode: game over at tick <n>`.

A session whose module's `Frame` returns 1 (`ui-dialogs`, after the player confirmed leaving) ends without a message and with
status 0: the core runs the removal of 4.8, step 2, at once with the tick counter at the last tick played (its events are
`outside` under that tick, its sounds stamped with it: `61 outside 26` in the digest of `ui-dialogs`), the frame completes, and
the last row of `trace.txt` and the `end` line of `commands.txt` are that last tick; the commands the module sent in the frame are
stamped one tick later. The module's leave command by itself (`ui-watch-prompt`, where the module returns 0) only sets bit 2 of
`endGameFlags`, so the match ends by the ordinary end test above, `testmode: game over at tick <n>`, with no removal and no frame
for that pass.

In a test-mode run a tick that runs when the match-over flag is set fails the run (`testmode: a tick ran after the match ended at tick <n>`,
exit 2); a live session runs every tick of its pass and ends the match after it. `after_end` needs `steps_per_frame` 1.

A run that ends this way draws **no frame for the pass it ends in**. The last frame of a run that ends at tick `ticks` is
the pass before the last: with `steps_per_frame` 1 and `ticks` 600 the last frame has tick 599, and with `steps_per_frame` 3
and `ticks` 120 the last frame has tick 117 (7, examples 3 and 4). The same holds for a run that ends at the match's last
tick without `after_end`. The trace holds that last tick's rows and its events: the tick is played and hashed in full
(`specs/engine-core.md`, 4.2), and no shutdown of the match is made, so the trace and the events end at the ending tick.

The UI log still holds the records of the ending tick. The interface's records are the module's own calls (`Scroll`, `View`, `Select`),
and a frame makes those calls for each tick the pass spans, naming that tick (the camera and the draws of a tick are the module's and run
inside its `Frame` call), so the ending tick's `scroll` and `view` records (stored: `30 scroll 317 17` of `console-iwin`,
`600 view 46533` of `ai-react`) can be made only by a `Frame` call for the pass that holds that tick. The core makes that call, as for any
pass, and writes of what it makes only the UI records: no frame line, no display, sound or commands record. Of the UI records the `scroll`
and `view` records for the ticks of the pass, up to the ending tick, and the `select` stamped with the ending tick are written (4.10);
any other record the call would make (`group`, `groupsel`, `speed`, the delivery of scripted input queued for a later frame) is
Unrecorded (7).

The 300-frame guard: after each drawn frame, with *a* the frames drawn since the tick counter last changed (for a session that starts at the menus the
frames before the load count for tick 0; a scenario that starts in a match counts none) and *l* the largest frame number among the scenario's `input <tick>.<frame>` lines of the current tick (0
when there are none), the run fails with status 2 (`testmode: no tick ran for 300 frames after tick <t>`) when *a* is above
*l* + 300. It is not applied once the match is over, and a frame at a tick above `ticks` is not counted. The check is made
at the end of the frame, after that frame's own scripted input is queued.

### 4.6 The frame

#### The load record

`PresentationLoad` is built before the first frame from the setup: `viewSeed` and `crtSeed` are the scenario's `view_seed`
and `crt_seed`; `width` 640 and `height` 480; `fromSave`, `cameraX` and `cameraZ` 0 (no saved game is played);
`map` is the scenario's `map` as the scenario spells it (256 bytes, empty for a session at the menus); for `game_type 1`
that is the mission's name in the campaign (`1: Arm Arrives on Hydross` in `mission-cc-skeeters`), not its file's, and the record has no
field for the campaign, so the core passes the name as it is and the presentation module finds the mission's file itself
(`specs/presentation-battle.md`, 4.B.2; the stored recordings' load records hold the name);
`interfaceType` is the setting, 0 by default; `pageBitCount` 0; `debugKeys` 1 when the scenario has `debug_keys 1` and
otherwise the setting (0 in every stored run); `difficulty` is the setup's, and `side` is the position, in the game's side data,
of the side of the viewed player's slot (its `side` key, else the slot's number modulo 2; for game type 1 the side the
mission's file gives). The module's `Load` returns 0, or the run ends with `Load returned <n>`. The three values of a
session that starts in a match are known only after the setup, so the setup (and for game type 1 the mission file) is read
before frame 1, and the load itself (4.3) runs after frame 1.

#### The frames before the first pass

The frames before tick 1 are the same in a session that starts in a match and in one the menus start, counted from the
frame in which the load is started:

| frame | tick | steps | view | `matchEvent` | events |
| --- | --- | --- | --- | --- | --- |
| *F* | 0 | 0 | none | NONE | none (the match's start: frame 1; the menus: the frame of the `StartMatch` call) |
| *F* + 1 | 0 | 0 | none | NONE | the load's events (tick 0), and its radar snapshots |
| *F* + 2 | 0 | 0 | none | NONE | none |
| *F* + 3 | the first pass's last tick | `steps_per_frame` | the whole view | LOADED | the events of the pass's ticks |

Frames after *F* + 3 carry the ticks of one pass each: `tick` is the counter after the pass, `steps` the ticks the pass ran
(at most 5 live), the view a delta or the same, and `matchEvent` NONE. The load runs between frame *F* and frame *F* + 1, and
completes before frame *F* + 1 (`kit:docs/ui-log.md`, "The view stream"). A frame **between** passes (a pass that ran no tick:
paused, or a menu) has `steps` 0, the previous frame's view (mode "same") and no events: the events raised outside a tick come with the first
frame drawn after the next tick, ahead of that tick's events, except the load's frame and the first frame after the match's
end.
`matchEvent` LOADED is on the first frame that has a view, for either kind of match. The first view frame's `tick` is
`steps_per_frame`, not 1, when `steps_per_frame` is above 1.

#### What a frame holds

Assembled after the pass, in this order of work: the frame's number is counted; the frame's inputs are written to the UI
log (4.10); the view is filled; the module's `Frame` is called, and every call it makes is recorded against this frame; the
display, sound and UI records are closed; scripted inputs queued for the frame are delivered (below). `Frame` returning 1
ends the run after that frame; no further frame is drawn and no tick runs.

- **`frame`** counts from 1. **`tick`** is the tick counter after the pass. **`steps`** is the ticks of the pass.
- **`view`** is the view of the end of the pass's last tick (`kit:docs/view.md`), whole on the first view frame, then as
  `kit:docs/presentation-recordings.md`, "The view", says. The view is also filled at the end of each earlier tick of the
  pass, for the `view` row of the trace; only the last is the frame's. Its `gameSpeed` and `effectiveGameSpeed` are the
  game's two speeds at that moment, and the messages in it are those of the pass's last tick: the events raised outside a tick since the previous tick's end
  come first when the pass is one tick, and are in the first tick's view, not the frame's, when it is more.
- **`events`.** Every sim event recorded since the last frame, in order: first the events raised outside any tick (the
  interface handling the previous frame's input), carrying the tick counter at their raising, then each tick's in tick
  order. The load's carry tick 0 and are in frame *F* + 1. The radar kinds (34 and 35) are delivered in `radar`, and an
  entry of `events` of that kind names the radar entry by its index among the frame's radar entries, its other arguments 0.
  A kind that is not a *message kind* always reaches the module. The message kinds are 1, 2, 12, 13, 14, 21, 22, 23, 25, 26, 30,
  31 and 33. A message-kind event reaches the module only when it is addressed to the viewer, **judged at the end of
  the tick whose frame carries it** (an event raised outside a tick is judged at the end of the next tick):

  | Kind | Reaches the module when |
  | --- | --- |
  | 30, 31 | bit *v* of argument 4 is set, *v* the viewed player (below 32) |
  | 1 | argument 0 is a unit index below the unit count, the unit has a type, is alive at the end of the tick, and belongs to the viewed player |
  | 23 | argument 0 is the viewed player |
  | 12 | argument 1 or 2 is the controller |
  | 25, 26 | argument 0 is the controller |
  | 2, 13, 14, 21, 22, 33 | always |

  An event of the load is judged when it is raised, with the same table. The removal's events (4.8) use the same
  table except for kind 1, which reaches the module when its unit's owner is the viewed player, whether or not the unit is
  alive. An event of more than six arguments is two records, the second with bit 15 of `flags`.
- **`radar`.** The snapshots of the radar events, in the order of those events. A mapped snapshot (kind 35) is 12 bytes and one
  byte for each cell of half the map's width by half its height (`kit:docs/sim-events.md`, `SIM_EVENT_RADAR_MAPPED`). It is made
  at the load, and again, while the map-changed flag is set, in the viewed player's update of the players phase (every 30
  ticks) and after each sight recalculation.
- **`poses`.** At the end of each tick every unit slot whose type is not 0 and that has a pose state is compared with the
  baseline of the previous scan: a pose is listed for (tick, slot) when `bank`, `heading` or `pitch` (signed 16 bits)
  differs, or the unit's kept picture is no longer kept; a unit that had no baseline, or whose unit id changed, compares
  with 0, 0, 0 and not kept; a slot with no pose state clears its baseline. The list is in tick order, then slot order.
  The baseline moves also when a frame is drawn, because drawing a model poses it at the unit's turn when the two differ by 8
  or more about an axis (`kit:docs/presentation-recordings.md`, "The poses"): after the frame, every unit is scanned once more
  with the result not listed, so the baseline is the pose the last tick **or the last draw** left. A live session also lists the poses that
  leave a kept picture out of date (4.11, "Kept pictures").
- **`inputs`.** The events queued since the last frame, in queue order: those that a `input <tick>.<frame>` line queued at
  the end of the numbered frame; the two host events (kinds 9 and 10, `kit:docs/presentation-interface.md`, "Frame"), which reach the
  module in the frame that follows the tick whose console line changed the interface type or bit 0x2 of `uiOptionFlags`; the three music commands (kinds 13 to 15, since 1.20: `musicmode <n>`, `cdplay <n>` and `cdstop`, with `a` the line's value as `atoi` reads it, unchecked, and `b` 0), in the first frame drawn after the tick of the console line, as the two host events are (the kit's other wordings are "the frame of the line", `kit:docs/commands.md`, section 4, and `kit:docs/scenario-format.md`, and "delivered as kind 9 is", `kit:docs/presentation-recordings.md`; no stored frame has `steps` 0 there), the commands of one frame in the order of their lines (`kit:docs/commands.md`, section 4; frame 825 of `frontend-console-music` holds `musicmode 2` and then `cdstop`); and,
  in a live session, the player's. A scripted `input <tick>` line (no
  frame part) is queued at the start of its tick, after that tick's `console` lines, and reaches the module in the frame
  after the pass that contains the tick. An `input <tick>.<frame>` line addresses the *frame*-th frame drawn after the step of
  tick *tick* (frame 1 is the first frame drawn after that tick's pass, or, for tick 0, the first of the run), and the event is
  queued at the end of that frame, after its flip, so the module sees it in the next frame. For the menus' frames, `input
  0.<frame>` addresses the frame of that number counted from the start of the run. Several lines of one frame are queued in file
  order. At most 256 inputs, and the whole frame record at most 327680 bytes (`kit:docs/presentation-interface.md`).
- **`matchEvent`:** NONE, LOADED on the first frame with a view, ENDED on the frame whose tick ended the match (a run with
  `after_end` only).

**The frame clock.** The module's timers read 33 milliseconds for each frame drawn since the module started, so at frame
*f* they read 33 x (*f* - 1) ms (`kit:docs/display-log.md`, "Three timers"); the module has no other clock, and the frame number
and `frameTime` (4.11, "Scrolling") are the only time the frame call gives it. The timers that count thirtieths of a second read `floor(33 x (*f* - 1) x 30 / 1000)`
in unsigned 32-bit arithmetic, in a match and in the menus, and after the match is over; the frame-rate counter is the module's,
from the same frame number. The pointer starts
at 320 240 and the host's own pointer events never reach the module.

A `frames` line of the scenario names ticks at which the frame is also dumped (`kit:docs/frame-dump.md`; `displaylist.txt` of
`kit:docs/display-log.md` is not read by the core gate, and a core need not write it); a tick that is
not the last of a pass is an error. A core that does not draw leaves the dump out.

### 4.7 The frontend: a session that starts at the menus

A scenario with `frontend 1` builds no match from its keys; the module's menus set it up. For the run:

- The core calls `Load` with `map` empty and `difficulty`, `side`, `fromSave` and `pageBitCount` 0, then draws frames, each
  with `tick` 0, `steps` 0, no view, no events and no match event, with `inputs` as 4.6 says, until the module calls
  `StartMatch`. The core skips the intro movie, the DirectX warning, the missing-sound-driver box and the CD player box
  (`kit:docs/scenario-format.md`, 3.5). The skirmish menu starts from the settings the module keeps and from the registry-like
  defaults of `specs/presentation-frontend.md`; none belongs to the core.
- Frame 1 to 3 hold nothing of a match. A scripted `input 0.<frame>` line the run never delivers is an error (`names a
  frame that the game did not draw, the run ended first`), and a line still undelivered when tick 1 starts is an error
  (`names a frame after a tick that the game did not reach, the game ran tick 1 first`).
- **`StartMatch(match)`** returns 0 when the core accepts the match and 1 when it refuses it; a refusal changes nothing.
  The core refuses while a match is loaded or a start is pending, and for: a null `map`; a `map` or a `campaign` that
  has a byte below 0x20 or equal to 0x7f; a `playerSlots` outside 0 to 10 (`limit` is 10 for game type 1; `kit:interfaces/presentation.h` says 2 to 10, the scenario key's
  range: a count of 0 or 1 is accepted by this check but never equals a scenario's setup); a non-open
  slot whose `side` has such a byte or is not a side of the game (compared with case ignored; a null `side` means the
  default); a map or a mission (and, for game type 1, a campaign) the data lacks; and, for a game type other than 1, a map
  with fewer start positions than the match has non-open slots. A record the module fills with a pointer outside its memory
  ends the run. The gate's host also compares the setup log it writes with the scenario's and answers 0 only when they are
  equal, so a stored `frontend 1` scenario is accepted by exactly the call it stores.
- **The setup log.** When the load starts, the core writes `setup.txt` from the record, before any load work, one line a key,
  in the order of `kit:docs/scenario-format.md`, 3.6:
  - the first line `# bt-setup 1`, then `game_type` when it is not 2, `campaign <name>` for game type 1 with a campaign name,
    and `map <name>` always (for game type 1 the settings' map name, not the mission's); `difficulty` when it is not 1;
  - for a game type other than 1: `commander_death`, `mapping`, `line_of_sight` and `los_type` when each is not 1, and
    `start_positions random` when the starts are random (`fixed` is never written); `player_slots` when the record's count is not
    the highest non-open slot plus one (the highest is taken as 0 when every slot is open, so the count written for is 1);
  - for every game type, `local_player` when it is not the first human slot (0 when there is none);
  - for each slot that is not open, in order: `player<i>.controller human` or `ai` always (a record's computer is `ai`);
    `player<i>.side <name>` when the slot's side is not the default (its number modulo 2 when that is below the number of
    sides, else 0), the name being the game's own spelling of the side; `player<i>.team` when it is not 5;
    `player<i>.color` when it is not *i*; and, for a game type other than 1, `player<i>.metal` and `player<i>.energy` when they
    are not 1000. An open slot writes nothing, inside the count too.
  - Game type 1 writes no `player_slots` and no `metal` or `energy`; a campaign's slots are open in the record, so it has no slot
    keys, and a non-open slot of a game type 1 record would get its `controller`, `side`, `team` and `color` keys by the rules
    above.
- **What the record becomes.** The 4.2 setup is made from the record: the interface's controller codes are open 0, AI 1, human
  2, and the game record's are open 0, human 1, computer 2, so a record's AI slot becomes a computer. The slot's default
  side is its number modulo 2. The local player is the record's `localPlayer`, or the lowest human slot, or 0.
- **After the call** the core runs the load as 4.3 says **right after the `Frame` call that made the call returns**, so the
  frames are those of 4.6's table with *F* the frame of the call. For game type 2 the module calls in the frame of the click
  on Start. For game type 1 the module calls in the frame after the click's: the click's frame is the briefing's
  release, and the next frame, which holds the layer's close, is the call's. The load follows the call, so the load's events
  come one frame later than a skirmish's, in frame 161 of `frontend-endmission` (`specs/presentation-frontend.md`,
  4.A.6.2).
- **Game type 3** after `StartMatch`: Unrecorded (7); its `netGameFlags` is Unrecorded as well.
- The two draws from the view stream that the music change makes when a match finishes loading are the module's, counted
  at the tick-2 `view` record; the core does nothing for them.
- A test-mode run cannot play a second match: any tick after the match's end exits 2 (4.5).

### 4.8 The end of a match

When the end test finds the match over (4.5) and the core has the module (`after_end`) or is a live session:

1. The ending tick's frame is drawn first: `matchEvent` ENDED, its view and its events (the tick's), and `tick` the ending
   tick. The match-over flag is set before this frame is drawn.
2. After it the core removes the match, for game types 1 and 2 at once, and for game type 3 after the view state is sent and
   one more pass: the game-in-progress bit of `netGameFlags` is cleared; **the end-of-game statistics are collected** (the
   players' kills, losses, units created, metal and energy produced and wasted, the won or lost state, and for a
   campaign the mission's status W or L), **then every live unit is killed with kill kind 8**, in unit-table order from
   the first slot upward, each raising the events of such a kill: `SIM_EVENT_REMOVE_UNIT_SPEECH` with the unit's id first; the explosion events of a
   unit that was already dying or had no health; when the kill takes its player's unit count to 0, in game type 2
   `SIM_EVENT_FORCES_DESTROYED` with the player's index, in game type 3 `SIM_EVENT_PLAYER_LEFT` with the player's id, and none in
   game type 1; and, when the unit is its side's commander, `commander_death` is not 0 and its player is active and of type 1 or
   2, `SIM_EVENT_POP_TO_GAME_LAYOUT` with argument 1 and then the damage a commander's removal does to its player's other
   units (`kit:docs/sim-events.md`); then **the sim events are drained once**; then the match is
   dropped. Nothing after the drain is traced or hashed.
3. The removal's events have the tick of the ending tick and the phase `outside`: in the digest of `events.txt` they are in
   the ending tick's `tick` line, so a run with `after_end` has a longer line for that tick than one without (the stored
   digest of `frontend-endgame` ends `30 outside 3` and `30 tick 12`). They are delivered in the first frame after the
   ENDED frame: `steps` 0, no view, tick the ending tick, `matchEvent` NONE.
4. The frames that follow have `view` none, `steps` 0, `tick` the ending tick, no radar and no poses, until `after_end`
   frames have been drawn since the ending tick's frame (the frame of the ending tick counting as the first). The module
   draws the fade, the statistics and the menus; its inputs are `input <ending tick>.<frame>` lines. The module's timers keep
   counting 33 ms each frame. `Load` is not called again and the module is not shut down.
5. The trace has no row after the ending tick, and nothing is hashed after it.

**A match between people.** The players module ends a match for the local player alone, and in a match that several machines
compute no player is local while a tick runs. The core therefore finds the end itself, after each tick and from state that every
machine shares, so that all of them end the match at the same tick:

- A player that plays is *out* when its `unitCount` is 0 and its `unitsCreated` is not. The match is *decided* when some player
  that plays has a `unitsCreated` other than 0 and every two players that play and are not out are allied, each to the other.
- A decided match does not end at once. It ends by the countdown of `specs/players.md` ("Advance the countdown"), which the core
  counts once for all the players: at tick 1 and at every tick divisible by 30, the ticks at which `UpdatePlayerBody` checks a
  player whose clock started at 0. At such a tick a decided match advances the countdown, and a match that is not decided leaves
  it as it is. So a match decided at tick 900 ends at tick 1050, and one decided at tick 901 at tick 1080. The ticks between
  are played in full, with the players' commands.
- A match that is decided at the scenario's last tick (`ticks`) ends at that tick, whatever is left of the countdown.
- The match ends with the standing of its last tick: a player that plays and is not out has won, any other has lost. A player
  who leaves loses every unit, so one who leaves before the end has not won.
- When the host leaves, or the connection to it is lost, while the match is decided, the match ends at the last tick played, with
  that result. A session that breaks off for any other reason gives no result, and neither does a desync.

A live session returns to the menus and may start another match: `StartMatch` is accepted again, and the next load drops the
state block and reopens the load region at its mark (`kit:docs/module-abi.md`, 18.4), reseeds the generator of `RandomInt` and
the load stream (4.11) and sets the tick counter, the pass streak and the owed-tick remainder to 0. The main stream is never
reseeded. The end-of-mission screens of a campaign read the next mission's file for their text and the module owns the
campaign's progress; the core publishes nothing for them in a run.

### 4.9 The module's requests

The requests are taken when the module makes them, inside `Frame`, outside any tick.

- **`Pause(paused)`** sets the paused request (the module sends 1 when the pause key paused or a dialog that stops ticks
  opened, and 0 when neither holds, as `specs/presentation-battle.md`, 4.A.8, says). While it is 1 no tick runs, in a test-mode run as in a
  live one: a frame is still drawn every pass, with `tick` unchanged, `steps` 0, the previous view and no events. It takes effect in the pass after the call (7, example 10). The module makes the call in the frame after the one that lists the
  key when a tick ran in the listing frame, and in the listing frame itself when no tick ran in it (`specs/presentation-battle.md`,
  4.A.8), so a pause lags the key by one frame and an unpause does not. Scripted lines of the next tick wait for it; an `input <tick>.<frame>` line is
  queued at the end of the numbered frame whatever the state. The request is not a command and no record of `ui.txt` or
  `commands.txt` is made. Only the module unpauses, with `Pause(0)`; a scenario that pauses and never unpauses meets the
  300-frame guard (4.5).
- **`Speed(speed)`** clamps `speed` to 1 to 20 and sets both game speeds to it; it prints no chat line (the module does). The
  `speed` record of `ui.txt` carries the speed after that clamp (a request of 21 is logged as 20, one of 0 as 1; the module asks only 1 to 20 in every stored run, and a gate fixture of the kit judges the clamp). Both speeds
  are 10 until a request changes them. The view's
  `gameSpeed` and `effectiveGameSpeed` hold it from the next frame that runs a tick. In a test-mode run it does not change
  the ticks of a pass.
- **`RestoreSpeed(speed)`** sets both game speeds to `speed`: no record, no chat line, nothing told to another machine.
- **`Console(line)`** runs a chat line that starts with `+` as a console line (`kit:docs/commands.md`, section 3): at most 79
  characters and 20 words, the classes by game type, the `now` cheat. A line that does not start with `+` is not sent. The
  events it makes are the interface's and are logged as `kit:docs/commands.md`, section 2, says.
  The line's cursor is the pointer's ground point of the frame that makes the call (`specs/presentation-battle.md`, 4.E.8, "The ground under the pointer"): the pointer is
  the position of the frame's mouse event `E` (4.E.6 and 4.E.8, the events delivered by 4.11; `0 0` before any mouse input, and in a run that started in the menus the
  menu cursor's position, as 4.E.8 says), (a frame whose input holds only a key reads the current mouse event, which stays, so the pointer is then the last mouse position), and the scroll is the one the module's `Scroll` calls last set in the frames before this one (the first call, which sets the scroll the run starts with, is in the first frame: `ui-console-unit-at-cursor` has 304 32 at tick 1, 4.10). Its cell is `(cx >> 4, cz >> 4)`, and the
  feature on it is the cell's. A pointer over the minimap rectangle makes the point by step 1 of 4.E.8, not by the view's clamp: `px = MapW * (mx - posX) / rw` and `ps = MapH * (my - posY) / rh`, then step 2. `MapW` and `MapH` are the `playWidth` and `playHeight` of the view the frame carries (4.E.2), which `+edge` changes; `posX posY rw rh` are the minimap's geometry, made once when the match's first radar event comes and kept to its end (4.E.9), so the point's `MapW` and the geometry's can differ after `+edge`. The pointer is the one above, so a pointer that is the menu cursor's takes this case as any other. This is read from 4.E.8; no stored scenario types a chat line with the pointer over the minimap. A core holds no selection box, so it always takes this case: the point of a frame in which a box is being dragged is Unrecorded (the core cannot see it; 4.E.8 takes the pointer over the minimap as in its second case then, E-U7). Unrecorded: whether a scroll step
  of the same frame comes before the call, which no stored scenario shows (the scroll of `ui-console-unit-at-cursor` never changes after tick 1). The commands of
  `kit:docs/commands.md`, section 4, that read the cursor read this point and not the fixed one: `burnone` and `feature` (section 4.2) use the cell, so their FEATURES_REMOVE
  and FEATURES_PLACE carry `(cx >> 4, cz >> 4)` as `x` and `z` instead of 40 and 16, and `burnone` tests the cell's feature; a unit name typed alone (4.2) creates its unit at the point;
  `move <dx> <dz>` (4.4) moves the point by `dx` and `dz` cells for that line only, a line that runs no other command, so it changes nothing a later line or frame sees (section 3, "The cursor"). The `target` of `assign` is the unit under the cursor (4.2); which unit that is for a
  chat line is the interface's hovered unit and not the ground point (Unrecorded). The fixed point 640 260 of section 3, "The cursor", is the cursor of a scenario's
  `console` lines only. That unit is moved as section 4.2, "A unit type name typed alone", says. The stored evidence is
  `ui-console-unit-at-cursor`: the pointer at 200 150 with the scroll at 304 32 gives, by 4.E.8, the point whose x is 304 + 200 - 128 = 376 and whose projected row is
  32 + 150 - 32 = 150; the stored recording has the click at 200 150 select the unit (`select 2` at tick 32), and the stored events digest holds two events outside a tick at tick 26 (their source and kinds are not stored: Unrecorded; the unit's appearance in the frame of tick 27 is
  likewise Unrecorded, no view of that frame being stored). The `pos` of the unit's creation is the point of 4.E.8 as three 16.16 values in the order x, height, z (`cx` times 65536, `ch` times 65536, and the 16.16 `z` of step 2 with its fraction), moved as section 4.2 says (the kit's page states that one move, made on the event's `pos`; whether the units module moves the position again when it makes the unit is Unrecorded, the snapped position at tick 27 not being stored); the unit's own position, the snapped one, is not in the kit (no view, frame list or position is stored for that scenario), so what is
  checkable is the selection and the tick. The stored command file of that scenario is `bt-interface 1` alone: the unit's `UNITS_CREATE` line is one the kit leaves out of the judgment (`kit:docs/commands.md`, section 2.2, the scenarios of `COMMANDS_LEFT_OUT`), so what a core writes in `commands.txt` for the event of a `Console` line, its stamp and how the gate treats that line, are Unrecorded. A word that is no
  enabled command and no unit type name does nothing (`kit:docs/commands.md`, section 3, "Which command").
- **`Send(event, size)`** publishes the event of a `PresentationCommandKind` whose payload is `size` bytes, at once, to the
  core's bus, and is recorded in `commands.txt` as an `interface` line stamped with the frame's `tick` plus 1; the event is
  applied while no tick runs, with the tick counter still at the frame's `tick`, so an order it creates has that tick as its
  `created`, and it comes before any scripted line of the next tick (`kit:docs/commands.md`, section 1). A kind or a size
  the kit does not allow is refused (`kit:docs/module-abi.md`, section 17).
- **`LeaveMatch()`** (since interface 1.16) takes nothing and returns nothing. While a match is loaded it removes every unit of the
  match, which raises the removal's events (4.8); the session goes on in the menus with no `Shutdown` and no `Load`. A leave is not an end by play: the rule that the frame of the tick that ends a match has `matchEvent` `PRESENTATION_MATCH_ENDED` is for a match that ends by play, no tick runs inside the call, and no frame says `PRESENTATION_MATCH_ENDED` for a leave (the kit's `LeaveMatch` comment).
  In a match between people the call leaves the match, as `Frame` returning 1 does: the player's `Leave` goes to the other machines, which play on. After the call the main menu opens; after a `Frame` of 1 the session ends.
  While no match is loaded it does nothing. It is not a command: no record of `ui.txt` or `commands.txt` is made. The gate's
  host does not end the match at the call (the stored recording fixes its end) and writes a `testpresent: LeaveMatch` line in the
  run's log. (`ui-exit-to-menu`'s frame 38 draws and sounds as the leave does, and the kit's interface document says the gate's host logs the call, a log that is not stored; the stored events digest of `ui-exit-to-menu` holds the removal's 27 events at tick 11, raised outside a tick, which are the reference's own leave, and no stored recording shows the core's effect of the call: Unrecorded are the `tick` and `steps` of the frames after the call, the frame that carries the removal's events, when the core unloads the match after the call and from which call on it accepts a `StartMatch` again (the gate's host does not end the match, so no recording shows either). btm's choice for them, in a live session of game type 1 or 2: the frame that made the call is finished and its other requests are applied; then the match is removed as 4.8, item 2, says for these types, before the next frame. The removal's events are delivered in that next frame, and it and the frames after it are the menus': `steps` 0, no view, `tick` the last tick played, `matchEvent` NONE. A `StartMatch` is accepted from that next frame on, and starts a new match as one after a match's end does (4.8); the module treats every frame of the leave state alike (the frontend spec's 4.F.1).)
- **`GraphicsRuntimeTooOld()`** (since interface 1.17) takes nothing and returns an int: 1 when the platform's graphics runtime is
  too old for the game, 0 when it is not; the answer does not change during a run. The main menu's first opening of a run answers
  a 1 with a warning box (the frontend spec, 4.A.3.1 and 4.F.1). It is not a command: no record of `ui.txt` or `commands.txt` is
  made. A live core's answer is the platform's own check, as 3.1c's is (Unrecorded: only the gate's host is defined); the module asks only in a run whose first `Load` has a map (the frontend spec's 4.F.1 "Which run asks"). The gate's host returns 1 in every recording, as the platform of the reference's recordings answers.
- **`Scroll`, `View`, `Select`, `Group`, `Groupsel`** are records of the UI log (4.10); in a live session the core stores
  the camera and the selection the module reports.

### 4.10 The files

- **`trace.txt`.** The header is `bt-trace 10`, `commit <40 hex digits or unknown>`, `scenario <path as given>`,
  `game_seed`, `crt_seed`, `view_seed` and `fpu_control_word 0x<5 hex digits>`; the gate reads only that the first line
  starts with `bt-trace ` (a trace with another version number is read), and ignores every other header line. Each row is
  `<tick> <phase> <16 lowercase hex digits>`; a `quirks` line and a `pathfinder` line may follow the header
  (`kit:docs/trace-format.md`, section 2) and are ignored too. A core writes a `tick` row for each tick, with the hash of
  `specs/engine-core.md`, section 3; it may write nothing else. The reader: lines are split at LF; after the first row
  every non-empty line must be a row (three words separated by single spaces, the first 1 to 18 decimal digits, the
  third 16 lowercase hex digits), and a row whose second word is `tick` is collected. For each stored tick, in order, the
  core's *i*th `tick` row must exist with the same tick number and digits; a core with more `tick` rows than the stored
  digest differs at the first extra one. So the ticks played must equal the stored count: a game-over tick one too early or one
  too late fails.
- **`events.txt`.** The digest of `kit:docs/events-log.md`: line 1 `bt-event-digest 2`, line 2 `log bt-events 1`, then the
  `tick` lines; the gate compares the two header lines and every line whose second word is `tick`, byte by byte. A core may
  leave out the runs lines, and none may have `tick` as its second word. No line is made for a tick with no records. A
  record has the tick counter at the moment it is recorded, so a command's events have the new tick, the events of the tail
  carry the tick, and those of the load and of the match end carry 0 and the ending tick.
- **`display.txt`.** One frame line for each frame, numbered as 4.6 numbers them, with the items the module's display
  calls make (`specs/host-display.md`). The core compares by frame number, tick, item count and the `set` form.
  A `Pixels` call makes a `pixels` item on its target whose picture is `@<target>:<W>x<H>:<hash>`: the target's name written as
  `kit:docs/display-log.md`, "Names", writes it (so a second live target of one name is `NAME#n`, the `#` itself written as `%23`
  in a name that has one), *W* and *H* the width and height of the call's area, and the hash of the pixels row by row; the
  `picture` line before the first such item gives that name, offsets 0 0 and transparent index 0.
- **`sound.txt`.** A line for each sound call, with the name as `kit:docs/sound-log.md`, "Format", the field `name`, says (the
  logical name the module gave, or for a file played from disk or a narration the file name without its directory; the core
  takes the text after the path's last `\` or `/`, and writes `-` when that text is empty: `kit:docs/sound-log.md`, "Format", the `name` row), stamped with the `tick` of the frame in which the module made the call (a module's call has no tick of
  its own); a removal's sounds are stamped with the tick counter then. Since interface 1.18 the module's `SetCategory`,
  `PlayTrack` and `StartNarration` calls are lines too, of the kinds `music_category` (the category in decimal), `music_track`
  (the track in decimal) and `narration` (the name without its directory), and since 1.19 its `StopMusic`, `PauseMusic`,
  `ResumeMusic` and `SetMusicVolume` calls, of the kinds `music_stop`, `music_pause` and `music_resume` (no name: `-`) and
  `music_volume` (`name` the volume in decimal and `volume` `-`: `kit:docs/sound-log.md`, "Kinds"), stamped and compared as the sound calls are
  (`specs/presentation-music.md`, section 4); `TrackCount` and `Playing` make no line. In a test-mode run the core answers
  `TrackCount` 16 (0 in a session that starts in a match) and `Playing` 0, refuses the calls that "A refused call" below lists, plays nothing and delivers the end of each fade it is asked for as a `PRESENTATION_INPUT_TRACK_END`, as the gate's host does
  (`specs/host-display.md`, section 4.8, "Music", "The gate's host"); the `music_category` line's `volume` field holds the call's `fade` (`kit:docs/sound-log.md`, "Kinds"). The sounds of a run's last pass, which draws no frame,
  are not written. The core's `sound.txt` is judged by the core gate's comparison below (`kit:docs/core-gate.md`, the
  table of the kinds, `sound`), not by the byte-for-byte check of `kit:docs/sound-log.md`, "What the check compares", which
  judges the engine's own log; the music lines are judged with it, so a `music_category` line stored at tick 21510 and
  stamped by a core with its frame's tick 21511 is equal (`skirmish4-long`, the tick before the frame's). The stored files stamp each request with the engine's tick counter when it was made and keep the last
  pass's, so the gate judges a core's file line by line, in order, as it judges a module's sound requests against a recording
  (`kit:docs/core-gate.md`, "The sound log"):
  - a stamp may differ from the stored one on a line that is otherwise equal when both are the tick of a frame or the tick
    before it, or when the core's is the tick of the first frame at or after the stored stamp, or of the first frame strictly
    after it (a request stored at tick 13 with frames at ticks 12 and 15 is stamped 15 by a core); any other stamp differs, and
    so does a request the core lacks or one it adds;
  - the tail is left out: the stored requests made after the last frame (the `music_stop` of `Shutdown` and the removal's sounds of a leave with the desktop intent, in that order, step 6 of 4.1), and the lines of the core's file stamped after the last
    frame's tick (`view-steps` has three at ticks 118 to 120 and `console-iwin` one at tick 30);
  - the scripted build-queue requests are left out of the stored log: as many `play ADDBUILD` lines stamped at the tick of an
    `order ... qbuild` of the scenario as there are such orders at that tick whose unit is not the viewer's (`local_player`, 0
    when unset) or whose build is a stockpile weapon's (`MAKENUKE`, `MAKEANTI`); a core's own line at that tick is a difference,
    and the qbuild of a viewer's unit is compared;
  - the tick-0 `stop_all` of a run the menus start (`frontend 1`) is not left out: a `stop_all` the core adds in frame 2 is a
    request the reference does not have, and differs.
- **`ui.txt`.** The first line is `bt-ui 2`. Each call of the module to `Scroll`, `View`, `Select`, `Group`, `Groupsel` or
  `Speed` makes exactly one record, whether or not its arguments repeat the last call's: the module is the one that calls
  `Scroll` and `View` only when they change. In a frame the delivered input comes first (a record for each, in queue order, with
  the frame's tick, which is the tick of its scenario line, since `input` lines need `steps_per_frame` 1; a host event of kind 9 or 10 makes none), then the module's records in the order it called. A `scroll` or
  `view` record carries the tick its call named (one record for each call: in a pass of several ticks, the ticks between two changes have none); `select`, `group`,
  `groupsel` and `speed` carry the frame's tick (`kit:interfaces/presentation.h`); the one stored multi-step case is the `1 select -` of
  `view-steps` and `view-steps-pieces`, which is also the first tick of the match, whose first frame is tick 3: a core
  stamps the select of a pass's first frame with that pass's first tick (`tick` less `steps` plus 1), and any other record of a
  multi-step pass is Unrecorded (7). A unit list is ascending, comma separated,
  with no spaces, `-` when empty. The records before tick 1 of a session that starts at the menus are the input ones, with tick 0.
  `Pause`, `Console` and `RestoreSpeed` write none.
- **`commands.txt`.** The gate decodes the file (`kit:docs/commands.md`, 2.1) and judges the decoded interface records against the
  stored ones; a file that does not decode is `failed`. Line 1 is `bt-commands 3`; line 2 is `units 3315584 280` for a core with the presentation module; the
  last line is `end <n>`, *n* the last tick played (the gate fails a file without it). Scripted lines may be left out: the
  gate skips every line whose second word is not `interface`. An `interface` line has six words: the tick (4.9), `interface`, `-`, `1`,
  the kind's name without its `PRESENTATION_COMMAND_` prefix, and the payload as lowercase hex, little endian, from the kind
  field. A unit field of a payload is 0 for none, else 3315584 + 280 x the unit's `id` in the view (`kit:docs/commands.md`,
  "A unit ref written by a presentation module"). After the match is over nothing is recorded: the mission loads behind the end-of-mission screens publish no record here, and the
  stored `kit:reference/commands/frontend-endmission.txt` holds the header line only (`kit:docs/commands.md`, section 2).
- **`setup.txt`.** As 4.7 says; a scenario with no `frontend 1` writes none.

### 4.11 The live loop

A live session runs the same match and the same passes, paced by a clock. Nothing stored judges it, so what follows is the
contract between the core, the module and the host; the clock and the player's input are the host's.

**The loop.** Each iteration of the host loop:

1. pumps the host's events; a close or quit request ends the loop, except the window's close request while a battle is on, which is the module's (below);
2. when the window has no focus and the game is not a network game, makes **no pass**: it waits for the next host event and
   goes round, so no tick runs and no frame is drawn;
3. runs a pass: decides the ticks, runs them as 4.4 says, with the commands the module sent in the last frame delivered at
   the start of the first, fills the view, builds the frame, calls `Frame`, and presents the frame the module drew;
4. tests the end of the match as 4.5 (the live game runs **all** the ticks of a pass before it tests, so a match can end
   in the middle of a pass and its later ticks still run).

**The frame cadence.** The module has no clock; its time is the frame (4.6, "The frame clock"). A live host calls `Frame` at
30 passes a second of its own monotonic clock, one for each unit of 1/30 second. At the normal speed 10 one pass then runs one tick
and the module's timers (33 ms a frame) run in real time; a host that draws faster or slower makes them run too fast or too
slow, so it presents again the last frame it drew when its display is faster, which is no `Frame` call.

**The clock unit.** The pacing clock counts thirtieths of a second: `floor(milliseconds * 30 / 1000)` computed in 64 bits,
from a monotonic millisecond clock that does not wrap (the host's `host_time_ms` is 32 bits and wraps after 49.7 days: a core
uses a wider count).

**The ticks of a pass** (the pacer). With *d* the whole clock units since the last pass whose pacer ran (the pacer's last
reading is replaced by this one), *s* the effective game speed and *r* = *s* x 0.1 as a double:

1. *x* = *d* x *r* + the owed-tick remainder, in double precision; the ticks owed are *n* = floor(*x*); the remainder
   becomes the 32-bit float of *x* - *n*; *n* below 0 is 0.
2. when *n* is above 5: *n* is 5 (the rest is lost, not carried) and the streak is increased by 1; when the streak is above 10
   it becomes 0 and, when *s* is above 1, *s* is decreased by 1. Otherwise the streak is decreased by 1; when it is below -100
   it becomes 0 and, when *s* is below the game speed, *s* is increased by 1.
3. *n* ticks run, 0 to 5.

A machine that cannot run 5 ticks a pass therefore runs slower than real time, never catches up, and loses one effective speed for each
11 net capped passes; it regains one only after 101 net uncapped passes. In a network game a player whose tick lags by
900 or more slows the rate by (3600 - lag) / 2700 (lag capped at 3600, a floor of 0.01 on the factor); a single machine has no such
player. Network play is outside this contract.

**While paused** the pacer is not run at all (the pacing clock, the remainder and the streak keep their old values) and no
tick runs; **while a dialog that stops ticks is open** the same. The first pass after either finds *d* equal to the whole time
away, and so runs a burst of up to 5 ticks and increases the streak once. A host may instead set the pacing clock to now
when the pause ends; no judged state depends on when a tick runs. The loop still draws a frame every pass.

**The speed.** The game speed at the start of a session is the host's setting, 10 when none is stored, and it is not
clamped when read. A game of type 3 sets both speeds to 10 at its load. The speed keys `-` and `+` (and `_` and `=`) belong to
the module; it asks for them with `Speed` (4.9).

**The input.** The host's events become the eight raw kinds of `PresentationInputEvent` in the order they arrive. A mouse
move replaces an earlier unqueued move; at most one mouse event and one key event are delivered each frame, and the queues hold
19 mouse and 29 key events, a full queue dropping the new event (`specs/host-display.md`, "Input"); in a test-mode run the
scenario's `input` lines allow one of each per frame, so the queues never fill. A key-up is delivered
as a key-up. The module reads the key and the character events and tracks the shift, control and alt state itself; the host
gives no polled state. The close button of the window, while a battle is on, is the module's: the core delivers it as an
input of kind 11, `PRESENTATION_INPUT_CLOSE` (since interface 1.16, `a` and `b` 0), and the module asks the player (`specs/presentation-interface.md`, 4.8.4); the module's confirmation sends `PLAYERS_LEAVE_GAME`
and returns 1, which ends the run after that frame (`kit:docs/commands.md`, section 1). At any other time the close button ends the
session at once. A battle is on from the load of a match until the match ends or is unloaded; whether it is on between `LeaveMatch` and the core's unload of the match is the core's choice, Unrecorded: btm unloads the match before the next frame (4.9), so it is off from that frame on.

**Kept pictures.** A unit is drawn at the turn it has, also while something aims at it. The simulation poses a unit's model
when a weapon asks for its aim point (`specs/scripts.md`, `GetSweetSpot`, Q5), which moves the turn the model was last posed
at and leaves `cacheDrawCount` as it was; the draw then finds the unit posed at its heading, asks for no new picture
(`specs/presentation-battle.md`, 4.C.6) and shows the kept picture at the turn it was made at, for as long as the unit turns
under aim, while its selection box follows the heading. The recordings have this (`specs/presentation-battle.md`, E5), so a
`CORE play` run keeps it. In a live session the core keeps, for each unit, the turn its kept picture was made at: the turn
the unit's `model` item left at a draw that found `cacheDrawCount` 0, or that followed a drop by this rule. At the end of
each tick, when `cacheDrawCount` is not 0, the root piece is `colored`, and the unit's last posed turn differs from that turn
by 8 or more about an axis (the test of `UpdateObjectState`, a signed 16-bit difference), the unit is listed in `poses` with
`dropped` 1, once until the unit is drawn again, and the module makes its picture anew. Nothing of it is written to the
simulation's state. That 3.1c itself has no such picture is taken from Q5, by which it reads the drawn copy there and poses
nothing; no recording shows it.

**Scrolling.** The module owns the camera: the host moves nothing. The arrows and the window's edge scroll it by
`min(scrollSpeed * frameTime, 128)` pixels a pass (one frame), where `frameTime` is the frame time in clock units of 1/30 second since the
previous frame (`specs/presentation-battle.md`, area E) and `scrollSpeed` is the module's own option (default 32,
`specs/presentation-interface.md`); the core neither stores nor passes it. The pointer is where the module's last mouse event left it: a pointer resting on an edge keeps scrolling in the frames
that deliver no mouse event. The core gives the module `frameTime` in the frame call (`PresentationFrameInput`, presentation 1.15): 0 in every frame of a
`CORE play` run, and, in a live session, the clock units since its last `Frame` call (1 at the cadence above, more after a late
pass). `frameTime` is the change, since the last `Frame` call, of the clock reading of "The clock unit" (thirtieths of a
second, in 64 bits, from a clock that does not wrap), read at each `Frame` call and not the pacer's last reading, so a
pause or a dialog that stops the ticks does not hold it back (a frame drawn while paused gives 1 at the cadence above);
a pass shorter than one unit gives 0 and the part carries into a
later pass, and the session's first `Frame` call gives 0
(`kit:docs/presentation-interface.md`, section 2, the `frameTime` row, at `interfaces-v249`; `specs/presentation-music.md`, 4.8, where the music clock reads it). The core passes `frameTime` by this rule at every frame: that the module scrolls by 0 at a match's first battle frame and at the frame after a screenshot it takes (`specs/presentation-battle.md`, 4.E.6, "Edge and arrow scrolling"; `kit:docs/presentation-interface.md`, section 4, "`interface`") asks nothing of the core. No stored frame scrolls. With 0 no arrow or edge input moves the camera (`ui-scroll-groups` holds such input and the stored frames show no
scroll). `steps` and `tick` of a frame keep what 4.6 says (`steps` is the ticks of the pass, 0 between passes); `frameTime` is its
own number.

**Seeds.** The main stream is seeded once, at program start, with the host's wall-clock seconds. At each match load the
generator of `RandomInt` is seeded with the sum of the two 32-bit halves of the host's high-resolution counter, and the
load stream with the wall-clock seconds; the view stream with the wall-clock seconds at start (the same value as
`viewSeed`). The values are reported to the module and nowhere else, and any seed gives a legal match.

**The settings.** The core takes, from a store of its own: the game speed (10), the interface type (0) and the debug-keys bit
(0); the last two are given to the module in `PresentationLoad`, and the game speed is changed by `Speed` and `RestoreSpeed`
(4.9). The module keeps its own options, the scroll speed among them.

**The end of the session.** A quit or a close ends the loop: `Shutdown` is called once, and a match in progress is not saved.
Anything else at exit is the host's.

**The program.** `CORE live --game DIR` takes the retail game directory, which the files service reads, and nothing else
is required. It does what 4.1 does with no scenario: it seeds the main stream (below), mounts the game data, opens the window
with `host_window_open` (a title, 640, 480, not fullscreen) and the display with `host_display_mode_set` (640 by 480 at the start, the display palette; a match at another size, 4.11 of `specs/presentation-interface.md`, has that size in `PresentationLoad.width` and `height`, and how a live session learns it is Unrecorded here), loads the modules, calls the presentation module's `Load` with the record of 4.7 (`map` empty, `difficulty` 0, `side`
0, `interfaceType` and `debugKeys` from the settings), and runs the loop above from frame 1, which is a menu frame, until the
module returns 1 from `Frame` or a quit ends the loop. The session exits with status 0. Everything a match needs comes from
the module's `StartMatch` (4.7).

**Left to the host:** the display's presentation and the wait for the monitor, the music's sound, its fades, the gaps between
tracks and the narration's delay (the music player of `specs/host-display.md`, section 4.8, "Music"; the requests are the module's, 4.12), the intro movie, the single-instance check, the network lobby, the saved games and the screenshot and movie
capture. Nothing in the logic reads their state.

### 4.12 The path to the host

In a live session the core calls the slots of `kit:interfaces/host.h` (the host is linked with it, `specs/host-window.md`, section
2.1) and hands the host what the module drew and asked for. The module's calls inside `Frame` are taken as these, in the order
the module made them, and handed over before the frame is presented:

- **The groups the core provides.** The presentation module imports six groups (`kit:docs/module-abi.md`, section 17, "What it may
  import"): `display`, `sound`, `interface`, `commands`, `music` and `files`. The core answers every call of every one of them, each by its name and
  with the signature the kit gives it (`kit:wasm/modules.json`, `signatures`; for `music`, the nine calls of section 17 of the ABI page). The groups hold 41, 8, 12, 1, 9 and 13 calls, in the order `display`, `sound`, `interface`,
  `commands`, `music` and `files`, and the 13 of `files` are the read calls that section 17 lists ("The `files` calls"), not every call of the files interface. The core holds the majors of the module's entry as the kit gives them (`kit:wasm/modules.json`, `majors`: `presentation`, `display`, `sound`,
  `interface`, `commands` and `music` 1; `files` and `view` 3). A module that imports
  a name the core does not answer, or one of another kind, is refused before any code of it runs, as `kit:docs/presentation-interface.md`, section 4, says: a start-up refusal that ends the run
  as `specs/engine-core.md`, section 4.8, says. The load is `kit:docs/module-abi.md`, section 17, "How the host loads it": the manifest is `kit:wasm/modules.json`, which the core carries (no call names one; whether the core checks the manifest's `layout` is its own choice, and a manifest whose `view` region does not hold a `PlayerView` ends the run at start-up). The first check that applies refuses the module, in the kit's order (the majors, the compile, the float operations, the import check, the instantiation, the exports, then the fuel exports). The import check reads each import's group, name and kind and never its signature, so a listed call imported with another signature is refused later, by the instantiation. A module need not import every call of a group, since the core defines all 84 first. Every refusal of the load is a start-up error that ends the run before `Load`, with a text of the loader's naming the module, and exit status 2 (`kit:docs/module-abi.md`, section 17). No vector of the core gate gives a module that its load refuses, so the order of the checks, the class, the words of the text, where the line is written and the place of the `view` check are the core's own, but for the float check, which stays before any import is linked (`kit:docs/module-abi.md`, section 3.3 and section 17, "The order"; `kit:docs/core-gate.md`, "loader and fuel"); the rest of the details of the loader belong to `specs/engine-core.md`, section 4.9, and are not stated here.
  In a test-mode run, which has no music device, the core answers the nine calls as the gate's host does
  (`kit:docs/presentation-interface.md`, section 4, "`music`"; `kit:docs/presentation-gate.md`, "The music's fades"): `TrackCount` 16 (0 in a
  session that starts in a match, where a `PlayTrack` is refused and ends the run), `Playing` 0, and the other calls written as the sound log's music lines
  (4.10; `kit:docs/sound-log.md`, "Kinds") and refused as "A refused call" below says, with the kit's texts `a music category is outside 0 to 4`,
  `a music track is outside 1 to the track count`, `a music volume is outside 0 to 64` and, for a narration path, `a sound name is longer than 255 bytes` or
  `a sound name has a byte outside 0x20 to 0x7e` (a path that is not inside the module's memory or runs past it is refused with the texts of `kit:docs/module-abi.md`, section 13; the faults of a `StartNarration` path or a sound name are found in the kit's order (an address outside the memory, a string with no 0 byte before the memory's end or within its first 65536 bytes, a byte outside 0x20 to 0x7e, then more than 255 bytes: `kit:docs/presentation-interface.md`, section 4, "What a refusal leaves", with the texts of `kit:docs/module-abi.md`, section 13), a call with one fault has no order, and a core's own order is judged by nothing, since no vector holds a refused music call). A `SetMusicVolume` that repeats the volume is logged: `frontend-menu-settings` asks for `music_volume 32` three times running and stores three lines (`kit:docs/sound-log.md`, "Kinds"). A `SetCategory` to the category the music already has is not logged (the same page), and for a `PlayTrack` of the track last asked for the kit's pages differ (`kit:docs/presentation-interface.md`, section 4, "music", says a second line; `kit:docs/sound-log.md` says a request for the track that already plays is not logged, and a test-mode run plays no track), so a repeated `PlayTrack` is Unrecorded, no stored run asking for one track twice running. (Unrecorded: a `SetCategory` whose `fade` is neither 0 nor 1, which the kit does not define and the module never makes.)
- **The frame.** The module's `DisplayCalls` make the frame's display list, the lines of `kit:docs/display-log.md`. At the end of
  `Frame` the core draws the list with the rasteriser (`specs/host-display.md`), into the 640 by 480 8-bit target `screen` (`width` by `height` of `PresentationLoad` in a match at another size),
  sets the display palette with `host_palette_set` (all 256 entries) when the frame's palette differs from the one last set,
  locks the back frame (`host_frame_lock` with `HOST_FRAME_BACK`), writes the target's pixels to it, unlocks it, and calls
  `host_frame_present` with 1, which swaps it with the frame on the screen. The pointer
  is the module's: it draws it as an item (the frame's `cursor` line), and the host's own pointer is hidden over the window.
- **The sound.** Each request of the module's `SoundCalls` (`Play`, `PlayFile`, `StopAll`, `StopStream` and the plain-path
  requests) reaches the host as the log-level request of `specs/host-display.md`, section 4.8, "The requests": its kind, its
  name, its volume and, for a placed one, a position. The stream request reaches it with the path the request gives (since interface 1.18 the
  path of `StartNarration`, which the module builds, `specs/presentation-music.md`, 4.10). The host plays them as that section says; the core reads no sound file.
- **The music.** Since interface 1.18 the module asks for its music with `MusicCalls` (`specs/presentation-music.md`, section 2),
  taken with its other calls in the order it made them, `TrackCount` at `Load` included. `TrackCount` and `Playing` are answered at
  once, and `SetCategory`, `PlayTrack`, `StartNarration` and, since 1.19, `StopMusic`, `PauseMusic`, `ResumeMusic` and
  `SetMusicVolume` are handed over, by the music player of `specs/host-display.md`,
  section 4.8, "Music", which plays them on the `host_music_*` and `host_mixer_*` slots as that section says (its own choices
  carry their labels there), and opens the music device before the module's `Load` (Decision, that section's "The device"). Each end the player reports (a track's end, or a fade's with the gap
  that follows it, one end for the two: `kit:interfaces/presentation.h`, `PRESENTATION_INPUT_TRACK_END`) becomes
  an input of kind 12, `PRESENTATION_INPUT_TRACK_END`, with `a` the track's number (0 after a fade that ended none) and `b` 0.
  The gate's host sends each fade's end 38 frames after the frame of the `SetCategory` (159 after one to category 0) as the last input of its frame
  (`kit:docs/presentation-gate.md`, "The music's fades": a later `SetCategory` with `fade` 1 replaces the pending end, a `StopMusic` drops it and a change with `fade` 0 leaves it, and the frames are the frames the core runs); for the ends of a host that plays, which the kit leaves to the host, three rules are this spec's (Decision): each end is one input, in the
  order the ends came; the inputs of a frame's ends come after that frame's other inputs, which is the kit's place for the gate's host; and an end that comes while no
  frame runs is delivered in the next frame that runs. The core
  makes no music request of its own and raises no music category of its own: what is heard follows the module's requests.
  **A refused call.** The host refuses a category outside 0 to 4, a track outside 1 to `TrackCount`, a volume outside 0 to 64
  and a narration path of over 255 bytes or with a byte outside 0x20 to 0x7e (`kit:docs/module-abi.md`, section 17;
  `kit:docs/presentation-interface.md`, section 4, "`music`"). What a refusal does is the kit's rule (`kit:docs/presentation-interface.md`,
  section 4, "What a refused call does"): every
  refusal of a call ends the run, the call does not return to the module, and the host's refusal is one line,
  `import <name>: <text>`, which the gate answers as `refused`; the refused call has no line of its own in any log, and the lines of the calls before it stay as they were written (`kit:docs/presentation-interface.md`, section 4, "What a refusal leaves"; no stored run and no vector ends in a refusal, so what a core writes before such a run ends is its own). The one exception is `StartMatch`'s refusal of a setup, which
  returns 1, changes nothing and lets the run go on (4.7); a `StartMatch` whose record, or a name in it, lies outside the
  module's memory ends the run like any other call. The name in the line is the call the host was running, but for a `Model`
  and its `Cargo` items, which are drawn at the next display call other than `Cargo` (`FrameEnd` included), and the cursor, which is checked at
  `FrameEnd`: a fault found there bears that call's name. Never refused are `Clip`, `Speed` (clamped to 1 to 20), `Scroll`,
  `View`, `Pause`, `RestoreSpeed`, `LeaveMatch`, `GraphicsRuntimeTooOld`, `StopAll`, `StopStream`, `TrackCount`, `Playing`,
  `StopMusic`, `PauseMusic` and `ResumeMusic`; `SetMusicVolume` refuses a volume outside 0 to 64. So a core ends the run with
  that line where a music call is refused. The module never makes such a call (its
  rules, 4.3 to 4.10 of `specs/presentation-music.md`, ask for no value outside those ranges and drop a narration path the kit
  would refuse), so no run of this spec reaches it.
- **The input.** At the start of each pass the core takes the events of `host_event_next` (4.11) and turns them into the frame's
  `inputs`, followed by the music player's ends ("The music" above; their place is a Decision); it reads `host_key_state` for no module. The module's own held-key state comes from the key events.

The test-mode gate's files and a live session's path to the host are two views of the same calls: `display.txt` records the
list a live frame draws, and `sound.txt` the requests a live host receives.

### 4.13 Failure

A run that fails writes its message to the error stream and exits with status 2. The messages are
`testmode: scenario line <n>: <key> <what><detail>` for a key or value, or `testmode: <text>`; the texts of the format are the reader's own and are not
judged (`kit:docs/scenario-format.md`, section 1), and the others are: `quirk flags changed at tick <n>`, `a tick ran after the match ended at tick <n>`,
`no tick ran for 300 frames after tick <t>`, `no frame was drawn at tick <n>` (a `frames` tick the run did not reach),
the input-line errors, each with the prefix `scenario line <n>: input` and the line's text (`has a tick after the last tick`, `names a
frame after the last tick, the run ends when that tick has run`, `names a frame before tick 1, which needs frontend 1`, `is a
second mouse event on its frame, the game takes one of each per frame`, `is a second key event on its frame, the game takes
one of each per frame` (a key and a character event are one class), `needs steps_per_frame 1, the UI takes its events once
per frame`, found when the scenario is read; and, during the run, `names a frame after a tick that the game did not reach, the
game ran tick <t> first` (any undelivered line of a tick below the one that is starting; a line of tick 0 fires when tick 1
starts) and `names a frame that the game did not draw, the run ended first` (any undelivered line when the run ends)),
`map "<name>" has fewer start positions than the scenario's <n> players`, and, each with the `scenario line <n>:` prefix of the
format, `no map named "<name>"`, `no mission named "<name>"`, `no campaign named "<name>"` and `the game has no side "<name>"`. A scripted `order`, `spawn` or `console` line the format refuses (`kit:docs/scenario-format.md`, 4.1 to 4.3: an unknown unit type, a selector with no live match at its tick, a build site the game refuses, a console word that is not allowed, or a position outside the map) fails the run at the tick the line runs; no stored scenario reaches one. The gate does not judge a message or a failed run's
status, so a core need only end the run with status 2 and some message; the words above are the oracle's. A fatal error of the game's own code (a unit with a player number that names no slot, a start position the map lacks,
a full sim event queue) ends the run through the module-fatal path with status 2 (`specs/engine-core.md`, 4.8).

### 4.14 Matches of a mod with a higher unit limit (btm's own)

This section is btm's own and, but for a frame's long input arrays, is reached only through a mod (`specs/mods.md`, 4.6): the original game stops at 500 units a player and the kit's
`PlayerView` holds no more. Without such a mod a match plays exactly as the rest of this spec says, with the same bytes in every log.

- **The unit limit** is the options record's `maxUnits` when it is not 0: `Game.maxUnits` and `maxUnitsSetting`, from which
  `units.AllocateUnitMemory` sizes the unit table. A campaign mission (game type 1) keeps 250, and its own `maxunits`. The highest limit is 3,200
  because ten players' units and the unused slot 0 are then 32,001 numbers: a weapon slot keeps its target's number as a signed 16-bit value, and a
  cell of the view keeps a unit's in 15 bits.
- **The search steps** are `searchSteps` when it is not 0: what `pathworld.SearchStepLimit` answers from the load on, and the head's word 0x1c.

**At the default limit or below** every table and area is where the kit puts it, with the kit's size, but for a frame's input arrays that
pass the scratch area.

**At any limit**, with or without a mod:

- **A frame's input arrays** (4.6) that together pass the scratch area are in 32 MiB of their own in the host's second region,
  the 256 MiB after the manifest's memory: its last 32 MiB at 250 or below. A mapped radar snapshot (4.6) passes the scratch area by
  itself on a map of 1280 by 1280 (Seven Islands): 409,612 bytes. Above 250 a radar snapshot of many units, at 48 bytes for each, does so too.

**Above 250**, in the host's memory and nowhere in the simulation's records:

- **The radar arena** (`SimCaptureAlloc`) is the 16 MiB after the frame's input arrays, its header of 16 bytes included, not the 2 MiB in the sim block.
- **The sim event queue** holds 65,536 records, not 4,096, or, when that is less than 40 x limit, the next power of two from there. It lies after the radar
  arena, its header first.
- **The head words.** At each match load the core writes the offsets of the match's queue and arena to the head's words 0x2c and 0x30, and their
  sizes to 0x34 and 0x38 (`specs/engine.md`, section 3, "Larger sizes"). At 250 or below the offsets are those of the block's own and the sizes are 0.

**Above 500** also:

- **The view.** The six tables of the `PlayerView` that grow with the units (`units`, `pieces`, `orders`, `blips`, `unitsMore`, `orderFlags`) are
  not in the `PlayerView` but after the sim event queue, at the end of the same region. With U = 10 x limit + 1 they
  hold U units, U blips and U `unitsMore` rows, and ceil(131072 x U / 5001) pieces and ceil(65536 x U / 5001) orders: the kit's proportions.
  Every other field of the `PlayerView` stays at its offset. The serialisation S has the same parts in the same order, with these tables' rows
  taken from where they are.
- **The view's record.** The 10 words after the `PlayerView` (offset 17393816) say so to the presentation module: 0x4c425456, the rows of
  units, pieces and orders, and the offsets from the view's start of `units`, `pieces`, `orders`, `blips`, `unitsMore` and `orderFlags`. They are
  0 at a limit of 500 or below. The module reads them only when the view's `maxUnits` is above 500, so a host that has no such record is never
  asked for one.

**A command to more than 512 units.** The set of an `OrdersGroupCommand` has a bit for each of 512 slots from its `unit` on. A command for units
further on is given as further commands, each with `unit` a multiple of 512 slots after the player's first (`specs/presentation-interface.md`,
"Giving an order"). In a match between people the peers take a group command whose `unit` is such a slot of its player's own range, and whose
set stays inside the range. When a player leaves such a match, at most 512 of the commands it had given and the host had not yet played come before
its leave; the rest are dropped. Each command is expanded alone (`specs/orders.md`, `ExpandGroupCommand`), so each set keeps its formation around its
own centre.

## 5. Exactness

- **Random draws.** The load draws: the shuffle of 4.3 (*n* - 1 `shuffle` draws on the load stream when *n* is above 2; for *n* of 2 or less one draw first, and the *n* - 1
  `shuffle` draws only when its test passes, 4.3), the load stream's draws of `weapons.InitExplosions` (`kit:docs/schedule.md`, "Draws from the load stream"), and for
  game type 3 two `RandomInt` draws for each active slot of type 1 or 2 before the watching test. `shuffle` is the shuffle draw of `specs/engine-core.md`,
  section 5, one draw whatever the range; for a range of 1 it still draws and gives 0. A `RandomInt` of a range below 2 gives 0 and draws nothing. The wind phase and the meteors phase of a tick draw from
  the main stream, as `kit:docs/schedule.md` says.
- **The view stream** is `state = state * 214013 + 2531011` and the result `(state >> 16) & 0x7fff`, seeded with
  `view_seed`. It is the module's, in no row of the trace, and counted in the `view` records of `ui.txt`.
- **Integer arithmetic.** `displayTimer` is a signed 32-bit field compared signed with the tick counter. The clock unit is a
  64-bit product and a division, rounded down. The owed-tick remainder is a 32-bit float, the product *d* x *r* a double.
  The streak is a signed 16-bit count; the game speeds are unsigned 16-bit values and are compared unsigned. A start
  position is 16.16 fixed point: x and z are the file's values shifted by 16.
- **Storage bonuses** are `max(200, value)` as floats.
- **Names.** The two 30-byte name fields of a player record are judged whole (4.2).
- **The tick of an event** is the tick counter when it is recorded.

## 6. Quirks

- **Q1. The engine writes `displayTimer`.** Each tick, the viewed player's `displayTimer` gains 30 when it is below the
  tick counter, and nothing else of the engine's per-tick work writes a judged field outside the modules. After tick *n* a
  viewed slot whose field started at 0 holds 30 x (floor((*n* - 1) / 30) + 1). A `view` change gives the new viewed slot
  the same rule from its old value, one add of 30 each tick until it is not below the counter, and the previous slot stops
  changing. No module slot writes the field after the player's set-up; `specs/players.md` does not describe it.
- **Q2. `InitPlayerResources` runs twice in a game type 2 load**, after the commanders and after the seal, and once in
  the other game types. The second call overwrites what the players phase of the load did to the two resources.
- **Q3. An open slot below the player count gets resources.** Its `metal` and `energy` are those of its `player<N>` keys (1000
  by default). A slot at or above the count holds 0. The stored traces of `view-acid-plants` and of the `frontend-*` scenarios hash it; `kit:docs/scenario-format.md`, 3.2,
  says the same.
- **Q4. Name tails.** A player record's name fields keep, past the end of their text, the bytes of `Player <i> First`
  and `Player <i> Second`; they are hashed. The `fullName` of an open slot below the player count holds the text of its
  `name` (4.2, item 5), so it keeps no tail of `Player <i> Second`: the two fields of such a slot are equal.
- **Q5. Game type 3 draws before the skip.** The two `RandomInt` draws of a slot are made before the watching test, so a
  watching slot still moves the generator.
- **Q6. The scripted lines run before each tick of a pass**, not the first.
- **Q7. A message kind is judged at the end of the tick.** A unit event for a unit that died later in the tick does not reach
  the module; one raised outside a tick is judged at the end of the next tick; one raised at load is judged when raised.
- **Q8. A pause keeps the pacer's clock.** The first pass after a pause owes the whole pause, capped at 5 ticks.
- **Q9. `after_end` counts the ending tick's frame** as the first of its frames.
- **Q10. The play's last pass has no frame.** A run ends inside the tick loop, so its last drawn frame is the pass before the
  last.

## 7. Examples

1. **The frames of a skirmish the menus start.** `kit:reference/display/frontend-skirmish.txt`: the click on Start is frame 273
   (206 items, tick 0). Frame 274 has 7 items and tick 0 (the load's events), frame 275 has 4 items and tick 0, frame 276 has
   tick 1, 82 items (the first view, `LOADED`) and frame 277 has tick 2. The `StartMatch` call is in frame 273; *F* = 273.
2. **The frames of a campaign mission.** `frontend-endmission`: the release of Start is frame 159 (52 items), the call is in frame
   160 (2 items, tick 0), the load's events are in frame 161 (7 items), frame 162 has 4 items and tick 0, and frame 163 is tick
   1 (54 items, `LOADED`). *F* = 160.
3. **A last frame.** `view-acid-plants`, `ticks` 580, `steps_per_frame` 1: frames 1 to 3 have tick 0, frame *f* has tick *f* - 3, and
   the last frame is 582 with tick 579; the pass of tick 580 draws none.
4. **A pass of three ticks.** `view-steps`, `steps_per_frame` 3, `ticks` 120: frame 4 has tick 3 and `steps` 3; frame 42 is the last
   frame, with tick 117; ticks 118 to 120 are played, hashed and recorded, and draw no frame. The frame 4 view holds the end
   of tick 3, and its events those of ticks 1, 2 and 3.
5. **The end of a match.** `frontend-endgame`: `console 30 +iwin`, `after_end 127`. Frame 305 has tick 30, `matchEvent` ENDED and 124
   items; frame 306 has tick 30, no view, and the 3 events of the removal; frames 307 to 431 have tick 30 and no tick runs.
   431 = 305 + 126: 127 frames count the ending tick's. The digest of `events.txt` ends `30 outside 3` and `30 tick 12`. In
   `frontend-endmission` the removal has 15 events, `30 outside 15` and `30 tick 311`.
6. **`displayTimer`.** Viewed slot 0, field 0 at the load. Tick 1: 0 < 1, field 30. Ticks 2 to 30: 30 is not below the counter,
   no change. Tick 31: 30 < 31, field 60. Tick 60: no change; tick 61: field 90.
7. **The pacer.** *s* = 10, *r* = 1.0, remainder 0: a pass that sees *d* = 1 runs 1 tick. At *s* = 15 (*r* = 1.5) the first pass
   with *d* = 1 gives *x* = 1.5, so 1 tick and a remainder of 0.5; the next with *d* = 1 gives *x* = 2.0, 2 ticks and a
   remainder of 0. At *s* = 1 ten units give 1 tick. After a pause of 10 units at *s* = 10, *x* = 10 gives 5 ticks, the
   streak increases by 1 and the rest is lost.
8. **A shuffle.** A random-start skirmish of 4 players: *n* = 4, so no leading draw; 3 `shuffle` draws on the load stream for
   the ranges 1, 2 and 3, swapping entry 1 with entry 0, entry 2 with the entry the second draw names, entry 3 with the entry the
   third names; each value is the shuffle draw of `specs/engine-core.md`, section 5, for its range (the vector of that spec's section 7,
   example 9, is the runtime entry of the same shuffle).
9. **Name fields.** A human slot 0 of a game type 2 match has `name` holding `Player` and a terminator, then, from the
   byte at offset 7, `0 First` and a terminator, and `fullName` holding `Player` and a terminator, then, from offset 7,
   `0 Second` and a terminator. A computer slot 1 on side 0 has `Arm` and a terminator in `name` and in `fullName`, then, from the byte at
   offset 4, `er 1 First` and a terminator in `name` and `er 1 Second` and a terminator in `fullName`.
9a. **An open slot's names.** In a game type 2 match of 4 slots where slots 2 and 3 are open
   (`kit:reference/setup/frontend-skirmish.txt`: `player_slots 4`, only slots 0 and 1 named), `name` and `fullName` of slot 2 both
   hold `Player 2 First`, a terminator and zeros (30 bytes each, equal), and slot 4, at the count, is not set up and keeps
   `Player 4 First` in `name` and `Player 4 Second` in `fullName`. A view of such a match shows the same: in
   `kit:reference/views/frontend-music-orders/21.bin`, a run with the same setup (`kit:reference/setup/frontend-music-orders.txt`),
   `chatNames[2]` and `chatNames[3]` are `Player 2 First` and `Player 3 First`, `chatNames[4]` is `Player 4 Second`, and
   `playerNames[2]` and `playerNames[4]` are `Player 2 First` and `Player 4 First` (`kit:docs/view.md`, `chatNames`, which says
   the chat names of a skirmish are the same for each player: that holds for the slots below the count, and a slot at or above it
   shows `Second`). `kit:reference/views/view-acid-plants/78.bin` (6 slots, slots 1 to 4 open) holds `Player <i> First` in
   `chatNames[1]` to `chatNames[4]` and `Player <i> Second` in `chatNames[6]` to `chatNames[9]`. Record 10, which no view holds,
   is hashed (`kit:docs/trace-format.md`, 7.4): `Player 10 First` in `name` and `Player 10 Second` in `fullName`, as in every
   match. With these fields the `tick` row of tick 1 of `frontend-skirmish` is 2fcf3937d6a667b1
   (`kit:reference/traces/frontend-skirmish.txt`).
9b. **A slot set up twice.** In `mission-kill-mobile` (game type 1, slots 0 and 1 both `human`), the records of tick 1 hold,
   in `name` of slot 0, `Player`, a terminator, `0 First` and a terminator; in `fullName` of slot 0, `Player`, a terminator,
   `0 Second` and a terminator; in `name` of slot 1, `Core`, a terminator, `r`, a terminator, `1 First` and a terminator; and
   in `fullName` of slot 1, `Core`, a terminator, `r`, a terminator, `1 Second` and a terminator. The `tick` row of tick 1 is
   e0e3b861f95f47e0 (`kit:reference/traces/mission-kill-mobile.txt`); with slot 1's fields as one set-up leaves them
   (`r 1 First` and `r 1 Second` after `Core` and a terminator) it is 3ce84d01f95f47e0, not a stored row.
10. **A pause.** `view-pause-pieces`: frame 168 (tick 165) lists the key; frame 169 runs tick 166 and the module calls `Pause(1)`
    in it; frames 170 to 174 run no tick (`steps` 0, tick 166). `166.5` is queued at the end of frame 173 and listed in 174, where
    the module calls `Pause(0)`; frame 175 runs tick 167.

11. **An unnamed `Wa`.** The first mission of `Core Campaign - Core Contingency` started from the menus (the scenario
    `frontend-cc-mission`: the menus to the mission, then 100 ticks with no input) has, among the computer's units, three
    of unit type 5 (unit slots 274, 275 and 337) whose texts are `o 1 2,wa`, `o 1 2,wa,p 2115 2053` and `o 1 2,wa,a CORPLAT,a CORASY`
    respectively, and others with `wa PING,g PING,...`. In the reference the first order of each of
    the three is of kind `WaitForAttack` and its link owner is the unit itself (`units[274].list[0].linkOwner` is `unit:274`
    and `linkNext` is null; likewise 275 and 337). The `tick` rows of ticks 1 and 2 are 50358d2af9e6b237 and
    b2a4030c87db5660, and a core that makes the same orders equals the reference's rows for all 100 ticks. A core whose first order of those units targets another mission unit gets, instead, the `linkNext` of units 275 and 337 not null (unit 274 may itself be the first unit with an empty identifier, which is why it shows no difference), and the rows cd089306e232100b and c5f10b3d7ed127ec. (The
    scenario is the reference's, played for issue ozgb/byte-tactics-moddable#1818, and is in no kit before the one after
    `interfaces-v223`.)

**Not covered by a stored recording:** the live loop (4.11) in full; the pacer's lag branch; a refusal of `StartMatch` and
its conditions other than the equal-digest rule; game type 3 after `StartMatch`; a second match in a session; the frame number of a campaign's call when the
module calls in the click's frame; the speed record for a request outside 1 to 20 (the kit states the clamp); the `ui.txt` records of a multi-step pass other than the first `select`; a value
of `Frame` other than 0 and 1 (a core treats it as 1); an arrow or edge scroll in a live session (4.11).

## 8. Kit version

Kit `interfaces-v267` and `reference-traces-v128`. Interfaces `presentation` 1.20, `view` 3.2, `players` 5.5, `features` 5.2,
`mission` 2.0, `los_radar` 5.1, `services` 4.8, `sim_events` 1.0 and `host` 3.2.

The music (4.12, "The music" and "The input", the `sound.txt` lines of the music requests in 4.10, and the "Left to the host" line of 4.11) is stated at `interfaces-v249` and `reference-traces-v119`, presentation 1.20, which gives the module `MusicCalls` and the inputs `PRESENTATION_INPUT_TRACK_END` and, for the console's music commands, `PRESENTATION_INPUT_MUSIC_MODE`, `_MUSIC_PLAY` and `_MUSIC_STOP` (`specs/presentation-music.md`); that statement replaces this spec's earlier one that the core makes no music call. The frame time of 4.11, "Scrolling" (what the core passes in `frameTime` at the first `Frame` call and after it), is stated at the same pair. The group the core provides to the module, the manifest's `music` major and its nine signatures (4.12, "The groups the core provides"), is stated at the same pair. The cursor of a `Console` line (4.12, `Console`) is stated at `interfaces-v252` and `reference-traces-v120`. The loader's rules for the presentation module and the lines of a repeated or refused music call (4.12, "The groups the core provides" and "The music") are stated at `interfaces-v253` and `reference-traces-v120`. The pin above holds for the whole of this spec; the earlier pairs named here say at which kit a passage was last stated, not a second pin.
