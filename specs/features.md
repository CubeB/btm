# features

## 1. Role

Features are the things on the map that are not units: trees, rocks, wrecks and the like. Each feature type has a
footprint of cells, and a placed feature fills its cells: the first cell (its origin) holds the type's number and the
others say how far they are from it. A feature with a 3D model, and a sprite feature that burns or plays its dying
animation, also holds a spot: an entry of a pool of 2048 kept on three lists (used, at rest and free). Other modules
publish to features when a unit leaves a wreck, a unit reclaims a feature, a wreck is resurrected and an explosion
hits a feature; the console and the map loader publish too. Each tick, in its phase, features advances the
animation of every animated type, scans one cell of the map, where a feature may seed a copy of itself nearby, and
updates each spot of the used list: a wreck falls or comes to rest, a fire burns, spreads and burns out, and a dying
feature turns into its dead type. Features also answers which feature is on a cell or under a position, and where a
footprint's centre is.

Features also loads its own data when a match loads: it reads every feature definition file of the game, builds the
table of feature types (`Game.features`) one type at a time, as the map and the unit types name them, from the
definitions, the animation files and the 3D models they name, and then links each type to the types it turns into.
What it reads and builds belongs to features alone, and the other modules reach it only through the type's number.

## 2. Interface

### Slots (`kit:interfaces/features.h`, version 5.2)

The module exports twenty slots, nine of which are load slots (`kit:docs/module-abi.md`, section 18.1: the host calls
each, in the order of `kit:docs/schedule.md`, "The load", while a match loads, never in a tick; the three that
`los_radar.LoadTntMap` imports are called at the places of its calls). The engine keeps three
slots (`engine` of the manifest entry, `kit:docs/module-abi.md`, section 6): it runs its own implementation of them and
the module does not export them.

| Slot | When it is called |
| --- | --- |
| `UpdateFeatures` | the features phase (phase 5), once a tick; see `UpdateFeatures` in section 4 |
| `LoadFeatureFileList` | match load, step 1: the feature definition files, kept until `FreeFeatureFileList` (module, load) |
| `NopAfterFeatureEnum` | match load, step 3: nothing (module, load) |
| `InitFeatureAnimPool` | match load, step 6, from `los_radar.LoadTntMap`, once, before the first `LoadFeatureType` (module, load) |
| `LoadFeatureType` | match load, step 6, from `los_radar.LoadTntMap`, once for each feature name of the map file (module, load) |
| `PlaceMissionFeatures` | match load, step 6, from `los_radar.LoadTntMap`, when it makes the call (once), after its last placing of a feature (module, load) |
| `StampFeatureMetal` | match load, step 6, from `los_radar.LoadTntMap`, when it makes the call (once), after its mapped memory and before its eyeball memory (module, load) |
| `FindOrLoadFeatureType` | match load, from `units.LoadUnitTypes` (step 7) once for each unit type's corpse, and from `ResolveFeatureLinks`; also while a unit type reloads during play (module, load) |
| `ResolveFeatureLinks` | match load, step 10: the dead, reclaimed and burnt types of every type (module, load) |
| `FreeFeatureFileList` | match load, step 11: the list of files is dropped (module, load) |
| `FreeFeaturePool` | when a match shuts down; the engine's (below) |
| `SaveFeatures`, `LoadFeatures` | when a game is saved or loaded, outside the tick; the engine's (below) |
| `GetCellFeature` | a query, from map, units, orders, weapons, ai and the engine |
| `GetFootprintCentre` | a query, from weapons and orders |
| `Apply` | for each event of features' inbox (PLACE, REMOVE, DAMAGE, RECLAIM, REMOVE_ALL): at once on a synchronous route or outside the tick, otherwise when the engine delivers the inbox |
| `Place` | synchronous, from units (a corpse under the sea); the engine delivers features' inbox first |
| `FeatureTypeCount` | a query, at the start of the features phase |
| `AnimateFeatureType` | in the features phase, once for each feature type in index order |
| `ScanFeatureCell` | in the features phase, once, after the type loop |
| `FirstFeatureSpot` | in the features phase, once, after the scan |
| `UpdateFeatureSpot` | in the features phase, once for each spot of the used list, from `FirstFeatureSpot` along the spot each call returns, until -1 |
| `FindFeatureAtPos` | a query, from orders and players |

`kit:docs/schedule.md`, "Routes", and `kit:data/routes.csv` give the routes: units' PLACE, orders' RECLAIM and REMOVE and
weapons' DAMAGE reach `Apply` at once (synchronous); the engine's PLACE, REMOVE and REMOVE_ALL (the map loader and the
console) and los_radar's PLACE (the features of the map, published from its load) are queued, and are published only outside the tick, where every route delivers at once. The engine
delivers features' inbox before the type loop, before the scan and before each spot (`kit:interfaces/features.h`, the comment
of the interface).

**The three load slots that `los_radar.LoadTntMap` calls.** `InitFeatureAnimPool`, `PlaceMissionFeatures` and
`StampFeatureMetal` are slots of features' own entry (the entry exports them, and a slot is the module's when the module
exports it, `kit:docs/module-abi.md`, section 18.1, so none of them is the engine's): `los_radar.LoadTntMap` (step 6) imports
each as `features.<slot>`, and the host answers the import by running the slot of the features module, at the place in the
load where the call stands (`kit:docs/module-abi.md`, section 18.3). The order of these calls among `LoadTntMap`'s other calls is los_radar's and is judged
as its imports; what each does to the block, and the imports it makes, are features' and are judged in features' load
recording.

**The engine's slots.** Features' entry in the kit's manifest (`kit:wasm/modules.json`, `engine`) keeps three slots in
the engine: `FreeFeaturePool` (the end of a match), `LoadFeatures` (a saved game's features, outside the tick and the
match load) and `SaveFeatures` (a query of a saved game, outside the tick). The module does not export them, and the host
calls the engine's native slot instead, with features' state in the block as the native slot reads it (ABI section 6,
"Engine slots"; section 9.3, "What stays in the engine"). Their subsection in section 4 states what each leaves in the
block that the module's slots then read.

### The manifest entry

The kit's manifest has features' entry, and the module must match it exactly (ABI 4.2 and 9.1):

- `name` and `interface`: `features`.
- `exports`, in this order: `UpdateFeatures`, `LoadFeatureFileList`, `FreeFeatureFileList`, `NopAfterFeatureEnum`,
  `ResolveFeatureLinks`, `InitFeatureAnimPool`, `PlaceMissionFeatures`, `StampFeatureMetal`, `GetCellFeature`,
  `FindOrLoadFeatureType`, `GetFootprintCentre`, `Apply`, `Place`, `FeatureTypeCount`, `AnimateFeatureType`,
  `ScanFeatureCell`, `FirstFeatureSpot`, `UpdateFeatureSpot`, `FindFeatureAtPos`, `LoadFeatureType`. The other three
  slots are the engine's (above). The entry lists the load slots as exports, and a module that lacks one is refused,
  naming it (ABI 18.8).
- `engine`: `FreeFeaturePool`, `SaveFeatures`, `LoadFeatures`.
- `data`: `g_game`, `g_simGlobals`, `g_extTdf`, `g_blockBase` (ABI 8.2). The module reads `g_game` and `g_blockBase`.
- `majors`: `features` 5, `los_radar` 5, `map` 9, `mission` 2, `network` 2, `scripts` 4, `weapons` 4, `files` 3,
  `services` 4.
- `data_base` 262144 and `table_base` 112: the module's window of `window` (32768) bytes from 0x40000, and its 32 table
  entries from 112 (ABI 2.2 and 2.3).
- `publishes`: `{"4": 24, "48": 8, "49": 12, "50": 20, "51": 20}`: economy's INCOME (`EconomyIncome`, 24 bytes), which
  the route table carries from features' outbox to economy, and features' own FREE_STATE (`FeaturesFreeState`, 8),
  INIT_STATE (`FeaturesInitState`, 12), PASS_MAPS (`FeaturesPassMaps`, 20) and AREA_DAMAGE (`FeaturesAreaDamage`, 20).
  `Emit` takes any kind a route carries from the calling module's outbox (ABI 9.3).
- `blocked`: the kit's entry is blocked, and its `fuel_budget` 7797520 and `size_budget` 71000 (at `interfaces-v237`) are provisional
  (ABI 4.2 and 11.3): the budgets were measured from an earlier clean-room module of the game, which had no load slots.
  The gate judges a module of it on the recordings route, without budgets (ABI section 15, "A blocked entry is judged
  without budgets"): every recording of `kit:tests/replay/features/`, with `budgets: not_judged`. A module built from this
  spec meters itself by rule version 1 (ABI section 11) and exports `__fuel_set` and `__fuel_get`. Its `.wasm` is
  larger than the 15800 bytes of this spec's pin when it holds the parsers and the loaders of the load slots below; the
  budget changes with the module that needs it, when the manifest is settled (section 8).
- NaNs: the module keeps the canonical-NaN rule, version 1 (ABI section 3.3, in the kit from `interfaces-v237`). Its
  build runs the kit's canonical-NaN pass, or one written from the rule, on the linked module, before or after the
  fuel pass, and last the kit pass's `--check` on the module as it ships, which must exit 0 (`specs/TEMPLATE.md`,
  section 2, "NaNs", gives the tool, its exit status and why the order does not matter). The engine's loader refuses a
  module that breaks the rule, and the module cannot count on the engine to rewrite it at load
  (`specs/engine-core.md`, section 4.9).
- Slot kinds, as the entry gives them:

| Slot | Kinds |
| --- | --- |
| `UpdateFeatures`, `ScanFeatureCell` | `[] -> void` |
| `GetCellFeature` | `[block] -> int` |
| `GetFootprintCentre` | `[linear, block, linear] -> void` |
| `Apply` | `[linear, int] -> int` |
| `Place` | `[linear] -> int` |
| `FeatureTypeCount`, `FirstFeatureSpot` | `[] -> int` |
| `AnimateFeatureType` | `[int] -> void` |
| `UpdateFeatureSpot` | `[int] -> int` |
| `FindFeatureAtPos` | `[linear, linear, linear] -> int` |
| `LoadFeatureFileList`, `FreeFeatureFileList`, `NopAfterFeatureEnum`, `ResolveFeatureLinks`, `PlaceMissionFeatures`, `StampFeatureMetal` | `[] -> void` |
| `InitFeatureAnimPool` | `[linear] -> void` (the map's information record, an address in the calling module's memory, which the slot does not read) |
| `FindOrLoadFeatureType`, `LoadFeatureType` | `[linear] -> int` (the name, a NUL-ended text of the caller's memory) |

The `unsigned short` results of `GetCellFeature`, `FindFeatureAtPos` and `FindOrLoadFeatureType` are returned
zero-extended (ABI 7).

- Imports, as the entry lists them:

| Import | Kinds | Used for |
| --- | --- | --- |
| `los_radar.GetMapCell` | `[int, int] -> block` | the cell at a cell position, or 0 off the map; the cell of a mission feature's placing, and the cells of a footprint that `StampFeatureMetal` writes |
| `los_radar.SoundHeardMask` | `[linear] -> int` | argument 4 of the sound of a feature that starts to burn |
| `map.GetCellMeanHeight` | `[linear] -> int` | the ground under a falling spot |
| `map.GetGroundHeight` | `[linear] -> int` | the height of a footprint's centre |
| `mission.GetGameType` | `[] -> int` | whether the match runs the multiplayer rules (game type 3) |
| `mission.CountMissionFeatures` | `[] -> int` | the number of features the mission places (`PlaceMissionFeatures`) |
| `mission.GetMissionFeature` | `[int, linear] -> int` | the mission's feature of an index, into a 12-byte record of the module's memory (`PlaceMissionFeatures`) |
| `network.SendFeatureHit` | `[block, int, int] -> void` | a hit that this machine does not apply (arguments: the weapon definition, x, z) |
| `network.SendFeatureKilled` | `[int, int] -> void` | a feature that a hit killed, in game type 3 (x, z) |
| `network.SendFeatureBurning` | `[int, int] -> void` | a feature that started to burn (x, z) |
| `network.SendFeatureReclaimed` | `[block, int, int] -> void` | a feature that a unit reclaimed, in game type 3 (the unit, x, z) |
| `scripts.ObjectStateSize` | `[linear] -> int` | the size of the piece state of a feature type's model |
| `services.GameRand` | `[int] -> int` | the two draws of a burning feature's smoke, from stream 0 (section 5, "Draws") |
| `services.RandomInt` | `[int] -> int` | the scan's seeding, a fire's burn time and its spread (section 5, "Draws") |
| `services.SimAllocTagged` | `[linear, int] -> linear` | the piece state of a placed feature with a model, tag `"Object State"`; the spots and the pseudo-unit of the pool, tags `"FEATURE ANIM DATA"` and `"Feature Unit"` (`InitFeatureAnimPool`) |
| `services.RecordSimEvent` | `[int, int, linear, int] -> void` | the three sim event kinds below |
| `services.InitGafSequence` | `[linear, linear, int] -> void` | starting a spot's animation and its shadow on a sequence of the type |
| `services.StepGafSequence` | `[linear] -> int` | advancing a type's or a spot's animation by a tick |
| `services.GetGafSequenceFrame` | `[linear] -> linear` | the frame a burning spot's animation shows, for its smoke (0 when the cursor has no entry) |
| `services.Emit` | `[linear, int] -> void` | publishing INCOME, FREE_STATE, INIT_STATE, PASS_MAPS and AREA_DAMAGE |
| `weapons.FindWeaponByName` | `[linear] -> block` | the burn weapon of a feature type the load adds (`LoadFeatureType`) |
| `services.SimRealloc` | `[linear, int] -> linear` | growing the table of feature types by one record (`LoadFeatureType`) |
| `services.LoadAlloc` | `[int] -> linear` | what the load keeps outside the block: files, GAF and model copies, texts (ABI 18.4) |
| `services.FatalError` | `[linear] -> void` | ending the game when a record is missing from the feature files |
| `files.LengthByName` | `[linear] -> int` | the size of a file the load reads |
| `files.ReadAt` | `[linear, linear, int, int] -> linear` | reading a whole file into a buffer of the load region |
| `files.FindFirst`, `files.FindNext`, `files.FindClose` | `[linear, linear, int, int] -> int`, `[int, linear] -> int`, `[int] -> int` | listing the feature files (`LoadFeatureFileList`) |

- Hooks: every slot of `kit:interfaces/features.h` says "Hooks: none", and the module raises none.

### Kit gaps

At the kit of section 8 these are the gaps, which this spec works around or states:

- **State between the load slots.** The file list that `LoadFeatureFileList` reads is used by `LoadFeatureType`,
  `FindOrLoadFeatureType` and `ResolveFeatureLinks` until `FreeFeatureFileList`. ABI section 12 says a module keeps
  nothing between ticks outside the block; it does not say what a module keeps between the calls of a load. The module
  may keep the list in the load region, with its address in a static of its own, until `FreeFeatureFileList` clears the
  static; the statics that the host hashes after each tick then hold what they held before the load.
- **Models.** ABI 7.1 says the host copies a loaded model into the load region when a field first points at one; ABI
  18.7 and 18.4 say a module that loads its own data writes the layout itself. This spec follows 18.7: the module
  builds the model (section 4, "A loaded model").
- **The budgets.** `size_budget` 15800, at this spec's pin, predates the load slots (above); at `interfaces-v237` it is 71000.
- **Load data of a module.** ABI section 13 words the load data error of a GAF service as an address that is "no copy the
  host made", and the gate's host maps the copies it made; the tables a module builds with `LoadAlloc` are in the same
  region (ABI 9.3, 18.7), and the replay answers the GAF imports from the recording, so only a live game shows whether
  the host takes them.
- **The order of writes among imports.** The recordings do not hold the order of a module's writes among its imports (a
  recording lists an import's call in order, and the call's writes at its end, `kit:docs/replay-format.md`), so a replay
  cannot judge what a publish's subscriber reads from the block. D20 states that order, and only the game judges it.
  `Spot.vel` is in no write set of `Apply` or `Place` (`kit:data/replay_schema.json`), so the `vel` words that
  `FEATURES_SINK` writes show in the recordings only as the `r Spot#N.velY` of a later `UpdateFeatures`
  (`edges-targeting-lead.txt`).

### Arguments outside the block

- **An event** given to `Apply` is a payload of `kit:interfaces/features.h` in the caller's memory (`linear`), `size`
  bytes, starting with `FeaturesEventHeader`: `FeaturesPlace` (48 bytes), `FeaturesRemove` (16), `FeaturesDamage`
  (16), `FeaturesReclaim` (20), or the header alone (4) for REMOVE_ALL. Every field is a 32-bit integer; the `unit`
  of RECLAIM is a block offset.
- **`Place`** takes a `FeaturesPlace` in the caller's memory, read only.
- **A cell** given to `GetCellFeature` is the address of a `Cell` of `Game.cells`, in the block.
- **`GetFootprintCentre`**: `cell` is the address of a `Point16` (`x`, then `y`, each signed 16 bits), read only;
  `def` is the address of a `Feature` of `Game.features`, in the block; `out` is the address of a `Vec3` that the slot
  writes whole.
- **`FindFeatureAtPos`**: `pos` is the address of a `Vec3`, read only; `cell` and `size` are each the address of a
  `Point16`, or 0. The slot writes them only as section 4 says.
- **A position** is a `Vec3` of three signed 32-bit fixed-point numbers, 65536 to a world unit and 2^20 to a cell
  (16 world units). A cell position (x, z) is in cells, z being the row.

### Events

Features records three kinds of sim event, each through `services.RecordSimEvent` with flags 0; `kit:docs/sim-events.md`
gives their arguments, phases and order:

- `SIM_EVENT_TIMED_SUB_PARTICLES`: when a feature whose type has the geothermal bit is placed (D9). Its position is
  the position the placement was given, or the footprint's centre; its list is 4.
- `SIM_EVENT_WHITE_SMOKE`: when a burning sprite spot is updated on a tick whose number is a multiple of 3 (D16). Its
  list is 5; its position is the footprint's centre moved by two draws scaled by the current frame (section 5).
- `SIM_EVENT_SOUND_AT_NAME`: when a feature starts to burn (D10), with sound name 1, at the cell (x, z): x and z are the
  cell coordinates times 2^20, y is the cell's `Cell.height` times 2^16, and argument 4 is what
  `los_radar.SoundHeardMask` returns for that position.

The terms "spot flag bit 0", "feature number 0xfffb" and "game type 3" are those of `kit:docs/sim-events.md`, Terms.

## 3. State

Features keeps no region of its own. Its state is view state in the block, hashed by the trace where it lies.

### Owned

| Field | Type | Meaning |
| --- | --- | --- |
| `Cell.feature` | u16 | on a feature's origin cell, the feature type's number (an index of `Game.features`); 0xffff for no feature, 0xfffe for a cell that another cell's feature covers, 0xfffd for a border cell that the map's load leaves with no feature (the recordings hold many), 0xfffc for what a placement of type 0xfffc writes (D9); the values 0xfffb to 0xffff are markers, not numbers (feature number 0xfffb) |
| `Cell.spot` | u16 | on an origin cell whose spot flag (`Cell.flag0`) is set, the spot's index; on an origin cell without it, the damage the feature has taken (D14); on a covered cell, the two bytes `Cell.offsetY` (low byte) and `Cell.offsetX` (high byte), the distance from the origin in rows and columns |
| `Cell.flags` | u8 | bit 0 (`Cell.flag0`): the origin cell holds a spot; bits 3 to 6 (`Cell.owner`): the player that owns the feature, 10 for none. Features writes these bits only; bits 1, 2 and 7 are map's and stay as they are |
| `Game.pool` (`Pool`) | | `entries` (a block offset: the 2048 spots), `usedHead`, `restHead`, `freeHead`: the spot at the head of each list, or -1; `featureUnit` (a block offset: the 280-byte pseudo-unit that `InitFeatureAnimPool` allocates), written by `InitFeatureAnimPool` and, as 0 at the end of a match, by the engine's `FreeFeaturePool`, and by no other slot |
| `Cell.metal` | u8 | the metal of the ground under a cell, which the map's load wrote; `StampFeatureMetal` replaces it under the footprint of a feature with metal, and no other slot of features writes it |
| `Spot` (48 bytes) | | the spots, below |
| `Game.scanIndex` | int | the cell the scan last visited, as an index of `Game.cells` |
| `Feature.anim`, `Feature.shadowAnim` | `Handle` | the animation cursors of a type that animates; the load starts them, and `AnimateFeatureType` steps them |
| `Game.features`, `Game.featureCount` | a block offset, int | the feature types, 256 bytes each (`Feature`), and their count: the load slots (section 4) build them, one type at a time; every other slot only reads them. No line of a recording names `Game.features`: the replay judges the table through `Feature#N` and the sharing of pointers, and the module keeps the table's address in the field, where its next call finds it |
| `Feature` | 256 bytes | the fields of a type below; the load slots write each of them |

A spot's fields, by `kit:layout.json`'s `Spot`; several overlay each other, and which ones a spot uses depends on its
type:

| Field | Offset | Meaning |
| --- | --- | --- |
| `prev`, `next` | 0, 2 | the list links: `next` is the spot nearer the head (-1 at the head), `prev` the spot after it, away from the head (-1 at the tail); a list is walked from its head along `prev` |
| `state` | 4 | a model's spot: the piece state, a block offset, 0 for none |
| `pos` | 8 | a model's spot: its position (three words at 8, 12 and 16) |
| `vel` | 20 | a model's spot: its velocity (three words at 20, 24 and 28) |
| `anim`, `shadow` | 4, 16 | a sprite's spot: the cursors of its animation and its shadow (12 bytes each: `index`, `value`, `kind`, three bytes, then `src` at offset 8, the frame table's address or 0) |
| `rot` | 32 | the rotation, three signed 16-bit angles |
| `damage` | 38 | u16: the damage a model's feature has taken |
| `x`, `z` (`cell`) | 40, 42 | the feature's origin cell, signed 16 bits each |
| `feature` | 44 | u16: the feature type |
| `timer` | 46 | u8: a burning spot's ticks until it spreads (the same byte as `burnTime` and `animBits`) |
| `flags` | 47 | u8: bit 0 `used` (the spot burns), bit 1 `reclaimed`, bit 2 `hasShadow`, bit 3 `noSend`, bit 4 `bit4`, bits 5 to 7 `bits5` |

**Which record carries each list field.** The spots of the pool are `Spot` records, and the recordings name them `Spot#N`:
`prev` is at byte 0 and `next` at byte 2. `FeatureSpot`, another record of `kit:layout.json` over the same 48 bytes, has the two
the other way round (`next` at 0, `prev` at 2), so a module that links the lists through `FeatureSpot` reads each link from
the wrong field; this spec's `prev` and `next` are those of `Spot`. The list heads are the fields `usedHead`, `restHead`
and `freeHead` of `Pool` (`Game.pool`, 20 bytes, the lines `Pool#0.usedHead`); `FeatureAnimPool` (`Game.anim`) is the same
memory seen from 16 bytes earlier, where those words are `activeHead` (the used list), `idleHead` (the rest list) and
`freeHead`. `Game.pool` and `Game.anim` start 16 bytes apart: `nameCount` and `names` are words of `FeatureAnimPool` only,
not of `Pool`, and they are `Game.featureCount` and `Game.features` (section 4, `InitFeatureAnimPool`).

A spot whose type has the noobject bit is a **sprite spot**: it uses `anim`, `shadow` and `timer`. Any other is a
**model spot**: it uses `state`, `pos` and `vel`. The bytes a spot does not use keep what an earlier user of the spot
left there (Q3, Q4, Q5).

### Read

| Field | Meaning |
| --- | --- |
| `Game.cells` | a block offset: the cells, `Game.width` times `Game.height` of 13 bytes, row by row; the cell at (x, z) has index z × width + x |
| `Game.width`, `Game.height` | the map's size in cells |
| `Game.features`, `Game.featureCount` | a block offset: the feature types, 256 bytes each, and their count (owned above: the load slots write them) |
| `Game.defs` | a block offset: the unit definitions; `InitFeatureAnimPool` copies it into the pseudo-unit (section 4) |
| `Game.weapons` | the 256 weapon definitions, `WeaponDef`, 277 bytes each: `damage` (u16) and `fireStarter` (u8) |
| `Game.ticks` | the tick |
| `Game.uiOptionFlags` | bit 3 (value 8): features can be damaged |
| `Game.playerIndex`, `Game.players` | this machine's player, and `Player.info` (a block offset, never 0 for this machine's player) of each player: `PlayerInfo.host` (bit 0 of the byte at `flags_97`). `Game.players` is 10 `Player` records of 331 bytes in a row, so this machine's `Player` starts at `Game.players` + 331 × `Game.playerIndex`; its `info` is the block offset in its 4 bytes at offset 39, and `PlayerInfo.host` is bit 0 of the byte at offset 151 of that |
| `Game.windX`, `Game.windZ` | the wind, signed |
| `Game.seaLevel` | u8, the sea level in world units |
| `Game.gravity` | int |
| `Cell.unit` | the unit on a cell, 0 for none (map's) |
| `Cell.height` | u8, the cell's height (map's) |
| `Unit.playerIndex` | u8, the reclaiming unit's player: the only field of the unit that RECLAIM's behaviour uses (the recordings restore `Unit.cell` and `Unit.footprint` before the call too; they are inputs the module does not use) |
| `Game.units`, `Game.unitsEnd` | block offsets: the unit table's first unit and its end, units of 280 bytes (`Unit`) |

The fields of a feature type (`Feature`, by `kit:layout.json`) that the slots of a tick read: `footprint` (two signed 16-bit numbers,
x then z), `object` (the address of the type's model, load data, or 0), `seqburn`, `seqburnshad`, `seqdie`,
`seqdieshad`, `seqreclamate`, `seqreclamateshad` (the addresses of frame tables, load data, or 0), `burnweapon` (a
block offset of a `WeaponDef` of `Game.weapons`, or 0), `burnTime`, `damage` (u16), `energy`, `metal` (f32), `dead`,
`burnt`, `reclamate` (u16 type numbers, 0xffff for none), `spreadChance`, `seedChance`, `seedSpread` (u8), and
`flags16`:

| Bit of `flags16` | `kit:layout.json` name | Meaning |
| --- | --- | --- |
| 0 | `noobject` | a sprite type, with no model |
| 1 | `animating` | the type's animation runs |
| 2 | `animtrans` | the sprite's pictures are drawn translucent (presentation's) |
| 3 | `shadtrans` | the shadow's pictures are drawn translucent (presentation's) |
| 4 | `flamable` | the feature can burn |
| 5 | `geothermal` | a vent: a placement records the plume |
| 6 | `blocking` | the feature blocks movement (map's) |
| 7 | `reclaimable` | a unit can reclaim the feature |
| 8 | `autoreclaimable` | a unit reclaims it by itself |
| 9 | `indestructible` | a plain remove (D8) refuses it, and DAMAGE does nothing |
| 10 | `nodisplayinfo` | the interface shows no information on it (presentation's) |
| 11 | `nodrawundergray` | it is not drawn under unexplored ground (presentation's) |

Bits 12 to 15 are 0. The load slots write all twelve (section 4, "`LoadFeatureType(name)`").

**The record's layout.** A `Feature` is 256 bytes, laid out by `kit:layout.json`. Its fields by offset: `name` 0 (128
bytes); `description` 128 (20 bytes); `footprint` 148 (`footprintX`, `footprintZ`, 16 bits each); the 16 bytes at 152
are `object` (a 32-bit address) for a type with a model and `filename` (a text of 16 bytes) for a sprite type; `anims`
168; `seq` 172; `seqshad` 176; `seqburn` 180; `seqburnshad` 184; `seqdie` 188; `seqdieshad` 192; `seqreclamate` 196;
`seqreclamateshad` 200; `anim` 204 and `shadowAnim` 216 (`Handle`, 12 bytes: `index` u16 at 0, `value` u16 at 2, `kind`
u8 at 4, `src` 32 bits at 8); `burnweapon` 228 (a block offset); `burnTime` 232 (u16); `damage` 234 (u16); `energy`
236 and `metal` 240 (f32); `dead` 244, `burnt` 246 and `reclamate` 248 (u16); `height` 250, `spreadChance` 251,
`seedChance` 252 and `seedSpread` 253 (u8); `flags16` 254 (u16).

**Load data of a type.** Four fields hold a linear address of the load region (`kit:docs/module-abi.md`, sections 7.1 and
18.4), never a block offset: `object` (the first node of the type's model), `anims` (the first byte of the type's
loaded GAF), the eight `seq...` fields (a sequence record of that GAF) and `anim.src`, `shadowAnim.src` (the sequence
record of `seq` and of `seqshad`, when a cursor runs). 0 is none. The load builds these (section 4, "A loaded GAF" and
"A loaded model"); no slot of a tick changes them.

A slot writes the fields it names above and no other byte of the block (`InitFeatureAnimPool` also writes the words of the pseudo-unit and the two words of the table that its section names): the spot bytes a spot's type does not use stay as
they are. `Cell.spot` is the same two bytes as `Cell.offsetY` and `Cell.offsetX` (the 16-bit number `offsetX` × 256 + `offsetY`: a spot
of 256 is an `offsetX` of 1 and an `offsetY` of 0), so a write of one shows in the recording as a line for each of the fields that changes.

### Between ticks

- Every spot is on exactly one of the three lists, and `Pool.usedHead`, `restHead` and `freeHead` name their heads.
- A cell whose `Cell.flag0` is set is an origin cell whose spot is `Cell.spot`, and that spot's `cell` is that cell.
- At match start (`InitFeatureAnimPool`) every spot is free: `freeHead` is 0, spot i has `prev` i + 1
  and `next` i - 1, spot 0 has `next` -1 and spot 2047 has `prev` -1, `usedHead` and `restHead` are -1, every other
  byte of the 2048 spots is 0, and `Game.scanIndex` is 0.

## 4. Behaviour

Within one call, the order of import calls is observable, and so is the order of a write among them, where an
import's callee reads the block: a publish through `services.Emit` of a kind whose route is synchronous, or any
publish outside the tick, is delivered at once, and its subscriber reads the block as the writes made before the
publish left it. D20 gives, for each kind features publishes, the writes the subscriber must find. Every other write
is compared at the end of the call, so the order the definitions list it in carries no meaning.

A **draw** is a call of `services.RandomInt`; `services.GameRand` is named where it is meant. Every import named
below is made at the point of its definition, in the order the definitions give, and each publish is one
`services.Emit` of the named payload with its size.

### Definitions

**D1. The cell at (x, z)** is the cell of index z × `Game.width` + x of `Game.cells`, taken without an import. **A
cell from `GetMapCell`** is what `los_radar.GetMapCell(x, z)` returns (0 off the map). A cell's position is its index
modulo `Game.width` (x) and its index divided by `Game.width` (z).

**D2. The origin of a cell** is the cell itself, except for a cell whose `Cell.feature` is 0xfffe: then it is the cell
whose index is the cell's index minus (`Cell.offsetY` × `Game.width` + `Cell.offsetX`), and its position is the
cell's position minus (`offsetX`, `offsetY`).

**D3. The footprint centre** of a cell position (cx, cz) for a type of footprint (fx, fz) is the position with x =
(fx + 2 × cx) × 2^19 and z = (fz + 2 × cz) × 2^19, and y = h × 2^16, where h is what `map.GetGroundHeight` returns
for the address of a `Vec3` that holds that x and z (its y is not read). One `GetGroundHeight` import each time it is
taken.

**D4. Moving spot i to a list** (used, rest or free; "the list's head" is `Pool.usedHead`, `restHead` or
`freeHead`). Spot i leaves the list it is on: the spot that was its `next` (when not -1) gets i's old `prev` as its
`prev`, the spot that was its `prev` (when not -1) gets i's old `next` as its `next`, and when i was the head of its
list (one of the three heads equals i) that head becomes i's old `prev`. Spot i becomes the head of the target
list: its `next` is -1, its `prev` is the target's old head (read after i left its list, -1 for an empty list), and
that spot, when not -1, gets `next` i.

**D5. Taking a spot.** When `freeHead` is -1 the pool is full and nothing is written. Otherwise the spot i at
`freeHead` is moved to the used list (D4) and its bit 0 of `flags` is cleared; its other bytes are left as they are.

**D6. Clearing a cell:** `Cell.feature` becomes 0xffff and bit 0 of `Cell.flags` is cleared. The other bits of
`Cell.flags` and `Cell.spot` stay (Q10).

**D7. A PASS_MAPS publish** for an origin at position (x, z) of a type of footprint (fx, fz): a `FeaturesPassMaps` of
x, z, fx, fz (20 bytes).

**D8. Removing the feature of a cell, plain or forced.** Let o be the origin of the cell (D2) and T the type that
`o.Cell.feature` names.

| Case | Imports, in order | Written | Result |
| --- | --- | --- | --- |
| `o.Cell.feature` is 0xfffb or more | none | nothing | 0 |
| plain, and T has the indestructible bit | none | nothing | 0 |
| otherwise | when `o.Cell.flag0` is set and T is not a sprite type: FREE_STATE (`FeaturesFreeState`, 8 bytes) with the spot's `state`; then PASS_MAPS (D7) for o and T's footprint | when `o.Cell.flag0` is set: for a model type the spot's `state` becomes 0, and the spot `o.Cell.spot` moves to the free list (D4). o is cleared (D6), and so is each cell of T's footprint from o (rows 0 to fz - 1, columns 0 to fx - 1) whose `Cell.feature` is 0xfffe | 1 |

The publishes of a removal fall among its writes as D20 says.

**D9. Placing type t on cell c, with a position or none, a rotation or none, and an owner.** Let (ax, az) be c's
position (D1), and T the type t (taken without checking `Game.featureCount`).

| Case | Imports, in order | Written | Result |
| --- | --- | --- | --- |
| t is 0xffff | none | nothing | none |
| t is 0xfffc | none | `c.Cell.feature` becomes 0xfffc | none |
| ax + fx is more than `Game.width`, or az + fz more than `Game.height` | none | nothing | none |
| a remove of a cell of the footprint gives 0 (a marker, or an indestructible feature) | the imports of the removes up to it (below) | what the removes before it wrote (Q7) | none |
| T is a model type and the pool is full after the removes | the removes' | the removes' | none |
| T is a model type | the removes'; D3 when no position is given; `scripts.ObjectStateSize(T.object)`; `services.SimAllocTagged("Object State", size)`; INIT_STATE; a geothermal type's plume (below); PASS_MAPS (D7) for (ax, az) and T's footprint | below | the spot |
| T is a sprite type | the removes'; a geothermal type's plume; PASS_MAPS | below | none |

The publishes of a placement fall among its writes as D20 says.

- **The removes.** The cells of the footprint from c are visited row by row (rows 0 to fz - 1, then columns 0 to
  fx - 1), and each whose `Cell.feature` is not 0xffff gets a plain remove (D8), with its imports and writes. The first
  remove that gives 0 ends the placement: the cells cleared before it stay cleared.
- **A model type:** a spot is taken (D5), spot i. Its `feature` becomes t, `damage` 0, `cell` (ax, az); `pos` becomes
  the given position, or the footprint centre of (ax, az) for T (D3); `rot` becomes the given rotation, or (0, 0, 0);
  `state` becomes the block offset of the address `SimAllocTagged` returned. Its `vel` and its `flags` but bit 0 are
  left as they are (Q3, Q5). The INIT_STATE is a `FeaturesInitState` (12 bytes) of that offset and t. `c.Cell.feature`
  becomes t, `c.Cell.spot` i, `c.Cell.flag0` 1.
- **A sprite type:** `c.Cell.feature` becomes t, `c.Cell.spot` 0, `c.Cell.flag0` 0.
- **Both:** `c.Cell.owner` becomes the owner's low 4 bits. Every other cell of the footprint, at row r and column k
  from c, gets `Cell.feature` 0xfffe, `Cell.offsetX` k, `Cell.offsetY` r and `Cell.flag0` 0.
- **The plume.** When T has the geothermal bit: `SIM_EVENT_TIMED_SUB_PARTICLES` with the given position, or with the
  footprint centre of (ax, az) for T, taken again (D3, one more `GetGroundHeight` import, after the model's
  INIT_STATE), and the list 4: `RecordSimEvent(10, 0, [x, y, z, 4], 4)`.

**D10. Lighting the cell (x, z).** Let c be the cell from `GetMapCell(x, z)` (one import) and T its type.

| Case | Imports after `GetMapCell`, in order | Written |
| --- | --- | --- |
| c is 0, `c.Cell.feature` is 0xfffb or more, `T.seqburn` is 0, `c.Cell.flag0` is set, or the pool is full | none | nothing |
| otherwise | `InitGafSequence(spot.anim, T.seqburn, 0)`; `InitGafSequence(spot.shadow, T.seqburnshad, 0)` when `seqburnshad` is not 0; the draw of the burn time; `los_radar.SoundHeardMask(position)`; `RecordSimEvent(31, 0, [1, x, y, z, mask], 5)` (`SIM_EVENT_SOUND_AT_NAME`, section 2); `network.SendFeatureBurning(x, z)` | below |

A spot is taken (D5). Its `feature` becomes `c.Cell.feature`; `x` and `z` become x and z; `timer` becomes the burn
time, b + `RandomInt`(b), where b is `T.burnTime` halved (rounded down), kept to its low 8 bits (Q11); in `flags`,
`used` becomes 1, `hasShadow` 1 when `seqburnshad` is not 0 and 0 otherwise, and `noSend` 0, the other bits as D5 left
them. `c.Cell.spot` becomes the spot's index and `c.Cell.flag0` 1. The sound's position is (x × 2^20,
`c.Cell.height` × 2^16, z × 2^20).

**D11. Felling the cell (x, z), by a hit (r = 0) or by a reclaim (r = 1).** c is the cell from `GetMapCell(x, z)`; when
its `Cell.feature` is 0xfffe, x and z become the origin's position (D2) and c the cell from a second `GetMapCell` of
that position. T is c's type. The first cell is never 0 (D11 is reached only for a cell that holds a feature) and
neither is the origin of a covered cell. For a sprite type the animation pair is (`seqdie`, `seqdieshad`) when r is 0
and (`seqreclamate`, `seqreclamateshad`) when r is 1; for a model type there is none.

| Case | Imports after the `GetMapCell`s | Written |
| --- | --- | --- |
| `c.Cell.feature` is 0xfffb or more | none | nothing |
| the pair's animation is not 0, and `c.Cell.flag0` is set or the pool is full | none | nothing |
| the pair's animation is not 0 | `InitGafSequence(spot.anim, animation, 0)`; `InitGafSequence(spot.shadow, shadow, 0)` when the shadow is not 0 | a spot is taken (D5): its `feature` becomes `c.Cell.feature`, `x` and `z` x and z, and in `flags` `used` 0, `reclaimed` r, `hasShadow` 1 or 0 as the shadow is given, `bit4` r; `c.Cell.spot` becomes its index and `c.Cell.flag0` 1 |
| otherwise (a model type, or no animation) | those of D12 for (x, z) and r | those of D12 |

**D12. Replacing the feature at (x, z) by its dead type, with r = 0 or 1.** c is the cell from `GetMapCell(x, z)` and T
its type. The new type v is `T.reclamate` when r is 1, otherwise `T.dead`.

| Case | Imports after `GetMapCell`, in order | Written |
| --- | --- | --- |
| c is 0, or `c.Cell.feature` is 0xfffb or more | none | nothing |
| `c.Cell.flag0` is set | a plain remove of c (D8); a placement (D9) of v on c with the position and rotation below, owner 10 | the remove's and the placement's |
| otherwise | a plain remove of c; a placement of v on c with no position, no rotation, owner 10 | the same |

When `c.Cell.flag0` is set, s is the spot `c.Cell.spot`: when bit 1 (`reclaimed`) of `s.flags` is set, v is
`T.reclamate` whatever r is (Q5). The placement's position is the three words of `s.pos` and its rotation `s.rot`,
read after the remove; for a sprite spot these are the bytes of its cursors (Q4). When the remove gave 0 (an
indestructible feature), the placement is still made, and is refused unless v is 0xffff or 0xfffc (Q6).

**D13. Burning out the spot s.** c is the cell from `GetMapCell(s.x, s.z)`. When c is 0 nothing more happens.
Otherwise a plain remove of c (D8), then, when the burnt type `Game.features[s.feature].burnt` is not 0xffff, a
placement of it on c with no position, no rotation and owner 10 (D9); when the remove gave 0 that placement is refused
unless the type is 0xfffc (Q6).

**D14. A hit on the cell (x, z) by weapon w** (`Game.weapons`[w]), where c is the cell at (x, z) (D1, no import) and T
its type. The result is 1 when the hit killed the feature.

| Case | Imports, in order | Written | Result |
| --- | --- | --- | --- |
| bit 3 of `Game.uiOptionFlags` is clear | none | nothing | 0 |
| `c.Cell.feature` is 0xfffb or more, or T has the indestructible bit | none | nothing | 0 |
| `GetGameType` is 3 and `PlayerInfo.host` of this machine's player (`Game.players[Game.playerIndex]`) is clear | `mission.GetGameType`; `network.SendFeatureHit(address of the weapon definition, x, z)` | nothing | 0 |
| T has the flamable bit, the weapon's `fireStarter` is not 0, and `c.Cell.flag0` is clear | `GetGameType`; those of lighting (x, z) (D10) | D10's | 0 |
| `c.Cell.flag0` is set and T is a sprite type | `GetGameType` | nothing | 0 |
| `c.Cell.flag0` is set, and the spot s = `c.Cell.spot` has (`s.x`, `s.z`) other than (x, z) | `GetGameType` | nothing | 0 |
| `c.Cell.flag0` is set: `s.damage` + the weapon's `damage`, kept to 16 bits, is less than `T.damage` | `GetGameType` | `s.damage` becomes that sum | 0 |
| `c.Cell.flag0` is set and that sum is `T.damage` or more | `GetGameType`; those of felling (`s.x`, `s.z`) with r = 0 (D11); in game type 3, `network.SendFeatureKilled(x, z)` | `s.damage` becomes the sum; D11's | 1 |
| `c.Cell.flag0` is clear: the weapon's `damage` + `c.Cell.spot` is less than `T.damage` | `GetGameType` | `c.Cell.spot` becomes that sum, kept to 16 bits | 0 |
| `c.Cell.flag0` is clear and that sum is `T.damage` or more | `GetGameType`; felling (x, z) with r = 0; in game type 3, `SendFeatureKilled(x, z)` | D11's | 1 |

`GetGameType` is made once, in the cases that reach it. A kill whose felling does nothing (a full pool, Q13) still
gives 1.

**D15. A reclaim by unit u at position p.** x and z are `p.x` and `p.z` divided by 2^20, rounded toward zero. c is the
cell from `GetMapCell(x, z)` and a second `GetMapCell(x, z)` gives the cell the type is read from, d: T is the type of
d's origin (D2). There is no type when d is 0, when `d.Cell.feature` is below 0xfffb and not below
`Game.featureCount`, when it is 0xfffb or more and not 0xfffe, or when it is 0xfffe and the origin's `Cell.feature` is
0xfffb or more.

| Case | Imports after the two `GetMapCell`s, in order | Written | Result |
| --- | --- | --- | --- |
| no type | none | nothing | 0 |
| `c.Cell.flag0` is set and T is a sprite type (Q9) | none | nothing | 0 |
| otherwise | INCOME (energy); INCOME (metal); those of felling (x, z) with r = 1 (D11); `mission.GetGameType`; when it is 3, `network.SendFeatureReclaimed(address of u, x, z)` | D11's | 1 |

The two INCOMEs are `EconomyIncome` payloads (24 bytes) of kind 4 (economy's INCOME), player `u.Unit.playerIndex`,
unit u's block offset (the unit's own account, not 0), and: resources 1, energy `T.energy`, metal 0.0; then resources
2, energy 0.0, metal `T.metal`. The floats are copied bit for bit.

**D16. Updating spot i.** s is spot i and T = `Game.features[s.feature]`. The result is `s.prev` as it was before the
update.

| Case | Imports, in order | Written |
| --- | --- | --- |
| model spot, `vel` all 0 | none | spot i moves to the rest list (D4) |
| model spot, `vel` not all 0 | `map.GetCellMeanHeight(address of s.pos)`, after `pos` is moved | `pos` becomes `pos` + `vel` (each word wrapping); with g = the height returned × 2^16: when `pos.y` ≤ g, `pos.y` becomes g and `vel` (0, 0, 0); else when `pos.y` < `Game.seaLevel` × 2^16, `vel` becomes (0, -11468, 0); else `vel.y` becomes `vel.y` - `Game.gravity` |
| sprite spot, `used` set (burning) | the smoke when `Game.ticks` (unsigned) is a multiple of 3; `StepGafSequence(s.anim)`; `StepGafSequence(s.shadow)` when `hasShadow` is set; then: when `s.anim.src` is 0, those of burning out (D13); else when `timer` is above 0 and `noSend` is clear, and `timer` - 1 is 0, those of the spread (D17) | when `s.anim.src` is 0: D13's; else when `timer` is above 0 and `noSend` is clear: `timer` drops by 1, and at 0 D17's |
| sprite spot, `used` clear (dying) | `StepGafSequence(s.anim)`; `StepGafSequence(s.shadow)` when `hasShadow` is set; when `s.anim.src` is then 0, those of replacing (`s.x`, `s.z`) with r = 0 (D12) | the cursors; D12's |

The results of `StepGafSequence` are ignored.

**The smoke:** the footprint centre of (`s.x`, `s.z`) for T (D3); `GetGafSequenceFrame(address of s.anim)`, the current
frame f, which is never 0 (a burning spot's `anim.src` is not 0 when its smoke is made, and its `index` is below the
table's count); two `GameRand(0)` draws; then `RecordSimEvent(28, 0, [x, y, z, 5], 4)` (`SIM_EVENT_WHITE_SMOKE`),
with x and y moved as section 5, "The smoke", gives.

**D17. The spread from a burning spot s of type T at (cx, cz).**

1. **Around:** each cell position (x, z) with z from cz - 3 to cz + 3 and, within each z, x from cx - 3 to cx + 3,
   but (cx, cz) itself: `GetMapCell(x, z)`; when the cell is not 0, its `Cell.feature` is below 0xfffb, its
   `Cell.flag0` is clear and its type has the flamable bit: a draw `RandomInt(100)`, and when the draw is below that
   type's `spreadChance`, those of lighting (x, z) (D10).
2. **Downwind:** a point starts at (cx × 2^16, cz × 2^16), and (lx, lz) at (cx, cz). Five times: the point's x grows
   by 2 × `Game.windX` and its z by 2 × `Game.windZ`; the cell position (x, z) is the point's high 16 bits, as signed
   numbers (section 5); when (x, z) is not (lx, lz), the same test as in step 1 is made on (x, z) (`GetMapCell`, and
   the draw and the lighting when the cell passes), and (lx, lz) becomes (x, z).
3. **The fire's damage:** when `T.burnweapon` is not 0: the footprint centre of (cx, cz) for T (D3), then an
   AREA_DAMAGE (`FeaturesAreaDamage`, 20 bytes) of the weapon's number, (`burnweapon` - the block offset of
   `Game.weapons`) / 277, and that centre. The publish is delivered at once, and weapons' handling of it can publish
   DAMAGE events to `Apply` (D14) before `Emit` returns; nothing of the update follows the publish but its result.

**D18. Animating type k.** When `Game.features[k]` has the animating bit: `StepGafSequence(address of its anim)`,
then `StepGafSequence(address of its shadowAnim)`. Otherwise nothing. The results are ignored.

**D19. The scan step.** `Game.scanIndex` drops by 1. When it is then below 0, it becomes `Game.width` ×
`Game.height` - 1, and nothing else happens. Otherwise, with c the cell of that index and T its type:

| Case | Imports, in order | Written |
| --- | --- | --- |
| `c.Cell.feature` is 0xfffb or more, or `c.Cell.flag0` is set | none | the index only |
| the draw `RandomInt(100)` is `T.seedChance` or more | none (the draw) | the index |
| otherwise | the draw; the x draw; the z draw; `GetMapCell(x, z)`; when that cell t is not 0, `c.Cell.unit` is 0 and `t.Cell.feature` is 0xffff, those of placing `c.Cell.feature` on t with no position, no rotation, owner 10 (D9) | the index; D9's |

x is the index modulo `Game.width` plus `RandomInt(T.seedSpread)` minus `T.seedSpread` / 2 (rounded down); z is the
index divided by `Game.height` (Q1) plus `RandomInt(T.seedSpread)` minus `T.seedSpread` / 2. The x draw comes before
the z draw. The test reads the scanned cell's unit, not the target's (Q2).

**D20. What a publish finds in the block.** The tables above list a definition's imports and its writes in two
columns. The order of a write among the imports matters for these publishes, whose subscribers read the block (the INCOME of
D15 carries its payload and reads none of features' writes), and for the `GetCellMeanHeight` of D16, which D16 places
after `pos` is moved:

| Publish | Subscriber | The block it finds |
| --- | --- | --- |
| FREE_STATE (D8) | scripts | none of the removal's writes is made: the spot's `state` holds its offset, the spot is on its list, and every cell of the footprint holds what it held when the removal began |
| INIT_STATE (D9) | scripts | the removes of D9 are made, and the spot's writes (D5's taking, `feature`, `damage`, `cell`, `pos`, `rot` and `state`), and none of the placement's cell writes: `Cell.feature`, `Cell.spot`, `Cell.flag0`, `Cell.owner` and the footprint's other cells are as the removes left them |
| PASS_MAPS (D8, D9) | map | every write of the removal or placement that publishes it: in a removal, when `o.Cell.flag0` was set, the spot is on the free list and a model type's spot has `state` 0; o and each covered cell of the footprint are cleared (D6); in a placement the spot's and the cell's writes are made, `Cell.owner` is the owner's low 4 bits, and every other cell of the footprint holds `Cell.feature` 0xfffe, `Cell.offsetX` its column, `Cell.offsetY` its row and `Cell.flag0` 0 |
| AREA_DAMAGE (D17) | weapons | every write of the update so far: the spread's lightings (D10) and `timer` already dropped |

A removal or placement that another definition makes (D12, D13, D19) publishes as it does alone: a removal of D12 or
D13 finishes, with its PASS_MAPS, before the placement after it begins, and the placement's PASS_MAPS is the last thing
the placement does. A REMOVE_ALL (`Apply`) is a forced remove (D8) of each cell in turn, each publishing as it does
alone. The `vel` words that a PLACE with `FEATURES_SINK` writes (`Apply`, PLACE) are written after the placement's
PASS_MAPS.

### `UpdateFeatures()`

The features phase. Its effects, in order: for k from 0 to `Game.featureCount` - 1 (the count read once, first), D18
for k; then D19; then, from i = `Pool.usedHead` (read once, after the scan) while i is not -1, D16 for spot i, i
becoming D16's result. `edges-targeting-lead` holds it (1,300 calls).

### `AnimateFeatureType(type)`

The effects of D18 for `type`.

### `ScanFeatureCell()`

The effects of D19.

### `FirstFeatureSpot()`

Returns `Pool.usedHead`. Writes nothing.

### `UpdateFeatureSpot(spot)`

The effects of D16 for spot `spot`, and returns D16's result.

### `FeatureTypeCount()`

Returns `Game.featureCount`. Writes nothing.

### `GetCellFeature(cell)`

Returns `Cell.feature` when it is below 0xfffb; the `Cell.feature` of the cell's origin (D2), whatever it is, when it
is 0xfffe; 0xffff otherwise. No import, no write.

### `FindFeatureAtPos(pos, cell, size)`

(x, z) is (`pos.x` / 2^20, `pos.z` / 2^20), each shifted right arithmetically and kept to its low 16 bits as a signed
number. p is the cell from `GetMapCell(x, z)`.

| Case | Imports | Written | Result |
| --- | --- | --- | --- |
| p is 0 | `GetMapCell` | nothing | 0xffff |
| `p.Cell.feature` is 0xfffe | two in all: `GetMapCell(x, z)`, which gave p, then `GetMapCell` of (x - `offsetX`, z - `offsetY`), each kept to signed 16 bits; that cell then stands for p in the two rows below (it is never 0: a covered cell's origin is on the map) | | |
| `p.Cell.feature` is 0xfffb or more | as above | nothing | 0xffff |
| otherwise | as above | `cell`, when not 0, becomes the position of p (the shifted position, or the moved one); `size`, when not 0, becomes `Game.features[p.Cell.feature].footprint` | `p.Cell.feature` |

### `GetFootprintCentre(cell, def, out)`

`out` becomes the footprint centre of (`cell.x`, `cell.y`) for `def`'s footprint (D3), with one `GetGroundHeight`
import. Nothing else is written.

### `Apply(event, size)`

A size below 4 gives 0 before `kind` is read. The module reads no more of an event than its kind's payload, never beyond `size`. Then by `kind`; an unknown kind gives 0 with no change. A size below the
kind's payload (PLACE 48, REMOVE 16, DAMAGE 16, RECLAIM 20) gives 0 with no change, and so does an event outside the
limits below (ozgb/btm#25: a malformed event changes nothing and does not trap). The recordings hold no event outside
them.

| Kind | Limits | Effects | Outcome |
| --- | --- | --- | --- |
| PLACE 32 | `x` from 0 to `Game.width` - 1, `z` from 0 to `Game.height` - 1; `feature` below `Game.featureCount`, or 0xffff, or 0xfffc; `owner` from 0 to 10 | placing `feature` (its low 16 bits) on the cell at (`x`, `z`) (D1), with the position `pos` when `flags` has `FEATURES_HAS_POS` (1) and none otherwise, the rotation of the low 16 bits of each `rot` word when `flags` has `FEATURES_HAS_ROT` (2) and none otherwise, and `owner` (D9). When a spot was placed and `flags` has `FEATURES_SINK` (4): the spot's `vel.y` becomes -11468 and its `vel.z` 0; `vel.x` stays (Q3) | 1 when a spot was placed, 0 otherwise (Q12) |
| REMOVE 33 | `x`, `z` on the map, as for PLACE | removing the feature of the cell at (`x`, `z`) (D8), forced when `force` is not 0 and plain when it is 0 | D8's result |
| DAMAGE 34 | `x`, `z` on the map; `weapon` from 0 to 255 | the hit on (`x`, `z`) by `weapon` (D14) | D14's result |
| RECLAIM 35 | `unit` not 0, at least `Game.units`, below `Game.unitsEnd`, and a multiple of 280 bytes from `Game.units` | the reclaim by that unit at (`pos[0]`, `pos[1]`, `pos[2]`) (D15) | D15's result |
| REMOVE_ALL 36 | none | for each cell of `Game.cells` in index order whose `Cell.feature` is below 0xfffb or is 0xfffe, as the cell is when it is visited: a forced remove of that cell (D8) | 1 |

### `Place(place)`

The PLACE row of `Apply` for the payload `place`, with its limits, and its outcome as the result.

### The load slots

`LoadFeatureFileList`, `NopAfterFeatureEnum`, `InitFeatureAnimPool`, `LoadFeatureType`, `PlaceMissionFeatures`,
`StampFeatureMetal`, `FindOrLoadFeatureType`, `ResolveFeatureLinks` and `FreeFeatureFileList` are load slots
(`kit:docs/module-abi.md`, section 18): the host calls them while a match loads, never in a tick or between ticks, in the
order of `kit:docs/schedule.md`, "The load": `LoadFeatureFileList` (step 1), `NopAfterFeatureEnum` (3), then, from
`los_radar.LoadTntMap` (step 6), `InitFeatureAnimPool` once, `LoadFeatureType` once for each feature name of the map file,
in the file's order, `PlaceMissionFeatures`, after the last placing of a feature, and `StampFeatureMetal`, after the map's
mapped memory (the last two once each, when `LoadTntMap` makes their calls); then `FindOrLoadFeatureType` (from `units.LoadUnitTypes`, step 7, for each unit type's
corpse), `ResolveFeatureLinks` (10) and `FreeFeatureFileList` (11). `FindOrLoadFeatureType` is also called while a unit
type reloads during play (ABI 18.6) and by `ResolveFeatureLinks`. `PlaceMissionFeatures` adds the types that the mission
names and the map does not, by the rule of `LoadFeatureType`, before it places them: the recording `mission-build-unit`
holds type 17, `IceMetal03`, added that way. Apart from the placings of `PlaceMissionFeatures`, which publish and record
as D9 says, these slots publish nothing, record no sim event, draw nothing from any stream (the load stream's `rng.load`
is the same before and after any of them) and make no call of another subsystem but those each slot's section names.
They write only the fields this section names, and they start from the block as the calls before them left it:
`Game.featureCount` and `Game.features` are 0 at the first call of `LoadFeatureType` of a match (`InitFeatureAnimPool` writes them).

The load recording `mission-build-unit` (`kit:tests/replay/loads.json`) holds their calls, and the gate judges the block
writes, the imports in order, the results and the draws (`kit:docs/replay-format.md`, "Load slots"). It does not judge the
bytes of the load region, the addresses that `services.LoadAlloc` returns, or the bytes of a file: every file the module
reads is answered from the game directory the replay runs with, which the replay checks against the recording's `f` lines
(`kit:docs/replay-format.md`, "A module's own load" and "The imports of a load"). The fields that hold a pointer into a table
the module built (`Feature.anims`, the `seq...` fields, `Feature.object`, `anim.src` and `shadowAnim.src`) are judged
by which fields share an object, never by an address or an ordinal (`kit:docs/replay-format.md`, "A pointer into a table a
module built"). So the `Feature#N.seq` of two types is the same object exactly when the two types hold the same
sequence record of one loaded GAF, and `Feature#N.anim.src` is the same object as the `Feature#N.seq` it started from. `Feature.anims` is a GAF copy the
module made: its value is an address inside a `services.LoadAlloc` allocation of the module (the replayer binds each name
the recording gives, `Gaf#1`, `Gaf#2` and so on, to the address of the first field that takes it), and 0 for a type whose
`anims` the recording leaves null (a type that reuses the copy of the first holder of its file, E13). `Feature.object` is
judged the same way: the address of the first node of the model the module built (section 4, "A loaded model"), an address
inside a `services.LoadAlloc` allocation, bound to the recording's `Object3do` name, and 0 where the recording has null; two
types the recording gives different `Object3do` names differ when the module stores one copy in both, and an address no
`LoadAlloc` of the load made reads `Object3do#?` and differs. The replayer never reads a model's bytes there, so a model
built wrongly is not found by this recording.

What a module builds for itself, the nodes of a model (section 4, "A loaded model"), the copy of a GAF and its sequence
records, and the order in which the walk of the file list finds the files, is therefore judged only through which fields
share an object and through the imports and results that depend on it: the layout of a model's nodes, of a frame table and
of the table of sequences is this spec's statement, and only a live game shows a module that gets one wrong.

**What the module reads and how.** It reads files only through `files.LengthByName` (the size of a named file, 0 for a
file that is not found or is empty) and `files.ReadAt(name, buffer, 0, size)` (the whole file into a buffer of the load
region, returning the buffer, or 0 on a failure), and lists a directory only with `files.FindFirst`, `FindNext` and
`FindClose` (the find record is `kit:docs/module-abi.md`, section 17). The entry lists none of `services.BuildDataPath`
and the `TdfFile_*` and `TdfRecord_*` services: the module builds each path itself and reads each TDF text itself, as below.
Every path it builds has the directory in the case written below, a `\` as separator, the name as the data gave it and the
extension in upper case. It reads the directories `features\`, `anims\` and `objects3d\` and no directory of a
language: 3.1c reads `anims-<language>\` and `objects3d-<language>\` first for a player who has a preferred language,
which no import gives a module, so a language directory is outside the contract (section 6, Q15): the `f` lines of the
recording that name an `anims-english` or an `objects3d-english` file are checked by the replayer before a slot runs,
whatever the module reads, so a module that makes no such probe passes. What it keeps (a
file's bytes, a copy of a GAF or of a model, a text) it allocates with `services.LoadAlloc` (zeroed, 8-byte aligned,
never freed, `kit:docs/module-abi.md`, section 18.4), and the working memory a parser needs is the module's own (no load slot calls
`services.SimAlloc`; the imports of each slot are the ones its subsection names).

**The text of a TDF file.** `kit:docs/files-gate.md` gives what the TDF reading yields, and the kit fixes the text's grammar
only through the `tdf`, `fbi` and `tdf_broken` vectors of its `formats` group (`specs/files.md`, "The parsers"). What the
feature files need of it: comments (`//` up to the end of the line, and `/*` up to the next `*/`) are read as blanks
wherever they stand, inside a key or a value too; a blank is a space, a tab, a carriage return or a line feed. A
section is `[`, its name, `]`, then `{`, its fields and sections, and `}`, with blanks allowed between the parts; its
name is the text between `[` and the next `]` without its leading and trailing blanks, and a section may hold
sections to any depth, which keep the file's order. A field is a key, `=`, a value and `;`: the key is the text up to
the first `=` and the value is the text after it up to the next `;`, each without its leading and trailing blanks (a
value may hold `=`, brackets and inner blanks, and may be empty). A `}` outside any section ends the reading there.
The fields of a section are those written directly in it, not those of its sections. A field is kept as the files gate
says (`kit:docs/files-gate.md`: fields sorted by name without regard to case, a name that differs only in case from earlier
ones placed before them), and **a lookup of a name, without regard to case, finds the first field kept for it**, which is the one that arrived
last in the file (`Name`, `name`, `Name` keeps three fields, the last one first). A field is *present* when a lookup
finds it, whatever its text, empty included. Text that does not follow this (a field with no `=` or no `;`, a section
with no `]` or no `{`, a section left open at the end of the file) is a fatal error in the game and outside the
contract. The *integer reading* of a field is its looked-up value read as an integer: leading blanks (space, tab, line
feed, vertical tab, form feed, carriage return) skipped, an optional `+` or `-`, then decimal digits up to the first
other character; no digit gives 0, and a number past 32 bits wraps modulo 2^32. Its *double reading* is the value read
as a double: the same blanks and sign, digits with an optional `.` and fraction, and an optional exponent
(`e`, `E`, `d` or `D`, a sign, digits; a number too large for a double reads as plus or minus infinity); text that is not
a number gives 0.0 (`inf` and `nan` are not read). Both are the readings
of `kit:docs/files-gate.md`, "The TDF reading", whose `integer` and `double` columns the kit's `tdf` vectors fix. A field that
is absent gives the default of the reading. *Text of n bytes* is the value cut to its first n − 1 bytes (and a NUL); an absent
field gives the default text, which is empty everywhere below. `truncate` is the truncated conversion of a double to a
32-bit integer (section 5, "Integers").

**The record of a name.** The module keeps the files of the list in the list's order. The *record named N* is the
first section of the file's root, taken file by file in the list's order and in each file in the section order of the
file, whose name equals N without regard to case. A record that appears in more than one file is taken from the first
file of the list that holds it: the file `features\Urban\CARS2.TDF` comes before `features\Urban\CARS.TDF` in the
list (E11), and both hold the record `CarScar05`.

### `LoadFeatureFileList()`

Lists the feature definition files and keeps them until `FreeFeatureFileList`. No import of the recording belongs to
it (the files calls are the module's own and are not lines), it writes nothing in the block, and it has no result.

**The files.** The list is the paths that the walk below yields, in its order. Each path is read whole: `files.LengthByName`
of the path gives the size, and one `files.ReadAt(path, buffer, 0, size)` into a buffer of the region reads it. A size
of 0, or a read that returns 0, leaves the file out of the list (it has no records). Every other file is read with
the TDF text above and enters the list, in the order of the walk.

**The walk.** The list is the feature files of the directory `features` and of every directory below it, in the order
of this walk. A directory is listed with `files.FindFirst` of `<dir>\*` (a find record of 280 bytes is
`kit:docs/module-abi.md`, section 17) and `files.FindNext` until it returns -1, then `files.FindClose`; a `FindFirst` that
returns -1 gives no entry and no `FindClose` follows it. The entries come in the order the search returns them, those named
`.` and `..` left out. An entry whose attributes (the word at byte 0 of the record) have bit 0x10 set is a directory:
the directory `<dir>\<name>` is listed at once, before the next entry of `dir`, and its files come in the list at that
place. Any other entry whose name matches the pattern `*.tdf` (a name that ends in `.tdf`, whatever its case, the name
`.tdf` too; `*` is any run of characters and `?` any one) is a feature file, with the path `<dir>\<name>` in the case
the entry gives it, and enters the list at that place.

The search of `features` reads the disk first, then the archives in their search order (`kit:docs/module-abi.md`, section 17,
"What a search reads"). A subdirectory is listed from the source that its entry
came from, with recursive 0: a directory of the disk from the disk alone, and a directory of the archive at position *p*
from archive *p* alone, so the list holds the files of the disk first and then those of each archive in position order,
each subtree from its own source. The find record does not say which archive an entry is of, so the module finds the
sources by searching them one at a time, in this order:

1. the disk: `files.FindFirst` of `features\*` with state -1 and recursive 0 reads the disk alone, and a directory it
   returns is listed with state -1 and recursive 0 again;
2. then each archive position *p* that holds entries of `features`, in increasing order: `files.FindFirst` of
   `features\*` with state *p* and recursive 0 reads the first archive at position *p* or later that holds the directory,
   which is archive *p* itself for these positions, and a directory it returns is listed with state *p* and recursive 0
   again (the first later archive that holds it when archive *p* stores a file under that name: the same search decides).

The positions are found by counting. Let *T(n)* be the number of entries that a search of `features\*` with state *n* of
0 or more and recursive 1 returns, every entry counted, directories included, and 0 when `FindFirst` returns -1 (such a
search reads every archive from position *n* on, and never the disk). *T* never grows with *n*, and the archive at
position *p* contributes *T(p)* − *T(p + 1)* entries. The positions are the *p*, from 0 up, for which *T(p)* is greater
than *T(p + 1)*, and the module stops at the first *n* with *T(n)* of 0. A directory that one archive stores twice is
returned twice and listed twice, so a file path can enter the list twice.

The order decides which file holds the record that a name finds (above): the recording's list has `features\Urban\CARS2.TDF`
before `features\Urban\CARS.TDF`, which both hold `CarScar05`. No recorded call names that type, so the replay does not
judge the order, and a map that names it would show it; the walk above fixes it (E11).

### `NopAfterFeatureEnum()`

Does nothing: no import, no write, no result. The recording holds one call of it, with no line.

### `FreeFeatureFileList()`

Drops the list of files: after it no record can be found, and the module's static that held the list is cleared
(section 2, "Kit gaps"). No import, no write, no result. A later call of `LoadFeatureType` or of `FindOrLoadFeatureType`
that needs a record, and one of `ResolveFeatureLinks`, is outside the contract.

### `LoadFeatureType(name)`

Adds one feature type to the table, from the record named *name* (the argument is a NUL-ended text of the caller's memory,
the map file's or a unit type's name), and returns the new type's number, the type's index in `Game.features`. It adds
the type whether or not a type of the name exists (`FindOrLoadFeatureType` looks first): a map file that lists a name
twice gets two types.

**The order of the call.** The record named *name* is found first (above); when there is none, the module ends the game
with `services.FatalError` of a text that names the missing record, before any import below (no recording holds it).
Otherwise the imports are, in order, one `services.SimRealloc` and one `weapons.FindWeaponByName`, and no others; the
recording shows exactly them for each of its 17 calls.

**The table grows by one record.** Let *n* be `Game.featureCount`. The call is `services.SimRealloc(a, 256 × (n + 1))`,
*a* being the linear address of `Game.features` (the block base plus the offset), or 0 when `Game.features` is 0 (the
recording: `i services.SimRealloc null 256 = alloc#3`, then `i services.SimRealloc alloc#3 512 = alloc#3`: `alloc#1` and `alloc#2` are the two allocations of `InitFeatureAnimPool`, which the match's load makes first). Its result
becomes `Game.features` as a block offset; a result other than *a* means that the table moved, and the old records
come with it (ABI 9.3, `SimRealloc`). The new record, at index *n*, is all zero bytes, and every field below that no rule
sets stays 0. `Game.featureCount` becomes *n* + 1 at the end.

**The record's fields.** Each is read from the record named *name*, by a key looked up without regard to case. An *integer*
or *double* is the reading of "The text of a TDF file", with the default shown; a *text of k bytes* has at most k − 1
characters.

| Field | Key | Reading, default | Value stored |
| --- | --- | --- | --- |
| `name` | none | the argument | *name* (a name of 128 bytes or more is outside the contract) |
| `description` | `Description` | text of 20 bytes, empty | the text |
| `footprintX` | `footprintx` | integer, 0 | low 16 bits |
| `footprintZ` | `footprintz` | integer, 0 | low 16 bits |
| `height` | `height` | integer, 0 | low 8 bits |
| `spreadChance` | `spreadchance` | integer, 0 | low 8 bits |
| `seedChance` | `reproduce` | integer, 0 | low 8 bits |
| `seedSpread` | `reproducearea` | integer, 0 | low 8 bits |
| `metal` | `metal` | integer, 0 | the low 16 bits as an unsigned number, as a single-precision float |
| `energy` | `energy` | integer, 0 | the same |
| `damage` | `damage` | integer, 0 | low 16 bits |
| `burnTime` | `sparktime` | double, 0.0 | low 16 bits of `truncate(x × 30.0)` (the product in double precision) |
| `flags16` bit 1 `animating` | `animating` | integer, 0 | the lowest bit |
| bit 2 `animtrans` | `animtrans` | integer, 0 | the lowest bit |
| bit 3 `shadtrans` | `shadtrans` | integer, 0 | the lowest bit |
| bit 4 `flamable` | `flamable` | integer, 0 | the lowest bit |
| bit 5 `geothermal` | `geothermal` | integer, 0 | the lowest bit |
| bit 6 `blocking` | `blocking` | integer, 0 | the lowest bit |
| bit 7 `reclaimable` | `reclaimable` | integer, 0 | the lowest bit |
| bit 8 `autoreclaimable` | `autoreclaimable` | integer, **1** | the lowest bit |
| bit 9 `indestructible` | `indestructible` | integer, 0 | the lowest bit |
| bit 10 `nodisplayinfo` | `nodisplayinfo` | integer, 0 | the lowest bit |
| bit 11 `nodrawundergray` | `nodrawundergray` | integer, 0 | the lowest bit, then 1 when *name* equals `DragonsTeeth`, `DragonsTeeth_Core`, `Fortification` or `Fortification_Core` without regard to case |

A flag field of 2 gives 0, and of 3 gives 1. Bit 0, `noobject`, is set by the next paragraph. `burnweapon` and the animation
words follow below.

**A model or a sprite.** When the field `object` is present (its text up to 255 bytes, empty or not), `noobject` is 0 and
`object` becomes the address of the model named by the text, loaded as "A loaded model" below; `anims`, `filename` and
every `seq...` field stay 0, and the keys `filename` and `seqname...` are not read. When it is absent, `noobject` is 1 and
the type is a sprite type:

- The text of `filename` (up to 255 bytes, empty when absent) is *file*. Among the types before this one (the records 0
  to *n* − 1), those with `noobject` 1 are compared with it, and the first whose `filename` equals *file* on the first
  16 bytes of each (a text shorter than 16 bytes counts as itself followed by zero bytes) is the *first holder*. Types
  with `noobject` 0 take no part (Q16).
- With a first holder, `filename` becomes the text `REUSE` (NUL-ended, the rest zero), `anims` stays 0, and the GAF that
  the sequences below are looked up in is the first holder's: the same loaded copy, so the sequences of two types of one
  file are records of one object (E13).
- Without one, `filename` becomes the first 16 bytes of *file* (a longer text is cut, with no NUL), and `anims` becomes
  the loaded GAF of the file `anims\<file>.GAF`, *file* with the text from its last `.` on dropped, loaded as "A loaded
  GAF" below. A file that is not found or is empty leaves `anims` 0 and the sequences below 0.
- **The sequences.** The keys below are read from the record, *R* being a key's text (up to 255 bytes). A key that is
  absent, a key whose *R* is empty and a type with no GAF leave the type's field 0. Otherwise the field is the address of
  the first sequence record of the GAF whose name equals *R* without regard to case, or 0 when there is none. For a key
  marked "yes", when the sequence is found, the byte at offset 2 of its record (the loop flag) is set to 0 in the loaded
  copy:

  | Key | Field | Loop flag cleared |
  | --- | --- | --- |
  | `seqname` | `seq` | no |
  | `seqnameshad` | `seqshad` | no |
  | `seqnameburn` | `seqburn` | yes |
  | `seqnameburnshad` | `seqburnshad` | yes |
  | `seqnamedie` | `seqdie` | yes |
  | `seqnamedieshad` | `seqdieshad` | yes |
  | `seqnamereclamate` | `seqreclamate` | yes |
  | `seqnamereclamateshad` | `seqreclamateshad` | yes |

  A sequence that `seqname` names and a "yes" key names too has its loop flag cleared, and the cursor started on it below
  takes the cleared flag, since the cursors start after every key is read.

**The burn weapon.** The text of `burnweapon` (up to 255 bytes, empty when the key is absent) is passed to one
`weapons.FindWeaponByName` (as a NUL-ended text of the module's memory), whether or not the key is present, and
`burnweapon` becomes the block offset that it returns (0 for none). In the recording the text is always empty and the
result null (`i weapons.FindWeaponByName "" = null`).

**The cursors.** `anim`, `shadowAnim` and their words are 0 unless `animating` is 1. When it is 1, `anim` starts on `seq`
if `seq` is not 0, and `shadowAnim` starts on `seqshad` if `seqshad` is not 0. Starting a cursor on a sequence record *s*
sets `src` to the address of *s*, `index` to 0 (no write: it is 0), `value` to the 16-bit duration of its first frame (the
unsigned 16-bit word at byte 44 of *s*) and `kind` to its loop flag (the byte at offset 2, as the sequences left it): what
`services.InitGafSequence` writes, but the module makes no import for it (the recording has no line, since the service is
quiet in a load). A cursor that does not start stays all zero.

### A loaded GAF

The GAF of a sprite type is the file `anims\<name>.GAF`, read whole into a `LoadAlloc` buffer of the file's size (as a
TDF file is read, above); the buffer is the *copy*, and *base* is the address of its first byte. `Feature.anims` is
*base*. The copy is the file's bytes with the words that hold an offset made addresses by adding *base* to them (the
file's layout is `kit:docs/files-gate.md`, "COB, GAF and 3DO"; the kit publishes of the loaded table only the count, the
8-byte entries from byte 40 and the loop flag at byte 2, `kit:docs/module-abi.md`, section 9.3, rows `GetGafFrame` and
`InitGafSequence`, and says its layout is not otherwise published, section 18.7: this statement is the rest), in these
places and no other:

- the file's count of sequences is the low 16 bits of its second word, read as a signed number, *c*; for each sequence
  *k* from 0 to *c* − 1, the word at byte 12 + 4*k* of the file is the offset of the sequence's record, and becomes its
  address;
- in each sequence record, for each frame *j* of its count (the 16-bit word at byte 0), the first word of the 8-byte
  pair at byte 40 + 8*j* is the offset of a frame record, and becomes its address;
- in each such frame record, the word at byte 16 is the offset of its data, and becomes an address; and, when the
  frame's byte at 10 (its subframe count) is not 0, each of the words of that many at the address just made is an
  offset of a subframe record, and becomes its address, and the word at byte 16 of each subframe record becomes an
  address too.

A frame that two sequences or two frames name would have its words made addresses twice; no GAF of the game has one
(`kit:docs/files-gate.md`, "Malformed COB, GAF and 3DO files"). The *sequence named R* of the copy is the first sequence
record, in the file's order, whose name (the NUL-ended text at byte 8 of its record, up to 32 bytes) equals *R* without
regard to case. The 16-bit duration of the frame *j* of a sequence is the word at byte 44 + 8*j*. The copy lies in the load region, which is the load data that the GAF services take (`kit:docs/module-abi.md`, section 9.3,
"The GAF services take load data"; weapons' explosion tables are made the same way). The copy is kept for
the whole match: the sequences are looked up in it by every type of the file, and the loop flags that the sequences
clear stay cleared.

### A loaded model

The model of a type with an `object` is the file `objects3d\<name>.3DO`, where *name* is the text of `object` with the
text from its last `.` on dropped (the extension of the file is `.3DO` in upper case), read whole into a `LoadAlloc`
buffer of the file's size; *base* is the address of its first byte, and `Feature.object` is *base* (the first node is at
offset 0). A file that is missing or empty ends the game (`services.FatalError` of the path) and is outside the
contract. The copy is built in place, in the layout of 3.1c's loaded copy (`kit:docs/module-abi.md`, section 7.1, the tables
of a node, a vertex and a face; `kit:layout.json`, `Object3do` and `PieceFrame`), as follows. A node is 52 bytes, and a
face 32 bytes; all words are 32-bit little-endian; counts are signed, and a negative count is none.

1. **Addresses.** For the node at offset 0, and then for each node reached through its `sibling` and `child` words
   (each only when its word is not 0): the words at byte 28 (`name`) and 32 (`active`)
   add *base* when not 0; the words at byte 36 (`vertices`) and 40 (`faces`) add *base* always; the words at byte 44
   (`sibling`) and 48 (`child`) add *base* when not 0, and the node they name is then given the same treatment. For each
   face of the node (from 0 to `faceCount` − 1, counted from the `faces` address): the word at byte 8 adds *base* when
   not 0, the word at byte 12 (`indices`, the address of the 16-bit vertex numbers) adds *base* always, and the word at
   byte 16 adds *base* when not 0.
2. **The order of the faces.** For each node, after its addresses are made: when `firstFace` (the word at byte 12) is
   not -1 and `faceCount` is greater than 0, the face at index `firstFace` and the face at index 0 change places (all 32
   bytes of each), and `firstFace` becomes 0. The faces from index 1 on are then put in ascending order of height, faces
   of equal height keeping their order; the face at index 0 never moves in this ordering. A face's *height* is the sum of the `y` of its vertices, each taken from the node's
   vertex list by the face's 16-bit vertex numbers, divided by the face's vertex count (the word at byte 4) as the C
   division of 32-bit signed integers (truncating toward zero). A face of no vertices does not occur in the data (the
   division by zero is outside the contract).
3. **The mirror.** After every node has its faces in order, for the node at offset 0 and each node reached through
   `sibling` and `child` words (each node once): the `x` and the `z` of each of its `vertexCount` vertices (12 bytes
   each: `x`, `y`, `z`) are negated, and so are the words at byte 16 (the box's x) and 24 (the box's z).

Nothing else of the file is changed. The module binds no texture: the words of each face at bytes 16 to 31 (the
texture name, the texture kind, the picture and the sequence, and the flags word at 28) keep what step 1 left, that is the
file's own words and, at byte 16, the address of the texture name's text, or 0 for none. The textures of a model are
presentation's, and the game's texture binding is not part of this load (the kit's table of a face, `kit:docs/module-abi.md`
section 7.1, lists the picture and sequence words as the host's). The copy is what `scripts.ObjectStateSize` and the other scripts services that take `Feature.object` read, and
they accept an address anywhere in a model's nodes (ABI 7.1).

### `FindOrLoadFeatureType(name)`

Returns the number of the type named *name*, loading it when there is none. The first type, from 0 to
`Game.featureCount` − 1, whose `name` (the text at byte 0 of its record, as `LoadFeatureType` stored it) equals *name*
without regard to case gives its number: no import, no write. When none does, the effects of `LoadFeatureType(name)` give
the number. The result is the low 16 bits of the number, zero-extended. The recording holds 148 calls, one for each unit type's corpse: 145 load a type and 3 find one
(`armamd_dead`, `armjam_dead` and `corvroc_dead`, numbers 22, 75 and 121).

### `ResolveFeatureLinks()`

Links each type to the types it turns into, loading those that do not exist. For *i* from 0, while *i* is below
`Game.featureCount` (read again at each *i*: a type that this slot loads is resolved in turn, later), in this order:

1. *record* is the record named by the `name` of type *i* (above).
2. For each of the keys `featuredead`, `featurereclamate` and `featureburnt`, in that order: when the field is present
   (its text up to 255 bytes, empty or not), the type's `dead`, `reclamate` or `burnt` becomes the result of
   `FindOrLoadFeatureType` of the text, with its imports and its table growth in place; when it is absent it becomes 0xffff.
   The write goes to the record of type *i* in the table as the call left it (a call that moved the table does not lose it).

The imports of the call are those of the nested loads, in order, each as a `LoadFeatureType`'s two (the recording of
the call: 122 pairs, the first `i services.SimRealloc alloc#5 41984 = alloc#6`: type 2, `IceChunk02`, names the type
`icechunk02scar` as its `featuredead`, and 163 types exist). The slot has no other import and no result; at its end
every type's `dead`, `reclamate` and `burnt` hold a type number or 0xffff (E17). `Game.loadPercent` is not in the write set of the recording and no trace hashes it: a module does not write it.


### `InitFeatureAnimPool(info)`

Sets up the pool of spots of section 3 for a match, once, before the first feature type is loaded. The argument is the
map file's information record (`TntInfo`), an address in the memory of the module that calls the slot (los_radar's, from
its `LoadTntMap`), and the slot reads nothing of it. The recording's `a info (17)` shows the one word of the record that
the gate judges (on los_radar's call of the slot), the number of feature names of the map file (17 in this recording). The slot has no result and no import but two allocations, in this order, both returned zeroed (ABI 9.3):

1. `services.SimAllocTagged("FEATURE ANIM DATA", 98304)`: the 2048 spots of 48 bytes;
2. `services.SimAllocTagged("Feature Unit", 280)`: the pseudo-unit.

Written: `Pool.entries` is the first allocation's address (a block offset) and `Pool.featureUnit` the second's, whatever they
held before (the recording's `r` lines hold null); `Pool.usedHead` and `Pool.restHead` are -1 and `Pool.freeHead` is 0; for
each spot *i* from 0 to 2047, `prev` is *i* + 1, except that spot 2047's is -1, and `next` is *i* - 1 (spot 0's is -1); every
other byte of the spots stays 0; and `Game.scanIndex` is 0. That is the state "Between ticks" in section 3 describes: a list is walked from its head by `prev` (the spot after *i* in a list is spot *i*'s `prev`), and `next` points back. The
recording holds the writes that differ from the last known value of their field (a spot whose `next` is 0 has no line for it).

The slot also writes, with no line of any recording (the replay judges none of these words: they hold the value written
already, or are not read in a tick, so they are **unjudged**): `Game.featureCount` and `Game.features` become 0, they being the words `nameCount`
and `names` of `Game.anim`, the view of `Game.pool` that starts 16 bytes earlier (`kit:layout.json`, `FeatureAnimPool`), so
the first `LoadFeatureType` of a match starts from an empty table. In the pseudo-unit
(`FeaturePseudoUnit`) the 32-bit word `def` becomes `Game.defs` as the block holds it at the call, `unitDefIndex` becomes 0,
`flags_110` becomes 0x20000200 and `flags_114` becomes 1. The replay judges none of these words (`def`, `unitDefIndex`, `flags_110`, `flags_114`), nor the two words of the table
(the zeroing of `Game.featureCount` and `Game.features`); a module writes them all, and only a live game shows one that
does not.

### `PlaceMissionFeatures()`

Places the features that the mission lists, each at the cell it names, after the map's own features are placed. No
argument and no result. For *i* from 0, as long as *i* is below `mission.CountMissionFeatures()` (`mission.CountMissionFeatures` is imported before each record and once more after the last: four
calls for the recording's three features):

1. `mission.GetMissionFeature(i, record)`, with *record* a 12-byte area of the module's memory. The call fills *record*
   with `name` (the address of a NUL-ended text in the block, empty for none) at byte 0, `x` (a 32-bit integer, the column)
   at byte 4 and `y` (a 32-bit integer, the row) at byte 8. The area is the module's own memory outside the block, and the
   module need not clear it: the call fills all three words. The result is 1 for every index below the count, and is not read (it is 0 only for an index outside the count,
   which the loop never passes). The `name` word is the address of the text, and the text is empty for none; a module that
   also takes a 0 word as no name loses nothing. A *record* whose text is empty is
   skipped: there is no further import for it, and *i* goes on. The *record* is an area of the module's own linear
   memory (a static, or the stack): the import's kinds in the manifest are `[int, linear]`, and ABI 7.2 has the host check
   that a `linear` argument lies inside the memory, so any 12 bytes of the module's own memory outside the block are a
   legal address. The host turns the `name` word that the call fills from a native pointer into a linear address (ABI 7.2),
   an address in the block, at the text of the mission's record; the module reads the text through it and does not write it.
2. *t* is the number of the first type, from 0 to `Game.featureCount` - 1, whose `name` equals the text without regard to
   case. When there is none, the type is loaded by the rule of `LoadFeatureType` for that text, with its imports in
   order and its writes as that slot gives them (the recording's first listed feature, `IceMetal03`, does so), and *t* is
   its number.
3. The cell is the cell from `los_radar.GetMapCell` (D1; one import) of (`x`, `y`) when type *t* has the `noobject` bit
   (bit 0 of `flags16`), and of (`x` - `footprintX` ÷ 2, `y` - `footprintZ` ÷ 2) otherwise, each division truncating
   toward zero. A cell off the map is outside the contract.
4. *t* is placed on that cell with no position, no rotation and owner 10 (D9), with the imports and the writes D9 gives.

The recording's call has these imports, in order: `mission.CountMissionFeatures`, `mission.GetMissionFeature` 0,
`services.SimRealloc` and `weapons.FindWeaponByName` (the load of `IceMetal03`), `los_radar.GetMapCell` 257 106, a
PASS_MAPS `services.Emit` of (50, 257, 106, 3, 3); then, for each of the other two features (`IceMetal01`, type 0, and
`IceMetal02`, type 1, both found), `mission.CountMissionFeatures`, `mission.GetMissionFeature` (1, then 2),
`los_radar.GetMapCell` and `services.Emit`; and a last `mission.CountMissionFeatures`. Its writes are
`Game.featureCount` 18, the fields of `Feature#17` as `LoadFeatureType` writes them, and, for each of the three
placings, the origin cell's `Cell.feature` and, for each of the other eight cells of its 3 × 3 footprint, `Cell.feature`
0xfffe with `Cell.offsetX`, `Cell.offsetY` and `Cell.spot` as D9 gives (`Cell.spot` is the same two bytes as the offsets,
section 3). The recording holds no line of `Cell.flags` in this call: it does not show whether the owner bits of a placing
are judged at load; the cells already hold owner 10 and bit 0 clear before the call (the recording reads `Cell.flags` 80 on
every cell in a call of the recording after the load slots, `r Cell#0+41100.flags 80*41100`), so the write changes no byte there, and a
module writes it as D9 says. A write that gives a field the value it already holds changes no byte and shows in no line.

**Not in the recording.** No recording holds the cases below, and the replay judges none of them. The recording's three features are sprite types (the `noobject` bit set) of one footprint, and every
placing is made. For the rest, the slot behaves as written above: a count of 0 makes the one `mission.CountMissionFeatures`
import and nothing else; an empty name makes no further import for that feature; a name no record holds ends the
game, as `LoadFeatureType` does; a type without the `noobject` bit (a model type) takes the cell of step 3 and D9's model row (its imports
and writes), which no recording judges, so the placing of a model type here is unjudged; a placing that D9 refuses (the footprint past the map's edge, or a remove that gives 0) writes and
imports nothing more than D9 says, and the loop goes on with the next feature.

### `StampFeatureMetal()`

Writes the metal of the features that carry some into the cells they cover, after the features of the map and of the
mission are placed. No argument, no result. It reads `Cell.feature` of every cell of `Game.cells` from the block as the
call supplies it (what the block holds at the call, which after the load's placings is the map's and the mission's
features, and not any value of the module's own), and the `metal` and `flags16` of the types in `Game.features`. For *c*
from 0 to `Game.width` × `Game.height` - 1, in order, with *T* the type that `Cell.feature` of cell *c* names when it is
below 0xfffb (a marker or no feature skips the cell): when *T*'s `metal` is not 0.0 and *T* has the `indestructible` bit (bit 9 of `flags16`), then for each row *z* from the
row of *c* through the row of *c* + *T*'s `footprintZ` - 1 and, in each row, each column *x* from the column of *c* through
the column of *c* + *T*'s `footprintX` - 1: one `los_radar.GetMapCell(x, z)`, in that order, and when the cell it returns is not
0, its `Cell.metal` becomes *T*'s `metal` truncated to an integer (a float of 122.0 gives 122) and kept to its low 8 bits. The
slot has no other import. The recording's call holds 90 `GetMapCell` imports, for ten features of 3 × 3 cells, and 90 writes of
`Cell.metal`: 45 of 122, 36 of 76 and 9 of 223, listed by cell number and not in the order of the imports.

**Not in the recording.** No recording holds the cases below, and the replay judges none of them. A type with `metal` that
lacks the `indestructible` bit stamps nothing, and a type with the bit and a `metal` of 0.0 (or -0.0, which equals 0.0)
stamps nothing, wherever its origin cell is (a placed feature of the map or of `PlaceMissionFeatures` alike); each
leaves `Cell.metal` as the map wrote it, and makes no `GetMapCell` import. `LoadFeatureType` gives `metal` an
unsigned 16-bit number as a single-precision float (Q20), so a negative or not-a-number `metal` does not occur in a
type the module loaded; were the table to hold one, it is not 0.0 and is stamped: a negative one is truncated toward zero
and its low 8 bits kept (-5.0 gives 251), and a not-a-number converts as 0 (section 5, "Integers": the conversion) and
gives 0. The cut to 8 bits wraps and never saturates: 256.0 gives 0, 300.0 gives 44, 65535.0 gives 255. The replay of the load does not judge one error of a module:
a `metal` value written on every cell of a placed footprint where the recording holds one other value on every cell of it;
the core's scenario and match judging catch it. A
cell that the walk reaches past the right edge or below the last row is a `GetMapCell` that returns 0 (the import is made):
nothing is written for it, and the walk goes on (a footprint never wraps to the next row). A cell that two footprints
cover takes the value of the later cell *c* of the walk. A footprint of 0 or less in either direction walks no cell and
makes no import. A type with metal and the `indestructible` bit is stamped whether it is a sprite or a model type. A number of a type that `Cell.feature` holds at or above `Game.featureCount` and below 0xfffb is outside the
contract.

### The engine's slots

- **`FreeFeaturePool`** frees the spots, the piece states (FREE_STATE for each model spot of the rest list, then of
  the used list) and the types, and leaves `Game.features` 0 and `Game.featureCount` 0.
- **`SaveFeatures`** reads the cells and spots; **`LoadFeatures`** places the saved features as D9, D10 and D11 do.

## 5. Exactness

### Draws

- `RandomInt(n)` is `services.RandomInt` (ABI 9.3): for n below 2 it gives 0 and draws nothing (no stream word
  moves), but the import is still called: every `RandomInt` named below is one call in the import trace whatever its
  argument, including a `burnTime` or `seedSpread` of 0 or 1. Features draws `RandomInt(100)` in the scan (one per scanned cell that holds a feature with no spot), then
  `RandomInt(seedSpread)` twice, x first, when the seed test passes; `RandomInt(burnTime / 2)` once per lighting
  (D10), after the cursors are started and before the sound; `RandomInt(100)` once per tested cell of a spread (D17),
  in the order of D17, each draw before the lighting it may cause, so a lighting's own draw comes between two of the
  spread's.
- The smoke draws `GameRand(0)` twice (stream 0, `rng.main`), x first. A draw v (0 to 0x7fff) scaled to n is
  floor(v × n / 32768), with n the frame's width (or height) halved, rounded down, as an unsigned 16-bit number. The
  draws are made whatever the frame's size.
- The load slots draw nothing: no `RandomInt`, no `GameRand`, and the load stream's `rng.load` is the same before and
  after each of them.

### Integers

- Cell positions in D1, D2, D9 and D15 are 32-bit: a cell's position is its index modulo `Game.width` and its index
  divided by `Game.width`, both of nonnegative numbers. D9's (ax, az), the PASS_MAPS fields and a spot's `x`, `z`
  are kept to signed 16 bits.
- D3: fx, fz, cx and cz are signed 16-bit numbers; x = (fx + 2 × cx) shifted left by 19, z likewise, y = the height
  shifted left by 16, each in 32-bit two's complement, wrapping.
- `FindFeatureAtPos`: x is `pos.x` shifted right by 20 (arithmetic), kept to 16 bits signed; z likewise from `pos.z`.
  The moved position subtracts the unsigned bytes `offsetX` and `offsetY` and keeps the result to 16 bits signed.
- D15: x = `p.x` / 2^20 and z = `p.z` / 2^20 in signed division rounded toward zero (-1 gives 0, not -1).
- D14: the weapon's `damage` and `c.Cell.spot` (both u16) are added as 32-bit numbers and compared with `T.damage`
  (u16); the stored sum is its low 16 bits. A spot's `damage` + the weapon's `damage` is kept to 16 bits before it is
  compared.
- D10: b = `T.burnTime` shifted right by 1 (u16); the burn time b + `RandomInt(b)` is stored as its low 8 bits.
- D16: the `timer` test is on the u8 `timer`; "a multiple of 3" is `Game.ticks` taken as unsigned 32 bits, modulo 3.
  `pos` + `vel` and `vel.y` - `Game.gravity` wrap in 32 bits; `Game.seaLevel` (u8) shifted left by 16 is compared
  signed with `pos.y`; g is the returned height shifted left by 16.
- The scan: x = index modulo `Game.width`, z = index / `Game.height` (Q1), both of the nonnegative index;
  `seedSpread` / 2 rounds down; x and z are then the 32-bit sums. The index wraps to `Game.width` × `Game.height` - 1
  when 1 less than it would be below 0.
- D17, downwind: the point's words start at cx × 65536 and cz × 65536, and each of the five steps adds 2 ×
  `Game.windX` (2 × `Game.windZ`) to the 32-bit word, wrapping; the cell position is the word's high 16 bits taken as
  a signed 16-bit number (the word shifted right by 16, arithmetic).
- D17, the weapon's number: the difference of two block offsets divided by 277, exactly.
- D4: a list head is read as a signed 16-bit number when it is stored in a `prev`.
- D9: the footprint tests ax + fx > `Game.width` and az + fz > `Game.height` are 32-bit signed; a footprint of
  0 in x or z visits no cell. The owner is stored as its low 4 bits.
- PLACE: `feature` is taken as its low 16 bits and `rot` as three signed 16-bit numbers, each the low 16 bits of its
  word.
- The load (section 4): an integer reading is a 32-bit integer reading, and each field it fills keeps the low bits its
  type has: `footprintX` and `footprintZ` the low 16 bits, signed; `height`, `spreadChance`, `seedChance` and
  `seedSpread` the low 8 bits; `damage` the low 16 bits; `metal` and `energy` the low 16 bits of the reading as an
  unsigned number, then converted to single precision exactly (a reading of -1 gives 65535.0); a flag the lowest bit.
  `burnTime` is the low 16 bits of `truncate(x × 30.0)`, `x` the double reading and `truncate` the truncated conversion
  of a double to a 32-bit integer: the value is truncated toward zero to a 64-bit integer and the low 32 bits of that
  are the result, so a not-a-number, an infinity and a magnitude of 2^63 or more give 0, and a magnitude from 2^31 up to
  below 2^63 keeps its low 32 bits (3000000000.0 gives 0xB2D05E00, whose low 16 bits are 0x5E00); the product is made in
  double precision.
- The load's sizes: `SimRealloc` takes 256 × (`Game.featureCount` + 1) bytes, and `Description` keeps 19 bytes and a
  NUL. A `filename` keeps 16 bytes and a NUL only when it is shorter.
- The model's faces: the sum of the `y` of a face's vertices is a 32-bit signed sum, and the division by the vertex
  count truncates toward zero.

### The smoke

Let (x, y, z) be the footprint centre of (`s.x`, `s.z`) for T, f the frame `GetGafSequenceFrame` returns, w its `width` and
h its `height` (`GafFrame`, u16), and dx, dy the two draws scaled to w halved and h halved (above). Each move is on the
high 16 bits of the word as a signed 16-bit number, wrapping in 16 bits, the low 16 bits unchanged:

- the high half of x grows by dx - `xOffset` + (w shifted right by 2), where `xOffset` is read as an unsigned 16-bit
  number;
- the high half of y grows by 2 × (`yOffset` - dy) - 2 × (h shifted right by 2), with `yOffset` read as an unsigned
  16-bit number;
- z is not moved.

### Floats

None is computed: `Feature.energy` and `Feature.metal` go into the INCOME payloads as their 32 bits, and 0.0 is the
bit pattern 0.

## 6. Quirks

- **Q1.** The scan's z is the scanned index divided by `Game.height`, not by `Game.width`.
- **Q2.** The seed lands only when the scanned cell has no unit (`c.Cell.unit` is 0); the target cell's unit is not
  read.
- **Q3.** A model spot's `vel` is not set by a placement: it keeps the three words a previous user of the spot left
  (for a spot that was a sprite spot, its shadow cursor from the `kind` byte on, then the four bytes after the
  cursor), so a placed model whose `vel` is not all 0 falls on its next update. SINK sets `vel.y` and `vel.z` only.
- **Q4.** Replacing a feature that holds a spot by its dead type places the new type at the three words of the spot's
  `pos` and with its `rot`, read after the old feature is removed: for a sprite spot these are its `anim` cursor's
  `kind` byte and the three bytes after it, its `anim.src`, and its `shadow` cursor's `index` and `value`, and a `rot`
  that no sprite writes.
- **Q5.** Taking a spot clears only bit 0 of its `flags`. A model spot's `reclaimed` bit is the one a previous user
  left, and when it is set the dead type is the `reclamate` type even for a hit.
- **Q6.** Replacing by the dead type and burning out make the placement even when the plain remove gave 0 (an
  indestructible feature); the placement then meets the feature still on the cell and is refused, except for the
  types 0xffff and 0xfffc.
- **Q7.** A placement refused part way leaves the cells it cleared cleared, with their imports made.
- **Q8.** DAMAGE reads the cell at (`x`, `z`) without resolving a covered cell (0xfffe), so a hit on a covered cell
  does nothing; a hit on a model compares the spot's cell with (`x`, `z`).
- **Q9.** RECLAIM refuses a sprite with a spot by the spot flag of the cell under the position, not of the origin.
  Through one of the covered cells of a burning or dying sprite, the two INCOMEs are published and the outcome is 1;
  the felling then does nothing when the type has a reclaim animation (the origin has its spot flag), and otherwise
  replaces the feature by its `reclamate` type (D12).
- **Q10.** A remove leaves `Cell.spot` (`offsetX`, `offsetY`, or the damage) and the owner bits of the cells it clears.
- **Q11.** The burn time is kept to 8 bits.
- **Q12.** A PLACE of a sprite type has outcome 0 though the feature stands on its cells.
- **Q13.** A hit that should fell a sprite whose death animation needs a spot, with the pool full, changes nothing and
  still has outcome 1.
- **Q14.** `GetCellFeature` returns the origin's `Cell.feature` for a covered cell even when it is a marker.
- **Q15.** The load reads the directories `features\`, `anims\` and `objects3d\` only. 3.1c reads a directory named for
  the player's preferred language first (`anims-english\`, `objects3d-english\`; the recording's `f` lines show the probe),
  and no import gives a module the language, so a language directory is outside the contract.
- **Q16.** A sprite type is compared with the earlier sprite types only (`noobject` 1). 3.1c compares the sixteen bytes of
  every earlier type, and a model type's sixteen bytes are its model's address: whether an empty `filename` matches such a
  type depends on that address, which the contract does not fix, so it is outside the contract. So is a `filename` of
  `REUSE`, which matches an earlier type that was given that text.
- **Q17.** `LoadFeatureType` makes a type for each call, whether or not an earlier type has the name: a map that lists a
  name twice gets two types, and `FindOrLoadFeatureType` and `ResolveFeatureLinks` always find the first. The second
  type of a sprite name has `filename` `REUSE` and no `anims`.
- **Q18.** A sequence's loop flag is one byte of the loaded GAF, shared by every type of the file. A type loaded after a
  type that cleared the flag (a `seqnamedie` or another of the last six keys) starts its `seq` or `seqshad` cursor with
  `kind` 0, while a cursor started before keeps the `kind` it took. The order of the calls decides it.
- **Q19.** A GAF that cannot be read leaves the type with `anims` 0 and every `seq...` field 0, and no error; a type of
  the same `filename` after it reuses nothing (its first holder has no GAF either). A model that cannot be read ends
  the game.
- **Q20.** `metal` and `energy` are read as unsigned 16-bit numbers, so a negative `metal` is a large positive one.
- **Q21.** A type added after `FreeFeatureFileList` (a reload of a unit type that names a corpse no type has) needs a
  record that no list holds, and is outside the contract; it would also leave its `dead`, `reclamate` and `burnt` 0
  (type 0), since only `ResolveFeatureLinks` sets them.
- **Q22.** The list of files can hold one path twice (a directory that an archive stores twice is walked twice), and
  two files can hold a record of one name: the first wins (E11).

## 7. Examples

Every example is from the kit's recordings, on a map of `Game.width` 224 and `Game.height` 102.

**E1.** `kit:tests/replay/features/commander-death.txt`, call at tick 182 of `GetFootprintCentre`: `cell` (50, 1),
`def` `Feature#6`, footprint (1, 1). x = (1 + 100) × 2^19 = 52953088, z = (1 + 2) × 2^19 = 1572864;
`map.GetGroundHeight pos=(52953088,1572864)` returns 1, so y = 65536. `out` is (52953088, 65536, 1572864). The next
call, (54, 4) for the same type, has ground 27: (57147392, 1769472, 4718592).

**E2.** Same file, the first `Apply` at tick 182: DAMAGE (`size` 16), `x` 50, `z` 1, `weapon` 213. `Game.uiOptionFlags`
12 has bit 3. The cell at (50, 1) is `Cell#274` (1 × 224 + 50) with `Cell.feature` 6 and no spot; `Feature#6` is a
sprite type, not flamable, with `damage` 0, and `WeaponHit#213` has `damage` 9999 and `fireStarter` 0. Imports:
`mission.GetGameType` = 2; the felling: `GetMapCell 50 1` = `Cell#274`, and since the death pair is (`FrameTable#9`,
null), `InitGafSequence Spot#0.anim FrameTable#9 0` and no shadow. The free head was 0: spot 0 moves to the used list
(`usedHead` 0, `freeHead` 1, `Spot#0.prev` -1, `Spot#1.next` -1); `Spot#0.cell` (50, 1), `Spot#0.feature` 6, its
`flags` stay 0; `Cell#274.flags` goes from 84 (owner 10) to 85, and its `Cell.spot` is 0, the spot's index
(unchanged). Outcome 1.

**E3.** `kit:tests/replay/features/orders-air-fights.txt`, `Apply` at tick 709: PLACE (`size` 48), `x` 47, `z` 20,
`feature` 321, `flags` 3, `owner` 1, `pos` (50462720, 65536, 22282240), `rot` (0, 0, 0). The type has a model and a
footprint (2, 2) of free cells, so no remove. Imports: `scripts.ObjectStateSize Object3do#304` = 88; `SimAllocTagged
"Object State" 88` = `ModelState#1`; the INIT_STATE (`Emit (49,ModelState#1,321) 12`); the PASS_MAPS (`Emit (50,47,20,2,2) 20`). The
free head was 2: `usedHead` 2, `freeHead` 3, `Spot#1.next` 2, `Spot#2.prev` 1, `Spot#3.next` -1; `Spot#2` gets the
state, `pos` (50462720, 65536, 22282240), `cell` (47, 20), `feature` 321. `Cell#4527` (20 × 224 + 47) gets
`feature` 321, `Cell.spot` 2, `Cell.flags` 9 (bit 0, owner 1); `Cell#4528` gets 0xfffe and `Cell.spot` 256
(`offsetX` 1, `offsetY` 0), `Cell#4751` 0xfffe and 1, `Cell#4752` 0xfffe and 257. Outcome 1.

**E4.** Same file, the next `UpdateFeatureSpot` of spot 2 at tick 709: a model spot with `vel` (0, 0, 0). It moves to
the rest list: `usedHead` 1, `restHead` 2, `Spot#1.next` -1, `Spot#2.prev` -1. No import. The result is 1, the
spot's `prev` before the move.

**E5.** `kit:tests/replay/features/orders-reclaim-feature.txt`, `Apply` at tick 245: RECLAIM (`size` 20), `unit` `Unit#1`
(`Unit.playerIndex` 0), `pos` (41943040, 65536, 17039360). x = 41943040 / 2^20 = 40, z = 16. Imports:
`GetMapCell 40 16` twice (`Cell#3624`, which holds type 1, a sprite type with no spot); the two INCOMEs
(`Emit (4,0,Unit#1,1,f32:0x437a0000,f32:0x00000000) 24` and `Emit (4,0,Unit#1,2,f32:0x00000000,f32:0x00000000) 24`); the felling with r = 1: `GetMapCell 40 16`, then `InitGafSequence Spot#0.anim
FrameTable#3 0` (the reclaim pair, no shadow); `mission.GetGameType` = 2, so no network call. Spot 0 is taken
(`usedHead` 0, `freeHead` 1) with `cell` (40, 16), `feature` 1 and `flags` 18 (`reclaimed` and `bit4`);
`Cell#3624.flags` becomes 85. Outcome 1.

**E6.** `kit:tests/replay/features/orders-air-fights.txt`, `UpdateFeatureSpot` calls from tick 709: the dying spot 1 steps
its cursor each tick, `StepGafSequence Spot#1.anim` returning 0, 0, 1, 0, 0 at ticks 709 to 713, and returns 0 (its
`prev`), with no other import while `anim.src` stays `FrameTable#2`.

**E7.** `kit:tests/replay/features/console-features.txt`, `Apply` at tick 90: REMOVE_ALL (`size` 4). Every feature of the
map is removed by a forced remove in cell order; each makes one PASS_MAPS (`Emit (50,50,1,1,1) 20`, then `Emit (50,216,1,1,1) 20`, and so on: x, z, then the footprint
1 by 1) and none holds a spot, so there is no FREE_STATE. Outcome 1.

**E8.** `kit:tests/replay/features/console-features.txt`, `ScanFeatureCell` at tick 90: `Game.scanIndex` goes from 22759
to 22758; the cell of index 22758 holds no feature, so nothing else is written and no stream word moves.

**E9.** `kit:tests/replay/features/commander-death.txt`, an `Apply` at tick 182: DAMAGE at (33, 19), `weapon` 213. The
cell at (33, 19), `Cell#4289`, holds type 0, whose `flags16` 777 has the indestructible bit (bit 9). Outcome 0, with no
import (`mission.GetGameType` is not called) and no write.

**E10.** `kit:tests/replay/features/console-features.txt`, `Apply` at tick 90 (E7), the first publish: `Emit (50,50,1,1,1)`,
the cell (50, 1), index 1 × 224 + 50 = 274 (`Game.width` 224). The call's `w` lines hold `w Cell#274.feature
65535`, and map reads the block when it receives that PASS_MAPS, so `Cell#274.feature` is already 0xffff then (D20),
not the type it held when the call began; the same holds for each of the 551 PASS_MAPS of the call, for its own cell.

**E11.** `kit:tests/replay/features/mission-build-unit.txt`, `LoadFeatureFileList`: the walk of `features`. With the
kit's game directory (no loose `features` directory, so the disk gives no entry), *T(n)*, the entries of `features\*` with
state *n* and recursive 1, is 62, 47, 32, 32, 17, 17, 17, 16, 15, 14, 14, 13, 12 for *n* from 0 to 12, then 11 for each
*n* from 13 to 25 and 0 from 26 on. *T(p)* is above *T(p + 1)* for *p* of 0, 1, 3, 6, 7, 8, 10, 11, 12 and 25, so
those ten archives contribute entries to `features` (the archive at position 0 contributes 15 entries, the one at
position 25 eleven), and the module walks `features` with state 0, 1, 3, ... 25 and recursive 0, in that order,
each directory it finds with the state of the walk that found it. The walk yields 177 paths, the 177 `f` lines of the
call, the first `features\Green\Watermetal.tdf`, the last `features\moon\METAL.TDF`. Among them
`features\Urban\CARS2.TDF` is before `features\Urban\CARS.TDF`, and both hold a record `CarScar05`, so that name
finds the file `CARS2.TDF` (its `filename` is `cars2`). A walk that searched every subdirectory in every archive again
(state 0, recursive 1) would list 1,231 paths, with repeats and with other spellings of a directory's name
(`features\Ice\SCARS.TDF` and `features\ice\SCARS.TDF`: an archive gives the name as it stores it), not the recording's 177.

**E12.** The first `LoadFeatureType`, `name` `IceMetal01`. The record, from `features\ice\METAL.TDF`: `description`
`Metal Deposit`, `footprintx` 3, `footprintz` 3, `height` 0, `filename` `icemetal`, `seqname` `metal01`, `seqnameshad`
present and empty, `animating` 0, `animtrans` 0, `shadtrans` 1, `metal` 122, `damage` 32009, `indestructible` 1; no
`object`, no `burnweapon`. Imports: `services.SimRealloc null 256` (the table is empty, 1 × 256 bytes) giving `alloc#3` (the recording's third allocation, after the two of `InitFeatureAnimPool`),
then `weapons.FindWeaponByName ""` giving null. The type has no first holder, so the module reads `anims\icemetal.GAF`
(12844 bytes) and its `anims` is that GAF's copy; `seq` is the sequence `metal01` of it; `seqshad` is 0 (empty text);
the cursors stay 0 (`animating` 0). `flags16` is noobject (1) + shadtrans (8) + autoreclaimable (256, the default) +
indestructible (512) = 777; `metal` is 122.0, `0x42f40000`. Writes: `Game.featureCount` 1, `Feature#0.name`,
`description`, `footprint` (3,3), `filename` `icemetal`, `anims`, `seq`, `damage` 32009, `metal`, `flags16` 777; `height`
and the other fields stay 0. Result 0.

**E13.** The second call, `IceMetal02` (the same file, `filename` `icemetal`, `seqname` `metal02`, `metal` 76): `i
services.SimRealloc alloc#3 512 = alloc#3` (the table did not move), `i weapons.FindWeaponByName ""`. The type 0 is the
first holder, so `filename` is `REUSE`, `anims` stays 0 (no write of it), and `seq` is the sequence `metal02` of type 0's
GAF copy: `Feature#1.seq` is another sequence of the object that `Feature#0.anims` names. `metal` is 76.0 (`0x42980000`),
`flags16` 777, result 1.

**E14.** The 17th call, `IceVent04`: `animating` 1, `geothermal` 1, `indestructible` 1, `nodisplayinfo` 1, `filename`
`icevents`, `seqname` `vent04`, footprint (1,1). `flags16` is noobject (1) + animating (2) + geothermal (32) +
autoreclaimable (256) + indestructible (512) + nodisplayinfo (1024) = 1827. The type animates and has a `seq`, so `anim`
starts on it: `Feature#16.anim.src` is the sequence `Feature#16.seq` names, `value` 10 (the duration of its first
frame) and `kind` 1 (the loop flag of the sequence, which no key of the record cleared); `index` stays 0, and
`shadowAnim` stays all zero (no `seqnameshad`).

**E15.** A `FindOrLoadFeatureType` of `armack_dead` (the unit type `armack`'s corpse): no type has the name, so the
effects of `LoadFeatureType` follow: `i services.SimRealloc alloc#4 5120 = alloc#4` (the table holds 19 types, 20 × 256
bytes), `i weapons.FindWeaponByName ""`. The record (`features\Corpses\arm_corpses.tdf`) has `object` `armack_dead`, so the
module reads `objects3d\armack_dead.3DO` (4231 bytes), builds the model and `Feature#19.object` is its first node;
`noobject` is 0, and `filename`, `anims` and every `seq...` field stay 0. `description` `Wreckage`, footprint (2,2),
`damage` 832, `metal` 240.0 (`0x43700000`), `height` 20, `blocking` 1, `reclaimable` 1 and the default
`autoreclaimable`: `flags16` is 64 + 128 + 256 = 448. Writes: `Game.featureCount` 20 and the fields; result 19.

**E16.** A `FindOrLoadFeatureType` of `armamd_dead`: a type of the name exists, at 22; there is no import and no write,
and the result is 22.

**E17.** `ResolveFeatureLinks`. The table holds 163 types when it starts. Types 0 and 1 have no `featuredead`,
`featurereclamate` or `featureburnt`: each of their three fields becomes 0xffff. Type 2, `IceChunk02`, has `featuredead`
`icechunk02scar`: no type has the name, so one is loaded as type 163 (`i services.SimRealloc alloc#5 41984 =
alloc#6`, 164 × 256 bytes, the table moved; `i weapons.FindWeaponByName ""`), and `Feature#2.dead` is 163 in the
table as it is after the call. The new type, from the record `IceChunk02Scar` (its `filename` `icescars`, `seqname`
`chunk02scar`, `animtrans` 1, `reproducearea` 6: `flags16` 261), names `icechunk02scar` as its own `featuredead`, so
when the loop reaches 163 `Feature#163.dead` is 163 with no import. The call loads 122 types in all (the table goes
from 163 to 285), each by a pair of imports, and writes 285 `dead`, `burnt` and `reclamate` triples.

**E18.** `InitFeatureAnimPool`, the call of `kit:tests/replay/features/mission-build-unit.txt` at the start of the map load: `a
info (17)` is the replay's record and nothing reads it; `i services.SimAllocTagged "FEATURE ANIM DATA" 98304 = alloc#1`,
`i services.SimAllocTagged "Feature Unit" 280 = alloc#2`; then `w Game.scanIndex 0`, `w Pool#0.entries Spot#0`, `w Pool#0.featureUnit alloc#2`,
`w Pool#0.usedHead -1`, `w Pool#0.restHead -1`, `w Pool#0.freeHead 0`, and for the spots `w Spot#0.prev
1`, `w Spot#0.next -1`, `w Spot#1.prev 2` and so on to spot 2047, whose `prev` is -1 and `next` 2046: 4,095 spot writes
(the `next` of a spot whose `next` is already 0 has no line).

**E19.** `PlaceMissionFeatures`, the second of the mission's three features: `i mission.CountMissionFeatures = 3`, `i
mission.GetMissionFeature 1 = 1` (the record: `IceMetal01`, 245, 119), a type that exists (type 0, a sprite type of
footprint 3 × 3, so the cell is (245, 119) itself): `i los_radar.GetMapCell 245 119 = Cell#32851` (cell number 119 × 274 +
245), `i services.Emit (50,245,119,3,3) 20`; the writes are `Cell#32851.feature 0` and `Cell.feature` 65534 (0xfffe) on the
other eight cells of the 3 × 3 square, with their offsets.

**E20.** `StampFeatureMetal`, the first feature the call stamps (a type with metal and the `indestructible` bit): its origin cell is (179, 14), number 4,015, on a map 274 cells
wide; its type has `metal` 122.0, 3 × 3 cells and the `indestructible` bit. The nine imports are `i los_radar.GetMapCell` (179,
14), (180, 14), (181, 14), (179, 15) to (181, 16), the cells 4,015 to 4,017, 4,289 to 4,291 and 4,563 to 4,565, and each
cell's `Cell.metal` goes from 3 to 122 (`w Cell#4015.metal 122` and so on).

**Recorded behaviours.** Beyond E1 to E20, `kit:tests/replay/features/edges-targeting-lead.txt` holds the phase driver
(`UpdateFeatures`, 1,300 calls), a DAMAGE that sets a tree on fire (D10), its smoke, a spread (D17) and two burn-outs
(D13), the end of a dying animation (D12), scans that draw, and `Place` (9 calls); and
`kit:tests/replay/features/console-features.txt` a forced REMOVE (D8) at tick 40, a PLACE at tick 50 and the REMOVE_ALL.
`kit:tests/replay/features/mission-build-unit.txt` holds the load (`LoadFeatureFileList`, `NopAfterFeatureEnum`, `InitFeatureAnimPool`, 17
`LoadFeatureType` calls, `PlaceMissionFeatures`, `StampFeatureMetal`, 148 `FindOrLoadFeatureType`, `ResolveFeatureLinks`, `FreeFeatureFileList`: E11 to E20) and the
PLACE events of the match start, a geothermal placement and an animated type among them.

**Not recorded (the load).** The recording judges no byte of the load region: the copies of the GAFs and of the models
(their addresses, the order of the faces, the mirror, a loop flag other than the `kind` a cursor takes) are seen only
through the sharing of the pointer fields and by the scripts services that read a model in other recordings. It holds
no missing record, no GAF or model that cannot be read, no `burnweapon` text other than the empty one (the text of
every `weapons.FindWeaponByName` of the recording is empty), no disk entry in the walk, and no call after
`FreeFeatureFileList`: for these the load slots above state the behaviour, and the replay does not judge it.

**Not recorded.** No recording holds a plain REMOVE (`force` 0), a RECLAIM that is refused or that fells a model, a
DAMAGE sent in game type 3, a full pool, an `Apply` with a size below its kind's payload, an unknown kind or an event
outside the limits, `FindFeatureAtPos` on a covered cell, a marker or off the map, `GetCellFeature` on a covered cell or
a marker (the recorded results are 65535, 1464 times, 1, 3 times, and 231, once: ordinary feature numbers apart from 65535, the no-feature marker), the overlays of Q3, Q4 and Q5 (the recordings name
the overlaid fields one by one), a scan whose type has a `seedChance` above 0 (D19's seeding, Q1 and Q2: the `RandomInt`
of `seedSpread` and the placement it makes), game type 3 in D14 and D15 (`GetGameType` is 2 in every recording, so the
arguments of `SendFeatureHit` and `SendFeatureKilled` and the read of `PlayerInfo.host` are unrecorded), a burning or
dying spot with a shadow (`seqburnshad` is null in every recording), a spread by a type whose `burnweapon` is 0, the
limits of `Apply` (each row of its table), the fall of a model spot below the sea level and under gravity (only the
floor hit is recorded), a hit of a sprite
type that leaves `c.Cell.spot` below `T.damage` (D14), a hit on a covered cell, and a feature number from
`Game.featureCount` to 0xfffa in a cell or a type's `dead`, `reclamate` or `burnt`, or a footprint that runs past the
last cell of `Game.cells`: no recording holds one, and the module's behaviour there is not specified.

## 8. Kit version

Kit `interfaces-v218` and `reference-traces-v109` (the kit since `interfaces-v211` and `reference-traces-v107`; since `interfaces-v215` its replayer binds a module's own GAF copy, `Feature.anims`, and since `interfaces-v218` a model the module built, `Feature.object`) whose manifest entry of features exports
`InitFeatureAnimPool`, `PlaceMissionFeatures` and `StampFeatureMetal`, imports `mission.CountMissionFeatures` and
`mission.GetMissionFeature`, and whose load recording `mission-build-unit` holds their calls with their imports and
writes. `interfaces-v209` (with `reference-traces-v106`) is the tag before the three: it gives features' entry the imports
`files.FindFirst`, `files.FindNext` and `files.FindClose` that `LoadFeatureFileList` needs, and gives `los_radar.LoadTntMap`
its calls of the three slots, but leaves the three to the engine. The gate judges against these tags. Features interface
5.2 (`kit:interfaces/features.h`, version 5.2), whose load slots `LoadFeatureFileList`, `FreeFeatureFileList`,
`NopAfterFeatureEnum`, `ResolveFeatureLinks`, `InitFeatureAnimPool`, `PlaceMissionFeatures`, `StampFeatureMetal`,
`FindOrLoadFeatureType` and `LoadFeatureType` the module exports (the entry lists them). The load recording is
`mission-build-unit` (`kit:tests/replay/loads.json`), and the module's other recordings of `kit:tests/replay/features/` start
after the load.

The NaNs rule and the manifest entry's budgets of section 2 are stated at `interfaces-v237`, the first kit that has the
canonical-NaN rule (ABI section 3.3). The pin above holds for the rest of this spec.

What the kit settles, which this spec relies on:

- the manifest entry lists `weapons.FindWeaponByName`, `services.SimRealloc`, `services.LoadAlloc`,
  `services.FatalError`, `files.LengthByName`, `files.ReadAt`, `files.FindFirst`, `files.FindNext` and `files.FindClose`,
  and `files`, `weapons` among its `majors`; it lists none of `services.BuildDataPath` and the `TdfFile_*` and
  `TdfRecord_*` services, which a load recording has no line of (`kit:docs/replay-format.md`, "Quiet services");
- how a replay names a pointer into a table the module builds with `LoadAlloc` (`Feature.anims`, the `seq...` fields,
  `Feature.object`, the cursors' `src`), by which fields share a table and not by its address
  (`kit:docs/replay-format.md`, "A pointer into a table a module built");
- how the files of a load recording are compared with the files a module reads: the module's reads of a name that no
  `load` line holds come from `--game-dir` (`kit:docs/replay-format.md`, "A module's own load", "The imports of a
  load"); the module makes no `BuildDataPath` call, so none is a line of the recording.

What is the contract's limit, or this spec's statement, and no gap:

- `LoadAlloc`'s allocations are not rows of any trace (`kit:docs/module-abi.md`, section 18.4), so what the load keeps outside
  the block is judged only through the pointers that name it, and a module that keeps less, or in another order, is not
  found out;
- `kit:docs/files-gate.md` fixes what the TDF reading yields and not its grammar: the text of "The text of a TDF file" in
  section 4 is the part of it that the feature files need, drawn from the `formats` vectors, and a file outside it is
  outside the contract;
- the layout of a frame table beyond the rows of `kit:docs/module-abi.md`, section 9.3 (the count, the 8-byte entries from
  byte 40 and the loop flag) is not published (section 18.7), so the GAF's own words in section 4 are this spec's
  statement, as the model's are where the kit's table of section 7.1 is silent.

One kit text disagrees with another: `kit:docs/module-abi.md`, section 7.1, says the host copies a model into the load
region when a field first points at one, while sections 18.4 and 18.7 have a module that loads its own data build it with
`LoadAlloc`. This spec follows 18.4 and 18.7 (section 4, "A loaded model").
