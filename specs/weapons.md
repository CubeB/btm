# weapons

## 1. Role

Weapons is responsible for every weapon of a unit and everything a weapon makes: a unit's three
weapon slots, aimed and fired in the unit's update; the projectiles in flight, their bursts, guidance,
collisions and detonations; the area damage of an explosion; the flashes, smoke and screen shake a
detonation leaves; the debris and the exploded pieces of a unit's model, and their falling; and the
damage rules for every kind of damage to a unit, weapon or not. Damage is computed here, and the
changes it makes to a unit's record leave as effects that units, orders, ai, scripts and features
consume. Weapons also answers the queries other subsystems make about weapons: a weapon by its name,
a weapon's range, whether a weapon can reach a unit or a position, and the projectile an interceptor
weapon can target.

Weapons also loads its own data when a match loads: it allocates the table of projectiles, reads every
weapon definition from the game's weapon files (and the sounds those definitions name) into its table of
definitions, builds the frame tables and the pool of debris pieces its explosions use, and installs the
cache the exploded pieces are carved from. The explosion pictures it draws are the only consumer of the
load stream of the random generator besides the engine's own start positions.

## 2. Interface

### Slots (`kit:interfaces/weapons.h`, version 4.0)

The module exports the first twelve slots, three of which are load slots (`kit:docs/module-abi.md`, section 18.1:
the engine calls them once each, in the order of `kit:docs/schedule.md`, "The load", while a match loads, and never
in a tick). The other six are engine slots (`engine` of the manifest entry, `kit:docs/module-abi.md`, section 6): the
engine runs its own implementation of them, and a module does not export them.

| Slot | Module or engine | When the engine calls it |
| --- | --- | --- |
| `Apply` | module | for each event of the module's inbox, in the order it was published, and at each phase boundary for the events still queued (`kit:docs/schedule.md`, "Routes") |
| `UpdateProjectiles` | module | every game tick, in the projectiles phase |
| `UpdateExplosions` | module | every game tick, in the explosions phase |
| `UpdateUnitWeapons` | module | in a unit's update, after units' head and before units' body, for a unit of an active player of type 1 or 2 |
| `FindWeaponByName` | module | a query: whenever a subsystem looks a weapon up by its TDF name |
| `GetWeaponRange` | module | a view read: orders and targeting ask for one of a unit's weapons' ranges |
| `WeaponCanReachUnit` | module | a query: targeting asks whether a weapon can hit a candidate |
| `FindTargetableProjectile` | module | a query: a unit with an interceptor weapon looks for a projectile to intercept |
| `WeaponCanReachPos` | module | a query: `UpdateUnitWeapons` asks whether a weapon can reach its target position |
| `AllocWeaponArray` | module (load) | match load, step 4 of the load: the table of projectiles |
| `LoadWeaponTypes` | module (load) | match load, step 5: the weapon definitions from the TDF files |
| `InitExplosions` | module (load) | match load, step 27 (the last): the explosion tables, the debris pool and the debris cache |
| `FreeWeaponArray` | engine | match unload: the table of projectiles |
| `FreeWeaponTypes` | engine | match unload: the weapon definitions |
| `FreeExplosions` | engine | match unload: the explosion tables and the debris cache |
| `LoadState`, `SaveState` | engine | restoring and saving a unit's weapon slots, outside the tick |
| `WriteState` | engine | the test harness's dump of the state, outside the tick |

### The manifest entry

The kit's manifest (`kit:wasm/modules.json`) carries this module's entry, and the module must match it
exactly (ABI 9.1). In full:

- `name` and `interface`: `weapons`.
- `exports`, in this order: `Apply`, `UpdateProjectiles`, `UpdateExplosions`, `UpdateUnitWeapons`,
  `FindWeaponByName`, `GetWeaponRange`, `WeaponCanReachUnit`, `FindTargetableProjectile`,
  `WeaponCanReachPos`, `AllocWeaponArray`, `LoadWeaponTypes`, `InitExplosions`.
- `engine`: `FreeWeaponArray`, `FreeWeaponTypes`, `FreeExplosions`, `LoadState`, `WriteState` and `SaveState`.
- `data`: `g_game`, `g_simGlobals`, `g_extTdf`, `g_blockBase` (ABI 8.2). With the `mods` feature, also
  `g_modRegion` (`specs/mods.md`, section 3.1) and then `g_hookWords` (`specs/hooks.md`, section 2) after these: `LoadWeaponTypes` writes the mod region's word
  `weaponCustomKeys` through it (section 4, "The custom keys").
- `majors`: `weapons` 4, `features` 5, `los_radar` 5, `map` 9, `mission` 2, `network` 2, `scripts` 4,
  `targeting` 4, `economy` 5, `services` 4; the module also imports from `files` 3, which the entry of
  `interfaces-v204` does not list and `interfaces-v205` does (section 8).
- `data_base` 360448, `table_base` 208.
- `publishes`, by kind and size in bytes:

  | Kind | Size | Kind | Size |
  | --- | --- | --- | --- |
  | 34 (features' damage) | 16 | 277 (PARALYZE) | 12 |
  | 98 (targeting's clear) | 12 | 278 (START_SCRIPT) | 44 |
  | 272 (ATTACKED) | 16 | 279 (DETACH_PIECE) | 16 |
  | 273 (HIT) | 16 | 280 (SHOT_FIRED) | 8 |
  | 274 (MARK_DAMAGED) | 8 | 281 (BUSY) | 12 |
  | 275 (DAMAGE_RECORD) | 16 | 282 (COMMAND_SHOT_FIRED) | 8 |
  | 276 (HEALTH) | 16 | 283 (OUT_OF_REACH) | 8 |

- Fuel: the module meters itself by rule version 1 (ABI section 11) and exports `__fuel_set` and
  `__fuel_get`. The manifest entry gives `fuel_budget` 3976070 and `size_budget` 182000 at `interfaces-v237` (ABI sections
  11.1 and 11.3); the entry is `blocked`, so both are provisional, and the module's `.wasm` stays
  within `size_budget` bytes.
- NaNs: the module keeps the canonical-NaN rule, version 1 (ABI section 3.3, in the kit from `interfaces-v237`). Its
  build runs the kit's canonical-NaN pass, or one written from the rule, on the linked module, before or after the
  fuel pass, and last the kit pass's `--check` on the module as it ships, which must exit 0 (`specs/TEMPLATE.md`,
  section 2, "NaNs", gives the tool, its exit status and why the order does not matter). The engine's loader refuses a
  module that breaks the rule, and the module cannot count on the engine to rewrite it at load
  (`specs/engine-core.md`, section 4.9).
- Slot kinds:

  | Slot | Kinds |
  | --- | --- |
  | `Apply` | `[linear, int] -> int` |
  | `UpdateProjectiles`, `UpdateExplosions` | `[] -> void` |
  | `UpdateUnitWeapons` | `[block] -> void` |
  | `FindWeaponByName` | `[linear] -> block` |
  | `GetWeaponRange` | `[block, int] -> int` |
  | `WeaponCanReachUnit` | `[block, block, int] -> int` |
  | `FindTargetableProjectile` | `[block, int] -> block` |
  | `WeaponCanReachPos` | `[block, linear, linear, int] -> int` |
  | `AllocWeaponArray`, `LoadWeaponTypes`, `InitExplosions` | `[] -> void` |

- Imports, every one listed and nothing else:

  | Import | Kinds | Used for |
  | --- | --- | --- |
  | `features.GetFootprintCentre` | `[linear, block, linear] -> void` | the centre of a feature's footprint, in area damage |
  | `los_radar.GetMapCell` | `[int, int] -> block` | the cells a detonation's area damage sweeps |
  | `los_radar.GetMapCellAtPosition` | `[linear] -> block` | the cell a projectile is in, and the sea-level test of a detonation |
  | `los_radar.SoundHeardMask` | `[linear] -> int` | the players who hear a recorded sound |
  | `map.GetCellMeanHeight` | `[linear] -> int` | the ground a debris piece or an exploded piece lands on |
  | `map.GetGroundHeight` | `[linear] -> int` | the ground under a cruise projectile's aim point |
  | `mission.GetMissionParams` | `[linear] -> void` | the mission's sea-level and lava settings |
  | `network.SendUnitDamage` | `[block, block, int, int, int] -> void` | announcing damage to a remote unit's machine |
  | `network.SendWeaponFire` | `[block, block, block, linear, linear] -> void` | announcing a shot in a network game |
  | `network.SendWeaponFireAt` | `[int, linear, linear] -> void` | announcing a spawned projectile in a network game |
  | `network.SendProjectileDetonated` | `[block, block] -> void` | announcing an intercepted projectile in a network game |
  | `network.SendScriptCallByName` | `[block, linear, int, int, int, int, int] -> int` | telling the other machines which aim script started |
  | `scripts.QueryScript` | `[block, linear, linear, linear, linear, linear] -> int` | asking a unit's script for the piece a weapon fires from |
  | `scripts.GetPieceOffset` | `[block, int, linear] -> void` | the offset of that piece from the unit |
  | `scripts.GetPiecePosition` | `[block, int, linear] -> void` | the position of a piece, for the explosions an explode opcode adds |
  | `scripts.GetAimFromPosition` | `[linear, linear, int] -> void` | the point a weapon aims from |
  | `targeting.GetWeaponTargetUnit` | `[block, int] -> block` | the unit a weapon aims at |
  | `targeting.GetWeaponTargetPos` | `[block, linear, int] -> int` | the position a weapon aims at |
  | `economy.Spend` | `[linear] -> int` | paying a shot's energy and metal |
  | `services.RandomInt` | `[int] -> int` | every draw the module makes |
  | `services.RecordSimEvent` | `[int, int, linear, int] -> void` | recording a sim event |
  | `services.GetGafFrame` | `[linear, int] -> linear` | a debris face's team-colour picture |
  | `services.InitGafSequence` | `[linear, linear, int] -> void` | starting an explosion's animation |
  | `services.StepGafSequence` | `[linear] -> int` | stepping an explosion's animation |
  | `services.Emit` | `[linear, int] -> void` | publishing every effect in the `publishes` table |
  | `services.SimAlloc` | `[int] -> linear` | the damage tables and the buffers of their entries (`LoadWeaponTypes`) |
  | `services.SimAllocTagged` | `[linear, int] -> linear` | the table of projectiles and the debris cache |
  | `services.SimFree` | `[linear] -> void` | the buffer of entries that a damage table outgrows |
  | `services.GameRand` | `[int] -> int` | every pixel of the explosion pictures, on the load stream (`InitExplosions`) |
  | `services.LoadAlloc` | `[int] -> linear` | what the load keeps outside the block: files, frame tables, frames and texts (ABI 18.4) |
  | `services.BuildDataPath` | `[linear, linear, linear, linear] -> linear` | none: the entry lists it and the module imports it, and makes no call of it (section 4, "The weapon files") |
  | `files.FindFirst` | `[linear, linear, int, int] -> int` | listing the weapon files |
  | `files.FindNext` | `[int, linear] -> int` | the next entry of that listing |
  | `files.FindClose` | `[int] -> int` | ending it |
  | `files.LengthByName` | `[linear] -> int` | the size of a file the load reads |
  | `files.ReadAt` | `[linear, linear, int, int] -> linear` | reading a whole file into a buffer of the region |

  The last eleven rows are the imports of the three load slots. The kit at `interfaces-v204` lists the first three
  of them (`SimAlloc`, `SimAllocTagged` and `SimFree`) and none of the other eight, which a module that loads
  through the files service needs all the same; `interfaces-v205` lists them (section 8). The module makes no call
  of `files.IsInArchive` and opens no file by handle: the find record of a listing tells it where an entry is stored
  (section 4, "The weapon files").

  The recordings carry a call of another subsystem under the engine's own service name
  (`services.ScheduleTargetingTargetPos`, `services.ScheduleTargetingTargetUnit`,
  `services.ScheduleEconomySpend`, and the scheduler's publish call for `Emit`); the module makes each
  through the import of the same argument list (`kit:docs/module-abi.md`, "Routes in the recordings").

- Hooks: the header names `VeterancyLevel` on the DAMAGE event kind of `Apply`, `WeaponSlotsForOrder` on the CLAIM
  event kind, `ProjectileExpired` and `VeterancyLevel` on `UpdateProjectiles`, and `VeterancyLevel` and `WeaponSpread`
  on `UpdateUnitWeapons`. With the base set this module raises no hook: the kit defines no hook interface for a module,
  and the gate's treatment of a hook is not defined (the kit's gap, section 7). With the `mods` feature its mods build, the
  one that runs with a set other than the base set (`specs/mods.md`, section 4.5), is its hooking build (`specs/hooks.md`,
  section 1): its entry also has `hooks` 1 in `majors`, `hooks.Raise`, of the kinds
  `[["int", "linear", "int", "linear"], "int"]`, in `imports`, and
  `raises` `["CanTarget", "CanFire", "CanReachOutOfWater", "ProjectileLeavesWater", "VeterancyLevel", "UnitDamaged", "DamageAmount", "WeaponFired"]` (section 4, "The hooks").

### Arguments outside the block

- **The event** (`Apply`'s two arguments): the address of a `WeaponsEventHeader` and the size in
  bytes of the whole event (`kit:docs/replay-format.md`, "Event arguments"). Each kind's payload is the
  struct `kit:interfaces/weapons.h` names for it, laid out in declaration order with no padding: the
  header's `kind` at byte 0 and `unit` at byte 4, then the payload's fields. The two kinds of other
  interfaces that the module publishes have their interfaces' structs (the features' damage, 16 bytes,
  and targeting's clear, 12).
- **`name`** (`FindWeaponByName`): a NUL-terminated weapon name in the module's memory, read only.
- **`from` and `to`** (`WeaponCanReachPos`): `Vec3`s in the caller's memory, read only: 32-bit *x*,
  *y* and *z*, 65536 to a map unit.
- **The points of the two network calls** (`network.SendWeaponFire`'s fourth and fifth arguments, the
  origin and the aim point or velocity, and `network.SendWeaponFireAt`'s second and third): each the
  address of a `Vec3` (three 32-bit coordinates, 65536 to a map unit) that holds the value and that
  the module keeps unchanged until the call returns. The host reads it in place. Each point lives in
  the module's own memory for the call, on its stack or in a static that the module restores before
  the call returns (`kit:docs/module-abi.md`, section 12), and the module passes that address: never 0,
  and no address the module has not written for the call.
- Every other argument is a block offset or a number (section 3).

### Events

The module records these kinds; `kit:docs/sim-events.md` gives each one's arguments, flags, phases and
order, and this section gives only when this module records it.

- `SIM_EVENT_WEAPON_SMOKE`: a shot of a weapon whose definition has `startSmoke` set is fired, once
  the projectile slot is allocated and after the fire script and the recoil script started
  (`UpdateUnitWeapons`, through its fire handlers).
- `SIM_EVENT_SCREEN_SHAKE`: a projectile detonates, with the weapon's shake magnitude and duration,
  except for the detonation that the sea-level setting suppresses (`Apply` of DETONATE and
  AREA_DAMAGE, and `UpdateProjectiles`).
- `SIM_EVENT_CD_ACTIVITY`: damage is applied to a live, not dying unit, of a kind other than 10, with
  an attacker unit named and the attacker's or the victim's player the local player: amount 1, the
  attacker's player and the victim's (`Apply` of DAMAGE and REMOTE_DAMAGE).
- `SIM_EVENT_BUILD_MENU_UPDATE`: a stockpile weapon fires and its stockpile drops by one
  (`UpdateUnitWeapons`).
- `SIM_EVENT_SMOKE`: an explosion effect is added with its last argument 0 and the high 16 bits of
  its position's *y* above sea level (`Apply` of DETONATE and AREA_DAMAGE, `UpdateExplosions`, and
  `UpdateProjectiles`).
- `SIM_EVENT_WHITE_SMOKE`: a detonation has the end-smoke property and is not the water case, a
  ballistic projectile with a lifetime expires without exploding, and a projectile with `smokeTrail`
  smokes on its interval (`Apply` of DETONATE and AREA_DAMAGE, and `UpdateProjectiles`).
- `SIM_EVENT_SOUND_AT`: a projectile is created (any creation), and a projectile detonates with the
  water or the hit sound (`Apply` of DETONATE and AREA_DAMAGE, and `UpdateProjectiles`).

The three load slots record no sim event.

A `SIM_EVENT_SOUND_AT` the module records is preceded by `los_radar.SoundHeardMask` of the same
position, whose result is the event's fifth argument (`kit:docs/sim-events.md`, `SIM_EVENT_SOUND_AT`). A
burst projectile's sound trigger records `SIM_EVENT_SOUND_AT` only when a slot was allocated for its
copy.

## 3. State

### Owned

- **The projectile table**: `Game.projectileCount` (int) and `Game.projectiles`, a `Ref` to 300
  `Projectile` records of 107 bytes, at `Game.projectiles` in the block. Only the first
  `projectileCount` entries are used; a new projectile is the entry at that index and raises the
  count. `Projectile` is `kit:layout.json`'s record: `type` (a weapon, a `Ref<WeaponDef>`), `position`,
  `start`, `direction`, `target` (`Vec3`s with 16 fractional bits), `angles` (`Angles16`),
  `speed`, `range`, `spawnTick`, `time`, `nextSmokeTick`, `targetUnit` (a `Ref` to a `Unit`: a unit's block
  offset, 0 for none; the layout has the word both as an int and as `targetUnitPtr`, and the recordings name it
  `targetUnit`), `attacker`, `interceptedProjectile` (a `Ref` to a `Projectile`, 0 for none; the layout's
  `field_56` is the same word), `cellX`, `cellZ`, `radius`, `active`, `piece`, `propellerSpin`, `owner` and
  `compactIndex`, and `flags`, 16 bits: bit 0 is the beam flag, bit 1 the *dead* bit, bits 2 and 3 are never read or
  written by this module, and bits 4 and 5 are the two-bit `state` of a `twoPhase` weapon (the kit gives the word
  and no bit list: this is the spec's definition, and `ai-antinuke-pair` shows it, its `twoPhase` projectiles
  having `flags` 16 (`state` 1) until a detonation writes 18). Its `angles` are
  an `Angles16`: `bank` and `pitch`, signed 16-bit, and `heading`, unsigned 16-bit (`kit:layout.json`). A dead projectile (`dead` set) stays in the table until the next compaction
  that reaches it.
- **The explosion and debris table**: `Game.count_1491b` (int) and `Game.debris`, 300 `Debris`
  records of 84 bytes. The first `count` entries are used. A `Debris` holds `obj` (a `Ref` to a
  `DebrisPiece`), two animation cursors `ref1` and `ref2` (12-byte `Handle` records of frame index,
  ticks left, kind and animation, which the GAF services write), `pos`, `size`, `vel`, `spin`,
  `angle_x`, `angle_y`, `angle_z` and `flags` (bit 0 is `flag`).
- **The debris piece pool**: `Game.slots`, 300 `DebrisPiece` records of 52 bytes; `Game.vertices`
  (300 arrays of eight `Vec3`) and `Game.frames` (300 arrays of six `PieceFrame` faces).
  `InitExplosions` sets the pool up (`DebrisPiece.state` −1 means free, `vertexCount` 8,
  `faceCount` 6, `firstFace` −1, `name` `"explodepiece"`, `verts` and `faces` into
  `Game.vertices` and `Game.frames`, every face's `flags` bit 0, `color` 200, `nverts` 4 and the
  `vindex` of one of the six face shapes: section 4, `InitExplosions`). A piece is in use when its `state` is not −1.
  `kit:layout.json` types `DebrisPiece.faces` as a `Ref` to `Face` and `Game.frames` as `PieceFrame`, two 32-byte
  records of one layout: the spec's face fields are `Face`'s (`color` at 0, `nverts` at 4, `vindex` at 12, `tex` at 16,
  `flags` at 28), which `PieceFrame` has as `fillColor`, `count`, `indices`, `ptr_10` with `texKind` and `color` (the
  three words of `tex`) and `flags`; the recordings name a face `DebrisFace`.
- **The exploded pieces**: `SimGlobals.g_explodedPieces`, 100 `Ref`s to `ExplodedPiece` records
  (48 bytes: `unit`, `index`, `angVelZ`, `angVelX`, `angVelY`, `vel_x`, `vel_y`, `vel_z`, `ticks`,
  `scale`, the `bits` word (`b0` to `b5`) and `rec`, a `Ref` to the piece record). A null `Ref` is a
  free slot. The block each holds is carved from the debris cache below.
- **The debris cache**: `SimGlobals.g_debrisMemCache` (a `DebrisCache`: `cap` 100000, `base`,
  `cur`, `handle`, `spare`) is an arena of `DebrisCacheChunk` headers (8 bytes: `owner`, a `Ref` to
  the slot's `Ref` word, and `size`) followed by the block they own, tiling the arena from `base` to
  `base + cap`. `cur` is the chunk the next allocation starts at. The arena and its headers are
  state: `kit:docs/replay-format.md`, "The start state of the debris cache", gives the allocator's
  contract. `InitExplosions` allocates the arena and installs the first chunk (section 4); the
  engine frees it when the match ends.
- **The custom keys**, with the `mods` feature and a mod set other than the base set: the weapon custom-key
  table, its custom-key lists and their texts in the custom-key area of the mod region, and the mod region's word `weaponCustomKeys`
  (section 4, "The custom keys"). No field of `WeaponDef` names them.
- **The weapon definitions** in `Game.weapons`, 256 `WeaponDef` records of 277 bytes, are load-time
  data (`kit:layout.json`'s `weapon` role): `LoadWeaponTypes` fills them from the weapon TDF files
  (section 4), and the rest of the module only reads them. The fields the ticks read are `name`, `index`, `flags` (with every
  named bit), `table` (the damage table), `speed`, `startSpeed`, `acceleration`, `range`,
  `coverage`, `reloadTime`, `lifetime`, `turnRate`, `burst`, `burstRate`, `spread`, `duration`,
  `lifeRand`, `smokeRate`, `flightTime`, `holdTime`, `damage`, `areaOfEffect`, `edgeDamage`,
  `accuracy`, `tolerance`, `pitchTolerance`, `energyPerShot`, `metalPerShot`, `pitch`,
  `shakeMagnitude`, `shakeDuration`, `sound`, `soundHit`, `soundWater`, `explosionSeq`, `splash`,
  `fire` and the damage table's entries. `fire` is the weapon's handler word: 0 for none, else the number of its
  handler plus 1 (section 4, `LoadWeaponTypes`, "The fire handler", which also says which weapons have one). A
  tick tests it for 0 and calls the handler it names, and never writes it; `LoadWeaponTypes` writes it. The fields
  `model` and `modelName` are not the module's: it never reads or writes them, and they stay 0.
- **A weapon's damage table.** `WeaponDef.table` is a block offset (0 when the weapon has none) of a
  `DamageTable`. Its `v` vector (`BlockVector`) holds three block offsets, never addresses: `firstWord`
  is the offset of the first entry and `lastWord` the offset just past the last (a third word, `endWord`,
  is the offset just past the buffer's capacity, section 4), so the entries are
  8 bytes each (`DamageTableEntry`, `name` then `value`) and their count is
  (`lastWord` − `firstWord`) ÷ 8; the two are equal for an empty table. Each entry's `name` is not a
  block offset: it holds the linear address of a zero-terminated string in the load region (`kit:docs/module-abi.md`,
  sections 7.1 and 18.4), which the module makes, with `services.LoadAlloc`, when it loads the definition, and never
  writes afterwards (section 7.1 of that page says the host makes the copy, which a module that loads its own weapon
  types does not rely on: section 8). The entries are in ascending order of
  name, compared without regard to case; the entry a lookup finds is the first one whose name is
  not below the unit type's name, when it matches it.
- **What the load keeps outside the block** (`kit:docs/module-abi.md`, section 18.4), all of it in the load
  region, allocated with `services.LoadAlloc`, never freed and never written after the load: the loaded
  copies of the GAF files the explosion fields name (a frame table of one is what `explosionSeq` and `splash`
  hold), the three explosion frame tables of `Game.lists` and the pictures they list, the six face shapes of
  the debris pool, the text `"explodepiece"`, and a copy of each damage table entry's name. No trace row
  walks any of it (`kit:docs/module-abi.md`, section 18.4).
- **Each unit's weapon slots**: `Unit.weapons`, three `UnitWeaponSlot` records of 28 bytes at bytes
  4, 32 and 60 of the `Unit`. Weapons owns every field but the first two (`aimTargetXOrUnitId` and
  `aimTargetZOrUnitSentinel`, targeting's): `aimCob` (the callback's first word and
  `nAimCobDone`), `weapon`, `muzzleAimFromDeltaZ`, `reloadTimer`, `fireHeading`, `firePitch`,
  `stockpile` and `flags`. The replay names them `weapon{w}Flags`, `weapon{w}ReloadTimer`,
  `weapon{w}FireHeading`, `weapon{w}FirePitch`, `weapon{w}Stockpile`, `weapon{w}MuzzleDelta`,
  `weapon{w}Def` and `aimCob`.

### Read

- `Game`: `ticks`, `width`, `height`, `seaLevel` (unsigned byte), `gravity` (int), `wind` (a
  `Vec3`), `featureCount`, `players` (10 `Player` records), `units` (the pool),
  `features`, `spots` (16-bit indices into `Game.spots`), `cells`, `uiOptionFlags` (bit 7 and bit 8,
  the damage scale flags), `netGameFlags` (bit 0, a network game), `flags_2a44` (the same word as
  `netGameFlags`), `localPlayer`, `value_142f3` (a unit), `tracked`, `trackedPos`, `value_1434b`, and the load-time
  frame tables `src1`, `src2` and `sources` (six pointers; `src3` is `sources[0]`: the layout holds the one word under both
  names, and the recordings' `GafSrc3#0.ptr` and `GafSources#0.ptr` are equal).
- `Unit`: `pos` (`Vec3`), `heading`, `pitch`, `flags`, `health` (signed 16-bit), `killCount`,
  `def`, `player`, `playerIndex`, `owner`, `id`, `motion`, `script`, `state` (a `Ref` that `kit:layout.json` types as
  `SpotState`; the page `kit:docs/replay-format.md` and the recordings call the record it leads to `ModelState`, and the
  two records agree on the one part this module reads, `pieces`, the array of `ModelPiece` at byte 34: this
  spec says "the model state"), `activateFlags`, `cell`, `footprint`. Three fields name a unit's player: `playerIndex`
  (a byte, the index into `Game.players`) is the unit's side in every friend-or-foe test, in the local-player test, in
  a projectile's `owner` byte and in `economy.Spend`; `player` (a `Ref` to a `Player`) gives the `active` and `type` of
  the damage rule and the debris colour (`info.color`); and `owner` (a `Ref` to a `Player`) gives the `energy` and
  `metal` that a shot's cost is tested against.
- `UnitDef`: `unitname`, `damagemodifier` (int), `flags1`, `weapons` (three `Ref`s), `explodeas`,
  `selfdestructas`, `maxHealth` (unsigned int), `modelMinX`, `modelMinY`, `modelMinZ`,
  `modelMaxX`, `modelMaxY`, `modelMaxZ`, `modelMaxYHigh`.
- `Player`: `active`, `type`, `info` (its `color`), `energy` and `metal` (`f32`).
- `UnitMotion`: `velocity` (a `Vec3`) and the 4-byte word at offset 32, the motion's `speed`, which
  the dropped projectile's handler reads as a range.
- `Cell`: `unit`, `unit2`, `height` (unsigned byte), `high`, `low`, `feature`, `spot` (with the
  `offsetY` and `offsetX` views of bytes 10 and 11), `flags` (bit 0).
- `Feature`: `height`, `footprint`.
- `Projectile`, `Debris`, `DebrisPiece`, `ExplodedPiece` and the animation cursor `Handle`, as
  section "Owned" gives them.
- `WeaponDef` as "Owned" gives it.
- `WeaponAimCobCb.nAimCobDone` (the aim callback's done word).

### Bits

| Field | Mask | Name |
| --- | --- | --- |
| `Unit.flags` | 0x10000000 | `alive` (bit 28) |
| `Unit.flags` | 0x00004000 | `killPending` (bit 14) |
| `Unit.flags` | 0x20000000 | `immobile` (bit 29), which the tracked-projectile test of a projectile creation reads |
| `Unit.activateFlags` | 0x02 | activation bit 1, which scales damage by the definition's `damagemodifier` |
| `UnitDef.flags1` | 0x04000000 | bit 26, a unit immune to paralysis |
| `UnitDef.flags1` | 0x00080000 | bit 19, which `WeaponCanReachUnit`'s water test reads |
| `UnitDef.flags1` | 0x00001000 | bit 12, which `WeaponCanReachUnit`'s water test reads |
| `Unit.weapons[w].flags` | 0x01 | the aim script returned (bit 0, `bit0`) |
| `Unit.weapons[w].flags` | 0x02 | the slot has a weapon (bit 1, `bit1`) |
| `Unit.weapons[w].flags` | 0x0c | the weapon index (bits 2 and 3) |
| `Unit.weapons[w].flags` | 0x10 | the slot is released from its orders (bit 4) |
| `WeaponDef.flags` | 0x00004000 | `unitsOnly` (bit 14): the projectile passes through features |
| `WeaponDef.flags` | 0x00010000 | bit 16: a projectile does not detonate on or above ground |
| `WeaponDef.flags` | 0x08000000 | `noAutoRange` (bit 27) |
| `Game.uiOptionFlags` | 0x0080 | bit 7: damage is doubled |
| `Game.uiOptionFlags` | 0x0100 | bit 8: damage is halved |
| `Cell.flags` | 0x01 | `flag0`: the cell is a feature's origin with a spot |
| `Debris.flags` | 0x0001 | `flag`: the debris makes an explosion when it lands or falls in the sea |

### Between ticks

Only the fields above. The module keeps nothing else: every table, count, cursor and chunk header
it needs is in the block. The recordings show `r rng.main`, `r rng.load` and `w rng.seed` around the
slots that draw: `rng.main` and `rng.load` are the game logic streams and are advanced by the
synchronous handlers of the effects the module publishes, never by the module in a tick (the load stream
by `InitExplosions` alone, below), and `rng.seed` is the generator of `services.RandomInt` (ABI
section 9.3), answered by the host. A tick draws only through `services.RandomInt`, and `rng.*` is
compared like any field (`kit:docs/replay-format.md`).

## 4. Behaviour

Within one call, only the order of import calls is observable. The block writes are compared at the
end of the call, so the order they are listed in carries no meaning.

**Across an import that can call back.** An import that publishes an effect (`Emit`) or reaches another
subsystem may run a slot of another subsystem, or of this module, to its end before it returns
(`kit:docs/module-abi.md`, section 9.3, "A slot call made while an import runs"); the module may be
re-entered. What the module wrote to the block before the import is there when
that call runs, and what the call wrote is there when the import returns, so a field the module read
before an import that could change it is read again after it when it matters. The module's own
memory outside the block (its stack and window) is as it was left, apart from what a re-entered call
wrote (`kit:docs/module-abi.md`, section 9.3, "Re-entry").

The rules below are shared by several slots. They are stated once, as behaviour, and each slot says
where it uses them. `u` is a unit, `w` a weapon index (0, 1 or 2), "the slot" is `u`'s weapon slot
`w`.

The rules use these words for the kit's own maths (`kit:runtime/vectors/README.md`, "Rules"):

- `heading(x, z)`: the angle of the vector (*x*, *z*), an int of which the low 16 bits are the angle
  stored in a field ("Angle of a vector").
- `sine(angle, scale)` and `cosine(angle, scale)`: the scaled sine and cosine ("Scaled sine and
  cosine").
- `distance(x, y)`: the length of the vector (*x*, *y*) ("hypot").
- `elevation(dx, dy, dz)`: the pitch angle of a gap, `heading(−w, h)` with *w* the whole part of *dy* (its high 16
  bits, read as signed 16-bit) and *h* the whole part of the length of the horizontal gap: `truncate(distance(dx,
  dz))` shifted right by 16 and cut to 16 bits as signed. A distance of 32768 whole units or more wraps negative.
- `length3(x, y, z)`: the length of a vector of three 32-bit components, an int: each component is converted
  exactly to a double, the three squares and their sum are double operations taken in the order *x*, *y*,
  *z* (*x*² + *y*², then + *z*²), and the result is `truncate` of the correctly rounded square root of that
  sum. Where the rules below
  say "the length" of a gap of three components, they mean this.
- `truncate(x)`: the truncated conversion ("the `ftol` entry"): a double truncated toward zero to a
  64-bit integer's low 32 bits, 0 for a NaN, an infinity or a magnitude of 2^63 or more.

### The damage rule

Every damage to a unit, of any kind, ends in one rule, and every kind's path is the same after the
amount is computed.

**The amount after armour.** For a kind other than 10, when `u.activateFlags` has bitmap 2 set and the
amount is below 30000, the amount becomes `(u.def.damagemodifier × amount) >> 16`, the product taken in
signed 64 bits, shifted arithmetically by 16 and truncated to 32 bits. Then, with *a* = `u.killCount`
÷ 5 capped at 5 (unsigned), the amount becomes `(25 − a) × amount × 4 ÷ 100`, truncating. For kind 10
the amount is not changed.

**The application**, given the victim unit, the attacker unit or none, the amount after armour cut to its low
16 bits and read as unsigned (0 to 65535: 70000 gives 4464 and −1 gives 65535; ATTACKED, PARALYZE and the health
below all use this number), the heading byte (bits 8 to 15 of the 16-bit direction) and the damage kind, ends as
effects in this order:

| Condition | Effects, in order |
| --- | --- |
| the victim is missing, not `alive`, or `killPending` | none: nothing changes |
| the kind is 10 | HEALTH: the health becomes `u.health + amount` when that sum, read as unsigned, is below `u.def.maxHealth`, else `maxHealth`; dying 0; and nothing else |
| any other kind | MARK_DAMAGED; then, when the kind is not 11, ATTACKED with the attacker's offset and the amount; then DAMAGE_RECORD with the kind and the attacker's offset; then, when an attacker is named and either the attacker's or the victim's `playerIndex` is `Game.localPlayer`, `SIM_EVENT_CD_ACTIVITY` is recorded (amount 1, the attacker's player, the victim's) |

Then, for kind 2, when the unit is still alive and not dying, its player is active and of type 1 or 2,
and `u.def.flags1` bit 26 is clear, PARALYZE is published with the amount as ticks; nothing else. For
every other kind, the new health is `u.health − amount` truncated to 16 bits as signed: when it is 0 or
below and the unit's player is active and of type 1 or 2, HEALTH is published with that value and
dying 1 and the rule ends; otherwise the health is 0 when the new health was 0 or below, and HEALTH is
published with it and dying 0. For kind 1 the two damage scripts then start: START_SCRIPT HIT_BY_WEAPON
with two arguments, `cosine(heading × 256, 400)` and `sine(heading × 256, 400)`, the heading
byte as its low 16 bits, and START_SCRIPT TAKE_DAMAGE with one argument, the health's percent of
`maxHealth` (`health × 100 ÷ maxHealth`, unsigned, clamped to 0 to 100).

The CD activity, the health's effect and the two damage scripts come after ATTACKED and DAMAGE_RECORD,
and the two scripts are the last effects.

**The announcement.** A damage of a kind other than 11 is announced through `network.SendUnitDamage`
when the victim's player is active and of type 3, whatever the application did, with the attacker (null for
none), the victim, the amount after armour (32-bit), the kind and the direction as an unsigned 16-bit value.
Every use of the rule makes it, so each unit that a weapon's hit or an area's damage hurts is announced like any
other (no recording has a victim of type 3).

### A weapon's damage

A weapon's hit, an area's damage and a projectile's damage to one unit compute the amount as follows,
then apply it with the damage rule, kind 2 when the weapon has `paralyzer` set and kind 1 otherwise,
and a direction of `heading(projectile.x − unit.x, projectile.z − unit.z) − unit.heading`.

The base amount is the weapon's `damage` (zero-extended 16-bit); when the weapon has a damage table and
the table (section 2, "A weapon's damage table") has an entry whose name matches `unit.def.unitname`
case-insensitively, the base amount is that entry's value (a signed 32-bit int). The base amount is then scaled: `truncate(base × scale)` where the product of the int *base* and
the single *scale* is the mathematically exact value (not rounded to single or to double first, though it
needs up to 55 bits for a 32-bit *base*) and truncated toward zero to its low 32 bits. A NaN or infinite *scale* is
outside the contract. A product just below a whole number, such as 50 × 0.16 (the single nearest 0.16 is a
little below it, so the exact product is 7.9999998), truncates to the number below (7); a single-precision
product would round up to 8. When the projectile names an
attacker, *a* = the attacker's `killCount` ÷ 5 capped at 5, and the amount becomes
`(a × 6 + 100) × amount ÷ 100`, truncating. When bit 7 of `Game.uiOptionFlags` is set the amount is
doubled, and when bit 8 is set it is halved (both integer, in that order). The result, before the
unit's own armour, is the amount the hit's HIT effect reports.

### A detonation

A detonation is given a projectile-like record (a weapon, a position, an owner and an attacker, and at
most one unit it hit). The steps are in the order of its imports and writes:

1. The impact cell is `los_radar.GetMapCellAtPosition` of the position; *hostile* is 1 when the cell
   exists and its `high` byte is below `Game.seaLevel`, else 0.
2. When the weapon does not have `noExplode` set, the projectile is untracked (below) and its `dead`
   bit is set.
3. `mission.GetMissionParams` is called, at every detonation whatever *hostile* is. When its
   `noSeaLevelTrigger` is set, *hostile* is 1 and no unit was hit, the projectile is untracked, its `dead` bit
   is set and the detonation ends; nothing else happens.
4. `SIM_EVENT_SCREEN_SHAKE` is recorded with the weapon's `shakeMagnitude` twice and its `shakeDuration`.
5. When *hostile* is 1 and no unit was hit: `SIM_EVENT_SOUND_AT` with the weapon's `soundWater` and the
   position, then an explosion effect (below) at the position with the weapon's `splash`, index 0 and
   a last argument of 1. Otherwise: `SIM_EVENT_SOUND_AT` with `soundHit` and the position; then, when
   the weapon has `endSmoke` set, `SIM_EVENT_WHITE_SMOKE` with the position and list 9, else an
   explosion effect at the position with `explosionSeq`, index 0 and a last argument of *hostile*
   (so a unit hit over water adds no smoke).
6. With *p* = the projectile's `owner` byte: when `Game.players[p]` is active and of type 3 the
   detonation deals no damage (the machine that owns the unit does). A projectile created with no unit has
   *p* 10, which names none of the 10 records of `Game.players`: its `active` and `type` are the bytes that
   follow the tenth record in the block (`kit:layout.json`'s `pad_2851`), which hold 0, so such a detonation deals its
   damage, and no recording detonates one. Otherwise, when the weapon's
   `areaOfEffect` is at most 16 and a unit was hit, the weapon's damage is applied to that unit with
   scale 1 and, if the projectile names an attacker, HIT is published on the attacker with the amount
   cut to its low 16 bits (0 to 65535, in HIT's 32-bit field) as the enemy or the friendly damage (the enemy one
   when the projectile's owner differs from the hit unit's `playerIndex`, the friendly one otherwise), and a
   projectile with no attacker publishes no HIT; with an `areaOfEffect` above 16, or no unit hit, the area damage
   rule runs at the position instead.

**Untracking** a projectile that is `Game.tracked`: `Game.trackedPos` becomes its position,
`Game.value_1434b` its weapon's `holdTime` (16 bits), and `Game.tracked` null; then its `dead` bit is
set regardless.

### The area damage rule

Given a weapon's definition and a centre (a `Vec3`), the radius is `areaOfEffect ÷ 2` (unsigned 16-bit),
*r* = radius ÷ 16 + 1, and the cell range is *x* from `cx − r` to `cx + r` and *z* likewise (*cx* =
`centre.x.whole ÷ 16`, with `centre.x.whole` read as signed 16-bit and the division truncating toward zero,
not flooring: a whole part of −17 gives −1; *z* from `centre.z.whole`), each bound clamped, the lower to 0 and
the upper to `Game.width` or `Game.height`; the cells visited have *x* below the upper *x* bound and *z* below the
upper *z* bound. `los_radar.GetMapCell(x0, z)` is called once for every row *z* from the lower *z* bound up to the
upper one (not included), at the start of the row, with *x0* the clamped lower *x* bound, whether or not the row has
any *x* in range; the cells of the row from *x0* on, as many as its *x* range holds, are the ones visited, and the
cell of a row that has a non-empty *x* range is never null in a valid block. The rule
keeps a list of at most 20 units and a list of at most 64 cells, each one added in the order it
is met, and only while the list has room: a unit or cell that meets a full list is not stored. "The two
lists" below says what that does to the damage.

For each cell, in *z* then *x* order, for the cell's `unit` and then its `unit2` (each a unit index,
0 being none):

- A unit that is already in the list, or the weapon's attacker, is skipped. Any other unit is new: it is
  added to the list when the list has fewer than 20 units, and it is not stored when the list is full, but
  it still counts as new and goes on to the distance below. A unit the full list could not store is
  therefore met as new again at every later cell that names it (and at its `unit2` and `unit` slots
  alike), and each time it is within the radius it is damaged again.
- The distance is the length3 of the gap between the centre and the unit's box (`unit.pos` plus the
  definition's `modelMin` and `modelMax` on each axis, 0 inside it), as its whole part (the length3
  shifted right 16), read as a signed 16-bit value. When it is below the radius, the weapon's damage is
  applied with a scale of 1 when the distance is 0, else of `((1 − edgeDamage) × (t × t)) + edgeDamage`
  with *t* = `distance ÷ radius − 1`: the distance and the radius are converted to double, `edgeDamage` is the
  single widened to double, every operation is a double one in the order the parentheses give, and the result is
  rounded to single; and the amount is added to the friendly total when the weapon's owner
  equals the unit's `playerIndex`, else to the enemy total.

For the cell's features, when the weapon does not have bit 14 of `flags` set: a cell whose `feature`
is 0xfffe is first replaced by its origin cell, read with `los_radar.GetMapCell` at (*x* − its
`offsetX`, *z* − its `offsetY`); a `feature` of 0xfffb or above is skipped, tested on the cell that results
from that replacement (so an origin cell whose own `feature` is 0xfffb or above is skipped). A `feature`
below 0xfffb is an index below `Game.featureCount` in every valid block, and an origin cell that does
not exist is a case no valid block has: both are outside the contract, and no recording holds
either. The distance from the
centre to the feature is, when the visited cell's `flags` bit 0 is set, the length3 of the centre minus
`Game.spots[cell.spot].pos`; otherwise `features.GetFootprintCentre` of the visited cell's coordinates
and the feature, and the length3 of the gap to the centre it writes; its whole part is the length3 shifted
right 16, read as a signed 16-bit value. A distance below the radius is new when the origin cell is not already in the list of cells, and
then publishes the features' DAMAGE (kind 34) with the origin cell's *x* and *z* and the weapon's index in
`Game.weapons`; a new origin cell is added to the list when the list has fewer than 64 cells and is not
stored when the list is full, and it still counts as new and still publishes. A feature whose origin cell
meets a full list is therefore published as damaged once for every visited cell that reaches it within the
radius.

**The two lists.** Both lists follow the same rule: an item found in the list is skipped; any other item is
new, and is stored only when there is room. A list is not shared with a nested sweep.

When the weapon has `interceptor` set, every projectile in the table that has its `dead` bit clear and
is not the projectile being detonated, and whose squared distance from its position to the centre, over
the three axes *x*, *y* and *z* (each difference taken as a signed 32-bit value that wraps, squared in signed 64
bits, the high 32 bits of the three squares summed as signed 32-bit numbers), is below `areaOfEffect²` (the 16-bit `areaOfEffect` squared as a signed 32-bit product, so a
value of 46341 or more squares to a negative number), is detonated with no unit, and
`network.SendProjectileDetonated` is called twice: with the attacker and that projectile, then with the
attacker and the projectile being detonated (the one whose sweep this is). A detonation that an
AREA_DAMAGE or DETONATE event starts has no projectile of the table to pass: the call's second
argument is the event's own record, which is no block address, so a module passes 0 there (the call
acts only in a network game, and no recording holds one). A detonated interceptor projectile whose own detonation reaches the area
damage sweeps in turn, inside the sweep that detonated it. The two
announcements of a projectile follow everything its detonation does, the sweeps nested in it included:
in `ai-antinuke-pair` at tick 5926, interceptor projectile 3 (attacker `Unit#252`) detonates projectile
4, whose own sweep detonates projectile 5, and the calls come in the order (`Unit#253`, 5), (`Unit#253`,
4), (`Unit#252`, 4), (`Unit#252`, 3).

A projectile whose weapon does not have `noExplode` set has its `dead` bit set by its detonation before
its area damage runs (step 2 of "A detonation"), so no later sweep detonates it again. A projectile whose
weapon has `noExplode` set keeps its `dead` bit clear, unless step 3 of "A detonation" ends its
detonation (which sets the bit and runs no area damage), so each later sweep that reaches one whose
detonation ran the area damage detonates it again. The sweep detonates every projectile its area reaches, at
whatever depth the chain of sweeps has, depth first in the order above. Each sweep has its own two lists, and
nothing of a sweep is left for the next one (`kit:docs/module-abi.md`, section 12). Two interceptor projectiles, of the
same weapon or of two, that are both `noExplode` and in each other's reach (directly, or through the sweeps of
others) detonate each other without end: the reference has no result for that cycle, and it is outside the
contract (no weapon of the game's data is both an interceptor and `noExplode`). The kit's recordings reach two
levels (`ai-antinuke-pair`, above) and its replay judges no deeper (`kit:docs/replay-format.md`, "Not recorded").

Finally, when the weapon's attacker is not null, HIT is published on it with the enemy and then the
friendly total (the sums of the amounts as 32-bit ints, not cut to 16 bits).

### An explosion effect

**The explosion effect** (*position*, *animation*, *index*, *flag*), when `Game.count_1491b` is below
300:

- The entry is `Game.debris[count]`, and the count rises by one.
- Its `pos` becomes the position and its `obj` null. Its `size`, `vel`, `spin`, `angle_x`, `angle_y`,
  `angle_z` and `flag` are not written: they keep what the entry held (Q1).
- With an animation, `services.InitGafSequence` starts `ref1` on it at frame 0; without one `ref1.src`
  becomes null.
- When `index` is not negative, `services.InitGafSequence` starts `ref2` on `Game.lists[index]` at
  frame 0; otherwise `ref2.src` becomes null.
- When `flag` is 0 and the high 16 bits of the position's *y*, read as signed 16-bit, are above
  `Game.seaLevel`, `SIM_EVENT_SMOKE` is recorded with the position, period 7, lifetime 15 and list 9.

At 300 entries it does nothing at all, including the smoke (Q2).

### A projectile's collision

Given a projectile *p* and its weapon, at its position, the checks below are made in the order of their imports and
writes, and a check that says the rule ends leaves the later ones unmade:

1. The cell is `los_radar.GetMapCellAtPosition` of the position. Without a cell, *p* is untracked, its
   `dead` bit is set and the rule ends.
2. When *p* has an `interceptedProjectile` and the squared distance to it, over the three axes *x*, *y* and *z*
   (the high 32 bits of each squared difference, summed, as signed 32-bit values), is below the weapon's
   `areaOfEffect²` (a signed 32-bit product, as in the area damage's interceptor test), *p* detonates with no unit.
   The later checks are made whether or not it did, so a projectile this check detonated can detonate again below
   (each detonation is a whole one, with its imports and writes).
3. `p.radius` becomes `(cell.high + cell.low) ÷ 2`.
4. When the cell's `unit` is not 0: the unit whose index it is detonates *p* with itself when its
   `playerIndex` differs from the projectile's owner and the projectile's *y* is below
   `unit.def.modelMaxY + unit.pos.y`; when it does, the rule ends, and otherwise the rule goes on.
5. When the cell's `unit2` is not 0: likewise when the *y* is from `modelMinY + pos.y` to
   `modelMaxY + pos.y` inclusive; a detonation ends the rule.
6. When the weapon's `flags` has bit 14 set (`unitsOnly`), the rule ends.
7. Features: *cx* = the whole *x* ÷ 16 and *cz* = the whole *z* ÷ 16, both as signed 16-bit. The cell's
   `feature` *f* is resolved: *f* below 0xfffb is `Game.features[f]` when *f* is below
   `Game.featureCount`, else none; 0xfffe means the feature of the cell's origin, which is the cell record
   `offsetX + Game.width × offsetY` records before the visited one in the block's cells (13 bytes each, so its block
   offset is the visited cell's less 13 times that number; `offsetX` and `offsetY` are the visited cell's bytes 11
   and 10), read from the block with no import (no recording holds the case), and whose own `feature` names
   `Game.features[feature]` when it is below 0xfffb, else none; any other value of 0xfffb and above is none. A feature whose `height`
   plus the cell's `low` is not above the whole *y* is dropped, and a feature that is above it is dropped
   too when the projectile's `cellX` and `cellZ` already equal *cx* and *cz* (the projectile already hit
   this cell); otherwise `cellX` and `cellZ` become *cx* and *cz*, and that feature survives (`cellX` and
   `cellZ` change only in this case). A surviving feature detonates *p* with no unit
   and the rule ends.
8. When the cell's `low` is above the whole *y*: a weapon with `groundBounce` set gets
   `direction.y = −(direction.y >> 2)` (arithmetic shift) and the rule ends without a detonation; any
   other weapon detonates *p* with no unit and the rule ends.
9. When the cell's `low` is not above the whole *y*: in this order, bit 16 of the weapon's `flags` ends the
   rule; a whole *y* (signed 16-bit) at or above `Game.seaLevel` ends it; `noSeaLevelTrigger` (a
   `mission.GetMissionParams` call, made only when the two tests before it did not end the rule) ends it. Any
   other case detonates *p* with no unit.

### `Apply(event, size)`

The event is refused, with outcome 0 and no change, when any of these holds (which of them is met first is not
observable): a `size` below 8, the size of the `WeaponsEventHeader` (`kit:docs/module-abi.md`, section 6.1: the
test is made before `kind` is read); a `kind` that is not one of the event kinds of the table below; a `size` below
the kind's payload; for every kind but SPAWN, AREA_DAMAGE and AIM_DONE, a `unit` of 0 (null); RELEASE or CLAIM a
`weapon` outside 0 to 3; ADD_STOCKPILE a `weapon` outside 0 to 2; AIM_DONE a `callback` of 0; SPAWN a `weapon`
below −1 or above 255; AREA_DAMAGE a `weapon` below 0 or above 255. These are the refusals of
`kit:interfaces/weapons.h`. The reference tests nothing else: a non-null `unit` or `callback` that names no unit of the
pool or no slot's aim callback has no reference result and is outside the contract, and no recording or vector holds
one. No weapons recording carries a `Game.poolCount` line, so a replay does not define what a module reads there, and a
refusal must not depend on it (section 8). A SPAWN with `weapon` −1 is not refused (the header allows it: it
names no weapon); the reference has no result for it, so what it does is outside the contract, no recording or
scenario holds one, and the module must not trap on it (a module may answer 0 with no change).

| Kind | What happens | Outcome |
| --- | --- | --- |
| DAMAGE 256 | the damage rule, on the unit as victim, with `source` as the attacker's offset, `amount`, `damageKind` and the heading byte bits 8 to 15 of `direction`, then the announcement | 1 |
| REMOTE_DAMAGE 257 | the damage rule's application alone, with the victim, the attacker, the amount as unsigned 16, the heading byte bits 8 to 15 of the direction and the damage kind, so no armour and no announcement | 1 |
| DETONATE 258 | `selfDestruct` selects the unit definition's `selfdestructas` when 1 and `explodeas` when 0; when the weapon is not null, a detonation at the unit's position with the unit's `playerIndex` as the owner, no attacker and no unit hit | 1 |
| RELEASE 259 | for the slots named (one, or 0 to 2 when `weapon` is 3): when the slot has a weapon and is not released, it becomes released and targeting's CLEAR (kind 98) is published with the unit and the slot | 1 |
| CLAIM 260 | for the slots named: when the slot has a weapon and is released, it stops being released and targeting's CLEAR is published with the unit and the slot | 1 |
| INIT_SLOTS 261 | each slot's `aimCob` first word is set to the aim callback's table address (`kit:docs/replay-format.md`, "A vtable pointer the code sets by hand": a replay does not check the store), then the slots are set up as "A unit's slots set up" below says | 1 |
| REMOVE_PROJECTILES 262 | the entries are examined in table order, up to the count as it stands at each step; one whose `active` is not 0 and whose attacker is the unit is untracked and the table is compacted at once (below), and the entry that moves down into its place is not examined (Q9) | 1 |
| AIM_DONE 263 | when `result` is not 0, the callback's done word (the 4-byte int after its first word) becomes 1; when 0 it is left | 1 |
| EXPLODE_PIECE 264 | a piece explosion, as "An explode opcode" below says | 1 |
| AREA_DAMAGE 265 | the area damage rule with `Game.weapons[weapon]` and the position, as a projectile whose `owner` byte is 10 (no unit's `playerIndex`), with no attacker and no unit hit | 1 |
| SPAWN 266 | when the projectile table has room, a projectile is created as "A spawned projectile" below says; outcome 1, else 0 with no change (a `weapon` of −1: see the refusals above) | 1 / 0 |
| SET_STOCKPILES 267 | each slot that has a weapon gets the stockpile `stockpiles[w]` (its low 8 bits) | 1 |
| ADD_STOCKPILE 269 | the slot's stockpile rises by one (8 bits) | 1 |

**The `source` of DAMAGE and REMOTE_DAMAGE** is 0 (no attacker) or the block offset of a unit (the first slot of
`Game.units` included). Any other value is outside the contract: the reference has no result for it, and no
recording holds one. The event is not refused for it.

**A unit's slots set up** (INIT_SLOTS): for each slot *w*: `reloadTimer` 0; `flags` keeps bits 5 to 7,
its bit 0 becomes 0, bits 2 and 3 become *w*, its bit 4 becomes 1 and its bit 1 becomes 1 when the
definition's `weapons[w]` is not weapon 0; `weapon` becomes `u.def.weapons[w]`; `stockpile` 0; `muzzleAimFromDeltaZ` becomes
`truncate((a.z − b.z) × 1.25)` where *a* is the position of the unit's weapon piece and *b* the aim
position (both as "The weapon piece's position" says); and the longest `reloadTime` of the three weapons
is kept. Then START_SCRIPT SET_MAX_RELOAD_TIME is published with one argument,
`longest × 1000 ÷ 30`.

**A spawned projectile** (SPAWN): the new entry is created as "A created projectile" below says with no
unit, the event's position, no aim point and the event's velocity as its direction; `announce` 1 makes
`network.SendWeaponFireAt` be called with the weapon's index, the position and the velocity, in a
network game (`Game.flags_2a44` bit 0).

**The weapon piece's position** (`u`, *w*): `scripts.QueryScript(u.script, one of "QueryPrimary",
"QuerySecondary", "QueryTertiary" by *w*, &piece, null, null, null)`, its result ignored, gives the
piece *p* (the out value; the recording shows it in `o arg0`); then `scripts.GetPieceOffset(u, p, &o)`
and the position is `u.pos + o`. When a piece index is given the query is not made. A slot index of
3 (no slot's weapon matches) is outside the contract.

**An explode opcode** (EXPLODE_PIECE): given `piece` and `flags`:

- When `flags` bit 5 is clear: six draws are made in this order, `services.RandomInt(3000)` three times
  (the three angular speeds), `services.RandomInt(40)`, `services.RandomInt(10)` and
  `services.RandomInt(40)` (the three velocities). The exploded piece's `bits` word is formed from the
  flags: bit 0 is the opcode's 0x10; bit 1 is 0x8; bit 3 is 0x4; with the opcode's 0x1 set, bit 2 is 1, bit 4
  is 0 and bit 5 is the opcode's 0x2; with it clear, bit 2 is 0, bit 4 is the opcode's 0x2 and bit 5 is 0
  (bits 6 to 31 are not judged); `scale` is 1 when the opcode has 0x1 set and 0 otherwise; `ticks` 900; `vel_x` = `(20 − r4) << 14`, `vel_y` =
  `r5 << 16`, `vel_z` = `(20 − r6) << 14`; of the angular speeds, `angVelZ` is the first draw,
  `angVelX` the second and `angVelY` the third; then a piece explosion at the unit (below).
- When `flags` has any of bits 8 to 13 set, the unit's piece position is read once
  (`scripts.GetPiecePosition(u, piece, &v)`) and, for each of bits 0x100, 0x200, 0x400, 0x800, 0x1000
  and 0x2000 in that order that is set, an explosion effect is added at that position with
  `Game.sources[0]` to `[5]`, index 2 and a last argument of 0.

**A piece explosion**: the piece is detaching, and its model's piece record is read — the entry of the
unit's model state (`ModelState.pieces`, 54-byte `ModelPiece` records) at the piece's index. DETACH_PIECE
is published with the piece and `pose` 1 (with every quirk flag off). When `bits` bit 2 is set the
piece shatters into debris (below). Otherwise a free exploded piece slot is taken (the first of the 100
whose block is null); with none the rule ends. The block is allocated from the debris cache (below) at
`vertexCount × 12 + 102` bytes (the 48-byte exploded piece, its 54-byte piece record and the vertices);
with no room the rule ends. The exploded piece is copied into the block, followed by its piece record,
copied from the model's, whose `verts` word points at the vertices after it and whose `pos` is moved by
the unit's position.

**Shattering a piece into debris** (a piece explosion whose `bits` bit 2 is set): with the model's
piece record, its description's faces are walked from 0, and for each face that has four vertices, has
bit 0 of its `flags` clear and is not the description's `firstFace`, while the debris table is below
300 entries:

- The entry is `Game.debris[count]` (the count rises by one), its `pos` is the piece's position plus the
  unit's position, and its `obj` is the first of the 300 pool pieces whose `state` is −1, whose `state`
  then becomes 0; with none the rule ends.
- Its `flag` becomes the exploded piece's `bits` bit 5; its `size` becomes, per axis, the unit's
  motion `velocity` shifted right by one (an arithmetic shift, section 5: half, rounded toward negative
  infinity, so a `velocity` of -3 gives -2), and is not written when the unit has no motion (Q3).
- Three draws: `RandomInt(160)` for `vel.x`, for `vel.z`, and for `vel.y`, in that order, each giving
  `(0x50 − draw) << 9`, the *y* one plus `Game.gravity × 30`; then three draws `RandomInt(0x640)` for
  `spin.x`, `spin.y` and `spin.z`, each giving `800 − draw`. `angle_x`, `angle_y`, `angle_z` become 0
  and `ref1.src` and `ref2.src` null.
- The pool piece's eight vertices: vertices 0 to 3 are the model piece's own vertices
  (`ModelPiece.points`) at the face's four indices, and 4 to 7 are the same in reverse order. Their 16-bit values are converted to single precision by
  multiplying by the double 1.5259021893143654e-05 and rounding to nearest single. With *a*, *b*, *c*
  the first three vertices, *n* is the normalised cross product of (*c* − *b*) and (*a* − *b*), each
  component computed in double and rounded to single (section 5).
- Two draws of `RandomInt(200)`: the first adds `draw ×` the truncation of `n.x × 512` to 16 bits as
  signed to `vel.x`, the second subtracts the same of `n.z × 512` from `vel.z`. Then vertices 4 to 7 lose
  `truncate(n × 65535) ×` the exploded piece's `scale` per axis (the product is the single `n` widened
  to double times 65535, and the truncation takes that double: section 5). The eight vertices are centred on
  their mean, each axis's sum divided by 8 truncating.
- Each of the six pool faces copies the model face's `tex`, `flags` and `color`; a face whose flags have
  bit 0 clear, bit 1 set and bit 2 set takes `services.GetGafFrame(tex.src, u.player.info.color)` as its
  `tex.pic` and loses bit 1. In the model's copy the module reads, the picture word of a face with
  bit 1 set is the sequence's current index and duration (`kit:docs/module-abi.md`, section 7.1), brought
  up to date every tick after the sequences step; a pool face copies the word as it finds it.

**The debris cache.** An allocation of *need* bytes, into a slot's word: with *need* at most 0 the slot
is nulled and nothing else happens. The size is *need* + 8. A block the slot already holds whose header
size is at least the size is kept and the allocation succeeds. A size above the arena's `cap` nulls the
slot and fails. Otherwise, with *first* = `base`, *next* = `cur` and *end* = *first* + `cap`: when
*next* + size is above *end*, the allocation wraps, and every block from *next* to *end* has its owner
released; the start is *first*. Otherwise the start is *next*. Then blocks are taken from the start
until their sizes total at least the size, each one's owner released, as `kit:docs/replay-format.md`, "The
start state of the debris cache", defines the arena. A block's owner is released by nulling the slot
word it points at when that word points at the block's body. When the total exceeds the size by more
than 8, a new free block begins at the start plus the size, with the rest as its size, and the cursor
becomes it; otherwise the whole total is taken, the cursor becomes the start plus the total (or
`first` when that reaches the end), and the block's size is the total. The start's owner becomes the
slot and its size the size; the slot becomes the start plus 8; the allocation succeeds.

**Compacting the projectile table**: every entry's `compactIndex` becomes its index, and the live
entries are packed in their order from the first dead entry's place: a dead entry is dropped and every live
entry after it moves down, whole record (its `compactIndex` with it, so a moved entry's is its index before the
move), with `Game.tracked` following the entry it pointed at when that moves. The count becomes the number of
live entries; the entries from the new count on keep what they held. Then each live entry that moved and has an
`interceptedProjectile` names the entry below the new count whose `compactIndex` equals the index its target
had before the packing; when no entry below the new count has it (the target was dead), its
`interceptedProjectile` stays as it was. An entry that did not move keeps its `interceptedProjectile` as it
was, even when its target moved.

### `UpdateProjectiles()`

The entries that the table holds when the call starts are stepped in order; a projectile the pass adds (a
burst's copy) is first stepped in the next tick. Each entry *p*, with *type* = its weapon and its whole *y* on entry:

- **A burst in progress** (`active` not 0): the entry is stepped by this rule alone, fired or not: it never
  moves, never meets the collision rule and gets none of the steps below, and the pass goes on to the next
  entry. When `Game.ticks` is at or above `spawnTick + burstRate`: when `burstRate` is at least 5 or `active` is
  odd, *p*'s position becomes its attacker's weapon piece position (with piece *p*'s `piece`), where the weapon
  slot is the first of the attacker's three whose weapon is *type* (index 3 when none); `active` drops by one and
  `spawnTick` rises by `burstRate`; a projectile is allocated and, when one was, it becomes a copy of *p* with
  `spawnTick` the current tick and then, in this order: a `soundTrigger` weapon records `SIM_EVENT_SOUND_AT` with
  its `sound` and *p*'s position; the copy's `time` is the current tick plus `lifetime` when that is not 0, else
  `(the projectile's range + 0x100000) ÷ its speed` (unsigned) added to the tick, and gains
  `RandomInt(lifeRand) − (lifeRand >> 1)` when `lifeRand` is not 0; the copy's `active` is 0; and a `spread`
  weapon draws `RandomInt(spread)` and sets *p*'s direction from the angle `draw + (heading − spread ÷ 2)`, its
  *x* and *z* the negative sine and cosine of that angle at the scale `cosine(pitch, speed)` (*speed* the weapon's,
  and *y* unchanged). The copy keeps the
  direction *p* had before the spread. When *p*'s `active` became 0 it is untracked (whether or not a copy was
  made).
- A `propeller` weapon adds 0x400 to `propellerSpin`.
- Then one kind of step is made, the first of these that the weapon has set, in this order: `selfProp`,
  `lineOfSight`, `ballistic`, `dropped`, `meteor` (a missile has both `selfProp` and `lineOfSight`, and is
  stepped as `selfProp` alone); a weapon with none of them is not moved and meets no collision.
- **A `selfProp` weapon**: when `time` is above the tick: a `waterWeapon` at or above sea level
  (`positionWords.yWhole`) loses `Game.gravity` from `direction.y` and its pitch becomes 0; any other weapon
  has its speed rise by `acceleration` when it is below `type.speed` (never above it; the test and the cap read the speed as unsigned 32 bits), then, when it seeks (a
  `twoPhase` weapon whose `state` (bits 4 and 5 of `flags`) is above 0, or any other weapon with `guidance`: a
  `twoPhase` weapon with `guidance` and `state` 0 does not seek), has its aim point taken (below) and is turned toward
  it (below), a turn of 0 detonating it with no unit, and then, seeking or not and whatever the turn gave, has its
  direction set from its heading and pitch with its speed (**the direction from angles**: `direction.y` is
  `sine(pitch, speed)`, and with *h* = `cosine(pitch, speed)`, `direction.x` is `−sine(heading, h)` and `direction.z`
  is `−cosine(heading, h)`, each angle the field's low 16 bits). When `time` is not above the tick: a
  `burnBlow` weapon detonates; otherwise it loses gravity from `direction.y` and, for a `twoPhase` weapon whose
  `state` is 0, its `time` becomes the tick plus `flightTime`, its `state` becomes 1, and a weapon
  without `tracks` loses its `interceptedProjectile` and its target unit. In every case above, then, its
  position gains its direction and the collision rule runs.
- **A `lineOfSight` weapon**: when `time` is above the tick, its position gains its direction; a
  `beamWeapon` then, when its first bit is set, moves its `start` with the direction, and otherwise sets that
  bit when the tick is above `spawnTick + duration`; then the collision rule runs. Otherwise it is untracked.
- **A `ballistic` weapon**: with a `lifetime` other than 0, while `time` is above the tick its position
  gains its direction and then `Game.wind`, its `direction.y` loses gravity, and the collision rule
  runs; at or below the tick a `burnBlow` weapon detonates, else `SIM_EVENT_WHITE_SMOKE` is recorded
  with its position and list 9 and it is untracked. With no lifetime, it moves as the first case and the
  collision rule runs.
- A `dropped` weapon moves like a ballistic one with no lifetime.
- A `meteor` weapon's position gains its direction (`Game.wind` and gravity do not act on it), its `angles.bank` gains
  the high 16 bits of `direction.x` read as signed and shifted left 8, its `angles.pitch` the same of
  `direction.z`, and the collision rule runs; the step leaves its direction as it was.
- An entry that is not dead after its step: a `smokeTrail` weapon whose `time` is above the tick and
  whose `nextSmokeTick` is below the tick records `SIM_EVENT_WHITE_SMOKE` at its position with list 9
  and raises `nextSmokeTick` by `smokeRate`; and when its whole *y* on entry was above sea level and
  its whole *y* is now at or below it, the cell at its position is read and, when it exists, its `high`
  is below sea level and `noSeaLevelTrigger` is clear, an explosion effect is added at its position with
  the weapon's `splash`, index 0 and a last argument of 1.

At the end the table is compacted. A projectile that explodes or ends during the pass keeps its place until
then, and is stepped like any other when the pass reaches it.

**A projectile's aim point**: with `cruise` set, the whole part of the length3 of
(*p*.position − *p*.target), read as signed, above 0x400 sets `p.start` to `p.target` with its whole *y*
0x2bc (the 16 fraction bits of `target.y` are kept) and returns `p.start`; otherwise a
`cruise` weapon sets `p.start` to `p.target` with its *y* `max(map.GetGroundHeight(target),
Game.seaLevel) << 16` and returns it. Without `cruise`: a non-null `interceptedProjectile`'s position is
returned; else the target unit's position when the target unit is alive (its `alive` bit set); else
`p.target`.

**Turning toward a point**: with `dx`, `dy` and `dz` = *p*.position − the point, the target heading is
`heading(dx, dz)`, and the target pitch is `elevation(dx, dy, dz)`. The projectile's heading difference, the
target heading minus its heading (16 bits, signed; the magnitude is the 16-bit signed absolute value, which
stays −32768 for a difference of exactly 0x8000, so that difference never fails and always sets the heading to
the target): when its magnitude is above 27000 and the weapon has
`burnBlow`, the turn fails (0); when it is below `turnRate` the heading becomes the target heading, else it
moves by `turnRate` toward it (down when the difference is negative, up otherwise). The pitch is treated the
same way with the target pitch, after the heading is written (a failure on the pitch leaves the heading
turned). The result is 1.

**Allocating a projectile**: when the count is below 300, the entry at the count is taken and the
count rises by one, its `dead` bit is cleared and its target unit is nulled; with the count at 300
there is no entry.

**A created projectile** (the rule every creation uses), given a weapon, a position, an optional aim
point, a spawn tick and an optional unit: `type`, `position` and `start` from the arguments; `target`
from the aim point when given; `spawnTick` the argument; `flags` keeps all bits but 0, which is cleared;
`active` 0; `nextSmokeTick` the current tick; `interceptedProjectile` null; `targetUnit` null; `flags`
bits 4 and 5 cleared. With a unit: `owner` the unit's `playerIndex`, `attacker` the unit; when the unit
has the `immobile` bit set and `Game.value_142f3` is the unit, `Game.tracked` becomes the projectile;
`piece` becomes the weapon piece the unit's slot for *type* queries (the first slot whose weapon is
*type*, index 3 when none); and BUSY is published with the unit and the tick plus 600. Without a unit:
`owner` 10 and `attacker` null. Then `SIM_EVENT_SOUND_AT` is recorded with the weapon's `sound` and the
position.

**A burst's next projectile** is an allocated entry filled by the copy.

### `UpdateExplosions()`

**The exploded pieces**: for each of the 100 slots in order, a slot whose block is not null is updated
(below) and becomes null when the update returns 0.

**The debris entries**: the entries are visited in order, up to `Game.count_1491b` as it stands at each step,
so an entry that a landing in the same pass adds (at the end of the table) is visited too:

- A debris piece (`obj` not null): its position gains its `size` and then its `vel` per axis; its
  `vel.y` loses `Game.gravity`; its `angle_x`, `angle_y` and `angle_z` gain its `spin` per axis
  (16-bit). *r* = `map.GetCellMeanHeight` of its position. *Above water* means its whole *y* is above
  `Game.seaLevel << 16` (the sea level read as unsigned) or *r* is at least sea level. Then one of three cases:
  - *Landing* (above water, and the high 16 bits of its *y*, signed 16-bit, are at or below *r*): its position
    reverts to the old one and `vel.y` becomes `−(vel.y ÷ 2)` (truncating division, then negation); when the
    high 16 bits of the new `vel.y` (signed) are at or below 0 the piece ends: with `flag` set an explosion
    effect is added at its position with `Game.sources[0]` (the word `Game.src3` also names), index 0 and a last
    argument of 0, and its pool piece's
    `state` becomes 0xff and `obj` becomes null; otherwise it stays, bouncing.
  - *In the air* (above water, and the high 16 bits of its *y* above *r*): nothing more happens to it.
  - *In the water* (not above water: the whole *y* is not above `Game.seaLevel << 16` and *r* is below sea
    level): with `flag` set, `mission.GetMissionParams` is called and, when its `noSeaLevelTrigger` is clear, an
    explosion effect is added at its position with `Game.src2` when `lavaWorld` is set and `Game.src1`
    otherwise, index −1 and a last argument of 1 (with `flag` clear no call is made); in every case the piece
    ends as above (`state` 0xff, `obj` null).
- `ref1.src` and then `ref2.src`, each when not null, are stepped with `services.StepGafSequence`. The service
  writes the cursor (frame index, ticks left and, for an animation that ends and does not loop, `src` 0: the
  recording's `o` lines of the call); the module writes none of it, and reads `src` after the steps for the
  removal below.

Then every entry whose `obj` is null and whose `ref1.src` and `ref2.src` are both null is removed: the other
entries keep their order and move down to close the gaps, and the count drops by the number removed. Each
removal leaves the last place as it was, so afterwards every place from the new count up to the one before the old
last holds a copy of the entry that was last before the removals (the old last place is not written again); the
recording's `Debris#N.*` lines past the new count are those copies (`combat-deaths`, tick 886: the count drops from
20 to 18 and `Debris#18` is written).

**An exploded piece's update**: its `ticks` drops by one and, when it was 0 before the drop, the
update ends and returns 0 (the slot's `ticks` is then −1).
When the record's *y* is at or below `Game.seaLevel << 16`: `mission.GetMissionParams` is called, whatever bit 4
holds; with the exploded piece's bit 4 set and `noSeaLevelTrigger` clear, an explosion effect is added at the
record's position with `Game.src2` when `lavaWorld` is set else `Game.src1`, index −1 and a last argument of 1;
the update returns 0. Otherwise *limit* =
`map.GetCellMeanHeight(record position) << 16`; when `vel_y + record.y` is at or below *limit*, `vel_y`
becomes `−(vel_y >> 1)` (arithmetic), `vel_x` and `vel_z` become their halves shifted arithmetically,
and when the new `vel_y` is below 0x20000: with the exploded piece's bit 4 set, an explosion effect is
added at the record's position with `Game.sources[0]`, index 0 and a last argument of 0; the update returns 0. Otherwise the
record's position gains the three velocities, its angles `angle_10`, `angle_12` and `angle_14` (the recording's names)
gain `angVelX`, `angVelY` and `angVelZ` (16-bit), and
with the exploded piece's bit 3 set `vel_y` loses gravity; the update returns 1.

### `UpdateUnitWeapons(u)`

For each slot *w* from 0 to 2, in order:

1. A slot without a weapon (bit 1 of its flags clear) is skipped.
2. `reloadTimer` drops by one when it is above 0.
3. `targeting.GetWeaponTargetPos(u, &pos, w)` gives the position to aim at; when it returns 0 the slot's
   bit 0 is cleared and the slot is done.
4. A slot whose weapon names no handler is done.
5. **A turret weapon** with its bit 0 clear: the aim angles are computed from `scripts.GetAimFromPosition(u,
   &aim, w)` (made for both kinds that aim) and the differences *aim* − *pos* — for a `ballistic` weapon the
   heading is `heading` of the differences minus `u.heading` and the pitch the launch angle rule of the raw
   differences, and a pitch of 0x8000 means no aim at all (no script is started, the slot's `firePitch`,
   `fireHeading`, aim callback and bit 0 are left as they were, and the slot goes on to step 7); for a
   `lineOfSight` weapon the heading is `heading` of the differences minus `u.heading`, and the pitch is
   `elevation` of the differences; any other turret weapon has no aim (and no import call is made). With aim
   angles, the slot's `firePitch` and `fireHeading` become them (as signed 16-bit), the aim callback's done word
   becomes 0, START_SCRIPT AIM_PRIMARY + *w* is published with the callback's offset, update 0 and two
   arguments (the heading and the pitch, each as an unsigned 16-bit value although the slot's fields are signed: a
   heading of −12062 goes as 53474, `mission-radius` tick 1641),
   `network.SendScriptCallByName` is called with the unit, the aim script's name (`"AimPrimary"`,
   `"AimSecondary"`, `"AimTertiary"`), the count 2, the heading and the pitch (unsigned 16-bit as well) and
   two zeros, and the slot's bit 0 is set.
6. **Any other weapon** with `vLaunch` set, with a non-zero stockpile when it has `stockpile`, and its
   bit 0 clear: the aim callback's done word becomes 0, START_SCRIPT AIM_PRIMARY + *w* is published
   with the callback's offset, update 0 and two zero arguments, and `network.SendScriptCallByName` is
   called with the same script's name, the count 2 and four zeros; the slot's bit 0 is set.
7. A `reloadTimer` still above 0 ends this slot.
8. `WeaponCanReachPos(u, &u.pos, &pos, w)` (below): when it returns 0, OUT_OF_REACH is published on the
   unit and the slot ends. When it returns 1: the shot is affordable — for a `stockpile` weapon, a
   non-zero stockpile; otherwise the owner's `energy` at least `energyPerShot` and its `metal` at least
   `metalPerShot`, compared in single precision. An unaffordable shot ends the slot.
9. `targeting.GetWeaponTargetUnit(u, w)` gives the target unit, and the handler that the weapon's `fire` word
   names is called with the unit, the slot, the target and *pos* (below); a result of 0 ends the slot.
10. A `stockpile` weapon's stockpile drops by one and `SIM_EVENT_BUILD_MENU_UPDATE` is recorded for the
    unit; any other weapon's `reloadTimer` becomes `(120 − healthShare) × (reloadPercent × reloadTime ÷
    100) ÷ 100`, truncated to 16 bits, where *healthShare* = `u.health × 20 ÷ maxHealth` (unsigned
    division), *reloadPercent* = `100 − veteranPart × 6` and *veteranPart* = `killCount ÷ 5` capped at
    5.
11. COMMAND_SHOT_FIRED when the weapon has `commandFire`, else SHOT_FIRED, is published on the unit; a
    weapon without `stockpile` then calls `economy.Spend` (its result ignored) with the address of an
    `EconomySpend` (`kit:interfaces/economy.h`) in the module's memory: `kind` `ECONOMY_SPEND` (3), `player` the unit's
    `playerIndex`, `unit` the unit's block offset, `resources` 3 (`ECON_ENERGY` and `ECON_METAL`, both bits
    whatever the costs are), `energy` `energyPerShot` and `metal` `metalPerShot` (both single).

**The four handlers.** Each returns 1 when a projectile was created. A turret weapon's handler:

- Only when the slot's bit 0 is set and the aim callback's done word is not 0; otherwise 0.
- With the slot's weapon `ballistic`: `scripts.GetAimFromPosition` gives the aim point; the differences
  *aim* − *pos* give the heading (`heading(dx, dz) − u.heading`, 16 bits) and the pitch (the launch angle
  rule of (dx, dy, dz, speed, pitch)); a pitch of 0x8000 means no aim. With `lineOfSight`:
  `scripts.GetAimFromPosition` gives the aim point as well, and the heading is `heading` of the differences
  minus `u.heading` (16 bits) and the pitch is `elevation` of the differences; any other weapon has no aim
  (and no import call is made).
- With no aim: the slot's bit 0 is cleared, OUT_OF_REACH is published and the handler returns 0. When
  the aim tolerance test (below) fails: the slot's bit 0 is cleared and it returns 0.
- The muzzle is the unit's weapon piece position. The slot's `fireHeading` gains `u.heading` (16-bit).
  The spread is `accuracy − ((u.health << 11) ÷ maxHealth) + 0x800`, cut to 16 bits as signed, with
  the division unsigned; when `killCount ÷ 12` is above 1 the spread becomes the unsigned 16-bit
  spread divided by that (truncating). A non-zero spread adds, to `fireHeading` and then to
  `firePitch`, `draw − (range >> 1)` cut to 16 bits as signed, with `range` the spread read as
  unsigned 16-bit and `draw` = `services.RandomInt(range)`, made in that order.
- The weapon's kind selects the projectile: `lineOfSight` or `selfProp` a line-of-sight projectile,
  `ballistic` a ballistic one (below), anything else none; with none the handler returns 0.
- The aim callback's done word becomes 0, the slot's bit 0 is cleared, `network.SendWeaponFire` is
  called with the unit, the slot, the target, the muzzle and *pos* in a network game, and the handler
  returns 1.

A `vLaunch` weapon's handler: with the aim callback's done word 0 it returns 0. The muzzle is the
weapon piece position; the slot's `fireHeading` becomes `heading(muzzle.x − pos.x, muzzle.z −
pos.z)` and its `firePitch` the `elevation` of the differences muzzle − *pos*.
An `interceptor` weapon asks `FindTargetableProjectile(u, w)` (below) and returns 0 when there is none;
any other weapon names none. A vertical-launch projectile is created (below); when one was, in a network
game `network.SendWeaponFire` is called with the unit, the slot, the target, the muzzle and *pos*, the
done word becomes 0, the slot's bit 0 is cleared and the handler returns 1; else 0.

A `lineOfSight` or `selfProp` weapon's handler: the muzzle is the weapon piece position; the slot's
heading and pitch are set from the differences as the vertical-launch handler sets them, with *pos*.
When the aim tolerance test (below) holds for the unit's heading and pitch and a line-of-sight
projectile was created,
in a network game `network.SendWeaponFire` is called with the unit, the slot, the target, `u.pos` and
*pos*, and the handler returns 1; else 0.

A `dropped` weapon's handler: the muzzle is the weapon piece position, a projectile is created with the
slot's weapon, the muzzle, no aim point, the tick and the unit; its heading is `u.heading`, its speed 0,
`direction.y` 0 and `direction.x`/`z` are minus `sine` and `cosine` of the heading with the word at byte
32 of the unit's motion (the motion's `speed`, which this handler reads as a range); in a network game
`network.SendWeaponFire` is called with the unit, the slot, the target, the muzzle and *pos*; the handler
returns 1. With no free projectile slot it returns 0.

**The aim tolerance test** (*u*, *slot*, *heading*, *pitch*): the tolerance is the weapon's `tolerance`
(unsigned 16-bit). When it is 0 the heading tolerance and the pitch tolerance are both 2000 when the unit's
`flags` has 0x0c set, else both 150. Otherwise the heading tolerance is the tolerance and the pitch
tolerance is the weapon's `pitchTolerance` when that is not 0, else the tolerance. The result is 1 when
the absolute value of `slot.fireHeading − heading` is at most the heading tolerance and the absolute value of
`slot.firePitch − pitch` is at most the pitch tolerance, each difference first cut to a signed 16-bit value and the
absolute value an ordinary one: a difference of −32768 has the absolute value 32768, which only a tolerance of 32768 or
more admits (the turn of a projectile treats the same difference otherwise: it stays −32768).

**The launch angle rule** (*dx*, *height*, *dz*, *speed*, *angle*), the differences and the height the
raw signed 32-bit values, *angle* the weapon's single-precision `pitch`: with *gravity* = `Game.gravity`,
*horizontal* = `distance(dx, dz)` (a double), *square* = *horizontal*², *gravityHeight* = *gravity* ×
*height*, *heightSquare* = *height*², *speedSquare* = *speed*², *sumSquare* = *heightSquare* + *square* and
*gravitySquare* = the 32-bit int product *gravity* × *gravity* (wrapping), converted to double where it is
multiplied; *gravityHeight*, *heightSquare* and *speedSquare* are products of doubles:

- *discriminant* = `((((speedSquare + 2·gravityHeight) × speedSquare) + heightSquare × gravitySquare) ×
  (square × square)) − (((square × square) × gravitySquare) × sumSquare)`, each operation a double rounded to
  nearest and none fused; a negative value gives 0x8000 (a NaN does not: it goes on).
- *discriminant* becomes its square root; *square* becomes (*speedSquare* + *gravityHeight*)·*square*;
  *highShare* = (*discriminant* + *square*) ÷ (2·*sumSquare*); *lowShare* = (*square* −
  *discriminant*) ÷ (2·*sumSquare*), the divisions double divisions (a zero divisor gives an infinity or a
  NaN as IEEE says).
- The high solution is `acos(sqrt(highShare) ÷ speed)` (a double division by the double *speed*) when
  *highShare* > 0, else π/2; the low solution is the same from *lowShare*. π is the double nearest
  3.14159265358979; π/2 and π/4 are that double halved and quartered. An `acos` argument outside [−1, 1], and a
  NaN, give a NaN (section 5).
- When *angle* (widened to double) is below the high solution and the high solution is at most π/4, the used
  angle is the high solution; else when the low solution is above *angle* and at most π/4 it is the low
  solution; else the result is 0x8000: every comparison with a NaN is false, so a NaN solution never wins, and
  when neither solution wins (there is no solution in range, or the discriminant is negative) the result is
  0x8000.
- The result is `truncate(used × 32768 ÷ π)` (the double product, then the double division) cut to 16 bits as
  signed.

**The line-of-sight projectile**: a free entry is allocated; the created projectile rule runs with the
slot's weapon, the muzzle, the target position as the aim point, the tick and the unit. Then `dx`, `dy`,
`dz` = muzzle − target: `range` = the truncated `distance(dx, dz)`; the heading is `heading(dx, dz)`
and the pitch is `elevation(dx, dy, dz)`; the speed is `startSpeed`, else `speed`
when `acceleration` is 0, else 0; the direction is set from the heading and pitch with that
speed (the direction from angles, above); `time` is `(the weapon's range << 16) ÷ the weapon's speed field + tick` when that field (not
the selected speed above, which can be 0 while the field is not) is not 0 and
`noAutoRange` is clear, else the tick plus `lifetime`; the target unit becomes the target; `active` the weapon's `burst`;
START_SCRIPT FIRE_PRIMARY + *w* is published with no callback and update 0 (the fire script); the
heading difference `u.weapons[w].fireHeading − u.heading` gives two arguments
`−cosine(diff, 800)` and `−sine(diff, 800)` for START_SCRIPT ROCK_UNIT; and a `startSmoke`
weapon records `SIM_EVENT_WEAPON_SMOKE` at the muzzle with list 9. With no free entry, nothing is
created and the handler returns 0.

**The vertical-launch projectile**: a free entry is allocated (else 0). The created projectile rule runs
with the slot's weapon, the muzzle, the target position as the aim point, the tick and the unit; then
its heading 0, its pitch 0x4000 and its aim callback's done word 0. The speed is selected as the
line-of-sight one's; the direction becomes zero; `time` is `(the weapon's range << 16) ÷ the weapon's speed field +
tick` when that field is not 0 and `noAutoRange` is clear, else the tick plus `lifetime`; the target unit becomes the target;
`interceptedProjectile` becomes the projectile to intercept (or null); `active` the weapon's `burst`;
then the fire script and the recoil script as the line-of-sight one starts them; and a `startSmoke`
weapon records `SIM_EVENT_WEAPON_SMOKE` at the muzzle with list 9.

**The ballistic projectile**: a free entry is allocated (else 0). The created projectile rule runs with
the slot's weapon, the muzzle, no aim point, the tick and the unit. Its heading becomes the slot's
`fireHeading` and its pitch the slot's `firePitch`. The drop is (`muzzleAimFromDeltaZ` read as
unsigned ÷ `speed`) × `Game.gravity`; `direction.y` = `sine(pitch, speed) − drop`;
*horizontalScale* = `cosine(pitch, speed)`; `direction.x` = `−sine(heading, horizontalScale)` and
`direction.z` = `−cosine(heading, horizontalScale)`. A `burnBlow` weapon's `time` is the truncated
`distance(muzzle.x − aim.x, muzzle.z − aim.z) ÷ horizontalScale` plus the tick; any other is the tick
plus `lifetime`. The target unit becomes
the target, `active` the weapon's `burst`, then the fire and recoil scripts and the start smoke as
above.

### The hooks

In a build with the `mods` feature this module raises eight hooks, each after the test of `specs/hooks.md`, section 4.1, and as
section 4.9 there defines them. With the base set, a word of 0 or a subject's bit 0, everything is as the rest of this section
states.

- **`CanTarget` and `CanFire`**, in `UpdateUnitWeapons`, between steps 4 and 5, for a slot whose `reloadTimer` is 0, with
  the weapon's ID as the subject. `CanTarget` is asked only of a released slot, and not when
  the unit's first order (`list`) is an `Attack_Chase` (`kind` 6) whose `ticks` is *w* and whose target is that unit: that order aims slot 1
  without claiming it. When either passes the test, `targeting.GetWeaponTargetUnit(u, w)`
  is called once, before both, one call more than step 9's. Then, in this order:
  - `CanTarget`, when the slot is released and that gave a unit that such an order doesn't aim the slot at, the one candidate, the answer word 1. Refused: the slot's bit 0 is
    cleared, targeting's CLEAR (kind 98) is published with the unit and the slot, and the slot is done, with no `CanFire`;
  - `CanFire`, the answer word 1. Refused: the slot's bit 0 is cleared, `WeaponCanReachPos(u, &u.pos, &pos, w)` is
    asked as in step 8 and OUT_OF_REACH published on the unit when it gives 0, and the slot is done.
- **`CanReachOutOfWater`**, in `WeaponCanReachUnit` with `waterWeapon` set, when either test of the target's height gives 0:
  raised once, the answer word 2. Allowed, neither test counts and the range test decides; refused, the result is 0.
- **`ProjectileLeavesWater`**, in `UpdateProjectiles`, for a `selfProp` `waterWeapon` at or above sea level whose `time` is above the
  tick: the answer word 2. Allowed, the projectile is stepped as "any other weapon" is there; refused, it loses gravity.
- **`VeterancyLevel`**, with the unit's type as the subject, in place of each reading of `killCount`: use 0 for the attacker in
  a weapon's damage, use 1 for the victim in the amount after armour (only when the amount given to the damage rule is below 30000), use 2 for
  *veteranPart* in the reload, and use 3 for `killCount` ÷ 12 in the turret handler's spread. The answer word is the value the
  engine reads there, and the result, held to the use's bounds, takes its place. For use 0, with *amount* the scaled base amount and above
  0, the result is also at most (14999 × 100 ÷ *amount* − 100) ÷ 6, both divisions truncating, or the engine's value when that is higher.
- **`DamageAmount`**, in the damage rule, for a kind other than 10 and an amount given to the rule below 30000, when the
  unit is alive and not dying, after the amount after armour is made, with the unit's type as the subject and that amount as the answer word. A result other than that
  amount, held to 0 to 29999, takes its place, in the application and in the announcement.
- **`UnitDamaged`**, in the damage rule's application, for a kind other than 10, when the unit is alive and not dying, before
  MARK_DAMAGED is published, with the unit's type as the subject. REMOTE_DAMAGE, which is the application alone, raises it too.
- **`WeaponFired`**, in `UpdateUnitWeapons`, when a slot's handler has fired, before the stock or the reload is written, with the
  weapon's ID as the subject and the target unit of step 9.

DETONATE's `selfDestruct`, in such a build, also takes 2 to 257: the weapon is then `Game.weapons[selfDestruct − 2]`, which
units' `DeathWeapon` hook answered (`specs/units.md`).

### `FindWeaponByName(name)`

A null or empty name gives null. Otherwise the first of `Game.weapons`' 256 entries, from 0, whose `name`
matches the text without regard to case (the kit's `strcmpi` rule, `kit:runtime/vectors/README.md`, "Rules") is the result: the
address of the definition (the recordings show `weapondef#N`); with none, null. No writes.

### `GetWeaponRange(u, w)`

The `range` of the weapon in slot `w & 0xff` of `u`; no writes. A slot without a weapon is outside the
contract.

### `WeaponCanReachUnit(shooter, target, w)`

The weapon is slot `w & 0xff`'s (a slot without a weapon is outside the contract). With `waterWeapon`
set: 0 when the target's definition has `flags1` bit 19 clear and its whole *y* is above
`Game.seaLevel`; 0 when `flags1` bit 12 is set and `(modelMaxYHigh >> 1) + target.yWhole` is above sea
level; otherwise 1 when the squared distance between the two positions is at most `range²`, else 0,
where the squared distance is the sum of the high 32 bits of the squared *x* and *z* differences.

Without `waterWeapon`: 0 when the shooter's whole *y* plus its `modelMaxYHigh` is at or below sea level,
0 when the target's is, 0 when the weapon is `toAirWeapon` and the target's `flags` bits 0 and 1 are not
2; for a `ballistic` weapon, 0 when the launch angle rule, of the differences (the shooter's position
minus the target's, raw) and the weapon's speed and pitch, gives 0x8000; otherwise 1 when the squared
distance is at most
`range²`, else 0.

### `FindTargetableProjectile(u, w)`

With `w & 0xff`'s slot stockpile 0, null. The radius is the weapon's `coverage << 16`. Every projectile
of the table, from 0, whose owner byte differs from `u.playerIndex`, whose weapon has `targetable` set,
whose target's *x* and *z* are each within the radius of `u.pos` (`(u.pos.x − target.x + radius)` read
as unsigned 32-bit at most `2 × radius`, likewise *z*), and which no other projectile in the table names
as its `interceptedProjectile`, is the result (an address, `Projectile#N`); with none, null.

### `WeaponCanReachPos(u, from, to, w)`

The weapon is slot `w & 0xff`'s. 0 when the squared distance between *from* and *to* (the high 32 bits
of the squared *x* and *z* differences) is above `range²`. With `waterWeapon` set, 1. 0 when *from*'s
whole *y* plus the definition's `modelMaxYHigh` is at or below sea level. For a `ballistic` weapon, 0
when the launch angle rule, of *from* minus *to*, the weapon's speed and its pitch, gives 0x8000.
Otherwise 1.

### The load slots

`AllocWeaponArray`, `LoadWeaponTypes` and `InitExplosions` are load slots (`kit:docs/module-abi.md`, section 18): the
engine calls each once while a match loads, at steps 4, 5 and 27 of `kit:docs/schedule.md`, "The load", and never in a
tick or between ticks. A load slot takes no argument and returns nothing. The three publish nothing, record no sim
event and make no call of another subsystem but `mission.GetMissionParams`, which `LoadWeaponTypes` makes. Between
them they write only the fields this section names. They start from a zero block and read from it only the `table` of a definition that an earlier record of the
same `ID` filled (`Game.soundCount`, `Game.soundFiles` and `Game.soundNames` are presentation's and no load slot
reads them).
Every address they store in a field that holds a pointer to load data is a linear address of the load region
(`kit:docs/module-abi.md`, section 7.1), made with `services.LoadAlloc` and never freed; every other pointer they
store is a block offset.

The load recording `console-features` (`kit:tests/replay/loads.json`) opens with these three calls, and the gate
judges the block writes, the imports in order, the draws of the load stream and the results of each
(`kit:docs/replay-format.md`, "Load slots"). The module reads files through the files service with the imports of
section 2, never any other way, and a file it reads is not a line the gate compares: the gate answers a read of a
name that one of the recording's `load` lines holds from that line's bytes, and a read of any other name (a weapon
file the recording lists no line for) from the game directory (`kit:docs/replay-format.md`, "A module's own load" and
"The imports of a load").

### `AllocWeaponArray()`

Allocates the table of projectiles: one `services.SimAllocTagged` call with the tag `"WEAPON ARRAY"` and the size
32100 (0x7d64: 300 `Projectile` records of 107 bytes), the call's only import. The allocation is zero, as every
allocation of the block is (ABI 9.3). `Game.projectiles` becomes the block offset of the allocation and
`Game.projectileCount` becomes 0. In the recording the call is `i services.SimAllocTagged "WEAPON ARRAY" 32100 =
alloc#1` and `w Game.projectileCount 0`.

### `LoadWeaponTypes()`

Fills `Game.weapons` from the game's weapon files. It sets, for each of the 256 definitions *i* from
0 to 255, `index` to *i* and the first byte of `name` to 0 (the recording has no line for the `index` of
definition 0, which stays 0).

**The weapon files.** The files are the entries that a search of the pattern `Weapons\*.tdf` returns, in the order
the files service returns them (the disk's entries sorted by name, then each archive's in the order it stores them:
`kit:docs/files-gate.md`, "The order of a disk listing"; `files.FindFirst` of the path `Weapons\*.tdf`, state −1 and recursive 1, with a
280-byte find record at its second argument, then `files.FindNext` until it returns −1, then `files.FindClose`;
`kit:docs/module-abi.md`, section 17, "The find record", gives the record, whose name starts at byte 20), leaving out
the entries named `.` and `..`. A directory whose name matches is an entry like any other: reading it gives no file, so
it is skipped. Each entry is read as follows, one after another, in that order:

- its path is built by the module in its own memory, and the module makes no call of `services.BuildDataPath`
  (the replayer has no run of it in a load, `kit:docs/replay-format.md`, "Quiet services"; the entry lists it, so the
  module imports it all the same): `Weapons\`, then the entry's name as the search gave it with the text from its
  last `.` on dropped (when it has a `.`), then `.TDF`, so the entry `WEAPONS.TDF` gives `Weapons\WEAPONS.TDF`, as the
  recording's file line shows, never `.TDF.TDF`. The module reads the directory `Weapons` and no directory of a
  language: 3.1c reads `Weapons-<language>` first for a player who has a preferred language, which no import gives a
  module, so a language directory is outside the contract (section 6, Q16);
- the entry's find record tells where it is stored: its last write time (the word at byte 12 of the record,
  `kit:docs/module-abi.md`, section 17, "The find record") is 0 for an entry of an archive and the file system's time for
  an entry on the disk. A weapon file is read only from an entry of an archive, or from an entry on the disk only
  when the game uses no archive. The game always uses archives (nothing turns that off), so an entry whose write
  time is not 0 is skipped: it has no records. A disk entry whose write time is 0 (read as an archive entry) is
  outside the contract. The test is made on weapon files alone: `allsound.tdf` and the GAFs below are read wherever
  the files service finds them, in an archive or loose;
- the file is read whole into a buffer of the load region: `files.LengthByName(path)` gives its size and one
  `files.ReadAt(path, buffer, 0, size)` reads it from its start. A size of 0 or a read that returns 0 skips the
  file: it has no records. The load keeps no other copy of the file, and its buffer is never freed;
- the buffer is read with the TDF reading (`kit:docs/files-gate.md`, "The TDF reading"; the text is below): each section
  of the file's root, in the file's order, is a weapon record, named by the section's name. The module makes no call of
  `services.SimAlloc` for the reading: the block allocations of this slot are the damage tables and their entry buffers below.

Every record of every file is loaded, in that order, by the rule below. A file whose text the TDF reading refuses
is outside the contract. A loose weapon file beside the game's archives is
therefore not loaded (section 6, Q12).

**The TDF text.** `kit:docs/files-gate.md` gives what the reading yields, and the kit fixes the text's grammar only
through the `tdf`, `fbi` and `tdf_broken` vectors of its `formats` group (`specs/files.md`, "The parsers"). What these files
need of it: comments (`//` up to the end of the line, and `/*` up to the next `*/`) are read as blanks wherever they
stand, inside a key or a value too; a blank is a space, a tab, a carriage return or a line feed. A section is `[`, its
name, `]`, then `{`, its fields and sections, and `}`, with blanks allowed between the parts; its name is the text between
`[` and the next `]` without its leading and trailing blanks, and a section may hold sections to any depth, which keep
the file's order. A field is a key, `=`, a value and `;`: the key is the text up to the first `=` and the value is the
text after it up to the next `;`, each without its leading and trailing blanks (a value may hold `=`, brackets and inner
blanks, and may be empty). A `}` outside any section ends the reading there. A field is kept as the files gate says
(`kit:docs/files-gate.md`: fields sorted by name without regard to case, a name that differs only in case from earlier ones
placed before them), and **a lookup of a name finds the first field kept for it**, which is the one that arrived last in
the file (`Name`, `name`, `Name` keeps three fields, the last one first). Text that does not follow this (a field with
no `=` or no `;`, a section with no `]` or no `{`, a section left open at the end of the file) is a fatal error in the
game and outside the contract.

**The sounds.** The load numbers the sounds of the weapon definitions itself, from a list of sounds that it builds
in its own memory (not in the block: the list is no allocation of the block, and no import line shows it) and drops
when the slot ends. The rule is `kit:docs/schedule.md`, "What the steps promise", "Four inputs have no step of their
own", and is repeated here. The list starts empty and holds at most 255 entries; an entry has a *name* (up to 32
bytes, empty for no name) and a *file* text (up to 32 bytes). It is read first, from `gamedata\allsound.tdf`: the
path is `gamedata\allsound.TDF`, built by the module as a weapon file's is (no call of `services.BuildDataPath`),
read whole as above and with the TDF reading, and a file that is missing or empty leaves the list empty. For each section of that file's root, in the
file's order, that has a field `sound` (the text of the field, up to 255 bytes, empty or not): with *name* the
section's name cut to 32 bytes, the entry is added by the rule *add*:

- *add*(name, text), for a section: when an entry of the list has the name *name* (an entry with no name never
  matches; names are compared without regard to case, on their first 32 bytes), nothing is added. Otherwise, when
  the list holds 255 entries nothing is added, and else an entry with the name and the first 32 bytes of the text
  as its file is appended.
- *find*(text), for a weapon: the number of the first entry whose file equals the first 32 bytes of *text*
  without regard to case; when there is none, with the list holding 255 entries the number is 0 and nothing is
  added, else an entry with no name and the first 32 bytes of *text* as its file is appended and its number is the
  new entry's index.

A definition that no record names stays as the start left it: zero, with its `index` set and its `name` empty.

**A weapon record.** The record's definition is `Game.weapons[id]`, where *id* is the integer reading of its field
`ID` (default −1); an *id* outside 0 to 255 is outside the contract. A second
record with the same *id* writes the same definition again over the first, field by field as below; what this
section does not say it writes stays as the first record left it (the damage table, `fire` and bit 31 of `flags`).
The record makes these writes and calls, and the fields it reads are looked up by name without regard to case,
a lookup finding the field that "The TDF text" says:

| Field written | Key | Reading, default | Value stored |
| --- | --- | --- | --- |
| `name` | the section's name | text | the name, with its NUL (a name of 32 bytes or more is outside the contract) |
| `description` | `name` | text, at most 63 bytes, empty when absent | the text, with its NUL |
| `speed` | `weaponvelocity` | double, 0.0 | `truncate(x × 2184.5333333333333)` |
| `startSpeed` | `startvelocity` | double, 0.0 | `truncate(x × 2184.5333333333333)` |
| `acceleration` | `weaponacceleration` | double, 0.0 | `truncate(x × 72.81777777777778)` |
| `range` | `range` | integer, 32767 | the integer |
| `coverage` | `coverage` | integer, 0 | the integer |
| `reloadTime` | `reloadtime` | double, 0.0 | low 16 bits of `truncate(x × 30.0)` |
| `energyPerShot` | `energypershot` | double, 0.0 | the double rounded to single |
| `metalPerShot` | `metalpershot` | double, 0.0 | the double rounded to single |
| `areaOfEffect` | `areaofeffect` | integer, 0 | low 16 bits |
| `edgeDamage` | `edgeeffectiveness` | double, 0.0 | the double rounded to single |
| `lifetime` | `weapontimer` | double, 0.0 | low 16 bits of `truncate(x × 30.0)` |
| `turnRate` | `turnrate` | double, 0.0 | low 16 bits of `truncate(x × 0.03333333333333333)` |
| `burst` | `burst` | integer, 0 | low 16 bits |
| `burstRate` | `burstrate` | double, 0.0 | low 16 bits of `truncate(x × 30.0)` |
| `spread` | `sprayangle` | integer, 0 | low 16 bits |
| `duration` | `duration` | double, 0.0 | low 16 bits of `truncate(x × 30.0)` |
| `lifeRand` | `randomdecay` | double, 0.0 | low 16 bits of `truncate(x × 30.0)` |
| `smokeRate` | `smokedelay` | double, 0.0 | low 16 bits of `truncate(x × 30.0)` |
| `flightTime` | `flighttime` | double, 0.0 | low 16 bits of `truncate(x × 30.0)` |
| `holdTime` | `holdtime` | double, 0.0 | low 16 bits of `truncate(x × 30.0)` |
| `pitch` | `minbarrelangle` | double, −11.25 | the double product `x × (3.14159265358979 ÷ 180)` rounded to single, the constant being the double quotient |
| `fireStarter` | `firestarter` | integer, 0 | low 8 bits |
| `shotKind` | `rendertype` | integer, 0 | low 8 bits |
| `colour` | `color` | integer, 0 | low 8 bits |
| `colour2` | `color2` | integer, 0 | low 8 bits |
| `accuracy` | `accuracy` | integer, 0 | low 16 bits, signed |
| `tolerance` | `tolerance` | integer, 0 | low 16 bits |
| `pitchTolerance` | `pitchtolerance` | integer, 0 | low 16 bits |
| `shakeMagnitude` | `shakemagnitude` | integer, 0 | the integer |
| `shakeDuration` | `shakeduration` | double, 0.0 | `truncate(x × 30.0)` |

The *integer reading* and the *double reading* are those of the TDF reading (`kit:docs/files-gate.md`, "The TDF reading":
the looked-up value read as a C `atoi` integer and as MSVC 5's `atof` double), a field that is absent giving the
default, and `truncate` is the truncated conversion of section 3 and section 5. A double that is rounded to single is
rounded to nearest, ties to even. Every field of the table is written for every record, with the default when the
field is absent.

The `flags` word takes one bit from each key, every one an integer reading with default 0 of which only the lowest
bit is kept (a field of 2 gives 0, of 3 gives 1): bit 0 `lineofsight`, 1 `ballistic`, 2 `shellweapon`, 3
`beamweapon`, 4 `vlaunch`, 5 `meteor`, 6 `noradar`, 7 `paralyzer`, 8 `dropped`, 9 `startsmoke`, 10 `endsmoke`, 11
`soundtrigger`, 12 `guidance`, 13 `tracks`, 14 `unitsonly`, 15 `groundbounce`, 16 `waterweapon`, 17 `toairweapon`, 18
`smoketrail`, 19 `turret`, 20 `selfprop`, 21 `propeller`, 22 `noexplode`, 23 `burnblow`, 24 `twophase`, 25 `cruise`,
26 `commandfire`, 27 `noautorange`, 28 `stockpile`, 29 `targetable`, 30 `interceptor`. Bit 31 is not written. The
record writes the 31 bits and nothing else of the word, so the recording's word for a weapon with only `dropped`
and `commandfire` is 0x04000100.

**The custom keys** (#196). This paragraph applies only in a build with the `mods` feature and with a mod set
that has a custom-key area (`specs/mods.md`, section 3.4: a mod of the set has `data_keys`). Otherwise, the base set
included, the load keeps no custom key, makes no allocation for one and writes no word of the mod region, whatever the
files hold. A *custom key* of a record is a field of the record's
section (not of a section nested in it, such as `DAMAGE`) whose key, without regard to case, is none of the keys this
section names: `ID`, the keys of the record's table above, the 31 keys of the `flags` word, `explosiongaf`, `explosionart`,
`lavaexplosiongaf`, `lavaexplosionart`, `waterexplosiongaf`, `waterexplosionart`, `soundstart`, `soundhit` and
`soundwater`. The record's custom keys are kept by the rules of `specs/units.md`, "The custom keys": the name in ASCII
lower case, the value as raw text without its leading and trailing blanks, and a name that comes more than once kept
once, with the value of the field a lookup finds (the one that arrived last in the file). They make a custom-key list,
as `specs/units.md` gives it. **A second record with the same `ID` replaces the definition's custom keys whole**: the
definition keeps the later record's list, or none when the later record has no custom key, and none of the first
record's custom keys remains (the first list and its copies stay in the area, unused). A record's custom keys are
among the fields the TDF reading above keeps for it, which are at most 2048: once a record holds 2048 fields every later field of it is dropped, so a custom key past that is lost.

**The weapon custom-key table** is one allocation of 4 + 4 × 256 bytes from the custom-key area (`specs/mods.md`,
section 3.4), made by this slot at its start, before any list, as are its lists and their texts. Each record's list is
allocated when the slot reads the record, then for each of its custom keys, in the order the reading keeps the
record's fields (sorted by name without regard to case), a copy of the name and then of the value; an allocation that
doesn't fit traps (`specs/mods.md`, section 3.4, gives the core's message). The table holds the word 256,
then for each definition *i* from 0 to 255 (the weapon ID, `Game.weapons[i]`) the address of its list, or 0 when it has
none. Its address is the mod region's word `weaponCustomKeys` (`specs/mods.md`, "The mod region"), which this slot
writes and nothing writes after the load. A module, and the Lua runtime (`specs/lua.md`), reads a weapon's custom keys
only through this table, as `specs/units.md`, "Reading them", says, and never writes it. The table, the lists and
their texts are in the custom-key area, which no trace, recording or sync hash covers, and making them calls no
`services.LoadAlloc`, so every address of the load region, and every recording, is the same whether a weapon file holds
custom keys or not. This slot's allocations come before units' in the area (`specs/mods.md`, section 3.4).

**The explosions.** `explosionSeq` is 0 and `splash` is 0, and then:

- When the record has the fields `explosiongaf` and `explosionart` (a field is present when the key is found, whatever
  its text, up to 255 bytes), `explosionSeq` is the address of the sequence named *explosionart* in the GAF named
  *explosiongaf*, loaded as "A loaded GAF" below.
- The record then calls `mission.GetMissionParams` once, with the address of a 124-byte `MissionParams`
  (`kit:interfaces/mission.h`) of the module's memory, whatever the record holds: this call is the only import of a
  record before its damage table, and the recording has one for each of the 198 records, in the order of the
  records. With the `lavaWorld` word (byte 20 of the struct) not 0, the keys `lavaexplosiongaf` and
  `lavaexplosionart` give `splash` as the first rule gives `explosionSeq`; with it 0, the keys
  `waterexplosiongaf` and `waterexplosionart` do. A record without both keys leaves `splash` 0.
- A GAF that is missing, and an art name that the GAF holds no
  sequence of, are outside the contract.

**A loaded GAF.** The module keeps one loaded copy of each GAF it names in this slot, found by the GAF's name
without regard to case; a second record naming the same GAF gets the same copy, so two weapons with the same
art have the same frame table. The copy is made like the file: the path is `anims\`, then the name with the text from its last `.` on dropped (when
it has one), then `.GAF` (no call of `services.BuildDataPath`), the file is read whole into `LoadAlloc` memory
exactly as a weapon file is, and the
words of the file that hold an offset become addresses by adding the address of the first byte of the copy
(the file's layout is `kit:docs/files-gate.md`, "COB, GAF and 3DO"; the kit publishes of the loaded table only the
count, the 8-byte entries from byte 40 and the loop flag at byte 2, `kit:docs/module-abi.md`, section 9.3, rows
`GetGafFrame` and `InitGafSequence`, and says its layout is not otherwise published, section 18.7: this spec's
statement below is the rest), as follows and in no other place:

- the file's count of sequences is the low 16 bits of its second word, read as a signed number; in the word at byte
  12 + 4*k* of the file, for each sequence *k*, the offset of the sequence's record, which becomes its address;
- in each sequence record, for each frame *j* of its count (the 16-bit word at byte 0), the first word of the
  8-byte pair at byte 40 + 8*j*, the offset of a frame record, which becomes its address;
- in each such frame record, the word at byte 16, the offset of its data, which becomes an address; and, when the
  frame's byte at 10 (its subframe count) is not 0, each of the words of that many at the address just made,
  each an offset of a subframe record, which becomes its address, and the word at byte 16 of each subframe record,
  which becomes an address too.

A frame that two sequences or two frames name would have its words made addresses twice; no GAF of the game has one
(`kit:docs/files-gate.md`, "Malformed COB, GAF and 3DO files"). The *frame table* a field holds is the address, in the
copy, of the record of the first sequence whose name (the NUL-ended text at byte 8 of its record) equals the wanted
art name without regard to case, taken in the order of the file's sequences. The module then sets the byte at
offset 2 of that record (the loop flag) to 0 in the copy.

**The sound numbers.** `sound` is 65535 when the record has no field `soundstart`, and else *find*(its text);
`soundHit` is 65535 without `soundhit`, else *find*(its text); and `soundWater` is 65535 without `soundwater`, else
*find*(its text); in that order, each text up to 255 bytes. A field that is present with no text still gives an
entry with the empty text.

**The damage.** The record's sub-section `DAMAGE` is the first sub-section of the record whose name equals `DAMAGE`
without regard to case. Without one, `damage` is 0 and the weapon's table is left as it was. With one:

- `damage` is the low 16 bits of the integer reading of its field `default` (default 0).
- Each other field of the sub-section, taken in the order the TDF reading keeps them (sorted by name without regard
  to case, equal names in the order the reading gives), whose name is not `default` (without regard to case), is a
  damage entry: its *key* is the field's name, as the reading keeps it, and its *value* the integer reading of a
  lookup of that name, default 0.
- A weapon's table is a `DamageTable`: it is made when the weapon's first entry is met and the weapon has none,
  by one `services.SimAlloc` of 17 bytes (the `less` byte, then the vector of 16 bytes, whose words `firstWord`, `lastWord` and `endWord` are at its bytes 4, 8 and 12 as `kit:layout.json` gives); the table is a block
  offset in `WeaponDef.table`. Its entries are in a vector (`BlockVector`) of `DamageTableEntry` records of 8
  bytes, `name` then `value`, kept in order of name without regard to case. A key is placed before the first entry
  whose name is not below it without regard to case; when that entry's name equals the key byte for byte its
  value is replaced, and otherwise (including a name that differs only in case) a new entry with the key and the
  value is inserted there, the later entries moving up by one.
- A new entry that the vector has no room for (it holds as many entries as its buffer does, or has no buffer yet)
  makes a new buffer first, of 1 entry when the vector had no buffer and of twice its entries otherwise: one
  `services.SimAlloc` of 8, 16, 32, 64 and so on bytes. The entries are copied across, with the new one at its
  place, and then, when the vector had a buffer, `services.SimFree` of the old buffer is called; a vector that had
  none makes no call of `SimFree`. A vector with room makes no call. So a table of *k* entries makes the calls
  `SimAlloc 17`, then for each growth `SimAlloc` of the new size and (after the first) `SimFree` of the old buffer,
  and the recording's order is that of the entries' arrival.
- After each growth the three words describe the new buffer (the old buffer's offset is freed). A vector with a
  buffer holds `firstWord` the buffer's offset, `lastWord` that offset plus 8 times its entries
  and `endWord` that offset plus 8 times its capacity, which is 1, 2, 4, 8 and so on (the recording's
  `DamageTable#N.entries [count/capacity]`, for example `[6/8]`); `less` and the padding byte stay 0.
- When every key has been entered, each entry's `name` holds the address of a NUL-ended copy of its text in the
  load region (made with `services.LoadAlloc`): a linear address, never a block offset (`kit:docs/module-abi.md`,
  section 7.1). The entries that a second record of the same `ID` finds in the table keep their place.

The recording writes the entries as `DamageTable#N.entries[i].name` (the text) and `.value`, and the table itself
as `WeaponLoad#N.table`; it judges the record's `damage` as `WeaponHit#N.damage`, its `fireStarter` as
`WeaponHit#N.fireStarter` and its name as `WeaponName#N.name` (the text, starting at the empty string); a weapon with a `DAMAGE` section that holds only `default` has no table.

**The fire handler.** When `turret` is set the weapon's handler is `weaponFire` entry 0;
otherwise when `vlaunch` is set, entry 1; otherwise, when `lineofsight` or `selfprop` is
set, entry 2; otherwise, when `dropped` is set, entry 3. The
record sets `fire` to a word that names that entry, and a record with none of the four flags leaves `fire` as
it was. The recording writes it as `WeaponFire#N.fire weaponFire[k]`. The word a module writes in a field of kind `code` is the index of
the entry in the code table plus 1, and 0 for none (section 8), so it is *k* + 1, and 0 for a weapon with no handler.

**Not done.** `model` and `modelName` of a definition are not written, and the load reads no `.3do` file and
makes no frame of a model: the models of weapons are presentation's (`kit:docs/view.md`, "Loaded data": presentation
reads the weapon definitions' models through the files service). The sound files are presentation's too: the load
loads none of them.

### `InitExplosions()`

Sets up what the explosions and the exploded pieces use. It makes one import, `services.SimAllocTagged`, and
draws 391,606 values from the load stream (`services.GameRand` with the stream argument 1,
`RAND_STREAM_LOAD`), in the order below; the recording has no line for a draw, and its `w rng.load` is the stream's
state after all of them (`kit:docs/replay-format.md`, "Load slots").

- `Game.count_1491b` becomes 0 and `Game.shade` becomes 100.
- **The three explosion lists.** For *k* of 0, 1 and 2, in that order, the list is built from a count *c*, a first
  size *a* and a last size *b* of (12, 64, 8), (15, 128, 16) and (15, 200, 32), with the step
  *t* = (*b* − *a*) ÷ *c* truncated toward zero (−4, −7 and −11). The list has *c* frames, frame *i* of size
  *s* = *a* + *i* × *t* (64 down to 20, 128 down to 30, 200 down to 46). The list is a frame table of the load
  region (the entries as `kit:docs/module-abi.md`, section 9.3, `GetGafFrame` says) of 40 + 8*c* bytes: the 16-bit count *c* at byte 0, the loop flag, byte 2, 0, bytes 3 to
  39 zero, and from byte 40, for each frame, the frame's address as a 32-bit word and then a 16-bit duration 2 and a
  16-bit 0. `Game.lists[k]` (the `GafLists#k.ptr` of the recording) is the address of the table, which the
  frames are written into as they are made, one after another, frame 0 first. A frame is a record of 24 bytes
  followed by *s* × *s* picture bytes, all in the load region: width and height *s* (16 bits each), the x and the
  y offsets (16 bits each) both `truncate(h)` where *h* is (*s* ÷ 2, integer division) as a double, the transparent
  index, byte 8, 0xff, the bytes 9, 10 and 11 0, the word at 12 zero, the address of the first picture byte (the
  frame's address plus 24) at byte 16 and 0 at byte 20.
- **A frame's picture.** For each row *y* of the frame from 0 to *s* − 1 and in it each column *x* from 0 to
  *s* − 1, row after row, the picture byte at *y* × *s* + *x* is made from one draw *v* of the load stream (0 to
  32767) by the rule below, with all the arithmetic in doubles: *r* is (*v* × 10) ÷ 32768 in 64-bit integer
  arithmetic (truncated toward zero, 0 to 9), *dy* = *h* − *y*, *dx* = *h* − *x*, *e* = `(dy × dy) × 1.33`,
  *d* = *r* + √(*dx* × *dx* + *e*) (the square root correctly rounded), and *q* the low 8 bits of
  `truncate((d ÷ h) × 32.0)`; with *c* the low 8 bits of 32 − *q*: the byte is 0xff when *c* is at least 0x22, 0x6e
  when it is 0x20 or 0x21, and *c* + 0x4f otherwise. The draw of a pixel comes before the pixel's arithmetic, and
  a frame's draws all come before the next frame's.
- **The debris pool.** For each of the 300 pieces *i* of `Game.slots`, in order: `state` is −1, `vertexCount` 8,
  `faceCount` 6, `firstFace` −1, `name` the address of a NUL-ended copy of the text `explodepiece` in the load
  region (one copy for all of the pieces), `active` 0, `verts` the block offset of `Game.vertices[i]` and `faces`
  the block offset of `Game.frames[i][0]`. For each face *j* of 0 to 5 of each piece: `flags` gets bit 0 set (and
  keeps its other bits), `color` is 200, `nverts` 4 and `vindex` the address of the face shape *j*, a table of
  six shapes of four 16-bit vertex numbers kept in the load region, shared by all the faces: (0, 1, 2, 3),
  (2, 1, 6, 5), (0, 3, 4, 7), (1, 0, 7, 6), (3, 2, 5, 4) and (4, 5, 6, 7).
  The 300 pieces' `state`, `vertexCount`, `firstFace` and `active`, and the 1800 faces' `color` and `flags`, are the
  lines the recording has.
- **The debris cache.** `services.SimAllocTagged` with the tag `"CMemoryCache CCH"` and the size 100000 gives the
  arena. `SimGlobals.g_debrisMemCache` becomes `cap` 100000, `base` and `cur` the block offset of the arena, and the
  arena's first chunk header (section 3, "The debris cache") is written: `owner` 0 and `size` 100000. The 100
  slots of `SimGlobals.g_explodedPieces` are zero. The recording shows it as `d cache 100000 0` and `d block 0
  100000 null` after the call.
- The lens frame (`Game.explosionLensFrame`) is not built and stays 0: it is presentation's picture, which
  nothing of the simulation reads (section 6, Q13).

### The engine slots

- **`FreeWeaponArray`** frees the table of projectiles and nulls the reference; **`FreeWeaponTypes`** frees
  the models and damage tables; **`FreeExplosions`** frees the lens frame, the lists and the debris cache.
  They run when a match ends, and the module has none of them.
- **`LoadState(u, w, state)`** and **`SaveState(u, w, state)`** copy the eight slot fields of a
  `WeaponsSlotState` between the slot and the record, a slot outside 0 to 2 changing nothing, with
  `typeByte` the weapon's `index` at byte 0x10a of the definition and `flags` the five low bits of the
  slot's flags.
- **`WriteState(writer)`** writes record 48: the four counts (projectiles, explosions, debris, pieces),
  each exploded piece and its record, each used debris entry and each pool piece it uses (its vertices
  and six faces), each unit slot whose `unitDefIndex` is not 0 (its six slot words) and each projectile
  whose `dead` bit is clear (its fields), in the order
  `kit:docs/trace-format.md`, section 8.31, gives. A projectile whose `dead` bit is set is left out.

## 5. Exactness

- **Random draws:** every draw of a tick is `services.RandomInt`, on the `rng.seed` generator of ABI section 9.3,
  in the order section 4 gives; the load's draws are the 391,606 of `InitExplosions`, each
  `services.GameRand` of the load stream (argument 1), and are the only draws of the load. The explode opcode draws six; a shattered piece's debris entry draws
  three, then three, then two; a spread shot's are one for the heading and one for the pitch when the
  spread is not 0; a `lifeRand` and a `spread` draw are made for a burst projectile's copy only when the
  copy was allocated and the weapon has them. Every draw the sections above name is a call of `services.RandomInt`
  whatever its bound: a bound below 2 (a `spread` or a `lifeRand` of 1) still makes the call, which gives 0 and
  leaves the generator alone, and the module never skips it. Every value is a signed 32-bit int.
- **The load's readings:** the integer and double readings of a weapon file's fields are those of the files
  gate (`kit:docs/files-gate.md`, "The TDF reading"): `atoi` and MSVC 5's `atof`. Every product the load makes is a
  double operation rounded to nearest double before `truncate` or the rounding to single; none is fused with
  another. `x × 30.0` and the other scale factors are the doubles written in section 4, and a value whose
  `truncate` has a magnitude of 2^63 or more gives 0 (section 3). An integer stored in a narrower field keeps its
  low bits.
- **The picture of an explosion frame:** the arithmetic of section 4, `InitExplosions`, in doubles with correctly
  rounded square roots; the byte of a pixel depends only on its draw and its place, and the draws are consumed
  one for each pixel, row by row, frame by frame, list by list.
- **`truncate` and the square root:** the kit's `kit:runtime/ftol.c` and `kit:runtime/sqrt.c` with
  `kit:runtime/vectors/README.md`, "Rules": a double truncated toward zero to a 64-bit integer's low 32 bits, 0 for a
  NaN, an infinity or a magnitude of 2^63 or more; a correctly rounded square root.
- **`length3`:** `x`, `y` and `z` are converted to double, `x × x`, then `y × y`, then their sum, then
  `z × z`, then the second sum are each a double operation rounded to nearest double, and the result
  is `truncate(sqrt(sum))` with the correctly rounded square root. It is not `distance(distance(x, z), y)`: the
  two differ in a few of every thousand gaps, by one in the whole part.
  Every three-component length the sections above name uses `length3`: the unit's box in the area damage,
  the feature's distance (both of its forms) and the cruise projectile's length. Every two-component length
  (`distance` of the *x* and *z* differences) keeps the kit's `hypot` rule.
- **`sine`, `cosine`, `heading` and `distance`:** the kit's `kit:runtime/vectors/README.md`, "Rules", "Scaled sine
  and cosine", "Angle of a vector" and "hypot". Their arguments are 32-bit ints; the angle's low 16
  bits are used by the sine and cosine, and `heading`'s result is a 32-bit int of which the callers
  keep the low 16 bits.
- **Integer arithmetic:** every 32-bit sum, difference, product and shift wraps at 32 bits unless the
  rule says 64. A division truncates toward zero, and a right shift is arithmetic. The 16-bit fields
  (`health`, `killCount`, the slot's `reloadTimer`, `fireHeading`, `firePitch`, `stockpile`, `flags`,
  the projectile's `active`, `piece`, `propellerSpin`, `compactIndex` and `flags`) wrap at 16, an
  unsigned 16-bit field zero-extends and a signed one sign-extends. `damage`, `areaOfEffect`,
  `reloadTime`, `lifetime`, `turnRate`, `burst`, `burstRate`, `spread`, `duration`, `lifeRand`,
  `smokeRate`, `flightTime`, `holdTime`, `sound`, `soundHit`, `soundWater`, `tolerance` and
  `pitchTolerance` are unsigned 16-bit; `accuracy` is signed 16-bit.
- **The unsigned divisions:** `u.health × 20 ÷ maxHealth`, `u.health × 100 ÷ maxHealth`,
  `u.health << 11 ÷ maxHealth`, `(muzzleAimFromDeltaZ ÷ speed)` and `(range << 16) ÷ speed` are
  divisions of unsigned 32-bit values (the 32-bit dividend read as unsigned, so a negative one is a large
  number); the result is an int. A division by 0 is outside the contract.
- **Floating point:** a single-precision value is an IEEE 754 single, each operation rounded to nearest
  single, and a double is an IEEE 754 double. In "A weapon's damage" `damage × scale` is the exact
  product of the int and the single, which is truncated without being rounded first (see that section). In the area damage's scale, `edgeDamage` is a
  single, the division is done in double, `t` is a double, `(1 − edge)` is a double, and the result is
  rounded to single when stored. The debris normal's cross product takes its six products in double and
  each difference is rounded to single; the normalisation's squares, sum and root are double and the
  three results are each a double division, the single component widened to double over the double
  root, the quotient rounded to single (the root is not rounded to single first). The debris normal's `truncate(n × 65535)` multiplies each
  component, widened exactly to double, by 65535 as a double, and truncates the double; a product
  that is just below a whole number in double stays below it, so it truncates to the number below.
  The 16-bit to single conversion multiplies by the double
  1.5259021893143654e-05 and rounds to single. A comparison of `Player.energy` or `metal` against a
  weapon's cost is a single comparison.
- **The launch angle rule's doubles:** every operation is a double, `sqrt` is correctly rounded, `acos` is the
  kit's rule (`kit:runtime/vectors/README.md`, "Rules", "acos", and `kit:runtime/dd.c`, the arctangent it
  rounds), which is not the correctly rounded arccosine: the kit's `acos` vectors leave out the 7 cases where
  the recorded result differs from the rule, and the rule is what a module follows; an argument outside
  [−1, 1] gives a NaN and a NaN argument is returned. π is the
  double nearest 3.14159265358979, and the final result is the truncating conversion (`truncate`) of
  `used × 32768 ÷ π`, truncated to 16 bits as signed.
- **The squared distances:** each difference is taken in 32 bits (wrapping), the product in signed 64
  bits, and the high 32 bits (`>> 32`) are added with 32-bit wrapping; a sum that overflows goes
  negative, which the comparisons then see.
- **`WeaponCanReachUnit`'s range test:** `range × range` is a 32-bit signed product (wrapping) compared
  with the squared distance at or below.

## 6. Quirks

- **Q1:** an explosion effect's entry keeps its `size`, `vel`, `spin`, angles and `flag` from its
  previous use; only `pos`, `obj` and the two animation cursors are written. The dump compares them.
- **Q2:** at 300 debris entries an explosion effect does nothing at all, including the smoke it would
  record and any write.
- **Q3:** a shattered piece's `size` is left unwritten when its unit has no motion.
- **Q4:** when the debris pool has no free piece, a shattered piece has already taken its debris entry
  and set its position, and ends without writing `ref1.src` or `ref2.src`; the entry keeps whatever
  those cursors held from the previous use of that entry, and that decides when the entry is removed.
- **Q5:** the fire heading of a turret is relative to the unit's heading until its handler adds the
  heading; the aim angles the script is given are relative too.
- **Q6:** a spread shot's two draws use the spread truncated to unsigned 16-bit after the accuracy and
  health terms, and the health term divides by `maxHealth` as unsigned; a spread that wraps negative is
  a large unsigned range (no recorded spread wraps negative).
- **Q7:** the area damage's per-unit distance is truncated to a signed 16-bit whole part, so a distance
  of 32768 or more reads as a negative number and is always below the radius.
- **Q8:** a created projectile keeps the entry's `range`, `cellX`, `cellZ`, `radius`, `propellerSpin`
  and `compactIndex`, and its `target` when the creation names no aim point; only the line-of-sight
  creation writes `range`, and the dump compares the rest as the entry held them.
- **Q9:** a unit's projectile removal does not examine the entry that moves down into the place of a removed one,
  so of two adjacent entries that both qualify, the second stays.

- **Q10:** a one-bit flag of a definition takes the lowest bit of the integer reading of its key, so a TDF value
  of 2 reads as 0 and one of 3 as 1.
- **Q11:** two records with the same `ID` write one definition: the later record's fields replace the earlier's
  (every field of section 4's table is written by every record), while the damage table keeps the entries of
  both (a key both name takes the later value), and `fire` and bit 31 of `flags` stay as they were. The
  sound list takes the sounds of both records, since each record adds its sounds whether or not its definition
  survives.
- **Q12:** a weapon file is read only when it comes from an archive (the game always uses archives), so a loose
  weapon file that a mod puts beside the archives is ignored. Reading it would be a change of behaviour, a quirk
  flag that is off by default, not the module's default.
- **Q13:** the module loads no 3D model for a weapon and builds no lens picture for the explosions: they are
  presentation's (section 4, `LoadWeaponTypes`, "Not done"), so `model`, `modelName` and
  `Game.explosionLensFrame` stay 0.
- **Q14:** a weapon that names the GAF `fx` (most do) gets a frame table of the module's own copy of that
  GAF, which is not the copy that `Game.src1`, `Game.src2` and `Game.sources` (whose first element is `Game.src3`)
  point into. A replay judges a pointer into such a table by which fields share it, and never by its address
  (`kit:docs/replay-format.md`, "A pointer into a table a module built").
- **Q15:** two keys of a `DAMAGE` section that differ only in case are two entries of the table, the key that
  comes earlier in the file first, and both take the value of the key that comes later in the file (the value a lookup
  finds, "The TDF text").
- **Q16:** the load reads the weapon files, `gamedata\allsound.TDF` and the GAFs from the directories `Weapons`,
  `gamedata` and `anims` only. 3.1c reads the directory of the player's preferred language first (`Weapons-english`, for
  one), and no import gives a module that language: a language directory is outside the contract, and reading it would
  be a quirk flag of Milestone 3 (ozgb/byte-tactics-moddable#1), not the default.

## 7. Examples

1. **`kit:tests/replay/weapons/orders-guard-attacked.txt`, the `Apply` call at tick 20 whose event is
   `Unit#2` weapon 0, kind 260 (CLAIM).** The slot's flags were 18 (value 2 set, value 16 set: released)
   and become 2 (value 16 cleared, value 2 kept, the aim done and weapon bits unchanged); targeting's
   CLEAR (kind 98, size 12) is published with the unit and slot 0; the outcome is 1.
2. **`kit:tests/replay/weapons/combat-deaths.txt`, the `Apply` call at tick 857 whose event is DAMAGE on
   `Unit#2` from `Unit#2`, amount 30000, kind 3, size 24.** `Unit#2` is alive, its health is 70 (the
   call's read), its `activateFlags` 0 and its `killCount` 0, so the amount after armour is
   `(25 − 0) × 30000 × 4 ÷ 100` = 30000 (the `activateFlags` term is skipped because the amount is not
   below 30000). The effects, in order: MARK_DAMAGED (8), ATTACKED (16), DAMAGE_RECORD (16),
   `SIM_EVENT_CD_ACTIVITY` with 1 and players 0 and 0, HEALTH (16) with `70 − 30000 = −29930` truncated
   to 16 bits and dying 1 (the unit's player is active and of type 1); no script, since the kind is
   not 1. The next call reads `Unit#2.health −29930` and its `killPending` bit set. The outcome is 1.
3. **`kit:tests/replay/weapons/combat-deaths.txt`, the `Apply` call at tick 857 whose event is
   EXPLODE_PIECE on `Unit#2`, piece 1, flags 286.** The six draws are 2896, 371, 1434, 23, 3 and 16:
   `vel_x` = (20 − 23) << 14 = −49152, `vel_y` = 3 << 16 = 196608, `vel_z` = (20 − 16) << 14 = 65536;
   the angular speeds are 2896, 371 and 1434. The opcode 286 is 0x11E: bit 0 clear, so `scale` 0,
   `bits` bit 5 clear, bit 4 set (0x2), bit 2 clear, bit 1 set (0x8), bit 0 set (0x10) and bit 3 set
   (0x4): `bits` = 27. DETACH_PIECE (16) is published with piece 1 and pose 1. The first free exploded
   piece slot is 0; its model piece has a `vertexCount` of 9, so the cache allocation needs
   `9 × 12 + 0x66` = 210 bytes, 218 with the header, and the arena line is `d cache 100000 218`,
   `d block 0 218 ExplodedSlot#0`, `d block 218 99782 null`. Flag 0x100 adds an explosion effect at the
   piece's position 42342683, 336891, 16334469 with `Game.sources[0]` (frame table 6), index 2 (frame
   table 3 for `ref2`, which is `Game.lists[2]`) and a last argument of 0; the effect's whole *y*'s
   high 16 bits are 5, above the sea level 0, so `SIM_EVENT_SMOKE` records the position with period 7,
   lifetime 15 and list 9. `Game.count_1491b` becomes 1.
4. **`kit:tests/replay/weapons/mission-radius.txt`, `UpdateUnitWeapons(Unit#269)` at tick 1644, slot 0.**
   The weapon is `weapondef#130` (flags 0x09141211, so a vertical-launch weapon: `vLaunch` set, and
   `turret` clear). Imports in order: `targeting.GetWeaponTargetPos` (result 1, position 123748351,
   3571711, 70148095), `targeting.GetWeaponTargetUnit` (`Unit#13`), `scripts.QueryScript`
   `"QueryPrimary"` (result 1, out piece 0), `scripts.GetPieceOffset` (328244, 1998847, 840607),
   `scripts.QueryScript` again (the created projectile's piece query), BUSY (12) with the tick plus 600,
   `los_radar.SoundHeardMask` of the muzzle 143986496, 5079039, 143969003 (result 2),
   `SIM_EVENT_SOUND_AT` (kind 30) with sound 69 and that mask, START_SCRIPT FIRE_PRIMARY (44),
   START_SCRIPT ROCK_UNIT (44), `SIM_EVENT_WEAPON_SMOKE` (kind 9) at the muzzle with list 9, SHOT_FIRED
   (8), `economy.Spend`. The new projectile 4 has speed 0, `spawnTick` 1644, attacker `Unit#269`, owner
   1, type `weapondef#130`, position and start the muzzle, direction zero, target the aim position,
   angles heading 0 and pitch 16384, `time` 1794, `nextSmokeTick` 1644 and `targetUnit` `Unit#13`; its
   `range` is not written and stays 12173867 (Q8). The slot's flags become 18, its reload 270, its
   `fireHeading` 2791 and its `firePitch` −206. `Game.projectileCount` becomes 5.

   The reload: `weapondef#130.reloadTime` is 270, `killCount` 0 gives a veteran part of 0 and a reload
   percent of 100, and
   `health × 20 ÷ maxHealth` = 1250 × 20 ÷ 1250 = 20, so `(120 − 20) × (100 × 270 ÷ 100) ÷ 100` = 270.
   The spread is `0 − (1250 << 11) ÷ 1250 + 0x800` = 0, so no draw.
5. **`kit:tests/replay/weapons/mission-radius.txt`, `UpdateProjectiles` at ticks 1644 and 1645, projectile
   4.** At 1644 it is a `selfProp` weapon, a `twoPhase` one with `guidance` set whose `state` bits are 0, so it does
   not seek (no aim point, no turn), and whose `time` 1794 is above the tick: its speed 0 rises by
   `acceleration` 2912 to 2912, and the direction (set whether the weapon seeks or not) from its pitch 16384
   (a quarter turn) is `y` = `sine(16384, 2912)` = 2912, `x` and `z` = 0 (the cosine is 0); its position
   *y* 5079039 gains 2912 and becomes 5081951. At 1645 the speed rises to 5824, the direction's *y*
   becomes 5824 and the position's *y* 5087775, the same rule. The recordings write exactly these.
6. **`kit:tests/replay/weapons/mission-radius.txt`, `WeaponCanReachUnit(Unit#13, Unit#275, 1)` at tick
   1640.** The weapon is `weapondef#100` (`range` 604, no `waterWeapon`, no `ballistic`, no
   `toAirWeapon`). The two whole *y*s are 47 (from 3080192), `modelMaxYHigh` is 14 and 12 and the sea
   level 47, so neither is at or below it; *dx* = 15400003 and *dz* = 11506829, so the squared
   distance is (15400003² >> 32) + (11506829² >> 32) = 55218 + 30828 = 86046, at most 604² = 364816:
   the result is 1, as recorded.

7. **`kit:tests/replay/weapons/orders-guard-attacked.txt`, `UpdateProjectiles` at tick 53, projectile 0.**
   The weapon is `weapondef#16` (`burst` 3, `burstRate` 3, `spread` 1024, `lifetime` 30, `lifeRand` 0,
   `speed` 655360). The projectile's `active` is 3, its `spawnTick` 50 and its `time` 68, so the burst
   fires; `active` 3 is odd (`burstRate` 3 is below 5), so the projectile's position becomes its
   attacker's piece position 212847674, 1388216, 88061747. `active` drops to 2 and `spawnTick` becomes
   53; a copy is allocated
   as projectile 1 with the parent's fields, its `spawnTick` 53, `active` 0 and `time` 83 (53 +
   `lifetime` 30); the parent's direction is then set from the draw 271: the angle is
   271 + (44523 − 512) = 44282, the scale is `cosine(−73, 655360)` = 655280, and the direction is
   (585289, unchanged −8080, 294604) — the recording's `Projectile#0.directionX` 585289 and
   `directionZ` 294604. The copy keeps the direction the parent had, (592328, −8080, 280206), and
   `Game.projectileCount` becomes 2.
8. **`kit:tests/replay/weapons/console-features.txt`, `LoadWeaponTypes`, the record `[ARMBOMB]` of
   `Weapons\WEAPONS.TDF`.** Its fields are `ID=3`, `name=Bombs`, `rendertype=6`, `dropped=1`, `range=1280`,
   `reloadtime=.18`, `areaofeffect=48`, `soundstart=bombrel`, `soundhit=xplomed2`, `commandfire=1`,
   `explosiongaf=fx`, `explosionart=explode3`, `waterexplosiongaf=fx`, `waterexplosionart=h2o`, the lava keys,
   `metal=10`, `energy=50` and a `DAMAGE` section of only `default=158`. The definition is `Game.weapons[3]`:
   `name` "ARMBOMB", `description` "Bombs", `shotKind` 6, `range` 1280, `reloadTime` the low 16 bits of
   `truncate(0.18 × 30.0)` = 5, `areaOfEffect` 48, `damage` 158, `flags` bits 8 (`dropped`) and 26
   (`commandFire`) = 0x04000100, `pitch` the single of −11.25 × (3.14159265358979 ÷ 180) = `f32:0xbe490fdb`, and
   `fire` the entry 3 of `weaponFire` (the handler of `dropped`), as `w WeaponFire#3.fire weaponFire[3]`. Every
   other field of the table is its default 0. There is no table (`WeaponLoad#3.table` has no line), since the
   `DAMAGE` section holds only `default`. The weapon makes one `mission.GetMissionParams` call, whose `lavaWorld`
   is 0, so `splash` is the sequence `h2o` of `fx`; `explosionSeq` is the sequence `explode3` of `fx`; the
   recording names them `FrameTable#7` and `FrameTable#8`. The sounds are the numbers 42 for `bombrel`, 43 for
   `xplomed2` and 65535 for the missing `soundwater`.
9. **`kit:tests/replay/weapons/console-features.txt`, `LoadWeaponTypes`, the sound list.** `gamedata\allsound.tdf`
   gives the first 41 entries of a list that holds 101 at the end of the load: entry 0 is named `ActivateAllStatBars` with the file `explode.wav`, entry 1 `ENDGAMESTATBAR`
   with `beep6`, entry 2 `ENDGAMESCORE` with `beep6`, entry 3 `BGM` with `drone2`, entry 4 `BIGBUTTON` with
   `butmain1`. Entries 41 to 44 are the nameless entries `Flamhvy1`, `bombrel`, `xplomed2` and `phaser`, which
   the weapon records add as they name them, so `[ARMBOMB]`'s `bombrel` finds entry 42 and its `xplomed2` entry 43
   (the weapons before it add `Flamhvy1` and the others).
10. **`kit:tests/replay/weapons/console-features.txt`, `LoadWeaponTypes`, the first weapon with five or more
   damage entries, the record with `ID=183` (`[CORSSUB_WEAPON]`, `Weapons\Corssub_weapon.TDF`).** Its `DAMAGE`
   section holds six keys besides `default`, which the definition's table keeps in the order `armatl`, `armsubk`,
   `armtl`, `coratl`, `corshark`, `cortl`. The record's imports after its `mission.GetMissionParams` are
   `SimAlloc 17` (the table), `SimAlloc 8` (the first entry), `SimAlloc 16` (the second entry; the 8-byte
   buffer is freed after), `SimAlloc 32` (the third; frees the 16), `SimAlloc 64` (the fifth, since the fourth fits
   in the 32 bytes; frees the 32), and no more for the sixth: the recording's `i services.SimAlloc 17`, `8`, `16`,
   `SimFree` of the 8-byte buffer, `SimAlloc 32`, `SimFree` of the 16-byte buffer, `SimAlloc 64`, `SimFree` of the
   32-byte buffer. Over the whole load the calls are 305 `SimAlloc`, 191 `SimFree` and 198 `GetMissionParams`,
   for 198 records and 57 tables.
11. **`kit:tests/replay/weapons/console-features.txt`, `InitExplosions`.** The lists have 12, 15 and 15 frames of sides
   64 down to 20 by −4, 128 down to 30 by −7 and 200 down to 46 by −11, so the draws are 23,456, then 107,335,
   then 260,815: 391,606 in all. The call reads `rng.load` 0x000005ac and writes 0x68abe2da (the state after
   391,606 draws of the stream from that state), and it writes `Game.count_1491b` 0, `Game.shade` 100, the three
   `GafLists#k.ptr`, the `state` 255 (−1), `vertexCount` 8, `firstFace` −1 and `active` 0 of 300 pieces, and
   `color` 200 and `flags` 1 of 1800 faces. Its one import is `i services.SimAllocTagged "CMemoryCache CCH"
   100000`, and the cache is `d cache 100000 0` with `d block 0 100000 null`. The first frame has 4096 picture
   bytes, 1850 of them 0xff (the pixels whose `c` is at least 0x22), computed from the rule and not recorded.

A call of `UpdateExplosions` that lands a debris piece, which the recordings hold many of, is left out
of the examples: its removal shifts the later entries down, so the call's `w` lines are the entries'
final positions, not the rule's arithmetic.

Not recorded in the kit's recordings (`kit:docs/replay-format.md`, "Not recorded"), each with the kit's
reason, or with the note that no recorded call reaches it:

- In the load recording: two records with the same `ID`, a mission with the lava world set (every call of
  `GetMissionParams` has 0), two keys of a `DAMAGE` section that differ only in case, a sound list that reaches 255
  entries, and the picture bytes of the explosion frames (the region is not recorded). The load recording's 198
  records have 198 different `ID`s, and the 58 definitions no record names keep every field 0 but `index`.

- An interceptor shot: the recorded interceptor is the anti-nuke of `orders-weapon-build`, which
  searches and finds no projectile, so `FindTargetableProjectile`'s hit and a projectile's chase of its
  `interceptedProjectile` are unrecorded. `ai-antinuke-pair` (ticks 5920 to 5930) holds the
  detonation of interceptor projectiles and its two `SendProjectileDetonated` calls each (ten calls, made
  whatever the game is), in a chain of two levels.
- `network.SendWeaponFire`, `network.SendUnitDamage` and `network.SendWeaponFireAt`: the module calls
  them in a network game only (`SendUnitDamage` for a victim of type 3), and no recording is one;
  `network.SendProjectileDetonated`'s call is made in every game and the host acts on it in a network game
  only. The kit's stated limits
  (`kit:docs/replay-format.md`, "Not recorded", weapons) also leave unjudged the two points' addresses,
  interceptor chains deeper than two levels, a moved interceptor with a dead target, writes through a corrupt
  pointer of the block and a damage table above 65536 entries.
- A hit of a paralyser weapon (a DAMAGE event of kind 2), PARALYZE's effect, damage of kind 11 and the
  recorded kinds' other values: the recorded DAMAGE events are of kinds 3 and 10.
- `Apply` of REMOTE_DAMAGE, SET_STOCKPILES and ADD_STOCKPILE, and a stockpile weapon's shot.
- A burst copy's `lifeRand` draw: the recordings hold burst copies and their spread draws (tick 53 of
  `orders-guard-attacked` is the first), but the recorded burst weapon's `lifeRand` is 0, so the draw
  that `time` gains is unrecorded. A spread that wraps negative is not recorded either.
- A `groundBounce` projectile's step, and a `cruise` projectile's step other than its aim point: the
  recordings name definitions with both flags, but only the aim point of a `cruise` projectile is recorded
  (`ai-antinuke-pair`, ticks 5920 to 5930, which fixes the `> 0x400` test and the length3 of a cruise gap, not the
  rounding of its square root).
- A sweep that fills the unit list (20) or the cell list (64): the largest recorded sweep has one unit in
  effect and 21 to 30 feature cells, so no recording reaches the full-list rule of "The area damage rule".
  The rule, and the length3 of the unit box and the feature distance, are shown by the reference's own
  scenarios (`edges-economy-targeting`, `skirmish4-long`, `features-forest-fire` and `long-great-divide-2p`
  at their first differing tick), not by a recording.
- The smoke an `endSmoke` detonation records, a `targetable` projectile's interception and a
  `paralyzer` weapon's hit: the recordings name such definitions, but no recorded call reaches these
  paths (only `shellWeapon` and `noRadar` definitions are absent), nor a stockpile weapon's effects.
- Every refusal of `Apply`: the recordings never deliver a malformed event.
- The 300-entry projectile, explosion and debris caps, a full debris pool (Q4) and an allocation that
  wraps the arena: no recording reaches them, and the kit's self-test rather than a recording checks
  the allocator (`kit:docs/replay-format.md`, "The start state of the debris cache").
- `WeaponCanReachPos` as a slot call: it is only made inside `UpdateUnitWeapons`, and its last
  argument is the weapon index (the header calls it `flags`).
- Ballistic weapons are recorded in part: `mission-radius` and `long-greenhaven-8p` hold ballistic turrets, the
  creation of ballistic projectiles and their steps (`mission-radius` reaches the launch angle rule from
  the turret aim of `UpdateUnitWeapons`: `Unit#9` at tick 1644 gets the pitch 2217 with the gravity 5097, and its
  `WeaponCanReachUnit` call at tick 1650 returns 1). Not
  recorded are a NaN or negative discriminant and the no-solution and low-solution outcomes of the launch angle rule
  (so these are stated from the rule alone), a ballistic projectile with a `lifetime`, and the ballistic test of
  `WeaponCanReachPos`.
- `WeaponCanReachUnit`'s `waterWeapon` branch and its `toAirWeapon` test: no recorded call reaches them.
- The `damagemodifier` armour (a unit with activation bit 1 set, taking an amount below 30000) and the doubling
  and halving of `Game.uiOptionFlags` bits 7 and 8: no recorded call reaches them. A weapon's damage-table match
  at hit time (a weapon with a table hitting a unit its table names): no recorded call reaches it either.
- A projectile's collision with a unit (steps 4 and 5 of "A projectile's collision"), a projectile turned by
  `turnRate` toward its aim point, a `burnBlow` weapon's detonations (the turn that fails, and the time-out of a
  `selfProp` or ballistic one) and a `twoPhase` weapon's time-out: no recorded call reaches them.
- An unaffordable shot (step 8 of `UpdateUnitWeapons` ending at the cost test): no recorded call reaches it.
- A REMOVE_PROJECTILES that removes a projectile (the recorded ones find none of the unit's with a burst left),
  and a compaction that moves `Game.tracked` or an `interceptedProjectile`: no recorded call reaches them.
- An exploded piece whose `ticks` runs out (the lowest recorded value is 713): no recorded call reaches that
  return of 0.
- `Game.tracked`, `Game.trackedPos` and `Game.value_1434b`: no recording names them in a call's fields, so
  what a creation, an untracking and a compaction write there is judged by no recording.

Questions the kit leaves open, which this spec does not answer:

- The `VeterancyLevel`, `ProjectileExpired`, `WeaponSlotsForOrder` and `WeaponSpread` hooks: the header
  names them and the kit defines no hook interface, so the gate's treatment of a module that raises
  none is undefined.
- The `fire` word's value in a module's block: the load sets it to a handler named by the flags (the kit's
  `weaponFire` table), and a tick reads it as the presence test; the word's encoding is this spec's (section 4).
- The word at byte 32 of a unit's motion, which the dropped handler reads: the kit names it `speed`,
  and the same word serves as a dropped weapon's range.
- A `SPAWN` naming no weapon: the header allows −1 and Apply does not refuse it, but the reference has no
  result for it and no recording holds one; what it does is outside the contract (section 4).
- The effect payloads as the replay sees them: a recording carries the scheduler's publish call with the
  outbox and the size only, so the fields of an effect are the interface's, not the recording's
  (`kit:docs/module-abi.md`, "Routes in the recordings").
- The addresses of the load-time frames and animations (`Game.lists`, `Game.sources` and the
  definitions' `explosionSeq`, `splash` and model faces): the kit gives them as outer addresses, and
  the module passes them to the GAF services as the kit's `linear` kind says.
- The faces of a model: a recording's `load model` lines do not give the loaded faces' order, flags
  or textures. The module reads them from the model's copy in the `load_data` region, in the order
  that copy holds (`kit:docs/module-abi.md`, section 7.1), so the shatter's face walk is checked by the
  writes it makes in the recordings.
- `FaceFlags`'s bit names: the kit gives only `FaceFlags.raw` and a `bits` union with no fields, so
  this spec numbers the three low bits of `FaceFlags.raw` as bits 0, 1 and 2, with no names.

## 8. Kit version

Kit `interfaces-v205` and `reference-traces-v106`, the first tags that carry a replay's judgement of a module's own
load. `interfaces-v204` has no manifest entry with the imports of a load and no encoding of a code word that a
module writes. Interface
`weapons` 4.0, whose load slots `AllocWeaponArray`, `LoadWeaponTypes` and `InitExplosions` the module exports (the
entry lists them). The load recording is `console-features` (`kit:tests/replay/loads.json`), and the module's other
recordings start after the load.

The NaNs rule and the manifest entry's budgets of section 2 are stated at `interfaces-v237`, the first kit that has the
canonical-NaN rule (ABI section 3.3). The pin above holds for the rest of this spec.

What `interfaces-v205` settles, which this spec relies on:

- the manifest entry lists `services.GameRand`, `services.LoadAlloc`, `services.BuildDataPath`, the five `files`
  imports of section 2 and `files` among its `majors`, and does not list `files.IsInArchive`; the entry lists
  `services.BuildDataPath` although a load slot may not call it (a service with no line in a load recording and no run
  in the replayer, `kit:docs/replay-format.md`, "Quiet services"), so the module imports it and builds its paths itself;
- how a replay reads the word a module writes in a field of kind `code`: the index of the entry in the code table
  plus 1, and 0 for none, which is what section 4 writes in `WeaponDef.fire`
  (`kit:docs/replay-format.md`, "A code field a module writes");
- how a replay names a pointer into a table the module builds with `LoadAlloc` (`explosionSeq`, `splash`,
  `GafLists.ptr`), by which fields share a table and not by its address (`kit:docs/replay-format.md`, "A pointer into a
  table a module built");
- how the files of a load recording are compared with the files a module reads: the module's reads of a name that no
  `load` line holds come from `--game-dir` (`kit:docs/replay-format.md`, "A module's own load", "The imports of a
  load"); the module makes no `BuildDataPath` call, so none is a line of the recording.

What is not a gap but the contract's limit, or this spec's statement:

- `LoadAlloc`'s allocations are not rows of any trace (`kit:docs/module-abi.md`, section 18.4), so what the load keeps
  outside the block (section 3) is judged only through the pointers that name it, and a module that keeps less, or in
  another order, is not found out;
- `kit:docs/files-gate.md` fixes what the TDF reading yields and not its grammar: the text of "The TDF text" in section 4
  is the part of it that the weapon files need, drawn from the `formats` vectors, and a file outside it is outside the
  contract;
- the layout of a frame table beyond the rows of `kit:docs/module-abi.md`, section 9.3 (the count, the 8-byte entries
  from byte 40 and the loop flag) is not published (section 18.7), so a frame's own fields in section 4 are this
  spec's statement.

One kit text disagrees with another: `kit:docs/module-abi.md`,
section 7.1, says the host copies each damage table entry's name into the load region, while section 18.4 has a
module that loads its own data allocate it with `LoadAlloc`. This spec follows 18.4 (the module makes the copy, as
section 3 says) and the recording's `w DamageTable#N.entries[i].name` lines, which show the text, not the address.
