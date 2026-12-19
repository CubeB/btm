# players

## 1. Role

Players is the per-player state the simulation keeps besides the economy: each player's 30-tick update and
the end of the match, the victory and defeat conditions of a campaign mission, a unit handed to another
player, the killing of all of a player's units, the transfer of energy and metal between players, and the
console's and dialogs' changes to a player (its store, its type, the local and viewed player, its watching flag,
the cheat toggles, the end of the game). The engine runs a player's turn in the players phase in three parts around
other subsystems' work (the head, the body and the tail), then the finish once per tick. Other modules and
the engine reach players with events through `Apply`. Players' own writes into units go out as effects to
units, its grants of resources as events to economy.

Players also sets up its own data when a match loads (`InitPlayers`): for each player slot in use it clears the
player's economy figures, its clocks and its counts, gives it a record of unit resources and a map of what it has
explored, and has the records of ai, units and los_radar made for it; then it has ai read the profiles of the
computer players. It reads no file and keeps nothing in the load region.

## 2. Interface

### Slots (`kit:interfaces/players.h`, version 5.5)

| Slot | When the engine calls it |
| --- | --- |
| `Apply` | for each event of players' inbox: before each run below, at each phase boundary, and at once for a synchronous route or an event published outside the tick (`kit:docs/schedule.md`, "Routes"; `kit:data/routes.csv`) |
| `UpdatePlayerHead` | in the players phase, for each player slot 0 to 9 in order (inside `UpdatePlayers`, section 4) |
| `UpdatePlayerBody` | in the same player's turn, when its head returned 1, after the other subsystems' work of the turn (inside `UpdatePlayers`, section 4) |
| `UpdatePlayerTail` | in the same turn, when the body returned 1 or 2, after economy's settlement and the viewed player's radar passes (inside `UpdatePlayers`, section 4) |
| `UpdatePlayersFinish` | once per tick, after the tenth player's turn (inside `UpdatePlayers`, section 4) |
| `UpdatePlayers`, `UpdatePlayersOnStream` | the whole players pass: `UpdatePlayers` once a tick in the players phase (`kit:docs/schedule.md`, the phase `players`), and `UpdatePlayersOnStream` with the load stream at the load of a match (`kit:docs/schedule.md`, "The load") |
| `DeactivateConditions` | when a unit command stops the conditions of the mission |
| `RegionSize`, `Init` | once per match, at its load, before any event and before the first tick |
| `InitPlayers` | a load slot (`kit:docs/module-abi.md`, section 18.1): once per match, while it loads, at step 25 of `kit:docs/schedule.md`, "The load", after `Init` and before the first tick; never in a tick |
| `Shutdown` | once per match, when it is unloaded |

### The engine's slots

The kit's entry (`kit:wasm/modules.json`, `modules`, the entry named `players`) names 16 slots under `engine`. By
ABI section 6, "Engine slots", each stays in the engine: the host calls the engine's native slot, the module
doesn't export it, and the native slot reads and writes the module's state in the block, the region included
(section 3). They are 14 slots of the engine's setting up and tearing down of a match (`LoadDefaultAIScript`,
`FreePlayers`, `InitPlayerResources`, `LoadPlayerControllers`, `LoadPlayers`, `SavePlayers`,
`RebuildAIFeatureCells`, `SetupPlayerSlot`, `LoadConditions`, `SaveConditions`, `RegisterConditions`,
`FreeConditions`, `DeleteConditions`, `NewConditions`), `UpdateBlink` (presentation) and `WriteState` (a dump
query, ABI 9.3, "What stays in the engine"). `InitPlayers` is the module's own load slot. Of the others, `InitPlayerResources` gives each player its starting resources, after the
steps of the load, and no module runs it: a module's load takes the branch of no saved game and `InitPlayers`
reads nothing of the resources (`kit:docs/schedule.md`, "The load", "What the steps promise").
This spec describes only what the engine's slots leave in the block that the module's slots read (section 3).

### The manifest entry

The kit's entry for players is the module's entry, and this spec follows it exactly:

- `name` and `interface`: `players`.
- `majors`: `players` 5, `mission` 2, `units` 7, `map` 9, `features` 5, `network` 2, `los_radar` 5,
  `pathfinding` 4, `movement` 5, `ai` 6, `economy` 5, `services` 4.
- `data_base` 524288 and `table_base` 368: the module's window is the 32768 bytes (the manifest's `window`)
  from 524288, and its table range the 32 entries (`table_slots`) from 368 (ABI 2).
- `exports`, in this order: `Apply`, `UpdatePlayers`, `InitPlayers`, `DeactivateConditions`,
  `UpdatePlayersOnStream`, `UpdatePlayerHead`, `UpdatePlayerBody`, `UpdatePlayerTail`, `UpdatePlayersFinish`,
  `RegionSize`, `Init`, `Shutdown`. `InitPlayers` is the load slot, and a module that lacks it is refused (ABI 18.8).
- `data`: `g_game`, `g_simGlobals`, `g_extTdf`, `g_blockBase`, `g_region` (ABI 8.2). The module reads
  `g_game`, `g_simGlobals`, `g_blockBase` and `g_region`; `g_region` is the address of its region in every
  slot after `Init`, so the module keeps no pointer of its own.
- Slot kinds (the entry's `slots`):

| Slot | Kinds |
| --- | --- |
| `Apply` | `[linear, int] -> int` (the event, its size) |
| `UpdatePlayers`, `UpdatePlayersFinish`, `InitPlayers` | `[] -> void` |
| `DeactivateConditions` | `[block] -> void` (the conditions object) |
| `UpdatePlayersOnStream` | `[int] -> void` (the stream: 0 main, 1 load) |
| `UpdatePlayerHead` | `[int] -> int` |
| `UpdatePlayerBody` | `[int, int] -> int` (the player, the stream) |
| `UpdatePlayerTail` | `[int] -> void` |
| `RegionSize` | `[linear] -> int` (a `PlayersMapInfo`) |
| `Init` | `[linear, block, int] -> void` (the `PlayersMapInfo`, the region, its size) |
| `Shutdown` | `[] -> block` |

- `imports`, every one listed and nothing else (ABI 9.1):

| Import | Kinds | Used for |
| --- | --- | --- |
| `mission.GetGameType` | `[] -> int` | the game type: 1 campaign, 2 skirmish, 3 multiplayer |
| `mission.GetMissionParams` | `[linear] -> void` | the respawn's lava test (a `MissionParams` of the module's own) |
| `units.CreateUnit` | `[int, int, linear, int, int, int] -> block` | the respawned commander |
| `units.FindUnitTypeId` | `[linear] -> int` | a unit type by name (conditions, the respawn) |
| `units.RefreshFactoryIndex` | `[int] -> void` | the pass, per player |
| `units.CreateFactoryIndex` | `[int] -> void` | `InitPlayers`: the index of a player's factories |
| `map.UnitsInRange` | `[linear, int, int, linear, int] -> int` | the units inside a radius condition's circle |
| `map.GetCellMeanHeight` | `[linear] -> int` | the respawn's lava test |
| `map.CanPlaceUnitFootprint` | `[block, int, linear, int] -> int` | the respawn's footprint test (a `Point16` cell of the module's own) |
| `features.FindFeatureAtPos` | `[linear, linear, linear] -> int` | the respawn's test for a feature |
| `network.BroadcastPlayerInfo` | `[] -> void` | a defeated local player put in watch mode |
| `network.SendShareMetal` | `[int, int, f32] -> void` | an announced transfer of energy (section 4, Q1) |
| `network.SendShareEnergy` | `[int, int, f32] -> void` | an announced transfer of metal (Q1) |
| `network.BroadcastPlayerEconomy` | `[block] -> void` | the viewed player's economy, in a multiplayer game |
| `los_radar.ClampWorldPosToTerrain` | `[int, int, linear] -> void` | a radius condition's centre, once |
| `los_radar.UpdateUnitLineOfSight` | `[block] -> void` | the pass, per live unit of a player |
| `los_radar.RecordRadarUnits` | `[] -> void` | the pass, the viewed player |
| `los_radar.UpdateSensorRadarAndCloak` | `[] -> void` | the pass, the viewed player |
| `los_radar.RecordRadarMapped` | `[] -> void` | the pass, the viewed player |
| `los_radar.RefreshUnitIndex` | `[int] -> void` | the pass, per player |
| `los_radar.CreateUnitIndex` | `[int] -> void` | `InitPlayers`: the index of a player's units |
| `pathfinding.Step` | `[] -> void` | the pass, first |
| `pathfinding.Poll` | `[linear, int, linear, int] -> int` | the pass, the path events (a 28-byte event buffer and a 64-point waypoint buffer of the module's own) |
| `movement.ApplyPathEvent` | `[linear, int, linear] -> void` | the pass, each path event |
| `ai.UpdatePlayerAI` | `[int] -> void` | the pass, per player |
| `ai.UpdateSquads` | `[int] -> void` | the pass, per player |
| `ai.CreateSquads` | `[block] -> void` | `InitPlayers`: a player's squads |
| `ai.CreateSquadManager` | `[block] -> void` | `InitPlayers`: a player's squad manager |
| `ai.CreatePlayerAI` | `[int] -> void` | `InitPlayers`: a player's AI state |
| `ai.LoadProfiles` | `[] -> void` | `InitPlayers`: the profiles of the computer players, once, after the last player |
| `economy.Spend` | `[linear] -> int` | the giver's spend of an announced transfer (an `EconomySpend` of the module's own) |
| `economy.UpdatePlayerEconomy` | `[int] -> void` | the pass, a player whose body gives 2 |
| `services.RandomInt` | `[int] -> int` | the respawn's position |
| `services.SimAlloc` | `[int] -> linear` | the condition an empty list gets (section 4, "Checks"); a player's record of unit resources and map of what it has explored (`InitPlayers`) |
| `services.LoadAlloc` | `[int] -> linear` | none: the entry lists it and the module imports it (ABI 9.1, "the lists are exact"), and `InitPlayers` makes no call of it |
| `services.RecordSimEvent` | `[int, int, linear, int] -> void` | the sim events of section 2, "Events" |
| `services.SchedPassDeliver` | `[int] -> void` | the pass, before each step (section 4, the pass) |
| `services.Emit` | `[linear, int] -> void` | every effect and event the module publishes |

- `publishes`, the kinds and sizes `Emit` takes (ABI 9.3): 0 (`ECONOMY_RESET`, 12), 4 (`ECONOMY_INCOME`, 24),
  128 (`LOS_RADAR_UPDATE_UNIT`, 8), 133 (`LOS_RADAR_RECALCULATE`, 8), 208 (`PLAYERS_EFFECT_KILL_UNIT`, 12), 209
  (`PLAYERS_EFFECT_SEND_UNIT`, 12), 210 (`PLAYERS_EFFECT_CAPTURE_UNIT`, 48). The module's slots publish 0 (only
  `InitPlayers`), 4, 133, 208, 209 and 210; 128 is published only by an engine slot. Every route of these kinds
  is synchronous except economy's two (`kit:data/routes.csv`), so an effect to units or los_radar has been applied
  when `Emit` returns, and its writes are in the block for what the module reads after it. Economy's routes
  are queued, and an effect published outside a tick, as the load's is, is delivered at once like a synchronous
  one (`kit:docs/schedule.md`, "Routes"), so the record economy resets for kind 0 is reset when `Emit` returns.
- `blocked`: true. By ABI 4.2 an entry with `blocked` has no `.wasm` of the repository's own build, and the host
  runs the native default for every slot unless a clean-room module is beside the exe; the gate judges a module of
  it on the recordings of `kit:tests/replay/players/` alone, without budgets. The entry gives `fuel_budget`
  2147483647 and `size_budget` 40000 (ABI 11.3; at `interfaces-v237`), which are provisional for a blocked entry: the gate does not judge them. A
  module built from this spec still meters itself by rule version 1 (ABI section 11) and exports `__fuel_set` and
  `__fuel_get`.
- NaNs: the module keeps the canonical-NaN rule, version 1 (ABI section 3.3, in the kit from `interfaces-v237`). Its
  build runs the kit's canonical-NaN pass, or one written from the rule, on the linked module, before or after the
  fuel pass, and last the kit pass's `--check` on the module as it ships, which must exit 0 (`specs/TEMPLATE.md`,
  section 2, "NaNs", gives the tool, its exit status and why the order does not matter). The engine's loader refuses a
  module that breaks the rule, and the module cannot count on the engine to rewrite it at load
  (`specs/engine-core.md`, section 4.9).
- Hooks: every slot of `kit:interfaces/players.h` says "Hooks: none"; the event kind `PLAYERS_GIVE_UNIT` names
  `UnitTransfer`, whose point is the `Apply` of a `PLAYERS_GIVE_UNIT` (ABI 6, "Hook points"). The kit defines no
  way to raise a hook and the import list has none, so the module raises none; no recording shows one.

### Routes and the recordings

The load recording is `skirmish2` (`kit:tests/replay/loads.json`): it opens with the calls of `RegionSize`, `Init` and
`InitPlayers` at tick 0, before the first tick call, and the gate judges the block writes, the imports in order, the
`Emit` payload and the results of each (`kit:docs/replay-format.md`, "Load slots"). Its `InitPlayers` call shows the
`SimAlloc` calls compared by size and order (`alloc#N` names the result), the `Emit` of kind 0 as
`i services.Emit (0,<player>,null) 12`, the imports of other subsystems as `i ai.CreateSquads Player#<p>` and the
like, and one `f "ai\\default.txt"` line, which is the file `ai.LoadProfiles` read and not a read of the module. No
other recording holds the load: they start after it, and the `r` lines of their first call show what it left.

A recording shows the module's `Emit` as `i services.Emit (<payload>) <size>`, the payload written as the
value of the payload struct of its kind (`kit:docs/replay-format.md`, "Services", the `effect` form): INCOME as
`(4,1,null,2,f32:0x00000000,f32:0x424c0000)` (`null` for `unit` 0), KILL_UNIT as `(208,Unit#251,0)`,
CAPTURE_UNIT as `(210,Unit#282,0,0,0,0,0,0,0,0,0,0)`. The replayer compares every field of the payload and the
size, so each field this spec gives an effect or event is judged. Its `economy.Spend` is recorded as
`i services.ScheduleEconomySpend` (the spend's fields are not on the line), and its
`map.CanPlaceUnitFootprint` as `i services.ScheduleMapCanPlaceUnitFootprint`.
An `o rng.seed` line after a publish or an import of the pass is what the synchronous delivery of the effect, or
the import, changed in the game, which the replayer sets from the line (`kit:docs/replay-format.md`, "A random draw
inside an import"); an `o Game.<field>` line after an import of the pass is the same for a `Game` field
(`kit:docs/replay-format.md`, "The phase driver"). The replayer makes no delivery, so no recording shows an
effect's own writes. The `w Game.playerIndex`
and `w Game.localPlayer` lines of the first `Apply` of a file are fields of the slot's write set that have no
known value yet (`kit:docs/replay-format.md`, "Lines"), not writes of the module; their values are the ones
already in the block. A field the recorded write set leaves out (the `active` of `PLAYERS_DEACTIVATE_CONDITIONS`)
has no `w` line, and a later call's `r` line shows its value. A `c` line under `map.UnitsInRange` doesn't occur:
the module takes ids, not a callback. The recordings name some fields by other spellings of the same bytes: a radius condition's `pos` as `posX`,
`posY` and `posZ`, and the `PlayerInfo` bits by their words `flags_97_wide` (bit 0 `host`), `flags` (bit 6 `bit6`, bit 7
`watching`) and `flags_9d_wide` (bit 1 `f9d_1`). A
unit id *n* names slot *n* of the unit table (`Game.units` plus 280·*n*),
which a recording writes `Unit#n`.

### Arguments outside the block

- **The event** of `Apply` is the payload struct of its kind in `kit:interfaces/players.h`, laid out with no
  padding (ABI 6.1): `PlayersEventHeader` (8 bytes: `kind`, `unit` as a block offset), then the kind's fields.
  Sizes: `PLAYERS_GIVE_UNIT` 48, `PLAYERS_KILL_UNITS` 12, `PLAYERS_TRANSFER` 28, `PLAYERS_SET_STORE` 24,
  `PLAYERS_SET_TYPE` 16, `PLAYERS_END_GAME` 12, `PLAYERS_SET_CHEATS` 16, `PLAYERS_SET_CONTROL` and
  `PLAYERS_SET_VIEW` 12, `PLAYERS_SET_WATCHING` 16, every other kind of the header (the header alone) 8, and the effect kinds 208, 209
  and 210 their payloads' 12, 12 and 48.
- **`PlayersMapInfo`** (`RegionSize`, `Init`): one `int`, `playerCount`. The module doesn't read it.
- **`InitPlayers`** takes no argument. The payload of its `Emit` of kind 0 is 12 bytes (an `EconomyEventHeader`:
  `kind` 0, `player`, `unit` 0).
- **What the module builds for an import** lives on its stack or in its window: the `EconomySpend` of
  `economy.Spend` (24 bytes: `kind` 3, `player`, `unit` 0, `resources`, `energy`, `metal`), the effects and
  events it gives `Emit`, the argument array of `services.RecordSimEvent`, the `Vec3` of a position, the
  `MissionParams` (124 bytes; the module reads `lavaWorld`, the sixth 32-bit field, at offset 20), the id
  buffer of `map.UnitsInRange` (256 unsigned 16-bit ids), the pass's path event buffer (28 bytes, a
  `PathfindingFinished`) and waypoint buffer (64 `PathPoint`s, 256 bytes) and the NUL-terminated names given to
  `units.FindUnitTypeId`. A name given to `units.FindUnitTypeId` may also be the field itself in the block
  (a condition's `name`, a `SideDef.commander`): the recording shows the text.
- **The `Vec3` of a radius condition** is the condition's own `pos` in the block: `los_radar.ClampWorldPosToTerrain`
  writes it in place, and `map.UnitsInRange` reads it there.

### Events

The module's slots record these kinds through `services.RecordSimEvent`, with flags 0; the kit's
`kit:docs/sim-events.md` gives their arguments and phases:

- `SIM_EVENT_SOUND` (kind 2), arguments `[0, 0]` (sound name 0, the victory condition sound, and play flag 0): when a
  victory condition is satisfied for the first time, in the cases of section 4, "Conditions" (it is recorded
  only while the condition's `celebrated` is 0, which it then sets to 1).
- `SIM_EVENT_FOCUS_COMMANDER` (kind 19), arguments `[1]`: when the commander of the local player is respawned
  (section 4, "The respawn").
- `SIM_EVENT_WATCH_PROMPT` (kind 25), arguments `[p]`: when the defeated local player *p* of a multiplayer game is put
  in watch mode and no active AI player is left (section 4, "Watch mode").
- `SIM_EVENT_WATCH_MODE_NOTICE` (kind 26), arguments `[p]`: on the same path, when an active AI player is left and at
  least one combat player.

`InitPlayers` records no sim event.

The terms "unit flag 0x10000000", "unit flag 0x4000", "map flag 1", "map flag 2" and "info flag 0x40" are
those of `kit:docs/sim-events.md`, Terms.

### Kit gaps

What this spec needs and the kit doesn't give. K1, K5 and K6 (the class words, the pass and the empty list)
were closed by the kit at `interfaces-v110`, and K2 and K3 at `interfaces-v68`, so the numbers skip them:

- **K4, the saved game's account names** serve only the engine
  slots `LoadConditions` and `SaveConditions`; no exported slot needs them.
- **K7, `PLAYERS_DEACTIVATE_CONDITIONS` with no conditions**: the header lists no refusal for it. This spec
  makes it change nothing with outcome 0 (section 4, `Apply`).
- **K8, a respawn whose `units.CreateUnit` gives null** has no defined result in the reference, and no
  gate can judge one, so this spec leaves it open (section 4, "The respawn").
- **K9, `InitPlayers` of a slot whose `explored` is not null on entry**: the entry lists no import that frees
  (`services.SimFree`), so what becomes of an old array has no defined result. No load has a non-null `explored`, so
  this spec leaves the case open (section 4, `InitPlayers`).
- **K10, a commander name for a `side` of 5 or more**: `Game.sideDefs` has 5 entries, so the respawn (section 4, "The
  respawn") and the conditions (section 4, "Conditions") have no name to read for such a `side`, and no gate can
  judge one, so this spec leaves it open.

## 3. State

### Owned

**The region** (`RegionSize`, `Init`; ABI 8.2 `g_region`), 84 bytes, little-endian. Its layout is fixed by the
slots that write it: `InitPlayers` sets the clocks of each player it sets up at the start of a match, and the engine's
`LoadPlayers` restores them and `SavePlayers` stores them:

| Bytes | Field |
| --- | --- |
| 0 to 1 | the *countdown*, a signed 16-bit number; below 0 means not running |
| 2 to 3 | unused, 0 |
| 4 to 43 | the *update clock* of players 0 to 9, ten unsigned 32-bit ticks (player *p* at 4 + 4*p*) |
| 44 to 83 | the *win clock* of players 0 to 9, ten 32-bit ticks; of the module's slots only `InitPlayers` writes it and none reads it; the engine's `LoadPlayers` and `SavePlayers` restore and store it |

**`Player`** (the array `Game.players`, 331 bytes apart from offset 7011; the record past the ten players is
element 10 of `Game.players_1b63`, the 11-element array at the same offset): `rank` (byte), `energy`, `metal` (floats; written by `PLAYERS_SET_STORE`),
`type` (byte), `energyStorageBonus`, `metalStorageBonus` (floats) and bit 0 of `flags` (the respawn).
`InitPlayers` writes more of the record than the other slots (section 4, `InitPlayers`): the economy figures of
the record (`energy`, `metal`, `energyIncome`, `energyUsage`, `energyCapacity`, `metalIncome`, `metalUsage`,
`metalCapacity`, the six totals `totalEnergyProduced`, `totalMetalProduced`, `totalEnergyConsumed`,
`totalMetalConsumed`, `energyWasted` and `metalWasted`, and `shareEnergy` and `shareMetal`), `econ`, `explored`,
`exploredWidth`, `exploredHeight` and `exploredSize`, `displayTimer`, `kills`, `losses`, `commanderKills`,
`commanderLosses`, and the two unnamed 16-bit words `unused_100` and `unused_102`. The 64-bit totals are
`double`s of the record. `econ` is a `Ref` to a **`UnitResources`**
(52 bytes: twelve floats, then a `Ref<Player>`, `player`), whose fields economy owns and `InitPlayers` only
allocates; `explored` is a `Ref` to a byte array of `exploredSize` bytes that nothing of this module reads.

**`PlayerInfo`** (a player's `info`, a `Ref`): `kind` (byte, `PLAYERS_SET_TYPE`), `bit6` (info flag 0x40) and
`watching` (bit 7 of `flags_9b`, `PLAYERS_SET_WATCHING`).

**`Game`:** `endGameFlags` (16 bits: bit 2 *ended*, bit 5 *won*, bit 6 *lost*), `endGameVictory` (byte),
`localPlayer`, `playerIndex` (bytes, the local and the viewed player), `uiOptionFlags` (16 bits) and bits 0 and
1 of `mapFlags` (map flags 1 and 2).

**`SimGlobals.g_economyPacketTick`** (32 bits): the count of the viewed player's tails in a multiplayer game.

**The conditions** (`Game.list_391ed`, a `Ref<MissionConditions>`, null when there are none): the record
`MissionConditions` (140 bytes): `victory` and `defeat` (16 `Ref<MissionCondition>` each), `victoryCount`,
`defeatCount` (at most 16) and `active`. Each condition starts with its class word, then `satisfied` and
`celebrated` at 4 and 8. The class word is a copy of an entry of the class word table (ABI section 7.1, "The
class word table starts the `load_data` region"; `class_words` of `kit:layout.json`): entry *i* is the 32-bit word
at 0x10100000 + 4·*i*. A condition's class is the class of the entry (with no `base`) whose word equals its
first word. The classes, their entry, by their `kit:layout.json` record, and the fields the module writes:

| Class | Entry | List | Fields after `celebrated` |
| --- | --- | --- | --- |
| `VictoryKillEnemyCommander` | 39 | victory | none |
| `VictoryDestroyAllUnits` | 34 | victory | none |
| `VictoryKillAllMobileUnits` | 35 | victory | `numUnits` (16) |
| `VictoryBuildUnitType` | 31 | victory | `name` (16, 32 bytes), `id` (48, 16 bits) |
| `VictoryCaptureUnitType` | 33 | victory | `name` (12) |
| `VictoryKillAllOfType` | 37 | victory | `name` (16), `id` (48), `count` (50, 32 bits) |
| `VictoryKillUnitType` | 40 | victory | `name` (12), `numLeftToKill` (44) |
| `VictoryMoveUnitToRadius` | 41 | victory | `name` (16), `pos` (48, a `Vec3`), `radius` (60) |
| `VictoryUnitTypePassesX` | 44 | victory | `name` (16), `x` (48) |
| `VictoryUnitTypePassesZ` | 46 | victory | `name` (16), `z` (48) |
| `VictoryTimerRunsOut` | 43 | victory | `endTick` (12, unsigned) |
| `DefeatCommanderKilled` | 14 | defeat | none |
| `DefeatAllUnitsKilled` | 6 | defeat | none |
| `DefeatAllUnitsKilledOfType` | 8 | defeat | `name` (16), `id` (48), `count` (50) |
| `DefeatUnitTypeKilled` | 16 | defeat | `name` (12), `numLeftToKill` (44) |
| `DefeatDeathTimerRunsOut` | 15 | defeat | `endTick` (12) |
| `DefeatAnyUnitPassesX` | 10 | defeat | `x` (16) |
| `DefeatAnyUnitPassesZ` | 12 | defeat | `z` (16) |

Offsets are bytes from the condition's start; `id` and `count` are unaligned. In a class whose first field
after `celebrated` is at 16, and in `DefeatAllUnitsKilled` (16 bytes, no such field), bytes 12 to 15 hold a
second class word: the table's entry for that class with a `base` (`UnitScanVisitor`, or
`RadiusUnitVisitor` for `VictoryMoveUnitToRadius`; entries 7, 9, 11, 13, 32, 36, 38, 42, 45 and 47). The
module reads it never, and writes it only in the condition it makes (section 4, "Checks"). A condition
whose first word is no entry of these 18 has no defined result in the reference; this spec treats it as a
class that acts on no notice and is met when its `satisfied` is not 0 (ozgb/btm#25). A `name` is NUL-terminated
(empty for "any type" in the radius and passes classes). The module writes a class word only in a condition it
makes, and never writes a `name`, an
`x`, a `z`, a `radius` or an `endTick`. A radius condition's `pos` holds the centre's x and z as given, and y
the marker 0x12345678 until the centre is put on the ground (section 4).

### Read

- `Game`: `ticks` (unsigned for every comparison; 0 at the load of every recorded match), `players`, `numPlayers` (unsigned 16 bits),
  `commanderDeath` (int: 2 is the respawn of a commander, "Deathmatch"), `baseX`, `baseY`, `width`, `height`
  (ints), `seaLevel` (unsigned byte), `units` and `defs` (`Ref`s to the unit table, 280 bytes a unit, and the
  unit types, 585 bytes a type), `sideDefs` (`SideDef[5]`, 562 bytes each; its `commander` is the name of the
  side's commander type), `field_1df2` (16 bits at 7666, the same word as `Game.players[1].unitCount`),
  `SimGlobals.g_quirks.rankCompactionPerTick` (`kit:interfaces/quirks.h`; 0 in every recording).
- `Player`: `active` (int), `type`, `index`, `rejectReason` (bytes), `info`, `unitsBegin`, `unitsEnd` (`Ref`s),
  `unitCount` (unsigned 16 bits), `unitsCreated` (int), `allied`, `alliedBy` (11 bytes each, indexed by player).
- `PlayerInfo`: `side` (byte), `host` (bit 0 of `flags_97`), `bit6` (info flag 0x40, watch mode), `watching`
  (bit 7 of `flags_9b`, the host's "watching allowed"), `f9d_1` (bit 1 of `flags_9d`, allied victory),
  `energy`, `metal` (unsigned 16 bits: the host's start resources, in hundreds).
- `Unit`: `flags` (bit 28 unit flag 0x10000000 alive, bit 14 unit flag 0x4000 dying, bit 5 (0x20), bit 30 of a
  carrier (0x40000000)), `player` (`Ref<Player>`), `playerIndex` (byte), `def` (`Ref<UnitDef>`),
  `unitDefIndex` (16 bits; 0 is an empty slot), `motion` (`Ref`, null for a unit that doesn't move), `buildLeft`
  (float), `postTransferHoldoff` (int), `carrier` (`Ref<Unit>`), `cell` (`Point16`, signed `x`, `y`).
- `UnitDef.unitname` (32 bytes, NUL-terminated).

### Words used here

- A player *plays* when its `active` is not 0, its `type` is 1, 2 or 3 and its `index` is not 10.
- A player is *still in* when it plays and its `unitCount` is not 0 or its `unitsCreated` is 0.
- *Active AI players*: the players 0 to 9 that are still in and whose `type` is 2.
- *Combat players*: the players 0 to 9 that are still in, whose `type` is 1, or 3 with `info.kind` 1, and whose
  info flag 0x40 is clear.
- A player is *counted for rank* when it plays, is not (`unitCount` 0 with `unitsCreated` not 0), and its info
  flag 0x40 is clear.
- The *host slot*: the lowest player 0 to 9 whose `type` is not 0 and whose `info.host` is set, else 10.
- *L* is `Game.localPlayer`; *local* means player *L*. The engine keeps *L* from 0 to 9; for another *L* the
  reference has no defined result.
- A player's *slice* is the unit table from its `unitsBegin` to its `unitsEnd`, both included, 280 bytes apart.
  A *scan* of a slice visits, in table order, each unit whose `unitDefIndex` is not 0 and stops after the first
  visit that says stop.
- Two names *match* when they are equal after mapping `A` to `Z` to `a` to `z` (ASCII, nothing else).
- *A unit can be counted* when its bit 5 (0x20) is set, its `buildLeft` is +0.0 or −0.0, its
  `postTransferHoldoff` is 0, and its `carrier` is null or a unit whose bit 30 (0x40000000) is set.
- *Celebrate* a condition: when its `celebrated` is 0, record `SIM_EVENT_SOUND` and set `celebrated` to 1.
- *Advance the countdown* with *v* (0 or 1): when the countdown is below 0 it becomes 4; otherwise it becomes
  one less, and when that is below 0 the match *ends with v*: `endGameFlags` gets bit 2 and bit 5 (*v* 1) or
  bit 6 (*v* 0), and `endGameVictory` becomes *v*.

### Between ticks

The region, the conditions and the fields above. Nothing else: the module keeps no statics between calls.

## 4. Behaviour

Within one call, only the order of import calls is observable. The block writes are compared at the end of
the call, so the order they are listed in carries no meaning, except where a later read in the same call sees
an earlier write, and except that every write this spec places before an `Emit` is in the block when that
`Emit` delivers its effect, since the subscriber reads the block (watch mode and the respawn, below).

### `RegionSize(info)`

Returns 84. No import, no write.

### `Init(info, region, size)`

The region is zero on entry. The countdown becomes −1 (bytes 0 and 1 are 0xff); nothing else is written. The
engine passes the size `RegionSize` gave.

### `Shutdown()`

Returns the region `Init` was given (as its address, which the host checks is in the block); no import, no
write. Without an `Init` it returns 0.

### `InitPlayers()`

The load slot (section 2). It takes no argument and returns nothing. It reads no file, draws from no stream, calls
`LoadAlloc` never, records no sim event and publishes only the kind 0 event below. It runs once per match, after
`Init`, so the region exists, and the `Game.ticks` it reads is the match's first (0 in every recording). Its imports
are `services.SimAlloc`, `services.Emit` and the six of other subsystems below.

For each player slot *p* from 0 to 9, in order, whose `type` is not 0, the slot is *set up* as below; a slot whose
`type` is 0 is left as it is (no import, no write; a recording may still list its fields, example 9). Any other value of `type` sets the slot up (a
player plays only with 1 to 3, section 3). After the tenth
slot, whether or not any was set up, the last import is `ai.LoadProfiles()`: the mission's AI script and the weight
scripts of the active computer players (`kit:docs/schedule.md`, step 25) are the work of `ai` behind it, not of this module. The module writes no field of the player's record other than those named below. The set-up of *p*, with
*t* = `Game.ticks` (32 bits, read when the set-up of *p* starts), makes these imports in this order, each of its other
reads taken when its step runs (`Game.width` and `Game.height` before step 3). The record of *p* that an import takes is its
address in the shared memory (the value of `g_game` plus 7011 plus 331·*p*), and the allocation that `SimAlloc` returns is a linear
address that `econ` and `explored` store as a block offset, the address less `g_blockBase` (ABI 7.1). `SimAlloc` never
returns null, and a size the block cannot hold, which a negative *n* is, ends the game (ABI 13):

1. When `econ` is null, `services.SimAlloc(52)`; the player's `econ` is the allocation it returns (zero-filled; as a block
   offset). When `econ` is not null it is kept, and nothing is allocated or released; no
   recording shows that case (`econ` is null on entry in every recording).
2. `Emit` of a kind 0 event (`ECONOMY_RESET`, 12 bytes): `kind` 0, `player` *p* (the slot number, not the `index`
   field), `unit` 0. Economy takes the event at once (section 2, `publishes`) and resets the record `econ` names, so
   `econ` is set before this `Emit`.
3. When *n* below is not 0, `services.SimAlloc(*n*)`; `explored` is the allocation it returns (zero-filled; as a block offset).
4. `ai.CreateSquads` with the record of *p*.
5. When *p*'s `active` is 0 or its `type` is not 3: `ai.CreateSquadManager` with the record of *p*, then
   `ai.CreatePlayerAI(i)`, `los_radar.CreateUnitIndex(i)` and `units.CreateFactoryIndex(i)`, with *i* the player's
   `index` field (an unsigned byte, 10 for a slot no one holds). A player that is active with `type` 3 gets none of
   the four.

And these writes, which carry no order among themselves or against the imports except that of step 2:

- The update clock and the win clock of *p* (region bytes 4 + 4*p* and 44 + 4*p*, section 3) and `displayTimer`
  become *t*.
- These fields of the record become 0 (floats +0.0, doubles +0.0): `energy`, `energyIncome`, `energyUsage`,
  `energyCapacity`, `metal`, `metalIncome`, `metalUsage`, `metalCapacity`, `totalEnergyProduced`,
  `totalMetalProduced`, `totalEnergyConsumed`, `totalMetalConsumed`, `energyWasted`, `metalWasted`, `shareEnergy`
  and `shareMetal`.
- Bit 0 of `flags` is cleared (its other bits are kept). `kills`, `losses`, `commanderKills` and `commanderLosses`
  become 0, and `unused_100` and `unused_102` become 0xffff.
- *w* is `Game.width` ÷ 2 and *h* is `Game.height` ÷ 2 (signed 32 bits, truncating toward 0). `exploredWidth` becomes
  *w*, `exploredHeight` *h*, and `exploredSize` *n*, the product *h*·*w* plus 7 with its low three bits cleared
  (signed 32 bits). When *n* is 0, `explored` becomes null and nothing is allocated. `explored` is null on entry in
  every recording; a non-null `explored` on entry is left open (K9). The entry values of `exploredWidth`,
  `exploredHeight` and `exploredSize` change nothing: the three are set afresh.

The set-ups follow each other in slot order, each with its imports in the order above. The recording `skirmish2` shows
two set-ups (the players 0 and 1, `active` 1, `type` 2) and then `ai.LoadProfiles`; section 7, example 9, recomputes it.

### `UpdatePlayerHead(player)`

*p* is the low byte of `player`. Returns 1 when *p* is below 10 and player *p* plays, else 0. No import, no
write.

### `UpdatePlayerBody(player, stream)`

*p* is the low byte of `player`. The engine passes 0 to 9 only; for a *p* above 9 the reference has no
defined result, and this spec makes the slot return 0 and change nothing (ozgb/btm#25). The stream is not
used.

1. When player *p*'s update clock is above `Game.ticks` (unsigned), the result is 0 and nothing else happens.
2. Otherwise the clock adds 30 (32 bits, wrapping). When *p* is not *L*, the part below is skipped.
3. For *p* = *L*, the first import is `mission.GetGameType`, *g*. The outcomes, with the imports after that
   first one in order (*V* is a victory check and *D* a defeat check, "Checks" below, each with its imports):

| Case | Imports after the first | Effect |
| --- | --- | --- |
| *g* = 1, *V* is 1 | *V* | advance the countdown with 1 |
| *g* = 1, *V* is 0, *D* is 1 | *V*, *D* | advance the countdown with 0 |
| *g* = 1, *V* and *D* are 0 | *V*, *D* | none |
| *g* ≠ 1, player *L* is active and its info flag 0x40 is set, *V* is 1 | *V* | advance the countdown with 1 |
| *g* ≠ 1, the flag case above, *V* is 0 | *V* | none |
| *g* ≠ 1, player *L* is not active or its info flag 0x40 is clear, *D* is 0, *V* is 1 | *D*, *V* | advance the countdown with 1 |
| the same, *D* is 0, *V* is 0 | *D*, *V* | none |
| the same, *D* is 1, the countdown is below 0 | *D* | the countdown becomes 4 |
| the same, *D* is 1, the countdown is 1 or more | *D* | the countdown becomes one less |
| the same, *D* is 1, the countdown is 0, `Game.commanderDeath` is 2 | *D*, the respawn's | the countdown becomes −1; the respawn (below) |
| the same, *D* is 1, the countdown is 0, `Game.commanderDeath` is not 2 | *D*, watch mode's | the countdown becomes −1; watch mode (below) |

4. The result, read after the writes above: 2 when player *p* is still in, its `type` is 1 or 2, bit 2 of
   `endGameFlags` is clear and the countdown is below 0; else 1.

**Watch mode** (player *L*, defeated; *h* is the host slot): the next import is `mission.GetGameType`, *g2*.

| Case | Imports after *g2*, in order | Effect |
| --- | --- | --- |
| *W* holds, and there is no active AI player | `Emit` RECALCULATE, `network.BroadcastPlayerInfo`, `RecordSimEvent` WATCH_PROMPT | *L*'s info flag 0x40 is set; map flags 1 and 2 are cleared |
| *W* holds, with an active AI player and a combat player | `Emit` RECALCULATE, `network.BroadcastPlayerInfo`, `RecordSimEvent` WATCH_MODE_NOTICE | as above, and `endGameVictory` becomes 0 |
| *W* holds, with an active AI player and no combat player | `Emit` RECALCULATE, `network.BroadcastPlayerInfo` | as the first row |
| *W* doesn't hold | none | `endGameFlags` gets bit 2, `endGameVictory` becomes 0, and bit 6 too when *L*'s `rejectReason` is 0 |

*W* holds when *g2* is 3, *L*'s `rejectReason` is 0, and `Game.players[h].info.watching` is set or there is at
least one active AI player.

RECALCULATE is a `LosRadarRecalculate` (`kind` 133, `reset` 1, 8 bytes); the two events carry `[L]`. *L*'s
info flag 0x40 and the map flags are written before the RECALCULATE `Emit`, which los_radar delivers at once and which
reads them; `endGameVictory` is written after the last import. The count of combat players is taken after
*L*'s info flag 0x40 is set (the count of active AI players doesn't
read the flag).

**The respawn** (player *L*; *h* is the host slot and *H* is `Game.players[h].info`, for *h* 10 the `info` of
the record past the ten players, element 10 of `Game.players_1b63`), with these imports in order:

1. `units.FindUnitTypeId` with `Game.sideDefs[s].commander`, *s* the `side` of player *L*'s info (K10); *t* is the
   result's low 16 bits, and *d* the unit type *t* of `Game.defs` (`Game.defs` plus 585·*t*, for any *t*, 0
   included).
2. Up to 9999 tries of a position *P*: *cx* = `baseX` / 10 and *cz* = `baseY` / 10 (section 5);
   `services.RandomInt(baseX − 2·cx)` gives *a*, then `services.RandomInt(baseY − 2·cz)` gives *b*;
   *P* = ((*a* + *cx*) · 65536, 0, (*b* + *cz*) · 65536). Then nine `map.CanPlaceUnitFootprint(d, 0, cell, 1)`, all nine on every try,
   for the nine cells (*X*, *Z*) with *Z* taking *P*.z − *Hh*, *P*.z and *P*.z + *Hh* in that order and, for each,
   *X* taking *P*.x − *Hw*, *P*.x and *P*.x + *Hw* (*Hh* = `height`·65536, *Hw* = `width`·65536); the cell is a
   `Point16` of the module's own, passed by its address, with `x` from *X* and `y` from *Z*, each the 16-bit
   truncation of the unsigned value shifted right by 20 (section 5). *P* is taken when all nine answer
   non-zero and then the low 16 bits of `features.FindFeatureAtPos(P, 0, 0)` are 0xffff (*P* as the address of
   the module's own `Vec3`, and both other arguments null) and either `mission.GetMissionParams`
   gives `lavaWorld` 0 (a `MissionParams` of the module's own, which the import fills whole), or `lavaWorld` is
   not 0 and `map.GetCellMeanHeight(P)` (the same `Vec3`) is above `seaLevel`. A try whose
   footprint count is below 9 makes neither of the last calls, and one whose feature test fails doesn't ask
   for the mission's figures. After the 9999th try the last *P* is taken.
3. `units.CreateUnit(L, t, P, 1, 1, 0)` gives the unit *u*. Whatever it gives, player *L*'s `flags` gets bit 0,
   its `energyStorageBonus` becomes the float of max(*H*.energy·100, 200) and its `metalStorageBonus` the float
   of max(*H*.metal·100, 200), all three after `units.CreateUnit` returns and before the first `Emit`. Then, for a
*u* that is not null, `Emit` INCOME (`EconomyIncome`, 24 bytes: `kind` 4, `player`
   *u*.`playerIndex`, `unit` the block offset of *u*, `resources` 1, `energy` float(*H*.energy)·100.0, `metal`
   0.0), `Emit` INCOME (`resources` 2, `energy` 0.0, `metal` float(*H*.metal)·100.0), `Emit` RECALCULATE
   (`reset` 1), and `RecordSimEvent` FOCUS_COMMANDER `[1]`. What follows a null *u* is not defined by the
   reference or any recording (K8).

### Checks

A victory check *V* and a defeat check *D* read the conditions object *C* = `Game.list_391ed`. The reference has
no defined result for a null *C* here; this spec makes the check give 0 with no import (ozgb/btm#25). When *C*.`active`
is 0 the check gives 0 with no import. Otherwise its first import is `mission.GetGameType`, *g*:

| *g* | *V* | *D* |
| --- | --- | --- |
| 1 | each victory condition in list order, stopping at the first that isn't met; 1 when all are met | each defeat condition in list order, stopping at the first that is met; 1 when one is |
| 2 | 1 when every player *i* from 0 to 9 other than *L* with `players[L].allied[i]` 0 has `unitCount` 0, whether or not it plays | 1 when player *L*'s `unitCount` is 0 |
| 3 | the allied victory below | as for 2 |
| other | 0 | 0 |

An empty list (its count 0), in a check of game type 1, first gets one condition, made with the import
`services.SimAlloc` straight after the check's `mission.GetGameType`: for the victory list `SimAlloc(12)`, a
`VictoryDestroyAllUnits` (word 0 the class word table's entry 34); for the defeat list `SimAlloc(16)`, a
`DefeatAllUnitsKilled` (word 0 entry 6, word 3, bytes 12 to 15, entry 7). Its `satisfied` and `celebrated` stay
0 (the allocation is zeroed). Its address becomes entry 0 of the list, and the list's count (`victoryCount` or
`defeatCount`) becomes 1; the check then runs the list as for any other.

**The allied victory** is 0 when `Game.commanderDeath` is 2. Otherwise, for each player *i* from 0 to 9 other
than *L* that plays and whose info flag 0x40 is clear: the result is 0 when its `unitsCreated` is 0; when its
`unitCount` is not 0, the result is 0 unless its `info.f9d_1` and player *L*'s are set, `players[L].allied[i]`
and `players[L].alliedBy[i]` are not 0, and `players[i].allied[j]` is not 0 for every player *j* 0 to 9 that
is still in (*L* and *i* included). After every *i*, the result is 1.

**A condition is met** (game type 1), by class, with its imports and writes:

| Class | Met when | Imports and writes |
| --- | --- | --- |
| `VictoryDestroyAllUnits` | `Game.field_1df2` is 0 | when met: celebrate |
| `VictoryBuildUnitType` | `satisfied` is not 0, or becomes so | when `satisfied` is 0: if `id` is 0, `units.FindUnitTypeId(name)` and `id` becomes its 16-bit result; then a scan of player 0's slice: a unit whose `unitDefIndex` equals `id` and whose `buildLeft` is ±0.0 sets `satisfied` to 1 and celebrates; the scan stops once `satisfied` is not 0 |
| `VictoryMoveUnitToRadius` | `satisfied` is not 0 after the visits | when `pos.y` is 0x12345678: `los_radar.ClampWorldPosToTerrain` with the x and z of `pos` and `pos` itself as the output. Then `map.UnitsInRange(pos, radius, k, ids, 256)` with *k* 0, 256, 512 and so on, while each answer is 256; each id *n* of the ids an answer gives (as many as its result), in order, visits unit slot *n* of `Game.units`: a unit with `playerIndex` 0, whose type matches `name` (any type when `name` is empty) and that can be counted sets `satisfied` to 1 and celebrates. Every id of every answer is visited |
| `VictoryUnitTypePassesX` (`Z`) | `satisfied` is not 0, or becomes so | when `satisfied` is 0, a scan of player 0's slice: a unit whose type matches `name` (any when empty) and whose `cell.x` (`cell.y`) is within 2 of `x` (`z`) sets `satisfied` and celebrates; stop once set |
| `VictoryTimerRunsOut`, `DefeatDeathTimerRunsOut` | `Game.ticks` ≥ `endTick`, both unsigned | none |
| `DefeatAllUnitsKilled` | no unit of player 0's slice can be counted | `satisfied` becomes 1 when it is met, 0 when it isn't |
| `DefeatAnyUnitPassesX` (`Z`) | `satisfied` is not 0, or becomes so | when `satisfied` is 0, a scan of player 1's slice: a unit whose `cell.x` (`cell.y`) is within 2 of `x` (`z`) sets `satisfied` to 1 (no sound); stop once set |
| every other class | `satisfied` is not 0 | none |

A unit's type matches when `name` matches its `def.unitname`. *Within 2*: |*c* − *x*| ≤ 2, with the cell's
coordinate sign-extended and the difference a 32-bit signed number.

### Conditions

The events `PLAYERS_UNIT_DIED` and `PLAYERS_GIVE_UNIT` tell every condition of the victory list, in order,
then every condition of the defeat list, of the unit *u*. Only these classes act; *d* is *u*.`def`, and the
commander name is `Game.sideDefs[s].commander` with *s* the `side` of *u*.`player`'s info (K10):

| Notice | Class | When | Effect |
| --- | --- | --- | --- |
| died | `VictoryKillEnemyCommander` | *u*.`playerIndex` is 1 and *d*.`unitname` matches the commander name | `satisfied` 1; celebrate |
| died | `VictoryKillAllMobileUnits` | *u*.`playerIndex` is 1 and *u*.`motion` is not null | `numUnits` becomes 0, then a scan of player 1's slice adds 1 for each unit with a `motion`, stopping once `numUnits` is above 1; when `numUnits` is at most 1: `satisfied` 1, celebrate |
| died | `VictoryKillAllOfType` | `satisfied` is 0, *u*.`playerIndex` is 1 and `name` matches *d*.`unitname` | `units.FindUnitTypeId(name)`, `id` becomes its 16-bit result, `count` becomes 0, then a scan of player 1's slice adds 1 for each unit whose `unitDefIndex` equals `id`, stopping once `count` is above 1; when `count` is at most 1: `satisfied` 1, celebrate |
| died | `VictoryKillUnitType` | `numLeftToKill` is above 0, *u*.`playerIndex` is 1 and `name` matches *d*.`unitname` | `numLeftToKill` becomes one less; when that is at most 0: `satisfied` 1, celebrate |
| died | `DefeatCommanderKilled` | *u*.`playerIndex` is 0 and *d*.`unitname` matches the commander name | `satisfied` 1 |
| died | `DefeatUnitTypeKilled` | `name` matches *d*.`unitname`, any player (Q3) | `numLeftToKill` becomes one less; when that is at most 0: `satisfied` 1 |
| died | `DefeatAllUnitsKilledOfType` | `name` matches *d*.`unitname`, any player | `units.FindUnitTypeId(name)`, `id` becomes its result, `count` 0, then a scan of player 0's slice and then one of player 1's, each adding 1 per unit whose `unitDefIndex` equals `id` and stopping once `count` is above 1 (so the second scan visits at most one unit when the first ended above 1, Q4); when `count` is at most 1: `satisfied` 1 |
| captured | `VictoryCaptureUnitType` | *u*.`playerIndex` is 1 and `name` matches *d*.`unitname` | `satisfied` 1; celebrate |

No class acts on `PLAYERS_UNIT_CREATED`.

### `Apply(event, size)`

The result is the outcome. A `size` below 8, or below the size of the event's kind (section 2), gives 0 with
no change and no import. *u* is the unit at block offset `event.unit` (null for 0), and *C* the conditions
object. By kind:

| Kind | Refused (outcome 0, no change) when | Effect, imports in order | Outcome |
| --- | --- | --- | --- |
| `PLAYERS_GIVE_UNIT` | *u* is null, `player` is above 9 (unsigned), or *C* is null | the hand-over below | 0 or 1 |
| `PLAYERS_KILL_UNITS` | `player` is above 10 (unsigned) | the kill below | 1 |
| `PLAYERS_UNIT_CREATED` | *u* or *C* is null | none | 1 |
| `PLAYERS_UNIT_DIED` | *u* or *C* is null | the died notice of "Conditions" | 1 |
| `PLAYERS_TRANSFER` | `from` or `to` is above 10 (unsigned), or `resource` is not 0 or 1 | the transfer below | 0 or 1 |
| `PLAYERS_SET_STORE` | `player` is above 9, or `resource` is not 0 or 1 | the store *S* (`energy` for 0, `metal` for 1) of the player becomes `amount` when `add` is 0, else *S* + `amount` (section 5) | 1 |
| `PLAYERS_SET_TYPE` | `player` is above 9 | the player's `type` becomes the low byte of `type`; when the 32-bit `type` is not 3, its `info.kind` becomes that byte too | 1 |
| `PLAYERS_END_GAME` | `victory` is not 0 or 1 | `endGameVictory` becomes `victory`; `endGameFlags` gets bit 2 and bit 5 (1) or bit 6 (0) | 1 |
| `PLAYERS_DEACTIVATE_CONDITIONS` | *C* is null (K7) | *C*.`active` becomes 0 | 1 |
| `PLAYERS_SET_CHEATS` | `clear` or `set` has a bit outside 0x788 | `uiOptionFlags` becomes (`uiOptionFlags` with the bits of `clear` cleared) with the bits of `set` set | 1 |
| `PLAYERS_LEAVE_GAME` | never | `endGameFlags` gets bit 2 | 1 |
| `PLAYERS_SET_CONTROL` | `player` is above 9, or the player doesn't play | `localPlayer` and `playerIndex` become `player` | 1 |
| `PLAYERS_SET_VIEW` | as SET_CONTROL | `playerIndex` becomes `player` | 1 |
| `PLAYERS_SET_WATCHING` | `player` is above 9 (unsigned), or the player is not active | the player's `info.watching` becomes 1 when `watching` is not 0, else 0 (the other bits of the byte are kept); the one import after it is `network.BroadcastPlayerInfo` | 1 |
| `PLAYERS_COMPACT_RANKS` | `g_quirks.rankCompactionPerTick` is not 0 | the rank pass below | 1 |
| any other kind (`ECONOMY_EFFECT_SHARE` included: the engine turns economy's SHARE into the announced `PLAYERS_TRANSFER` below before it reaches `Apply`) | always | none | 0 |

A field the table doesn't use is not read: the `unit` of a kind that names none is ignored.

**The hand-over** of *u* to player *r* = `player`, with *o* = *u*.`player`:

| Case, by the first row that matches | Imports | Outcome |
| --- | --- | --- |
| *o* is player *r* (the same record) | none | 0 |
| *u* is not alive (unit flag 0x10000000 clear) or is dying (unit flag 0x4000 set) | none | 0 |
| *o* is active with `type` 1 or 2, and *r* is not active | the captured notice | 0 |
| *o* is active with `type` 1 or 2, and *r* has `type` 3 | the captured notice, `Emit` SEND_UNIT | 1 |
| *r* is not active, or its `type` is not 1 or 2 | the captured notice | 0 |
| any other | the captured notice, `Emit` CAPTURE_UNIT | 1 |

The captured notice (section "Conditions") comes before the `Emit`, and its `RecordSimEvent`, when it has one,
is the first import. SEND_UNIT is a `PlayersSendUnit` (12 bytes: 209, *u*'s offset, *r*); CAPTURE_UNIT a
`PlayersCaptureUnit` (48 bytes: 210, *u*'s offset, *r*, then the event's `record`, all nine words copied as
they are).

**The kill** of player *k*'s units (*k* = `player`, 10 being the record past the ten players): nothing happens
when the player's `unitCount` is 0 or its `unitsBegin` is null. Otherwise `unitsEnd` is read once, and each unit
from `unitsBegin` to it, in table order, that is alive and not dying when its turn comes gives one `Emit`
KILL_UNIT (`PlayersKillUnit`, 12 bytes: 208, the unit's offset, `selfDestruct`): `selfDestruct` is 0 when the
unit's `player` is active with `type` 1 or 2, else 1 (`type` 3 included). Each KILL_UNIT is delivered before `Emit` returns, so a
later unit's flags are read after the kills before it took effect.

**The transfer** (`from` *f*, `to` *t*, `amount` *a*, `announce` *n*, nonzero meaning announced):

| Case | Imports | Outcome |
| --- | --- | --- |
| *f* or *t* is 10 | none | 0 |
| *n* is not 0, and *a*, lowered to the giver's store (`energy` for resource 0, `metal` for 1) when it is above it (section 5), is 0.0 | none | 0 |
| *n* is not 0, and the lowered *a* is not 0.0 | `economy.Spend`, `Emit` INCOME, the network send | 1 |
| *n* is 0, *a* = 0.0 | none | 0 |
| *n* is 0, *a* ≠ 0.0 | `Emit` INCOME | 1 |

The spend is an `EconomySpend` for player *f*, unit 0, with `resources` 1 and `energy` *a* (resource 0), or
`resources` 2 and `metal` *a* (resource 1), the other amount 0.0; its result is ignored. INCOME is an
`EconomyIncome` (24 bytes: 4, player *t*, unit 0, the same `resources` and amounts). The network send is
`network.SendShareMetal(f, t, a)` for resource 0 and `network.SendShareEnergy(f, t, a)` for resource 1 (Q1).
The module writes no store: the spend and the income are economy's.

**The rank pass**: for each place *i* from 0 while *i* < `numPlayers`: when no player 0 to 9 counted for rank
has `rank` *i*, every player counted for rank whose `rank` is above *i* gets `rank` one less. The pass goes on to
*i* + 1 either way (Q2). No import.

### `UpdatePlayerTail(player)`

*p* is the low byte of `player`. When *p* is `Game.playerIndex`: `mission.GetGameType`; when it gives 3,
`g_economyPacketTick` adds 1 (32 bits, wrapping), and when the new value's low two bits are 0,
`network.BroadcastPlayerEconomy` with the address of player *p*'s record. Otherwise nothing.

### `UpdatePlayersFinish()`

When `g_quirks.rankCompactionPerTick` is not 0, the rank pass runs first. Then `mission.GetGameType`; when it
gives 3, `Game.commanderDeath` is not 2 and there is no combat player, advance the countdown with 0.

### `DeactivateConditions(conditions)`

The `active` of the given object becomes 0; a null object changes nothing. No import.

### `UpdatePlayers()`, `UpdatePlayersOnStream(stream)`

The players pass of `kit:docs/schedule.md` (the phase `players`), with *stream* 0 (the main stream) for
`UpdatePlayers` and the argument for `UpdatePlayersOnStream`. *Deliver m* is the import
`services.SchedPassDeliver(m)`, with the scheduler module ids of `kit:docs/replay-format.md`, "The phase driver"
(economy 1, units 2, players 4, ai 10, los_radar 11). A delivery to players (4) runs the events queued for
players through this module's `Apply`, inside the import, in the order they were published; a recording shows
each as a `c players.Apply` line under the import's `i` line (no stored recording has one). The pass's head,
body, tail and finish have exactly the behaviour, imports and writes of `UpdatePlayerHead`,
`UpdatePlayerBody`, `UpdatePlayerTail` and `UpdatePlayersFinish` above, at the places below, and add no import
line of their own.

The imports, in order:

1. `pathfinding.Step`.
2. The path events: the module zeroes its 28-byte event buffer, then `pathfinding.Poll(event, 28, points, 64)`
   with its 64-point waypoint buffer (not cleared) gives *n*. When *n*, as a signed 32-bit number, is below 20
   (the size of a `PathfindingEventHeader`), the path events end. Otherwise
   `movement.ApplyPathEvent(event, min(n, 28), points)`, and this step repeats from the
   zeroing.
3. For each player *p* from 0 to 9:
   1. Deliver 4; the head of *p*. When it gives 0, *p*'s turn ends here.
   2. Deliver 10, `ai.UpdateSquads(p)`; deliver 11, `los_radar.RefreshUnitIndex(p)`; deliver 2,
      `units.RefreshFactoryIndex(p)`; deliver 10, `ai.UpdatePlayerAI(p)`.
   3. The line of sight: when player *p*'s `unitsBegin` (read once, here) is not null, for each unit *u* of the
      unit table from `unitsBegin` while *u* is not past `unitsEnd` (read again before each unit), 280 bytes
      apart: when *u*'s unit flag 0x10000000 is set, deliver 11 and `los_radar.UpdateUnitLineOfSight(u)`. The
      test is that flag alone.
   4. When *p* equals `Game.playerIndex` (read here): deliver 11, `los_radar.RecordRadarUnits`.
   5. Deliver 4; the body of *p* with *stream*, giving *b*. When *b* is 0, *p*'s turn ends here.
   6. When *b* is 2: deliver 1, `economy.UpdatePlayerEconomy(p)`.
   7. When *p* equals `Game.playerIndex` (read again here): deliver 11,
      `los_radar.UpdateSensorRadarAndCloak`; deliver 11, `los_radar.RecordRadarMapped`.
   8. Deliver 4; the tail of *p*.
4. Deliver 4; the finish.

A delivery or an import of another subsystem can change the block, and each read above is made at its place
in the order: the recordings set what those calls changed from their `o` lines.

## 5. Exactness

- **Random draws:** none in any recorded call, and none in `InitPlayers` (the load stream is not drawn from). Only the respawn draws, from `services.RandomInt` (the
  generator of `rng.seed`, not a game logic stream), two draws per try, x first; the ranges are
  `baseX − 2·(baseX / 10)` and `baseY − 2·(baseY / 10)`, 32-bit signed, the division truncating toward 0.
  `RandomInt` of a range below 2 gives 0.
- **The respawn's arithmetic:** (*a* + *cx*)·65536 and (*b* + *cz*)·65536 are 32-bit, wrapping. The footprint
  cells start at *P*.z − *Hh* and *P*.x − *Hw*, computed as unsigned 32-bit differences, add *Hh* or *Hw* per
  step (wrapping), and are shifted right by 20 as unsigned numbers; the cell's `x` and `y` keep the low 16 bits.
  max(·, 200) is a signed 32-bit comparison of *H*.energy·100 (a 16-bit value times 100, an int). The storage
  bonuses are the exact float of that int. The incomes are float(*H*.energy) × 100.0 in 32-bit float, rounded
  to nearest even.
- **The explored map's size** is the product *h*·*w* plus 7 with its low three bits cleared, in signed 32-bit arithmetic, *w* and *h* the halves of
  `Game.width` and `Game.height` by integer division truncating toward 0 (224 × 102 gives 112, 51 and 5712). The
  clocks and `displayTimer` copy the 32 bits of `Game.ticks`; the last two words are 0xffff, which `unused_100` and
  `unused_102` hold unsigned.
- **The countdown** is signed 16-bit: 0 less one is −1, stored as 0xffff.
- **Clocks and counters:** the update clock adds 30, `g_economyPacketTick` adds 1, both 32-bit wrapping. The
  clock's test is unsigned: clock > `Game.ticks`.
- **Transfers:** the clamp is the 32-bit float comparison *a* > store (false for a NaN on either side, so a NaN
  amount is kept); the zero test is *a* = 0.0 in float, true for +0.0 and −0.0 and false for a NaN. The amount
  passed on is the clamped float, bit for bit.
- **SET_STORE:** *S* + `amount` is one 32-bit float addition, rounded to nearest even.
- **Integer comparisons:** `player`, `from`, `to` and the cheat bits are tested as unsigned 32-bit numbers.
  `unitCount` and `numPlayers` are unsigned 16 bits; `rank` is an unsigned byte compared with the place *i*.
  `numLeftToKill`, `numUnits` and `count` are signed 32-bit; `numLeftToKill` of `DefeatUnitTypeKilled` can go
  below 0.
- **Ids:** `units.FindUnitTypeId` returns an unsigned 16-bit value (ABI 7: zero-extended), 0 for a name with no
  type (`kit:interfaces/units.h`), which the module uses as it is; `id` stores its low 16
  bits, and a unit's `unitDefIndex` is compared with `id` as 16-bit values.
- **`buildLeft`** is compared with 0.0 as a float: −0.0 counts as 0, a NaN does not.

## 6. Quirks

- **Q1.** `network.SendShareMetal` announces a transfer of energy and `network.SendShareEnergy` one of metal,
  as `kit:interfaces/network.h` names its resource kinds.
- **Q2.** The rank pass looks at each place once, so a run of gaps or a rank past `numPlayers` takes more than
  one pass to close; one `PLAYERS_COMPACT_RANKS` is one pass.
- **Q3.** `DefeatUnitTypeKilled` counts the deaths of matching units of any player, and its `numLeftToKill`
  keeps going down past 0.
- **Q4.** `DefeatAllUnitsKilledOfType` scans player 1's slice after player 0's even when the count is already
  above 1, so that scan visits one unit and may add one more to `count`.
- **Q5.** The respawn's footprint test offsets the position by the whole map's `height` and `width` in
  position units, not by a cell: of the nine cells most lie off the map.
- **Q6.** `VictoryDestroyAllUnits` is met while player 1 has no units, whatever the other players hold, and it
  never sets its `satisfied`.
- **Q7.** `InitPlayers` makes the profiles call (`ai.LoadProfiles`) once after the slots, even when no slot is set up,
  and a player that is active with `type` 3 (a player on another machine) gets the call that makes its squads and none of
  the other four calls.

## 7. Examples

Each is taken from the kit's recordings and recomputed from this spec's definitions.

1. `kit:tests/replay/players/console-economy.txt`, call at tick 10 of `Apply`: `PLAYERS_SET_STORE`, player 0,
   resource 0, `add` 1, `amount` f32:0x447a0000 (1000.0), size 24; `Player#0.energy` is f32:0x447a0000.
   *S* + `amount` = 2000.0: `w Player#0.energy f32:0x44fa0000`, result 1, no import.
2. The same file, tick 40, `PLAYERS_TRANSFER` from 0 to 1, resource 1 (metal), `amount` f32:0x42c80000
   (100.0), announced. `Player#0.metal` is f32:0x424c0000 (51.0), so *a* becomes 51.0: `economy.Spend` (the line
   `i services.ScheduleEconomySpend = 1`), `Emit` INCOME of 24 bytes to player 1, `resources` 2, `energy` 0.0
   and `metal` 51.0 (`i services.Emit (4,1,null,2,f32:0x00000000,f32:0x424c0000) 24`), then
   `i network.SendShareEnergy 0 1 f32:0x424c0000`; result 1. At tick 50, resource 0 with `Player#0.energy`
   1000.0 keeps 100.0 and sends `network.SendShareMetal 0 1 f32:0x42c80000`.
3. `kit:tests/replay/players/mission-defeat-all-units.txt`, tick 360, `UpdatePlayerBody(0)`: game type 1, clock 360
   (not above the tick), countdown 0, `active` 1. The clock becomes 390 (`4:86`, 0x186). *V*: one
   `GetGameType`, `VictoryDestroyAllUnits` not met (`Game.field_1df2` is not 0). *D*: one `GetGameType`;
   `DefeatAllUnitsKilled` finds no unit of player 0 that can be counted, so it is met. The countdown goes from 0
   to −1 (`0:ffff`) and the match ends with 0: `endGameFlags` 0 → 68 (bits 2 and 6). Three `GetGameType` in all;
   result 1, since bit 2 is now set.
4. `kit:tests/replay/players/allied-victory.txt`, tick 330, `UpdatePlayerBody(0)`, game type 3, countdown 1: *D* is
   0 (player 0's `unitCount` is not 0), *V* (the allied victory) is 1, so the countdown becomes 0 (`0:00`); clock
   330 → 360 (`4:68`, 0x168); result 1. `UpdatePlayerTail(0)` then: `GetGameType` 3, `g_economyPacketTick` 11 →
   12, whose low two bits are 0, so `network.BroadcastPlayerEconomy Player#0`. At tick 360 the countdown goes
   from 0 to −1 and the match ends with 1: `endGameFlags` 36 (bits 2 and 5), `endGameVictory` 1.
5. `kit:tests/replay/players/mission-capture.txt`, tick 499, `Apply` of `PLAYERS_GIVE_UNIT`, `Unit#282` to player
   0, size 48. *o* is `Player#1` (active, `type` 2) and *r* `Player#0` (active, `type` 1); the unit is alive
   (`flags` 0x30280321, bit 28 set, bit 14 clear). The captured notice: `VictoryCaptureUnitType#1` (`name`
   "CORGEO") matches `UnitDef#123` "CORGEO" and `playerIndex` 1, so `satisfied` and `celebrated` become 1 with
   `i services.RecordSimEvent 2 0 [0,0] 2`; then `Emit` CAPTURE_UNIT, 48 bytes, with *r* 0 and the event's nine
   `record` words, all 0 (`i services.Emit (210,Unit#282,0,0,0,0,0,0,0,0,0,0) 48`); result 1. The `UNIT_DIED` of `Unit#282` in the same tick runs `DefeatAllUnitsKilledOfType#1`:
   `units.FindUnitTypeId "CORGEO" = 123`, `id` 123, and the scans give `count` 2.
6. `kit:tests/replay/players/skirmish2.txt`, tick 29 and 30, `UpdatePlayerHead`: players 0 and 1 (`active` 1,
   `type` 2, `index` 0 and 1) give 1, players 2 to 9 (`active` 0) give 0. At tick 30 the bodies of players 0 and 1 (clock 30)
   both give 2; for player 0: it is still in, `type` 2, `endGameFlags` bit 2 clear, countdown −1.
7. `kit:tests/replay/players/mission-defeat-passes-x.txt`, tick 0, `UpdatePlayerBody(0)`: the
   `VictoryMoveUnitToRadius#1` centre (8000, 4700) has the marker y, so
   `los_radar.ClampWorldPosToTerrain 8000 4700` writes (524288000, 5505024, 310771712) to `pos`; one
   `map.UnitsInRange` with skip 0 and capacity 256 answers 14, under 256, so it is the only one; none of the 14
   units meets the condition.

8. `kit:tests/replay/players/orders-move-attack.txt`, `UpdatePlayers` at tick 180: `pathfinding.Step`, then one
   `pathfinding.Poll` answering 0 (below 20), so no path event. Player 0 (`Game.playerIndex` 0, `localPlayer`
   0): deliver 4, the head gives 1; deliver 10, `ai.UpdateSquads 0`, deliver 11, `los_radar.RefreshUnitIndex 0`,
   deliver 2, `units.RefreshFactoryIndex 0`, deliver 10, `ai.UpdatePlayerAI 0`; its one live unit, deliver 11,
   `los_radar.UpdateUnitLineOfSight Unit#1`; deliver 11, `los_radar.RecordRadarUnits`; deliver 4, the body:
   clock 180 (`4:b4`) is not above the tick, so it becomes 210 (`4:d2`); game type 2, *D* (one more
   `GetGameType`) 0 and *V* (one more) 0, so three `GetGameType`, and the body gives 2; deliver 1,
   `economy.UpdatePlayerEconomy 0`; deliver 11, `los_radar.UpdateSensorRadarAndCloak`, deliver 11,
   `los_radar.RecordRadarMapped`; deliver 4, the tail: `GetGameType` 2, nothing else. Player 1 the same up
   to its body (`Unit#251`, no `RecordRadarUnits`), whose clock becomes 210 (`8:d2`) and which gives 2 with
   no import, as 1 is not *L*: deliver 1, `economy.UpdatePlayerEconomy 1`, deliver 4 and the tail, which does
   nothing. Players 2 to 9: deliver 4 each, the head gives 0. Then deliver 4 and the finish's `GetGameType`.
   At tick 181 `Poll` answers 24 (a STARTED event, `movement.ApplyPathEvent` with size 24), then 28 (a FINISHED
   event with its four waypoints, size 28), then 0; each body gives 0, as each clock, 210, is above 181, so
   neither turn goes past its body.

9. `kit:tests/replay/players/skirmish2.txt`, `InitPlayers` at tick 0 (the load): the game is 224 by 102, players 0 and 1
   are `active` 1, `type` 2, `index` 0 and 1, with `econ` and `explored` null, and players 2 to 9 have `type` 0, so
   they are left as they are. Player 0: *t* is 0, so the clocks and `displayTimer` stay 0 (the region has no write
   line, the clocks being 0 already; `displayTimer` is outside the recorded write set), and the figures are 0. `econ` is null, so `i services.SimAlloc 52 = alloc#1`
   and the player's `econ` is `UnitResources#1` (a state object is numbered by first appearance in the recording, not by allocation, `kit:docs/replay-format.md`, "Objects": player 1's is `UnitResources#2`); then `i services.Emit (0,0,null) 12`. *w* is 112 and *h* 51, so
   `exploredWidth` 112, `exploredHeight` 51, `exploredSize` (51·112 + 7) with its low three bits cleared, 5712 (it is
   already a multiple of 8), and `i services.SimAlloc 5712 = alloc#2` gives `explored` (`w Player#0.explored [5712]`,
   every byte 0). The player is active with `type` 2, so after `i ai.CreateSquads Player#0` come
   `i ai.CreateSquadManager Player#0`, `i ai.CreatePlayerAI 0`, `i los_radar.CreateUnitIndex 0` and
   `i units.CreateFactoryIndex 0`. Player 1 does the same with `alloc#3` and `alloc#4` and `Emit (0,1,null)`
   (an `o rng.seed` line follows its `SimAlloc` of 52: a change of the seed that the replayer sets from the line, as in
   "Routes and the recordings"; the module draws nothing and ignores it). The call ends with `i ai.LoadProfiles`
   and its `f` line. The `w` lines show `kills`, `losses`, `commanderKills` and `commanderLosses` 0 and the
   figures 0 for every slot 0 to 9: a field of the write set with no known value counts as different
   (`kit:docs/replay-format.md`, "Lines"), so the slots 2 to 9, which the module leaves as they are, show those fields too,
   and `w Player#N.exploredWidth 0` and `exploredHeight 0` are theirs.

10. `kit:tests/replay/players/commander-respawn.txt`, tick 360, `UpdatePlayerBody(0)`: game type 3, `commanderDeath` 2,
    countdown 0, so after *D* (the second `GetGameType`) the respawn runs. `Game.sideDefs[0].commander` is "ARMCOM":
    `units.FindUnitTypeId "ARMCOM" = 34`. `baseX` and `baseY` are 4096, so *cx* and *cz* are 409 and the ranges are
    4096 − 818 = 3278 (`i services.RandomInt 3278 = 206`, then `= 3198`). *P* is ((206 + 409)·65536, 0,
    (3198 + 409)·65536) = (40304640, 0, 236388352). `width` and `height` are 256, so *Hw* and *Hh* are 16777216 and
    the nine cells, each the unsigned value shifted right by 20, are (22, 38, 54) for *X* and (209, 225, 241) for
    *Z*, which the nine `ScheduleMapCanPlaceUnitFootprint` lines show in order. All nine answer 1, `FindFeatureAtPos` gives 65535,
    and the mission's `lavaWorld` (the sixth word of the `GetMissionParams` record) is 1, so `map.GetCellMeanHeight`
    (50, above `seaLevel` 35) is the last test and *P* is taken. `units.CreateUnit 0 34 (40304640,0,236388352) 1 1 0`
    gives `Unit#1`; `Player#0.flags` becomes 1, the two `Emit`s of INCOME carry 100000.0 (0x47c35000) as `energy`
    and then as `metal` (the host's 1000 in hundreds, times 100), then `Emit` RECALCULATE and the
    FOCUS_COMMANDER event; the countdown becomes −1 and the update clock goes from 360 to 390 (`w region 0:ffff 4:86`);
    the result is 2.

Not covered by any recording: `UpdatePlayersOnStream`, `DeactivateConditions` and `Shutdown`; a
`c players.Apply` delivery inside the pass; a `Poll` answer above 28;
watch mode, and a respawn with `lavaWorld` 0, a try that fails a test or a null unit; `PLAYERS_SET_CHEATS`,
`PLAYERS_LEAVE_GAME`, `PLAYERS_COMPACT_RANKS` and every refusal of `Apply`; SEND_UNIT and the refusals of the hand-over; an unannounced transfer and the zero amount;
the classes `VictoryKillEnemyCommander`, `VictoryKillAllMobileUnits`, `VictoryBuildUnitType`,
`VictoryUnitTypePassesX`, `VictoryUnitTypePassesZ`, `VictoryTimerRunsOut`, `DefeatUnitTypeKilled`,
`DefeatDeathTimerRunsOut` and `DefeatAnyUnitPassesZ`, and a radius condition met; an empty condition list; a
second `map.UnitsInRange` call; the rank pass of `UpdatePlayersFinish`; in `UpdatePlayerBody`, game type 1
with *V* 1, a game type other than 1 with *L*'s info flag 0x40 set, and every row in which *D* is 1 outside
game type 1 (the countdown rows and watch mode, the respawn row aside); a check of a game type other than 1 to 3; and
a *p* above 9; the advance of the countdown in `UpdatePlayersFinish`; `PLAYERS_SET_TYPE` with `type` 3;
`PLAYERS_END_GAME` with `victory` 0; `PLAYERS_KILL_UNITS` for player 10 and a KILL_UNIT with `selfDestruct` 1;
a transfer with a NaN amount or store, or with `from` equal to `to`; and an `Apply` whose `size` is too small;
`PLAYERS_SET_WATCHING`; and, in `InitPlayers`, a player of `type` 3 or 1 (the load recording has only computer
players), a slot with `type` not 0 and `active` 0, an `econ` or an `explored` that is not null on entry, a map
whose halves give a size of 0, and a `Game.ticks` that is not 0. The recordings do not judge the clocks
(0 at tick 0, so no `w` line), `displayTimer`, `unused_100` and `unused_102` (outside the recorded write set), or the
clearing of bit 0 of `flags` (0 on entry). The values this spec gives are the ones to write. A module that zeroes the figures, `kills`,
`losses`, `commanderKills` and `commanderLosses` of a `type` 0 slot cannot be told from one that leaves them: the `w`
lines give 0 after the call, and the block holds 0 there. The halving of an odd width or height and the rounding of the size are not shown either
(224 by 102 gives 5712, a multiple of 8 already).

## 8. Kit version

Kit `interfaces-v209` and `reference-traces-v106`, with players at `kit:interfaces/players.h` version 5.5, whose entry
exports the load slot `InitPlayers`, lists the imports of other subsystems and `services.LoadAlloc` for it (section 2) and
gives provisional budgets, and whose header has `PLAYERS_SET_WATCHING` (kind 206). The load recording is `skirmish2` (`kit:tests/replay/loads.json`),
and the other recordings of `kit:tests/replay/players/` start after the load; `commander-respawn` is the recording of the
respawn (section 7, example 10).

The NaNs rule and the manifest entry's budgets of section 2 are stated at `interfaces-v237`, the first kit that has the
canonical-NaN rule (ABI section 3.3). The pin above holds for the rest of this spec.

What `interfaces-v209` settles, which this spec relies on:

- `InitPlayerResources` is an engine slot that no module runs, and a module's load takes the branch of no saved game
  (`kit:docs/schedule.md`, "What the steps promise"), so `InitPlayers` reads and writes nothing of the starting resources;
- the replayer compares `services.SimAlloc` calls in order by size, and answers a load publish at once
  (`kit:docs/replay-format.md`, "The imports of a load", "The calls of a load into other subsystems").
