# ai

## 1. Role

Ai is the computer players: each one's picture of its own units and of the enemies it has seen, the squad
managers that divide those units into ten squads and send each squad orders on timers, and the build queue of
each factory and metal maker. It runs no query another module calls and serves no human player: the engine
calls it per player once a tick, and other modules reach it only through events in its inbox. Its state is the
per-player `PlayerAI`, the `SquadManager` and its timers, the ten squads, and the match-wide switch of the AI
commands that the console and the AI profile scripts set.

## 2. Interface

### Slots (`kit:interfaces/ai.h`, version 6.1)

The header's slots, in its order. The engine slots (see the manifest entry) stay in the engine: the host calls
their native default, and the module does not export them.

| Slot | When the engine calls it |
| --- | --- |
| `Apply` | once for each event in ai's inbox, in the order the events were published; the inbox is delivered before each of the two runs and at each phase boundary |
| `CreatePlayerAI` | at match set-up, for each player slot in use unless its player is both active and of type 3 |
| `DestroyPlayerAI` | when a match shuts down, for a player that has a `SquadManager` |
| `UpdatePlayerAI` | once each tick for each player whose head update reports it in use, in the players phase, right after the line of sight and factory indexes are refreshed |
| `RebuildFeatureCells` | at the end of a saved game's load, for each player whose `Player.ai` is not null |
| `CreateSquads` | at match set-up, for each player slot in use |
| `FreeSquads` | when a match shuts down, for each player |
| `UpdateSquads` | once each tick for each player whose head update reports it in use, in the players phase, before the line of sight and factory indexes are refreshed |
| `CreateSquadManager` | at match set-up, for each player slot in use unless its player is both active and of type 3 |
| `FreeSquadManager` | when a match shuts down, for a player that has a `SquadManager` |
| `DumpPlayerAI` | an engine slot: the console's AI dump command, for one player and an open file, outside the tick |
| `ResetAIPlayers` | an engine slot: the profile reload an `AI_RELOAD_PROFILES` event asks for |
| `ParseDownloadableAiWeightScripts` | an engine slot: `LoadProfiles`, for each active computer player |
| `ReparseAiWeightScriptsIfLimitNotSticky` | an engine slot: `LoadProfiles`, for each active computer player |
| `WriteState` | an engine slot: the trace's dump, once per dump |
| `LoadProfiles` | an engine slot: at match set-up, after the players are set up |

`CreateSquadManager` and `CreatePlayerAI` are called together, in that order, for a player that is not both
active and of type 3 (an inactive player of type 3, a player of type 1 and an inactive player all get both). `CreateSquads` is called for every player slot in use, type 3 included.

### The manifest entry

The kit's manifest (`kit:wasm/modules.json`) has the module's entry, and a module must match it exactly (ABI 9.1).
In full:

- `name` and `interface`: `ai`.
- `exports`, in this order (the header's, without the engine slots): `Apply`, `CreatePlayerAI`,
  `DestroyPlayerAI`, `UpdatePlayerAI`, `RebuildFeatureCells`, `CreateSquads`, `FreeSquads`, `UpdateSquads`,
  `CreateSquadManager`, `FreeSquadManager`.
- `engine`: `DumpPlayerAI` (a dump query: it writes its report to a file, which no import gives a module),
  `ResetAIPlayers`, `ParseDownloadableAiWeightScripts`, `ReparseAiWeightScriptsIfLimitNotSticky` and
  `LoadProfiles` (the load class), and `WriteState` (a dump query the harness calls). The engine keeps the native
  default of each, and a module does not export any of them.
- `data`: `g_game`, `g_simGlobals`, `g_extTdf`, `g_blockBase` (ABI 8.2).
- `majors`: `ai` 6, `orders` 6, `mission` 2, `los_radar` 5, `weapons` 4, `economy` 5, `targeting` 4, `map` 9,
  `services` 4.
- `publishes`: `{"96": 16, "97": 24, "98": 12, "240": 44, "241": 16, "243": 12, "245": 16, "246": 16}`, the
  targeting intents SET_UNIT, SET_POS and CLEAR, and the effects ADD_ORDER, QUEUE_BUILD, STOP, ACTIVATE and
  SET_STATES (below, "Effects and intents").
- `data_base` 294912, `table_base` 144, `fuel_budget` 45100000 and `size_budget` 120000 (the bases: ABI 2 and 16; the budgets: ABI 11.3 and the entry of
  `kit:wasm/modules.json` at `interfaces-v237`).
- Slot kinds:

| Slot | Kinds |
| --- | --- |
| `Apply` | `[linear, int] -> int` |
| `CreatePlayerAI`, `DestroyPlayerAI`, `UpdatePlayerAI`, `RebuildFeatureCells`, `UpdateSquads` | `[int] -> void` |
| `CreateSquads`, `FreeSquads`, `CreateSquadManager`, `FreeSquadManager` | `[block] -> void` |

- Imports, every one listed and nothing else:

| Import | Kinds | Used for |
| --- | --- | --- |
| `orders.GetOrderType` | `[int, block, block, linear] -> int` | the order kind a squad sends its units |
| `mission.GetGameType` | `[] -> int` | the build rating in a campaign match |
| `mission.GetNameSlot` | `[int] -> linear` | none of the module's slots calls it; the manifest lists it, so the module imports it |
| `mission.GetMissionParams` | `[linear] -> void` | the metal of a cell, for placement |
| `los_radar.GetMapCell` | `[int, int] -> block` | the feature cells |
| `los_radar.IsPointVisible` | `[block, linear] -> int` | a probe position |
| `los_radar.GetSeenUnitsInRadius` | `[int, linear, int, linear, int] -> int` | the enemies a probe sees |
| `weapons.FindTargetableProjectile` | `[block, int] -> block` | an interceptor's target |
| `weapons.WeaponCanReachPos` | `[block, linear, linear, int] -> int` | whether a unit can fire at the best spot |
| `economy.GetEnergyUse` | `[int] -> f64` | the energy a unit type makes or uses |
| `targeting.GetWeaponTargetUnit` | `[block, int] -> block` | the unit a weapon already aims at |
| `targeting.FindWeaponTarget` | `[block, int, int] -> block` | a new target for a weapon |
| `map.CanBuildAt` | `[block, linear, int, block] -> int` | a build position near a feature |
| `map.CanPlaceUnitFootprint` | `[block, int, linear, int] -> int` | a random placement cell |
| `services.RandomInt` | `[int] -> int` | every draw |
| `services.SimAlloc` | `[int] -> linear` | each allocation |
| `services.SimAllocTagged` | `[linear, int] -> linear` | each allocation of a squad table |
| `services.SimFree` | `[linear] -> void` | the old storage of a growing vector |
| `services.RecordSimEvent` | `[int, int, linear, int] -> void` | the build-queue sound event |
| `services.Emit` | `[linear, int] -> void` | each effect and targeting intent |

A recording shows a publish (`services.Emit`) as a line with the effect's fields in parentheses and its size in
bytes, and carries the scheduler's own names for some of the other calls: `services.ScheduleTargetingTargetUnit` is
`targeting.GetWeaponTargetUnit`, `services.ScheduleTargetingFind` is `targeting.FindWeaponTarget`,
`services.ScheduleMapCanBuildAt` is `map.CanBuildAt` and `services.ScheduleMapCanPlaceUnitFootprint` is
`map.CanPlaceUnitFootprint` (`kit:docs/module-abi.md`, "Routes in the recordings").

- Fuel: the module meters itself by rule version 1 (ABI section 11) and exports `__fuel_set` and `__fuel_get`.
  The budget is 45100000 units per tick for all of the module's slot calls together (ABI section 11.3, which also
  gives the load window, and the entry of `kit:wasm/modules.json`). The entry is not `blocked`: the game loads the module,
  so the gate judges it in the game's scenarios as well as on its recordings.
- NaNs: the module keeps the canonical-NaN rule, version 1 (ABI section 3.3, in the kit from `interfaces-v237`). Its
  build runs the kit's canonical-NaN pass, or one written from the rule, on the linked module, before or after the
  fuel pass, and last the kit pass's `--check` on the module as it ships, which must exit 0 (`specs/TEMPLATE.md`,
  section 2, "NaNs", gives the tool, its exit status and why the order does not matter). The engine's loader refuses a
  module that breaks the rule, and the module cannot count on the engine to rewrite it at load
  (`specs/engine-core.md`, section 4.9).

### Arguments outside the block

- **The event** (`Apply`'s two arguments): the address of an `AiEventHeader` in the module's memory, and the
  size in bytes of the whole event, payload included. The header is `kind` (int, offset 0) and `unit` (unsigned
  int, offset 4, a unit as its block offset, 0 for none). The payload of each kind follows at offset 8, the
  struct `kit:interfaces/ai.h` names for it, declared fields laid out at their natural offsets (no packing): all are
  four-byte fields but for WEIGHT's and LIMIT's `types[16]`, a 64-byte array of 16 words.
- **The effects** (the module's outbox): the same header followed by the payload of the kind, as section 4,
  "Effects", gives each one. The effect kinds and their sizes are the manifest's `publishes`.
- **The `StateWriter`** (`WriteState`): the engine's record writer; the slot calls it with `Begin`, `Int`,
  `Bytes` and `Handle`, whose names and field order `kit:docs/trace-format.md`, section 8.30, fixes.
- **The `Player`** (`CreateSquads`, `FreeSquads`, `CreateSquadManager`, `FreeSquadManager`) is a block offset to
  the player's record, `Player`, the same address the recording names `Player#n`.

### Events

`SIM_EVENT_BUILD_QUEUE_SOUND`: recorded when the build timer queues a build at a factory, once per unit type
queued. Its arguments, flags and phase are `kit:docs/sim-events.md`, and its terms are that page's Terms section
(`kit:docs/sim-events.md`, Terms). The module records it through `services.RecordSimEvent`, which the kit's manifest
entry lists.

### Effects and intents

The five effects the module publishes, and the three targeting intents, with their payloads:

| Kind | Payload | Fields after the header |
| --- | --- | --- |
| 96 `TARGETING_SET_UNIT` | `TargetingSetUnit` | `weapon` (int), `target` (a unit's block offset) |
| 97 `TARGETING_SET_POS` | `TargetingSetPos` | `weapon` (int), `pos` (three ints) |
| 98 `TARGETING_CLEAR` | the targeting header alone | `weapon` (int) |
| 240 `AI_EFFECT_ADD_ORDER` | `AiAddOrder` | `type`, `queue`, `target` (a unit's block offset), `hasPos`, `pos[3]`, `params[2]` |
| 241 `AI_EFFECT_QUEUE_BUILD` | `AiQueueBuild` | `type` (a unit type), `count` |
| 243 `AI_EFFECT_STOP` | `AiStop` | `all` |
| 245 `AI_EFFECT_ACTIVATE` | `AiActivate` | `bits`, `on` |
| 246 `AI_EFFECT_SET_STATES` | `AiSetStates` | `movement`, `firing` |

The targeting header is `kind`, `unit` and `weapon` (three ints, 12 bytes). A targeting intent names the
weapon as its slot, 0 to 2. ADD_ORDER's `pos` holds world coordinates with 16 fractional bits; `queue` is 0 to
replace the unit's orders that are not marked to stay and 1 to queue behind them; `params` are the order's two
arguments. Each effect is published after the module has written it, and the module's report of it carries
outcome 1.

**The limits of the effect kinds.** An effect that names no unit where its kind needs one (offset 0), a unit
offset that is not a unit, or a value outside the range its kind allows changes nothing in the subscriber and
does not trap (ozgb/btm#25). The fields each kind needs:

| Kind | The unit it names | The rest of its limits |
| --- | --- | --- |
| 96 SET_UNIT | yes | `target` is a unit or 0, and `weapon` 0 to 2 |
| 97 SET_POS | yes | `weapon` 0 to 2, and `pos` three words |
| 98 CLEAR | yes | `weapon` 0 to 2 |
| 240 ADD_ORDER | yes | `target` is a unit or 0, `hasPos` 0 or 1, `type` an order kind, `params` two words |
| 241 QUEUE_BUILD | yes | `type` a unit type, `count` positive |
| 243 STOP | yes | `all` 0 or 1 |
| 245 ACTIVATE | yes | `bits` the state bits, `on` 0 or 1 |
| 246 SET_STATES | yes | `movement` 0 to 2, `firing` 0 to 2 |

The module's own publications are never malformed: every effect names a unit it holds, and every targeting
intent the unit and slot it was made for.

## 3. State

### Owned

| Field | Type | Meaning |
| --- | --- | --- |
| `SimGlobals.g_aiCommandsEnabled` | int | the AI commands are on (1) or off (0) |
| `SimGlobals.g_playerAI[n]` | `Ref<PlayerAI>[10]`, n = player slot | each player's AI record, null when the player has none |
| `Player.ai` | `Ref<SquadManager>` | the player's squad manager, null when the player has none |
| `Player.groups` | `Ref<Squad>` | the player's ten squads, `Squad[10]`, null when the player has none |
| `Unit.group` | int | the squad a unit is in, -1 for none |

`PlayerAI` (record `PlayerAI`, 269 bytes): `owner` (a player), `index`, `centre` (`x`, `y`, `z`), `pos_41`
(`x`, `y`, `z`), `cells` (a vector of `KeyedCell`, 8 bytes each), `center` (`x`, `y` and a pad word),
`vec_65` (`BuildRatingWeights`, 3 bytes: `a`, `b`, `c`), `builders`, `counts` (a vector of short),
`vec_8d`, `weights`, `vec_ad` (`PercentByte`, 1 byte), `vec_bd`, `values` and `locked` (`UnitTypeInt`, 4
bytes), `lastTick`, `spacing0`, `offset0`, `margin0`, `spacing1`, `offset1`, `margin1` and `searchRadius`. The
recordings name the point fields `centreX`, `centreY` and `centreZ`, and a `Point16` as a pair `(x,y)`.

`SquadManager` (record `SquadManager`, 61 bytes): `player`, `index`, `countdown`, `unused_9`, `nextAction`,
`timers` (ten slots, `Ref<SquadTimer>`) and `cursor` (a unit).

`Squad` (record `Squad`, 32 bytes): `owner` (a player), `index`, two unused words, and `items` (a vector of
units, 4 bytes each). The recording calls the two unused words `spare8` and `spareC`, and the layout's `Group`
is the same record.

The ten timer slots hold these classes, by slot: 1 `BuildTimer`, 2 `AssaultTimer` (kind 3, limit 20000), 3
`EscortTimer` (other 2), 4 `ScoutTimer`, 5 `SquadTimer` (the recording's `PlainTimer`), 6 `AssaultTimer` (kind
7, limit 50000), 7 `EscortTimer` (other 6), 8 `SquadScoutTimer`, 9 `SpatialTimer`; slot 0 is empty. Every timer
has `owner` (its manager), `group` (its squad), `next` (the tick it next runs) and `player` (its manager's
index). The extra fields of each class are `AssaultTimer`: `minimum` 3, `maximum` 6, `limit`, `kind`,
`attacking`; `EscortTimer`: `other`; `SpatialTimer`: `best`, `probe` and `step` (`Vec3`) and `bestRating`.

The first word of every timer, at offset 0, holds the class word of the timer's class: the entry of the kit's
`class_words` table (`kit:layout.json`) whose `class` is the class's name, read from the table that starts the
`load_data` region (`kit:docs/module-abi.md`, "The class word table"). The slot 5 timer's class is `PlainTimer`. The
manager, the squads and the player's record have no class word.

### Read

- `Game.ticks`, `Game.difficulty`, `Game.maxUnitsSetting`, `Game.unitDefCount`, `Game.unitsPerPlayer`,
  `Game.units` (the unit table's first element), `Game.unitsEnd`, `Game.poolCount`, `Game.defs` (the unit
  definitions), `Game.players[0]` to `Game.players[10]`, `Game.features`, `Game.width`, `Game.height`,
  `Game.baseX`, `Game.baseY`, `Game.mapWidth`, `Game.mapHeight`, `Game.mapFlags`, `Game.windSpeedMax`,
  `Game.windSpeedDenominator`.
- `Player.active`, `Player.type`, `Player.index`, `Player.allied`, `Player.unitCount`, `Player.name`,
  `Player.energy`, `Player.metal`, `Player.energyIncome`, `Player.energyUsage`, `Player.metalIncome`,
  `Player.metalUsage`, `Player.energyCapacity`, `Player.metalCapacity`, `Player.unitsBegin`, `Player.unitsEnd`,
  `Player.explored`, `Player.exploredWidth` and `Player.exploredHeight` (a probe's cell, section 4).
- `Unit`: `flags`, `pos` (`x`, `y`, `z` in 16.16), `cell`, `footprint`, `def`, `player`, `playerIndex`,
  `unitDefIndex`, `group`, `list`, `buildLeft`, `motion`, `weapons` (three slots) and `activateFlags`. The
  recording names a weapon slot's fields `weapon0Def`, `weapon1Def`, `weapon2Def` and `weapon0Flags`,
  `weapon1Flags`, `weapon2Flags`.
- `UnitDef`: `count`, `ids` (a vector of unit type numbers as unsigned 16-bit values), `mobile`, `energyCost`, `metalCost`, `energymake`, `extractsMetal`, `makesMetal`,
  `windgenerator`, `minwaterdepth`, `sonardistance`, `radardistance`, `footprintx`, `footprintz`, `origin`,
  `side`, `flags1`, `flags2`, `weapons[0]` to `weapons[2]`, `weaponCategories[0]` to `weaponCategories[2]`,
  `aiWeight`, `unitname`, `name`.
- `WeaponDef.flags`, `WeaponDef.damage`, `WeaponDef.range`, `WeaponDef.index`; `UnitTypeSet.bits`;
  `Order.flags_42`.
- `MissionParams.surfaceMetal` (the `GetMissionParams` record); `SimGlobals.g_lastPlaceMetalSum` (the placement
  record the map's build tests leave); `Cell.feature`; `Feature.metal`, `Feature.flags16`.
- The recording's `rng.seed`, the generator `RandomInt` advances.

The flag bits read are the ones `kit:layout.json` names: `Unit.selectable` (0x20), `Unit.immobile` (0x20000000),
`Unit.armed` (0x80000000), `Unit.alive` (0x10000000), `Unit.killPending` (0x4000), `Unit.fireOrder` (bits 20
and 21, value 2 for fire at will), `Unit.mode` (bits 0 and 1), `UnitDef.downloadable` (flags1 bit 5), `UnitDef.canbuild` (bit 6),
`UnitDef.flying` (bit 11), `UnitDef.c08` (flags2 bit 8), `UnitDef.c04` (flags2 bit 4), `UnitDef.capture`
(flags2 bit 12), and `WeaponDef.dropped` (bit 8), `WeaponDef.commandFire` (bit 26),
`WeaponDef.paralyzer` (bit 7) and `WeaponDef.interceptor` (bit 30). The fourth argument of
`weapons.WeaponCanReachPos` is 0.

### Between ticks

The state above, and the vectors it holds, is all that carries between calls. Every comparison against time
is against `Game.ticks` as an unsigned 32-bit value at the time of the call. Nothing else is kept: the module
keeps no region of its own, and every allocation it makes is in the block and reachable from this state.

## 4. Behaviour

Within one call, only the order of import calls is observable. The block writes are compared at the end of the
call, so the order they are listed in here carries no meaning.

### `Apply(event, size)`

If `size` is below 8, nothing changes, `kind` is not read, and the result is 0. Otherwise the event's payload
must hold the whole struct of its kind (below); one that is smaller changes nothing and gives 0. A kind that is
not one of the six below (an effect kind included) changes nothing and gives 0.

| `kind` | Payload | Outcome |
| --- | --- | --- |
| 224 REACT_TO_ATTACK | `AiReactToAttack`, 16 bytes: `attacker`, `damage` | the unit reacts, 1 |
| 226 SET_SQUAD | `AiSetSquad`, 12 bytes: `squad` | the unit changes squad, 1; 0 when the squad is outside -1 to 9, or the unit or its player's squads are null |
| 227 PLAN | `AiPlan`, 12 bytes: `difficulties` | the commands are switched, 1; 0 when a bit above 3 is set |
| 228 WEIGHT | `AiWeight`, 80 bytes: `scale`, `fix`, `types[16]` | the weights are scaled, 1; 0 when the commands are off |
| 229 LIMIT | `AiLimit`, 80 bytes: `limit`, `fix`, `types[16]` | the limits are set, 1; 0 when the commands are off |
| 230 RELOAD_PROFILES | the header alone, 8 bytes | the profiles are reloaded, 1 |

An event's `unit` is a unit as its block offset; 0 is no unit. An event naming no unit where its kind needs one
(REACT_TO_ATTACK, SET_SQUAD) gives 0. The recorder's schema names the kinds and events of the module: a
recording's `a event.kind` line gives the number and its other `a event.*` lines the fields.

**REACT_TO_ATTACK.** If the unit's definition has `UnitDef.capture` (flags2 bit 12) set, its player is active
and its player is of type 2, then its squad manager's `nextAction` becomes `RandomInt(300)` plus `Game.ticks`
plus 30, the sum wrapping at 32 bits, and a STOP effect (`all` 0) is published for the unit. Otherwise nothing
changes. `attacker` and `damage` are not read.

**SET_SQUAD.** The unit leaves the squad in `Unit.group` and joins squad `squad`, as the squad move does:
- if `Unit.group` is not -1, the unit is removed from that squad's `items`: the last entry of the vector takes
  its place and the vector shrinks by one (so the order of the others is not kept); a unit that is not found
  leaves the vector alone;
- if `squad` is not -1, the unit is appended to that squad's `items`;
- `Unit.group` becomes `squad`.

**PLAN.** `SimGlobals.g_aiCommandsEnabled` becomes 1 when bit 3 (8) is set, or when the match's difficulty
selects one of the set bits: difficulty 0 and bit 0, difficulty 1 and bit 1, or difficulty 2 and bit 2. It
becomes 0 otherwise.

**WEIGHT.** For each player slot 0 to 9 whose `Player.ai` is not null, the weight scaling runs for that player:
for each unit type 1 to `unitDefCount` − 1 whose bit is set in `types`, when the type's `vec_bd` entry is 0,
`vec_ad` becomes `bx_ftol(vec_ad × scale)` clamped to 0 to 100, and, when `fix` is not 0, `vec_bd` becomes 1.
Types whose `vec_bd` entry is not 0 are left as they are, with or without `fix`.

**LIMIT.** For each player slot 0 to 9 that is active and of type 2, the limit setting runs: for each unit type 1
to `unitDefCount` − 1 whose bit is set in `types` and whose `locked` entry is 0, `values` becomes `limit`, and,
when `fix` is not 0, `locked` becomes 1.

**RELOAD_PROFILES.** For each player slot 0 to 9 that is active and of type 2, the unit tables of its
`PlayerAI` are reset (the unit-table reset, below). The profile files' reload is the engine slot `LoadProfiles`,
which the host does; no recording carries this event (section 8).

**The type set.** `types` is a set of unit type numbers: type n is bit n mod 32 of word n divided by 32, its
low five bits of n selecting the bit. Only types 1 to `unitDefCount` − 1 are looked at, so type 0 and the bits
past the last type change nothing.

### `DumpPlayerAI(player, file)`

An engine slot, from the console's AI dump command: the engine keeps its native default, which writes the
player's report to the open file. The module does not export it and no import gives it a file to write, so
nothing in this spec describes the report. The `DumpPlayerAI` calls of `ai-react.txt` are the engine's own: the
replay runs the entry's engine slots natively (`kit:docs/replay-format.md`, "Against the WASM module").

### `ResetAIPlayers()`

For each player slot 0 to 9 that is active and of type 2, the unit tables of its `PlayerAI` are reset
(the unit-table reset), then `LoadProfiles` runs.

### `LoadProfiles()`

1. Let *name* be the mission's name slot 7. Read the file it names; when there is none, read `ai\default.txt`.
   Both are read below the game's data directory, as the mission's other files are. If neither can be read,
   nothing happens in this step.
2. Run the text as profile lines (below), then release the file.
3. For each player slot 0 to 9 that is active and of type 2, run `ParseDownloadableAiWeightScripts` and then
   `ReparseAiWeightScriptsIfLimitNotSticky` for it.

**Profile lines.** The text is split at each `\n`; a line's last segment after the final `\n` is a line too.
Each line is tokenized: tokens are separated by spaces, tabs and other white space; `#` starts a comment and
ends the line; at most 20 tokens are kept; a token is cut at 126 characters in all. A line with no token does
nothing. Its first token, compared without case, selects the line's meaning:

- `plan`: `SimGlobals.g_aiCommandsEnabled` is set from the difficulties, as PLAN sets it. The word `any` counts
  only as the second token of the line (the first argument); `easy`, `medium` and `hard` count as any token
  after the first.
- `weight`: the second token names a unit type or a category, and the third, read as a number, is the scale;
  the weights are scaled as a WEIGHT event scales them. When the token is a unit type's name, the weights are
  fixed (the WEIGHT `fix` 1); when it is a category's name, they are not. A name that is neither sets no type
  and does not fix.
- `limit`: the same, with the third token read as an integer and the limits set as a LIMIT event sets them.
- any other first token: nothing. Every shipped profile holds only `plan`, `weight` and `limit` lines and `//`
  comment lines, which are lines of the other kind and do nothing.

A missing second or third token counts as an empty token: a `weight` line without one names no type and scales
by 0.

### `ParseDownloadableAiWeightScripts(player)`

`SimGlobals.g_aiCommandsEnabled` becomes 1. For each unit type 1 to `unitDefCount` − 1 whose definition has
`UnitDef.downloadable` set, when the player's `PlayerAI.vec_bd` entry for it is not 1, the definition's
`aiWeight` text is run as profile lines when it is not empty.

### `ReparseAiWeightScriptsIfLimitNotSticky(player)`

As `ParseDownloadableAiWeightScripts`, except that the test is the `locked` entry not being 1 rather than the
`vec_bd` entry.

### `CreateSquads(player)`

`Player.groups` becomes `SimAllocTagged("SQUADS", 320)`, the address stored as a block offset. Each of the ten
`squads` gets `owner` = the player, `index` = its position 0 to 9, `spare8` and `spareC` 0, and an empty
`items`.

### `FreeSquads(player)`

If `Player.groups` is not null, the ten vectors are destroyed (`SimFree` of each non-null `items` storage) and
the ten-squad allocation is freed with `SimFree`; `Player.groups` becomes null. The slot writes nothing when it
is null already.

### `CreateSquadManager(player)`

`Player.ai` becomes `SimAlloc(64)`, stored as a block offset, and the manager is written: `player` = the
player, `index` = the player's `index`, `countdown` 30, `unused_9` 0, `nextAction` 0, `cursor` null, and the
ten `timers` as section 3 gives them, each a `SimAlloc` of its class's size (20 for the four plain classes,
40 for `AssaultTimer`, 24 for `EscortTimer`, 60 for `SpatialTimer`), its `owner` the manager, its `group` the
squad of its slot, `next` 0 and `player` the manager's `index`, and its first word the class word of its class
(section 3). The `SpatialTimer`'s `best`, `probe` and `step`
become (`bx_ftol` of `Game.baseX` divided by 2 as an integer, times 65536.0, then 0, then the same with
`Game.baseY`), and `bestRating` 0.

The allocations are made in this order: the manager (64 bytes), then the timers of slots 1, 4, 5, 2, 3, 6, 7, 8
and 9 in that order, of 20, 20, 20, 40, 24, 40, 24, 20 and 60 bytes.

### `FreeSquadManager(player)`

If `Player.ai` is null, nothing happens. Otherwise each non-null timer is freed with `SimFree`, then the
manager, and `Player.ai` becomes null.

### `CreatePlayerAI(player)`

*player* is a player slot 0 to 9. The callers never pass 10, so slot 10 never gets a `PlayerAI` or a manager.

`SimGlobals.g_playerAI[player]` becomes `SimAlloc(269)`, stored as a block offset, and the record is written
in this order:

1. `owner` = the player, `index` = `player`, `centre` = (0, 0, 0), `pos_41` = (0, 0, 0), `center` =
   (`Game.width` divided by 2, `Game.height` divided by 2) with its pad word 0, `builders` 0, `lastTick` 0,
   `searchRadius` 0.
2. The placement grid, in this order, each range the argument to `RandomInt`:
   `margin0` 3; `spacing0.x` = `RandomInt(10)` + 11; `spacing0.y` = `RandomInt(3)` + 11;
   `offset0.x` = `RandomInt(spacing0.x)` − `spacing0.x` divided by 2; `offset0.y` =
   `RandomInt(spacing0.y)` − `spacing0.y` divided by 2; `margin1` 6; `spacing1.x` = `RandomInt(20)` + 14;
   `spacing1.y` = `RandomInt(3)` + 14; `offset1.x` = `RandomInt(spacing1.x)` − `spacing1.x` divided by 2;
   `offset1.y` = `RandomInt(spacing1.y)` − `spacing1.y` divided by 2. A division truncates toward zero.
3. `weights` becomes *n* bytes, all 0 (`SimAlloc(n)`); `counts` becomes *n* shorts, all 0 (2*n* bytes);
   `vec_65` becomes 3*n* bytes, all 0; `vec_ad` becomes *n* bytes, all 0; `vec_bd`, `values` and `locked`
   become 4*n* bytes each, all 0. Each vector is a fresh allocation of exactly its element size times *n*.
4. the unit-table reset (below).
5. the base weights (below), which allocates `vec_8d` as *n* bytes.

**The unit-table reset.** For each unit type 0 to *n* − 1: `weights` becomes 0, plus 40 when the definition is not
`mobile` and plus 20 when its `ids` is not null; `counts` 0; `vec_ad` 100; `vec_bd` 0; `values` −1; `locked` 0.

**The base weights.** When `vec_8d` is empty (its first run, from `CreatePlayerAI`) it is allocated as *n* bytes
of 0, and when `vec_65` is empty it is allocated as *n* three-byte entries of 0; on a later run both are
already *n* entries and their storage and contents are kept (their entry 0 included). Then for each type 1 to
*n* − 1:

- `vec_8d` becomes the low byte of its rating (below);
- `vec_65.a` becomes *x* (below), `vec_65.b` and `vec_65.c` the metal and energy ratings below.

**The type's rating** (of a definition). Let *r* be 1. When the definition extracts metal (`extractsMetal` is not 0), *r*
becomes 11. When it makes metal (`makesMetal` is not 0), *r* grows by 10. When `economy.GetEnergyUse` of the
type is below 0, *r* grows by 10. *r* becomes the integer part of *r* minus `metalCost` times the 32-bit float
−0.01 minus `energyCost` times the 32-bit float −0.002: each cost is widened to double and multiplied there by
that float widened, and each subtraction is truncated to an integer in turn (so *r* is truncated twice). *r* grows by the weapon rating below, taken as a
signed byte. The result is *r* clamped to −100 to 100 (compare with 100 first, then with −100).

**The weapon rating.** Let *r* be 1, or 11 when `UnitDef.c04` (flags2 bit 4) is set. For each of the three
weapons whose `index` is not 0, *r* grows by `damage` divided by 40 plus `range` divided by 100 plus 5, each
division truncating toward zero. The result is *r* clamped to −100 to 100, compared the same way.

**`vec_65.b`, the metal rating.** Let *m* be `metalCost` × −0.02 in double precision from the float widened,
plus 25 when the definition makes metal, converted to a 32-bit float, then plus 100 when it extracts metal (in
double). The entry is the value clamped to 0 to 100, truncated toward zero, then stored as a signed byte.

**`vec_65.c`, the energy rating.** Let *e* be `energyCost` × −0.0025, computed as a 32-bit float product and
kept as a float, minus five times the type's `economy.GetEnergyUse` value in double precision. The entry is *e*
clamped to 0 to 100, truncated toward zero, then stored as a signed byte.

**`vec_65.a`, the weight.** Let *x* be 1. It becomes 21 when `UnitDef.c04` is set. It grows by 30 when the
definition can build (`canbuild`) and `counts` is below 3. It grows by 50 when the type's
`economy.GetEnergyUse` is below 0, by 50 when the definition extracts metal, and by 25 when it makes metal. It
grows by 40 when `flags1` bit 11 is set, by 15 when `sonardistance` is not 0 and by 5 when `radardistance` is
not 0. Then *x* becomes *x* plus `energymake` clamped to 0 to 30, as a float sum truncated toward zero. When
`counts` is 0, *x* is multiplied by 4; when 1, by 2. When `minwaterdepth` is not below 0, *x* is multiplied by
3. When `Player.unitCount` is above `Game.unitsPerPlayer` divided by 2 (as an unsigned 16-bit value), *x* grows
by the type's `vec_8d` value, taken as a signed byte, divided by 2. *x* becomes 0 when `UnitDef.c08` (flags2
bit 8) is set, when `flags1` bit 24 is set, or when `windgenerator` is not 0 and `Game.windSpeedMax` is below
`Game.windSpeedDenominator` divided by 2. Finally *x* is capped at 100 and stored as a signed byte.

**The energy use calls.** For each type, `economy.GetEnergyUse` is called 4 times, or 6 times when the value
*e* above is strictly between 0 and 100; the calls are the same argument and result each time.

### `DestroyPlayerAI(player)`

For the player's `PlayerAI` record, the storage of each of its nine vectors is freed first, one `SimFree` each
(its begin offset, null for an empty vector), in the order `locked`, `values`, `vec_bd`, `vec_ad`, `weights`,
`vec_8d`, `counts`, `vec_65`, `cells`; then the record is freed with `SimFree` and the entry
`SimGlobals.g_playerAI[player]` becomes null. A null entry is left alone.

### `UpdatePlayerAI(player)`

Let *p* be `SimGlobals.g_playerAI[player]`. When it is null, nothing happens. Otherwise, when `Game.ticks` is at
least `lastTick` + 30 (unsigned), the slot:

1. refills the unit tables (the unit-list refresh, below), sets `lastTick` to `Game.ticks`, and
2. when `RandomInt(30)` is 0, runs the base weights.

Nothing else is written, and no other import is called.

**The unit-list refresh.** `builders` becomes 0, every `counts` entry 0, and the sums *x*, *y*, *z* and *w* below
0. For each unit from slot 1 of the unit table through `Game.unitsEnd` inclusive: the unit counts when it is
ready, that is, its `Unit.alive` flag is set and `Unit.killPending` is clear. A unit whose player the owner is
not allied with is skipped; of the rest, only a unit of the owner's own player whose `buildLeft` is exactly 0.0
counts: its `counts` entry grows by 1; when its definition's `ids` is not null, `builders` grows by 1; and the
four sums take the unit's `weights` entry as a signed byte *c*: *w* grows by *c*, *x* by +`pos.x` × *c*, *y* by
+`pos.y` × *c* and *z* by +`pos.z` × *c*, each scaled by 2^−16, and each sum is rounded to a 32-bit float after
every unit. Then, when *w* is not 0, each of *x*, *y* and *z* is divided by *w* (a 32-bit float division).
`centre` becomes (`bx_ftol` of *x* times 65536.0, the same for *y* and *z*). The other fields are not
written.

### `RebuildFeatureCells(int player)`

`PlayerAI.cells` becomes empty, then is filled with one `KeyedCell` for each map cell, in map order: for each
row *y* from 0 to `Game.height` − 1, the row's cells are read with `los_radar.GetMapCell(0, y)`, and for each
*x* from 0 to `Game.width` − 1, a cell whose `Cell.feature` is below 0xfffb (as an unsigned 16-bit value) refers
to a feature; when that feature's `metal` is not 0.0 and its `flags16` has bit 0x200 set, `(x, y)` and the
feature's `metal` are appended to the vector. Pushing grows the vector as section 5 says.

### `UpdateSquads(player)`

Let *m* be `Player.ai`; when it is null, nothing happens. A player with a manager always has a `PlayerAI`, as the
two are created together and neither is destroyed while the timers run; what the timers do for a manager whose
`g_playerAI` entry is null is not defined by this spec. Then:

- when the player is active and of type 2: *m*'s `countdown` decreases by 1; when it is 0 or below, it becomes
  30 and the assignment pass runs; then, for each timer slot 0 to 9 whose timer is not null and whose `next` is at
  most `Game.ticks` (unsigned), that timer runs; then the cursor pass with force;
- otherwise only the cursor pass without force.

**The assignment pass.** For each unit of the player's own range, from `unitsBegin` through `unitsEnd` inclusive,
whose `Unit.selectable` flag is set:

- publish SET_STATES with `movement` 1 when the definition's `UnitDef.capture` (flags2 bit 12) is set and 2
  otherwise, and `firing` 2; and
- when `Unit.group` is 0, put the unit in a squad as the squad move does, by these tests in order: a structure (`Unit.immobile` set) joins squad 5 when `Unit.armed` is set and squad 1
  otherwise; else a builder (`flags1` bit 6) joins squad 4; else a flying unit (`flags1` bit 11) joins squad 8;
  else a unit whose definition's `minwaterdepth` is above 0 joins squad 7; else an armed unit joins squad 3;
  any other unit is left as it is: its `Unit.group` stays 0 and no squad's `items` changes.

A unit whose `Unit.group` is 0, the value a unit is made with, is tested, and every other unit (a squad of its
own, or -1) keeps what it has. Every selectable unit gets
SET_STATES on every assignment pass.

**The cursor pass.** The manager walks a slice of the player's units, one step per iteration, for
`i` from 0 through `Game.maxUnitsSetting` divided by 30 inclusive:

1. The cursor steps: when it is not null and not equal to `unitsEnd`, it moves to the next unit; otherwise it
   becomes `unitsBegin`.
2. When the unit under the cursor is a unit (`unitDefIndex` not 0), finished (`buildLeft` 0.0), armed
   (`Unit.armed`) and its firing state is fire at will (`Unit.fireOrder` value 2), each of its three weapon
   slots is considered: a slot whose `flags` has bits 1 and 4 (0x2 and 0x10) set, whose weapon is not
   `dropped`, and whose weapon is not `commandFire` unless `force` is not 0.
3. For such a slot, the target is `targeting.GetWeaponTargetUnit(unit, slot)`; the module also reads
   `Unit.weapon0Flags`, `Unit.weapon1Flags` and `Unit.weapon2Flags` for the slot's flags. A target that is the
   unit's ally (`Player.allied` of the target's player), or whose type is in the slot's
   `weaponCategories` set, or that is paralysed (`activateFlags` bit 0x10) and shot at by a `paralyzer`,
   counts as no target.
4. With no target, the slot is retargeted (below).

**Retargeting one slot.** When the slot's weapon is an `interceptor`, the projectile
`weapons.FindTargetableProjectile(unit, slot)` is the new aim: when there is one, publish SET_POS for the unit
and slot with the projectile's `position`; otherwise publish CLEAR. For a weapon that is not an interceptor,
when the unit's firing state is fire at will, `targeting.FindWeaponTarget(unit, slot, 1)` picks a unit: when it
gives one, publish SET_UNIT for the unit and slot with it; otherwise publish CLEAR. The two targeting queries
are synchronous: the engine delivers targeting's inbox before each call.

### The squad timers

Each timer's run below sets its own `next` and may give orders; the plain timer of slot 5 does nothing at all.

**Giving a squad orders.** Some timers give orders to a squad, one order per unit, over the units of the
player's own range from `unitsBegin` through `unitsEnd` inclusive whose `unitDefIndex` is not 0 and whose
`Unit.group` equals the squad's `id` (the order of that range is the units' order): for each, the order kind
comes from `orders.GetOrderType`, asked with the timer's mode, that unit, the target and the position as its
arguments, and an ADD_ORDER effect is published for the unit with that kind, the timer's queue argument, the
target (a block offset, or none), the position (when one is given) and the timer's two extra arguments. Other
timers give their orders by walking their squad's `items` instead: the same units start in it, but a unit that
left the squad's vector was replaced by its last entry, so the vector's order and the range's differ.

**A direction of a length.** A direction of angle *a* and length *s* is the vector
(`−S(a, s)`, 0, `−C(a, s)`) with S and C section 5's scaled sine and cosine.

**`BuildTimer`.** `next` becomes `Game.ticks` + 30. For each unit of its squad's `items`: when the unit is a
structure, alive and not dying (its `Unit.immobile`, `Unit.alive` and `Unit.killPending` flags), and:

- its definition makes metal: when the player's `metal` doubled is below its `energy` and the player's
  `energyIncome` − `energyUsage` is above 0, one `RandomInt(5)` draw is made, and ACTIVATE is published for the
  unit with `bits` 1 and `on` 1 when the draw is not 0 (nothing is published when it is 0). When the doubled
  metal is not below the energy, no draw is made and ACTIVATE is published with `bits` 1 and `on` 0. (The
  doubled metal's test comes first, so the draw is made only inside it and only with a positive income.)
- otherwise, when the definition builds (`count` not 0) and the unit has no orders (`Unit.list` is null):
  the build choice (below) gives a unit type; when it is not 0, publish QUEUE_BUILD for the unit with
  `count` 1 and record `SIM_EVENT_BUILD_QUEUE_SOUND` with the unit's `playerIndex` and 1.

The draw (`RandomInt(5)`) happens before the ACTIVATE and only on that path.

**`ScoutTimer`.** `next` becomes `Game.ticks` + 90. Let *base* be the player's base position: its `PlayerAI`
`centre` (the base position), a `Vec3` of 16.16 coordinates. Two passes over the squad's `items`:

1. Build units. A unit with `count` not 0, whose definition is not a `capture` unit, or is one while
   `PlayerAI.builders` is below 5 and `Game.ticks` is at least the manager's `nextAction` (unsigned), and whose
   first order (the one `Unit.list` points to; later orders are not looked at) has the bit of value 8 of
   `Order.flags_42` clear (a unit with `Unit.list` null passes): the build choice
   gives a type; when it is not 0, the build position search (below) runs for the unit, with the unit's own
   position (`Unit.pos`, all three coordinates) as its start position, and gives a result and, on success, a
   position, whose x and z are the search's and whose y is 0 (a position is made afresh for each unit, and a
   search that fails leaves it (0, 0, 0)); for a `capture` unit, *base*'s y becomes that position's y whether or
   not the search succeeded, and the position is rejected when the length of the vector from *base* to it is
   above `((Game.mapWidth + Game.mapHeight) / 3) << 16` (a 16.16 length, compared with a 16.16 bound, not with a
   whole number of map units); when the position is accepted, publish
   ADD_ORDER with `GetOrderType(14, unit, null, pos)`, queue 0, the position, and `params` the type and 1.
2. Movement. A unit with no orders or whose first order has the bit of value 0x4000 of `Order.flags_42` set,
   and that is not a `capture` unit, or is one while `builders` is 5 or more:
   - a `capture` unit: *base*'s y becomes the unit's y, *d* is the vector from the unit to *base*, and the
     target becomes *base* plus *d* (so twice *base* minus the unit's position), except that when *d*'s length
     is above 0x2800000 the target is *base* plus a direction of length 0x2800000 at a fresh
     `RandomInt(0x10000)`. Publish ADD_ORDER for the unit with `GetOrderType(2, unit, null, target)`, queue 0,
     that position; then a second ADD_ORDER with `GetOrderType(9, unit, null, base)`, queue 1, and *base*.
   - otherwise: the target begins as *base* (with its y as the last pass left it). The vector from the unit to
     *base* is its move: when the move's length is below 0x1400000, the target becomes the unit's position plus
     it, where a length below 0x100000 replaces the move with a direction of length 0x1400000 at a fresh
     `RandomInt(0x10000)`, and any other length scales the move to a length of 0x1400000 (a fixed-point
     quotient and a fixed-point product, section 5). Publish ADD_ORDER for the unit with
     `GetOrderType(9, unit, null, target)`, queue 0, the target.

**`EscortTimer`.** `next` becomes `Game.ticks` + 150. When its squad and the squad of the timer it escorts
(`other`) both have units, and that other timer's average position gives one, every unit of the player's range
in that squad (the range walk above) is given orders there, with mode 2, queue 0, no target, that position,
and the two extra arguments 0.

**`AssaultTimer`.** `next` becomes `Game.ticks` + 300. The squads are rebalanced first (below). Then, when the
squad has units:

- when its size is at most `minimum`, or `attacking` is 0 and its size is below `maximum`, and the average
  position of the squad of timer 5, else of timer 1, else of timer 4 (the first that gives one) gives a position:
  `attacking` becomes 0 and the squad's units of the player's range are given orders there with mode 2, queue 0,
  `params` 160 and 0, and the timer ends;
- in every other case, including that condition with none of the three squads giving a position, `attacking`
  becomes 1, the squad's average position gives a position, the nearest enemy gives
  one, and, when it does, the squad's units of the player's range are given orders against it: mode 3, queue
  0, the target, no position, `params` 0 and 0.

**The assault rebalance** (with the other timer, the one in manager slot `kind` whose squad is squad `kind`,
and `limit` this timer's):
when the other timer is not this one, and this squad is empty while the other is not, the other squad's first
unit joins this squad. Then the sums of the squad's units' whole x and z give *cx* and *cz*, each divided by
the squad's size, and:

- while the squad has more than one unit, the unit with the strictly largest squared distance from (*cx*,
  *cz*) (the first such unit when two are equal) leaves for the other squad when that distance is at least
  `limit` times the squad's size; the sums and the mean are recomputed after each move, and the two sums lose
  the whole x and z of the unit now in the moved unit's place in the squad's vector, not of the moved unit (the
  move replaced it with the vector's last entry);
- then each unit of the other squad whose squared distance to (*cx*, *cz*) is below `limit` times the size this
  squad had when the scan began joins this one, in the order the other squad's vector holds them (the scan
  collects them before any of them moves).

A unit moves between squads as the squad move does (`Apply`'s SET_SQUAD steps).

**`SquadScoutTimer`.** `next` becomes `Game.ticks` + `RandomInt(900)` + 30. Then:

- when the squad has fewer than 5 units, let *base* be the player's base position. When *base*'s x and z
  whole parts are both 0, the squad's average position gives a position and the nearest enemy gives an enemy:
  the squad's units of the player's range are given orders with mode 9, queue 1, no target, that enemy's `pos`
  as the position, and `params` 0;
  when there is no enemy the timer returns and sends nothing (quirk Q1). Otherwise *n* is `RandomInt(2)` + 2
  and *w*, *h* are `Game.baseX` and `Game.baseY` divided by 8; for *i* from 0 to *n* − 1 a destination is
  built from *base* by adding `(RandomInt(w) − w / 2) << 16` to x and `(RandomInt(h) − h / 2) << 16` to z,
  keeping y; the first destination is sent with mode 2 and the others with mode 9 (queue 0 for the first,
  1 for the rest), no target and `params` 0, over the same range walk;
- otherwise (5 units or more) a destination is chosen: `dest.y` is 0; when `RandomInt(2)` is not 0, x is
  `RandomInt(baseX) << 16` and z is `(baseY − 1) << 16` when `RandomInt(2)` is 0 and 0 when it is not;
  otherwise x is `(baseX − 1) << 16` when `RandomInt(2)` is 0 and 0 when it is not, and z is
  `RandomInt(baseY) << 16`. The squad's units of the player's range are given orders there with mode 9, queue 0,
  no target, `params` 0.

**`SpatialTimer`.** `next` becomes `Game.ticks` + `RandomInt(150)` + 30. When the squad is empty the timer
ends. Otherwise:

- when `RandomInt(10)` is 0, `probe` becomes `best`, `step` becomes a direction of length 0x1400000 at a
  fresh `RandomInt(0x10000)`;
- `probe` grows by `step`, componentwise with 32-bit wrap;
- when the probe's position is visible to the player (below), *r* becomes the total of the seen units'
  ratings there (below) with a range of 0xa0, and when `RandomInt(r)` is above `RandomInt(bestRating)`, `bestRating` becomes *r* and `best`
  the probe;
- for each unit of the squad's `items` whose definition has `UnitDef.c04` set, when the unit has a motion, or its
  weapon can reach `best` (`weapons.WeaponCanReachPos` from the unit's position), `GetOrderType(3, unit, null,
  best)` gives a kind; when it is not 0, publish ADD_ORDER for the unit with it, queue 0, the position
  `best`, `params` 0 and 0.

The probe is visible when `Game.mapFlags` bit 1 (value 2) is set and the player's explored map has the probe's
cell, or, with the bit clear, when `los_radar.IsPointVisible(player, pos)` says so. The explored map's cell is
the probe's whole x divided by 32, and its whole z minus half its whole y, that difference divided by 32; each
is compared as unsigned against the player's
explored width and height, and the byte at the row times the width plus the column is the answer.

### WriteState(writer)

The engine slot the harness calls once per dump. It writes record 43, never hashed, as
`kit:docs/trace-format.md`, section 8.30, gives it, with these orders:

- the `commandsEnabled` line, then the `count` line, then each squad manager's `player`, `countdown`,
  `nextAction` and the ten timers' next ticks, over player slots 0 to 10 inclusive (the count line counts the
  same range);
- then, for each player slot 0 to 9 whose `PlayerAI` is not null, a record with the `PlayerAI` table's scalar
  fields in order and, after them, the nine vectors `cells`, `vec_65`, `counts`, `vec_8d`, `weights`, `vec_ad`,
  `vec_bd`, `values` and `locked`, each as its element count and its bytes (the order the table itself lists
  them in is not this order);
- then, for each player 0 to 9 with a manager, the manager's fields and, for each non-null timer, its class and
  fields;
- then, for each player 0 to 9 with squads, each squad's fields and its unit vector.

The field names, their order and the timer classes are the kit's: `kit:data/trace_schema.json`'s `PlayerAI`,
`SquadManager`, `Squad`, `SquadTimer` and each timer class, and `kit:docs/trace-format.md`, section 8.14, for the
classes.

### Definitions the slots share

**The build choice.** Given a player and a unit, `chosen` is 0 and `total` 0. For each of the definition's build
entries, `ids[0]` to `ids[count − 1]`: the build rating of that type (below); when it is above 0, it grows
`total` and, when `RandomInt(total)` is below the rating, `chosen` becomes the type. When `chosen` is not 0 and
its definition's `side` differs from the building unit's definition's `side` (a byte compare of the two
strings), `chosen` becomes 0. The result is `chosen`.

**The build rating.** Given a player and a unit type: 0 when the player's `energy` is below 50.0; else 0 when
its `metal` is below 25.0; else the game type is asked (`mission.GetGameType`), and the rating is 0 when it is 1
and the type's `flags1` bit 5 is set. The game type is asked for every type whose player passes the first two
tests, whether or not the type is at its limit, and only then is the limit tested: 0 when `counts` of the type
is not below the type's AI limit. Otherwise:

- *e* = max(0, (min(1000, *energyCapacity*) − *energy*) × 0.125), truncated; *m* = max(0, (min(500,
  *metalCapacity*) − *metal*) × 0.25), truncated, with the two capacities converted from float to int first;
- *m* grows by 20 when `metalIncome` − `metalUsage` is below 1.0, *e* by 20 when `energyIncome` − `energyUsage`
  is below 1.0;
- *e* grows by 100 when `energyIncome` is below 50.0, else by 10 when it is below 200.0; *m* grows by 100 when
  `metalIncome` is below 3.0, else by 20 when it is below 5.0;
- *m* becomes *m* clamped to 0 to 100; *e* becomes *e* − *m* clamped to 0 to 100; *n* becomes 100 − *m* − *e*
  clamped to 0;
- the rating is (*n* × `vec_65.a` + *m* × `vec_65.b` + *e* × `vec_65.c`) × `vec_ad` all divided by 10000, with
  the products and the sum wrapping at 32 bits and the division truncating toward zero.

The type's AI limit is 1 (unlimited) when its `values` entry is −1, and otherwise `counts` compared as below
the `values` entry.

**The build position search.** Given a player, a start position (all three of its coordinates) and a unit type,
and returning a cell: let *r* be `PlayerAI.searchRadius` and *maximum* the larger of `Game.baseX` and `Game.baseY`; when *r* is below
*maximum*, *r* grows by 160 and is stored. The position to search from is the start moved toward
`PlayerAI.centre` by at most `r << 16` (section 5, "A position moved toward another": the centre itself when it is
no farther than the limit). The mission's `surfaceMetal` is read with
`mission.GetMissionParams` here:

- when the type extracts metal and `surfaceMetal` is below `RandomInt(255)`, the cell is found near the
  player's cached cells (the feature placement search, below), with a range of *r* × 4;
- otherwise the cell is found by a random placement (the random placement search, below), with a range of *r*.

On success the cell is turned into a world position (section 5, "Cell coordinates"), `searchRadius` becomes 0,
and the result is 1; on failure the result is 0 and nothing is written but `searchRadius`.

**The random placement search.** Given a unit type, a position, a range and an output cell: the mission's
params are read again with `mission.GetMissionParams` (a second call of the import, once and before the first
attempt; the feature search makes none). Then up to 30 attempts, each: the distance is
`RandomInt(range) << 16`, the angle `RandomInt(0x10000)`, the candidate is a direction of that angle and
length from the position; the cell is the candidate in cell coordinates (section 5). With the spacing, offset
and margin of the type's water class
(`spacing0`, `offset0` and `margin0` for a land type, `minwaterdepth` below 0; the `1` fields otherwise) the
cell's x becomes its x divided by the spacing's x, times the spacing's x, plus the offset's x, plus a draw of
the spacing's x minus the margin minus `footprintx`; its y the same with `spacing.y`, `offset.y` and
`footprintz`; each result is stored
back in the cell's signed 16-bit coordinate, so it wraps. The attempt succeeds when the footprint test of
`map.CanPlaceUnitFootprint` (the type, 0, the cell and 1 as its arguments) is not 0 and
`SimGlobals.g_lastPlaceMetalSum` is at most `surfaceMetal × footprintz × footprintx × 2` (the products
wrapping at 32 bits); the cell is then the result.

**The feature placement search.** Given a unit type, a position, the player's cell list, a range and an output
cell: when the list is empty there is no result. The cell of the position is found (section 5), and the cells
of the list whose squared distance from it is at most `range × range` are kept, each with a key of minus that
distance, in the order the list holds them. They are taken nearest first, by the heap order section 5 gives.
For each, its cell is shifted by `−((footprintx − 3) / 2)` in x and `−((footprintz − 3) / 2)` in y, its squared
distance from the position's cell is computed, and the search stops once that distance is above the first
accepted cell's distance plus 160. A cell is accepted when the build test of `map.CanBuildAt` (the type, the
cell, 0 and 0 as its arguments) is not 0 and `SimGlobals.g_lastPlaceMetalSum` is above the best so far, the best
starting at 0 (so a placement record of 0 or less is never accepted), a higher placement record replacing it.
With no accepted cell the result is 0.

**The ratings in range.** For a player, a position and a radius in whole map units: `los_radar.GetSeenUnitsInRadius`
gives the count of seen enemy units within it, into a buffer of 64 entries (the radius it compares against each
unit's x and z squared, the same rule as the nearest enemy below); when the count is above 64 the import is called again with a
buffer of `count` entries. The result is the sum, wrapping at 32 bits, of the `vec_8d` entries of those units'
types, each taken as a signed byte.

**The nearest enemy.** For a position: the nearest unit of another player that the player is not allied with,
over player slots 0 to 9 whose player is active, of type 1, 2 or 3, whose index is not 10 and that the player is
not allied with, and over their units from `unitsBegin` through `unitsEnd` inclusive. A unit counts when it is
alive, its `Unit.mode` is not 2, bit 15 of `Unit.flags` (`Unit.unknown_110_15`) is clear and its `activateFlags`
bit 0x4 is clear. The distance is `((dx × dx) >> 32) + ((dz × dz) >> 32)` with dx and dz the position's x and z
minus the unit's (arithmetic shifts, then the sum), and the smallest distance wins; no unit gives null.

**The average position.** With *n* the squad's unit count: 0 when it is 0; otherwise the sums of the units'
`pos.x`, `pos.y` and `pos.z` whole parts (their high 16 bits), each divided by *n* and shifted left 16 bits, and
1.

### Import results

The result of each import is read or ignored as follows; no import's result can make a call fail but those the
tables above name.

- `services.SimAlloc` and `services.SimAllocTagged` give the address stored; the block's refusal to hold an
  allocation ends the game (ABI 13), so no call tests for a null one. `services.SimFree` has no result.
- `services.RandomInt` gives each draw whose use section 5 lists.
- `economy.GetEnergyUse` gives the energy figure whose sign and value section 4 reads.
- `mission.GetGameType` counts only when it is 1. `mission.GetMissionParams` only writes the record.
- `los_radar.GetMapCell` gives the row read. `los_radar.IsPointVisible` gives the visibility, and
  `los_radar.GetSeenUnitsInRadius` the count of units it wrote.
- `weapons.FindTargetableProjectile` and `targeting.GetWeaponTargetUnit` answer null for none, and
  `targeting.FindWeaponTarget` for no target; `weapons.WeaponCanReachPos` gives the reach.
- `map.CanBuildAt` and `map.CanPlaceUnitFootprint` give the fit and leave the placement record the caller reads
  as `SimGlobals.g_lastPlaceMetalSum`.
- `orders.GetOrderType` gives the kind: an order to a squad's units publishes the effect whatever the kind is,
  and the spatial timer publishes it only when the kind is not 0.
- `services.Emit` has no result.

### `Apply`'s effects on the block, and nothing else

The module writes no state of another subsystem: its effects reach orders and units through the engine's
handlers, and its targeting intents through targeting's. The state it writes is the state of section 3.

## 5. Exactness

- **Random draws.** Every draw is `services.RandomInt`, whose generator is the recorded `rng.seed`; it is not a
  game logic stream, and `rng.main` and `rng.load` are never advanced by this module. A range below 2 is still
  a call: the import returns 0 and leaves the generator alone. A draw of range *r* gives a value from 0 to *r* − 1. The draws, in order:
  - `CreatePlayerAI`: 8, with ranges 10, 3, the new `spacing0.x`, the new `spacing0.y`, 20, 3, the new
    `spacing1.x` and the new `spacing1.y` (section 4's order);
  - `UpdatePlayerAI`: one of range 30, after the unit tables are refilled;
  - `BuildTimer`: one of range 5 per metal maker that passes its energy test;
  - `ScoutTimer`: one of range 0x10000 in each of the two places section 4 names;
  - `SquadScoutTimer`: one of range 900; then, for a squad of fewer than 5 units and a base that is not the
    origin, one of range 2 and then a draw of range `Game.baseX / 8` and one of `Game.baseY / 8` per
    destination; or, for 5 units or more, one of range 2 and then either `Game.baseX` and 2 or 2 and
    `Game.baseY`, as section 4 gives the branches;
  - `SpatialTimer`: 150, then 10, then 0x10000 when the probe is turned, then two of range *r* and
    `bestRating` (in that order) when the probe is visible;
  - the build choice: one of the running total per build entry with a positive rating, in entry order;
  - the build position search: one of range 255 when the type extracts metal (and then the random placement
    search's draws when that draw sends the search there instead of to the features);
  - the random placement search: 30 attempts of four draws each, in the order distance, angle, x offset and
    y offset, stopped by the first accepted cell;
  - `Apply`'s REACT_TO_ATTACK: one of range 300, after the tests.
- **`RandomInt`'s value.** Every draw advances the generator the services interface gives it, recorded as
  `rng.seed`, and gives a value in `[0, range)`; the game logic streams are not touched.
- **Integers.** Fields are 32-bit two's complement unless the table says otherwise. Sums, products and left
  shifts wrap at 32 bits; `>>` is an arithmetic shift (it floors a negative value); `/` truncates toward zero.
  Tick comparisons are unsigned 32-bit. A 16-bit field is sign-extended when read, or zero-extended when it is
  unsigned, and a store truncates to the field's width. A conversion to a signed byte keeps the low eight bits;
  a read of an unsigned byte as `char` is a signed byte. A `Point16` stores each coordinate as a signed 16-bit
  value, wrapped.
- **Fixed point.** A world position is 16.16: whole units in the high 16 bits. `x << 16` wraps; `x >> 16` floors;
  a fixed-point product of *a* and *b* is their 64-bit product shifted right 16, floored, and kept as a signed
  32-bit value; a fixed-point quotient of *a* by *b* is *a* shifted left 16 in 64 bits, divided by *b* and
  truncated toward zero, kept as a signed 32-bit value. A length is
  `bx_ftol(bx_sqrt(x × x + y × y + z × z))` with the three coordinates widened to double, each product and each
  addition a double operation in that order, and `bx_sqrt` the correctly rounded square root (`kit:runtime/bitexact.h`).
  A unit's whole position is the high half of each coordinate.
- **Floating point.** `bx_ftol` truncates a double toward zero to a 64-bit integer and keeps its low 32 bits; a
  NaN, an infinity or a magnitude of 2^63 or more gives 0 (`kit:runtime/bitexact.h`). Where a value is a 32-bit
  float, each operation is rounded to 32 bits: the unit-list refresh's four sums, the base weights' `cost` and
  the `b` and `c` ratings, and the build rating's capacity terms. A double operation is correctly rounded to 53
  bits. A float converted to an integer is widened to double first.
- **The metal and energy ratings** (section 4) are computed in double from the floats widened, each clamp's
  bounds converted to the argument's type by the comparison, and the truncation to an integer happens before
  the store to the signed byte. A value outside the byte's range keeps its low eight bits.
- **A position moved toward another.** With `d` the vector to the destination, *L* its length (above) and *m*
  the limit: when *m* is at least *L* the result is the destination; otherwise `d` is scaled by
  (`m << 16`) / *L* (a fixed-point quotient) and added to the start.
- **The sine and cosine.** S and C are the scaled sine and cosine of
  `kit:runtime/vectors/README.md`, "Scaled sine and cosine": the entry of the 512-entry table is
  `((angle + 32) >> 7) & 511` for the sine and `((angle + 0x4020) >> 7) & 511` for the cosine, the angle taken as
  an unsigned 16-bit value, and the result is `(entry × scale + 4096) >> 13`, computed in 64 bits and kept as its
  low 32 bits. The table itself is that page's "Sine table".
- **Vectors.** A vector is 16 bytes: a pad byte and three block offsets (begin, end, capacity). A push that has
  no room allocates `element size × (size + max(1, size))` bytes with `SimAlloc`, copies the elements, frees the
  old storage with `SimFree` and keeps the new as begin, end and capacity; so a vector grows 0, 1, 2, 4, 8, ...
  elements. `Resize(n)` from empty is one allocation of `n × element size`; a resize downwards keeps the
  storage. `Clear` destroys the elements and keeps the storage.
- **Allocations.** Every allocation's size is exactly the element size times the count, or the record's size
  (269 for `PlayerAI`, 61 for `SquadManager`, 32 for a `Squad`, 20, 24, 40 or 60 for a timer, 320 for the ten
  squads). `SimAlloc` returns zeroed memory, so a field a call does not write is 0. These are the only
  allocations: a work area for a call (a list of cells, of units or of seen units) is made in the module's own
  memory, never with `SimAlloc`, which a recording would show.
- **Sizes of the work areas.** The lists of one call (feature cells, seen units, the units an assault rebalance
  moves) have no bound in the behaviour. The recordings reach at most 4 feature cells and 80 seen units, so no
  recording shows a list far larger than that. A module holds these lists in its own memory, inside its window
  (ABI 2.2), and what it does with a list its window cannot hold is not defined by this spec.
- **Addresses.** A unit, player, squad or manager is stored in a `Ref` as its block offset: its address minus
  the data word `g_blockBase`. Offset 0 is null, and a null pointer is stored as offset 0. A loaded offset is
  the address the block base gives it.
- **Cell coordinates.** A world position's cell is its x minus the type's `origin.x` shifted left 19, plus
  0x80000, shifted right 20 (arithmetic), and its z minus `origin.y` shifted left 19, plus 0x80000, shifted
  right 20; each is a signed 16-bit value, so a value outside that range wraps. `UnitDef.origin` shares its two
  words with `footprintx` and `footprintz` (`kit:layout.json` gives them the same offset), so the origin a cell is
  measured from is the unit type's footprint. A cell becomes a world position with x = (`origin.x` + 2 × cell x)
  shifted left 19 and z = the same with cell y; its y is not written.
- **The visit order of equal keys.** The feature placement search visits its kept cells by a max-heap on their
  key. Sifting an entry down from a hole over a length *n*: with the hole at *h* and *k* = 2*h* + 2, while *k*
  is below *n* the larger of the children *k* − 1 and *k* moves into the hole (the right one, *k*, unless it is
  below the left), and the hole moves to it; when *k* equals *n* the single left child *k* − 1 moves up and the
  hole moves to it; then the entry sifts back up from the hole while the entry above it is below it. Building
  the heap sifts each index from half the list's size down to 0 that way. Each visit takes the first entry and
  sifts the last entry down from the first over the list without its last entry.
- **Comparisons of `Game.ticks`.** `next` and `lastTick` are unsigned 32-bit; a timer runs when `next` is at
  most `Game.ticks` as unsigned values, and `UpdatePlayerAI` recomputes when `Game.ticks` is at least `lastTick`
  + 30 as unsigned values.

## 6. Quirks

- **Q1. The squad scout's null enemy.** When a squad of fewer than 5 units has the origin as its rally point
  and there is no enemy on the map, 3.1c sends the squad to the position of a null unit. The timer returns
  without sending anything, which is the `ai.patrol-null-enemy-skip` quirk's behaviour; the module has no way to
  read the flag, so it always returns, and the reference's crash on that path is not defined by this spec. No
  recording reaches it.
- **Q2. The scout's base height.** `ScoutTimer`'s first pass writes the y of the position it last tried to
  build at into the base position's y, and the second pass's move for a non-capture unit uses that y. The x and
  z of the base are unchanged.
- **Q3. The metal maker's draw.** `BuildTimer` draws `RandomInt(5)` only when the player's energy is more than
  twice its metal and its energy income is above its usage; the ACTIVATE-off branch of the same test makes no
  draw.
- **Q4. `plan any`.** In a profile line, `any` counts only as the second token; in the console's own parsing
  the same rule holds. A `plan hard any` line in a medium match therefore leaves the commands off, while
  `plan any hard` turns them on for every difficulty.
- **Q5. A sticky weight.** A profile `weight` or `limit` line whose second token is a unit type's name fixes the
  affected entries (`fix` 1); one whose token is a category's name does not (`fix` 0).
- **Q6. The commands switch per line.** Every `plan` line replaces the switch with the bits its own words give,
  so the last `plan` line of a profile decides, and a line with no difficulty word turns the commands off.
- **Q7. A reset clears the limits.** Resetting the unit tables sets every `vec_bd`,
  `values` and `locked` entry back, so a reloaded profile starts from unlimited values and unlocked entries.
- **Q8. Only group 0 is replaced.** A unit is placed in a squad only while its `Unit.group` is 0, the value a
  unit is made with; a unit moved to squad -1 keeps -1 and is never placed again, and a unit whose `Unit.group` is
  0 that matches none of the tests stays at 0. The ten squads are numbered, not typed: the timers' squad
  numbers are conventions of the default.
- **Q9. `Unit.armed`, not the definition's flag.** Squad assignment's armed test reads `Unit.armed`, the bit set
  when the unit was made from a type with a weapon, not the definition's `flags1` bit.
- **Q10. A countdown that is not reset.** Only a player that is active and of type 2 decrements the manager's
  `countdown`; a player of another kind keeps its value and never assigns squads, while its weapon retargeting
  still runs.
- **Q11. Circles are measured without y.** The nearest enemy and the count of a squad's units within a radius
  measure distance in x and z only, each square shifted right 32 bits before use, so a horizontal distance is in
  whole map units. The assault rebalance also measures x and z only, but works on the whole parts and does not
  shift.
- **Q12. The cursor's slice.** The cursor pass looks at `maxUnitsSetting / 30 + 1` units per call, starting
  after the manager's `cursor`, so a player's units are retargeted over several ticks.
- **Q13. The energy use's call count.** For a unit type whose energy-rating argument lies strictly between 0 and
  100, the base weights make `economy.GetEnergyUse` six times; every other type takes four. A module that
  calls it once per rating would diverge from the recording on that type.
- **Q14. `values` starts unlimited.** A fresh `PlayerAI` has every `values` entry −1, which the limit test
  reads as unlimited, and `vec_ad` 100, so a type's build rating starts at full weight.
- **Q15. The origin is the footprint.** A unit type's `origin`, which a cell is measured from and a cell becomes
  a world position from, is the same two words as `footprintx` and `footprintz`: the placement searches put a
  cell on the footprint's lattice.

## 7. Examples

From `kit:tests/replay/ai/` of the kit. Calls are given by tick and slot; the arguments and the recorded results
are quoted exactly.

The replay gate compares each call's imports (their order, arguments and results), the slot's own arguments and
result, and the fields `kit:data/replay_schema.json` lists in that slot's read and write sets
(`kit:docs/replay-format.md`); a field the schema does not list for a slot is not compared, and an effect only as the
publish's outbox and size. So the examples below are what the gate can see.

**The squads**, `console-sight.txt`, call at tick 0 of `CreateSquads` (`a player Player#0`):
`i services.SimAllocTagged "SQUADS" 320` gives the ten-squad table; `Player#0.groups` becomes
`Player#0.groups[0]`, and squad 0 has `owner` `Player#0`, `index` 0, `spare8` 0, `spareC` 0 and empty `items`.

**The manager**, `console-sight.txt`, call at tick 0 of `CreateSquadManager` (`a player Player#0`): the
allocation sizes are 64, 20, 20, 20, 40, 24, 40, 24, 20 and 60, in that order, and the manager has `index` 0,
`countdown` 30, `unused_9` 0, `nextAction` 0, `cursor` null, `timers[0]` null and slots 1 to 9 as section 3
lists them. The plain timer of slot 5 is the recording's `PlainTimer#1`. The spatial timer's `best`, `probe`
and `step` are (117440512, 0, 53477376), because `Game.baseX` is 3584 and `Game.baseY` 1632; the recording reads
`bestX` 117440512 and `bestZ` 53477376.

**The placement grid**, `console-sight.txt`, call at tick 0 of `CreatePlayerAI` (`a player 0`): the eight draws
are 6, 0, 15, 6, 19, 0, 7 and 0. So `spacing0` is (17, 11) (6 + 11 and 0 + 11), `offset0` (7, 1)
(15 − 8 and 6 − 5), `margin0` 3, `spacing1` (33, 14) (19 + 14 and 0 + 14), `offset1` (−9, −7) (7 − 16 and
0 − 7) and `margin1` 6. The next call reads `spacing0 (17,11)`, `offset0 (7,1)`, `spacing1 (33,14)` and
`offset1 (-9,-7)`.

**The unit tables**, `console-sight.txt`, call at tick 0 of `CreatePlayerAI`: `Game.unitDefCount` is 279, and
the allocations after the record's 269 bytes are 279, 558, 837, 279, 1116, 1116, 1116 and 279 bytes, for
`weights`, `counts`, `vec_65`, `vec_ad`, `vec_bd`, `values`, `locked` and `vec_8d`. `vec_65` and `vec_8d` read
back as 279 entries.

**Three base weights**, the same call, with the definitions the recording reads:
- type 1: `extractsMetal` 0, `makesMetal` 0, `energyCost` 4521.0, `metalCost` 2210.0, `energymake` 0.0,
  `minwaterdepth` −10000, `radardistance` 1200, `canbuild` set, `counts` 0, and `economy.GetEnergyUse 1 = 0.0`.
  *x* is 1 + 30 (it can build and its count is below 3) + 5 (radar) = 36, ×4 for a count of 0, so 144 → capped
  100. *b*: 2210.0 × −0.02 = −44.2, clamped 0. *c*: 4521.0 × −0.0025 = −11.3025, so 0. The recording writes
  `vec_65[1]` = (100, 0, 0) and calls the import four times.
- type 55: `makesMetal` 1, `metalCost` 0.0, `energyCost` 1480.0, `minwaterdepth` 11, and
  `economy.GetEnergyUse 55 = 0.0`. *x* is 1 + 25 = 26, ×4 ×3 = 312 → 100. *b* is −0.0 + 25 = 25. *c* is
  −3.7 − 0 = −3.7, clamped 0. The recording writes (100, 25, 0), with four import calls.
- type 112: `energyCost` 760.0, `metalCost` 145.0, `makesMetal` 0, `extractsMetal` 0.0,
  `economy.GetEnergyUse 112 = -20.0`. *x* is 1 + 50 = 51, ×4 = 204 → 100. *b* is 145 × −0.02 = −2.9, clamped 0.
  *c* is −1.9 − (−20 × 5) = 98.1, so 98. The recording writes (100, 0, 98), with six import calls, because
  98.1 is between 0 and 100.

**A player that is not a computer player**, `console-sight.txt`, call at tick 0 of `UpdateSquads`
(`a player 0`): `Player#0` is not active as a computer player, so the manager's `countdown` is not decremented,
no timer runs, and the cursor pass without force gives `i services.ScheduleTargetingTargetUnit Unit#1 0 = null`, then
`i services.ScheduleTargetingFind Unit#1 0 1 = null`, then a publish of 12 bytes (`services.Emit`, one CLEAR); the
cursor becomes `Unit#9`. No draw is made.

**One tick of a computer player**, `console-sight.txt`, call at tick 0 of `UpdateSquads` (`a player 1`): the
countdown goes from 30 to 29, all nine timers are due (`next` 0 at tick 0) and each writes its next tick:
`BuildTimer#2.next` 30, `AssaultTimer#3.next` 300, `EscortTimer#3.next` 150, `ScoutTimer#2.next` 90,
`AssaultTimer#4.next` 300, `EscortTimer#4.next` 150, `SquadScoutTimer#2.next` 653 and `SpatialTimer#2.next` 43.
The two draws are `RandomInt 900 = 623` and `RandomInt 150 = 13`, so 653 = 0 + 623 + 30 and 43 = 0 + 13 + 30;
`PlainTimer#2` writes nothing: its run does nothing. The cursor pass with force then gives two CLEARs, one for
`Unit#251` slot 0 and one for slot 2, each a publish of 12 bytes, and the cursor becomes `Unit#259`.

**An empty squad's probe**, `skirmish2.txt`, call at tick 254 of `UpdateSquads` (`a player 1`): the spatial
timer is due, `RandomInt 150 = 142` gives `SpatialTimer#2.next` 254 + 142 + 30 = 426, and because squad 9 has
no units the timer makes no other draw and writes nothing else.

**A build position that fails**, `skirmish2.txt`, call at tick 270 of `UpdateSquads` (`a player 1`): the build
and scout timers are both due and write `next` 300 and 360. `ScoutTimer`'s first pass rates the build entries, drawing
`RandomInt 19 = 15`, `RandomInt 38 = 12` and `RandomInt 43 = 29`; `mission.GetMissionParams` gives
`surfaceMetal` 3; `RandomInt 255 = 109` is above 3, so the cell search runs near the player's features with a
range of 4 × (320 + 160) = 1920 and tries the four cached cells, `(185,78)`, `(188,29)`, `(33,19)` and `(9,52)`, with
`services.ScheduleMapCanBuildAt` for each (`UnitDef#268` at the cell, answering 0). No cell is accepted, so no order is published, and
`searchRadius` becomes 480 (320 + 160).

**A scout's order**, `skirmish2.txt`, call at tick 630 of `UpdateSquads` (`a player 0`): the scout timer is due,
and its build pass rates the build options with `RandomInt 8 = 6`, `RandomInt 10 = 3`, `RandomInt 29 = 19`,
`RandomInt 48 = 26` and `RandomInt 53 = 15`. The type it chose is placed by the random placement search, whose
four draws are `RandomInt 320 = 114`, `RandomInt 65536 = 18192`, `RandomInt 9 = 1` and `RandomInt 3 = 0` (a
range of `searchRadius` 320); `services.ScheduleMapCanPlaceUnitFootprint UnitDef#112 0 (10,9) 1 = 1` accepts
the cell, `orders.GetOrderType 14 Unit#1 null (13107200,0,12058624) = 25` gives the kind, one ADD_ORDER is
published (a publish of 44 bytes) and `searchRadius` becomes 0.

**The weighted centre**, `skirmish2.txt`, call at tick 270 of `UpdatePlayerAI` (`a player 0`): the unit tables
are refilled and `lastTick` becomes 270, and `RandomInt 30 = 22` is not 0, so the base weights are not
recomputed. One unit counts: `Unit#1`, a ready unit of type 34 with `buildLeft` 0.0 and
`posX` 33742842, and the weight of type 34 is 20, so the only sum is 20 and *x* is 33742842 × 20 × 2^−16 =
10297.498…, which as a 32-bit float is 10297.498046875. `centre` x becomes `bx_ftol((10297.498046875 / 20) ×
65536.0)`, the division a 32-bit float one, and the result is 33742840, the value the recording writes as
`PlayerAI#1.centreX`; `centreY` is 65536 (1.0 whole). The same
rule at tick 480, when `Unit#1` and `Unit#2` are the counted units and their weights sum to 60, writes
`centreX` 35364860.

**A weight recomputed**, `skirmish2.txt`, call at tick 570 of `UpdatePlayerAI` (`a player 0`): `RandomInt 30 = 0`
so the base weights are recomputed, and the call makes 1120 `economy.GetEnergyUse` calls, four for each type and
six for four of them. Type 135's rating argument *e* is 28.88… (509.0 × −0.0025 minus five times −6.03), between 0 and 100, so it
takes six calls, and
`PlayerAI#1.vec_65[135].c` becomes 28; type 278's does the same and becomes 28.

**A squad assignment**, `skirmish2.txt`, call at tick 269 of `UpdateSquads` (`a player 0`): the countdown falls
to 0, so it becomes 30 and the assignment pass runs. `Unit#2` is a selectable structure that is not armed and is in
no squad, so it gets `Player#0.groups[1].items [1/1] Unit#2`, `Unit#2.group` becomes 1, and its SET_STATES
(a publish of 16 bytes) is published.

**One event**, `console-sight.txt`, call at tick 0 of `Apply` (`a event.kind 226`, `a event.unit Unit#1`,
`a event.squad 0`, `a size 12`): `Unit#1` leaves no squad and joins squad 0; `SimAlloc 4` allocates the squad's
vector, `Unit#1.group` becomes 0, `Player#0.groups[0].items` becomes `[1/1] Unit#1`, and `o result 1`.

**The feature cells**, `console-sight.txt`, call at tick 0 of `RebuildFeatureCells` (`a player 0`): the map's
`width` and `height` rows are read with `los_radar.GetMapCell 0 <y>`; four cells hold a feature with a
non-zero metal and bit 0x200 of `flags16` set, `(33,19)`, `(188,29)`, `(9,52)` and `(185,78)`, each with metal
223.0 (`f32:0x435f0000`), so `PlayerAI#1.cells` becomes `[4/4]` with those four entries in that order and that
key. The vector grows to one, two and four entries: `SimAlloc 8`, `SimAlloc 16` and `SimAlloc 32`, each
freeing the one before.

**Not in any recording:** `ResetAIPlayers`, `ParseDownloadableAiWeightScripts`,
`ReparseAiWeightScriptsIfLimitNotSticky`, `LoadProfiles` and `WriteState`; REACT_TO_ATTACK, PLAN, WEIGHT, LIMIT and RELOAD_PROFILES in `Apply`;
a `SquadScoutTimer` with five or more
units and one with no enemy; a build position search from a unit that is not at the player's base (every recorded
builder is the commander, standing at it); an `EscortTimer` with both squads non-empty; an `AssaultTimer` that
sends its squad; and a `SpatialTimer` that turns its probe, sees it and sends orders. Only the scenario traces check
these.

## 8. Kit version

Kit `interfaces-v123` and `reference-traces-v68`, the versions the gate judges against. Interface `ai` 6.1. The
imports are against `orders` 6, `mission` 2, `los_radar` 5, `weapons` 4, `economy` 5, `targeting` 4, `map` 9 and
`services` 4.

The NaNs rule and the manifest entry's budgets of section 2 are stated at `interfaces-v237`, the first kit that has the
canonical-NaN rule (ABI section 3.3). The pin above holds for the rest of this spec.

The kit's manifest entry is not `blocked`: it has a `fuel_budget` and a `size_budget` (section 2), and the game loads
the module. `DumpPlayerAI` is an engine slot of the entry, and the module does not export it. One gap is left, and
the spec works around it:

- `AI_RELOAD_PROFILES` has no way to call `LoadProfiles`, so a module cannot reload the profile files.
