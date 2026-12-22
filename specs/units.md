# units

## 1. Role

Units owns the unit table: every unit's record in the block, from the moment it is created to the moment it
dies. It creates units (finished, as a console or a capture makes them, or as a construction a builder has just
started), gives each its script, its model state, its weapons, its movement and its place on the map through
the other subsystems, and announces it. Once a tick, for each unit of each playing player, it counts the unit,
runs its wind generator, steps its timers, its health percentage, the sea's damage and its self-repair, puts it
back on the ground after it moved, and kills it when it is dying. A death credits the kill, ranks the players,
leaves a wreck and removes the unit from every subsystem. Units also answers the build and repair progress of
builders, says whether one unit can load, reclaim or repair another, keeps the references other subsystems'
orders hold to a unit, keeps each player's index of factories with a pad, finds unit types by name, and applies
the events other subsystems publish to change a unit (its flags, position, angles, stance, health, cargo and
owner).

Units also loads its own data, while a match loads: it reads every unit type's definition from the game's files
(the unit files, the movement classes, the sound categories, the models, the gui and download menu files and the
list of what each builder can build), sorts and numbers the types, makes the unit table of the match and says what
each movement class allows. These are the five load slots of section 4, "The load slots".

## 2. Interface

### Slots (`kit:interfaces/units.h`, version 7.2)

| Slot | When the engine calls it |
| --- | --- |
| `Apply` | for each event of units' inbox, in the order it was published (`kit:docs/schedule.md`, "Routes") |
| `UpdateAllUnits` | the units phase (`kit:docs/schedule.md`, the passes `units.players` and `units`) |
| `UpdateUnitHead`, `UpdateUnitBody`, `UpdateUnitTail` | once a tick for each unit of the units pass, in that order with the other subsystems' steps between them (`kit:docs/schedule.md`, the pass `units`) |
| `KillUnit` | when the engine shuts a match down (each unit) |
| `CreateUnit` | when another subsystem makes a unit (a factory's or a builder's order, players' respawn) |
| `FindUnitType`, `FindUnitTypeId` | when another subsystem looks a unit type up by name |
| `AddBuildProgress`, `AddRepairProgress` | from a builder's order, each tick it builds or repairs |
| `CanLoad`, `CanReclaim`, `CanRepair` | queries of orders |
| `UnitRefInit`, `UnitRefSetUnit`, `UnitRefGet`, `UnitRefSetValue`, `UnitRefUnlink` | when orders and movement build, point, read or drop a reference to a unit |
| `CreateFactoryIndex`, `FreeFactoryIndex` | when a player's factory index is made or freed, outside the tick |
| `RefreshFactoryIndex` | once a tick for each player that has an index |
| `GetFactoriesInRadius` | when an aircraft looks for a repair pad |
| `InitUnitCategories` (load) | match load, step 2 of `kit:docs/schedule.md`, "The load": the table of category names starts empty |
| `LoadUnitTypes` (load) | match load, step 7: the unit types, the movement classes, the models and the lists of what builders build |
| `LoadDownloadMenus` (load) | match load, step 8: the build menus of the download files |
| `AllocateUnitMemory` (load) | match load, step 9: the unit table of the match and each player's slice of it |
| `GetMovementLimits` (load) | match load, step 12: the limits of the movement classes, which the engine passes to `map.BuildAllPassMaps` |
| the 16 engine slots (below) | by the engine only |

The entry's `engine` slots stay in the engine (ABI section 6, "Engine slots", and section 9.3, "What stays in
the engine"): the module does not export them, and the host calls the engine's native slot, which reads and
writes the module's records in the block as section 3 lays them out. So the module's records must be exactly the
`kit:layout.json` records of section 3, at the offsets it gives. The five load slots above are the module's
(`kit:docs/module-abi.md`, section 18); the entry keeps in the engine the slots that free what the load made
(`FreeUnitMemory`, `FreeUnitInfo`, `FreeUnitTypes`, `FreeDownloadMenus`, `FreeMovementClasses`,
`FreeUnitCategories`), the slots that read the unit files again or read a saved game (`RefreshUnitInfo`,
`ReloadUnitType`, `LoadUnits`, `LoadUnit`) and the others of the manifest list below.

### The manifest entry

The kit's manifest (`kit:wasm/modules.json`) has the entry `units`, and the module must match it exactly (ABI 4.2
and 9.1):

- `name` and `interface`: `units`.
- `majors`: `units` 7, `economy` 5, `features` 5, `files` 3, `los_radar` 5, `map` 9, `mission` 2, `movement` 5,
  `network` 2, `orders` 6, `scripts` 4, `services` 4, `weapons` 4. `files` is the major of the
  file imports of the load and `orders` the major of `orders.MissionTypeFromName` (section 8).
- `data_base` 491520 (0x78000) and `table_base` 336: the module's window of `window` (32768) bytes and its
  `table_slots` (32) table entries (ABI 2.2 and 2.3).
- `blocked`: `true` in the kit's manifest, with `fuel_budget` 2147483647 and `size_budget` 100000 at `interfaces-v237` (48000 at this spec's pin; ABI sections 11.1 and 11.3, and the note after K13 below): both provisional while the entry is
  blocked, and the module's `.wasm` stays within `size_budget` bytes. The gate judges a module of it on the recordings route, with `budgets: not_judged` (ABI
  section 15).
- `exports`, in this order: `Apply`, `UpdateAllUnits`, `AllocateUnitMemory`, `LoadUnitTypes`,
  `LoadDownloadMenus`, `InitUnitCategories`, `KillUnit`, `CreateUnit`, `FindUnitType`, `FindUnitTypeId`,
  `AddBuildProgress`, `AddRepairProgress`, `CanLoad`, `CanReclaim`, `CanRepair`, `UnitRefUnlink`,
  `UpdateUnitHead`, `UpdateUnitBody`, `UpdateUnitTail`, `GetFactoriesInRadius`, `CreateFactoryIndex`,
  `FreeFactoryIndex`, `RefreshFactoryIndex`, `UnitRefInit`, `UnitRefSetUnit`, `UnitRefGet`, `UnitRefSetValue`,
  `GetMovementLimits`.
- `engine`, 16 slots, each with the entry's reason: `UnitTypeSetAddTypeOrCategory` ("engine load: a name lookup
  that ai.LoadProfiles and the console call, and no step of docs/schedule.md is its own"), `FreeUnitMemory`,
  `FreeUnitInfo`, `FreeUnitTypes`, `FreeDownloadMenus`, `FreeMovementClasses`, `FreeUnitCategories` ("engine free"),
  `RefreshUnitInfo`, `KillUnitsOfType`, `ReloadUnitType` ("reload"), `KillAllUnits` ("engine free: kills every unit"),
  `LoadUnits` and `LoadUnit` ("saved game"), `SaveUnits` ("a query of a saved game, outside the tick"),
  `FindMissionUnit` ("only units itself calls it, through the seam, while it places the units of a mission at the
  mission's load, which no recording holds") and `WriteState` ("a dump query, called from the harness only").
- `data`: `g_game`, `g_simGlobals`, `g_extTdf`, `g_blockBase` (ABI 8.2; `g_extTdf` is exported and the module does not read it). The module reads `g_game` (the `Game`
  record), `g_simGlobals` (the `SimGlobals` record, for `g_factoryIndex`) and `g_blockBase` (to turn a block
  offset into an address and back). The module reads `g_simGlobals` also for `g_movementClasses`, which the load
  writes (section 3).
- With the `mods` feature the entry's `data` also has `g_modRegion` (`specs/mods.md`, section 3.1) after these, and
  before `g_hookWords` in its hooking build (`specs/hooks.md`, section 2): the load writes the mod region's word
  `unitCustomKeys` through it (section 4, "The custom keys").
- `publishes`: `{"0": 12, "1": 60, "2": 24, "4": 24, "32": 48, "99": 12, "100": 20, "128": 8, "129": 8, "130":
  8, "131": 28, "137": 8, "138": 16, "160": 8, "161": 8, "162": 8, "163": 8, "164": 12, "165": 8, "166": 8,
  "169": 12, "193": 12, "194": 8, "195": 8, "226": 12, "256": 24, "258": 12, "259": 12, "261": 8, "262": 8,
  "267": 20, "288": 44, "290": 12, "291": 8, "292": 16, "320": 8, "321": 8, "322": 48, "323": 12, "324": 12,
  "416": 76}`. The route table (`kit:data/routes.csv`, the rows with publisher `units`) carries each from units'
  outbox. The exported slots publish the kinds of "Effects" below; ECONOMY_LOAD (1), TARGETING_LOAD (100),
  LOS_RADAR_SIGHT_LOAD (138), MAP_RECLAIM_FOOTPRINT (163), MAP_SET_YARD (164), MAP_LOAD_PATH_LOCK_STAMP (169),
  ORDERS_ADD (288), MOVEMENT_LOAD (322) and MOVEMENT_SET_SPEED (324) are published only by engine slots.
- Fuel: the module meters itself by rule version 1 (ABI section 11) and exports `__fuel_set` and `__fuel_get`.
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
| `UpdateAllUnits` | `[] -> void` |
| `KillUnit`, `UpdateUnitTail` | `[block, int] -> void` |
| `CreateUnit` | `[int, int, linear, int, int, int] -> block` |
| `FindUnitType` | `[linear] -> block` |
| `FindUnitTypeId` | `[linear] -> int` |
| `AddBuildProgress`, `AddRepairProgress` | `[block, block, f32] -> int` |
| `CanLoad`, `CanReclaim`, `CanRepair` | `[block, block] -> int` |
| `UnitRefUnlink`, `UpdateUnitHead` | `[block] -> void` |
| `UpdateUnitBody` | `[block] -> int` |
| `GetFactoriesInRadius` | `[int, linear, int, linear, int] -> int` |
| `CreateFactoryIndex`, `FreeFactoryIndex`, `RefreshFactoryIndex` | `[int] -> void` |
| `UnitRefInit` | `[block, block, block] -> void` |
| `UnitRefSetUnit`, `UnitRefSetValue` | `[block, block] -> void` |
| `UnitRefGet` | `[block] -> block` |
| `AllocateUnitMemory`, `LoadUnitTypes`, `LoadDownloadMenus`, `InitUnitCategories` | `[] -> void` |
| `GetMovementLimits` | `[linear, int] -> int` |

A `block` argument or result is an address in the block (0 for null), as ABI 7 gives it. The `unsigned char`
`player` of `CreateUnit` is its `int` argument's low 8 bits, and its `unsigned short` `typeId` and `int` `id`
are taken as their low 16 bits, unsigned.

- Imports, every one listed and nothing else:

| Import | Kinds | Used for |
| --- | --- | --- |
| `los_radar.GetMapCell` | `[int, int] -> block` | the cell under a dying unit, for its wreck |
| `map.GetGroundHeight` | `[linear] -> int` | the ground under a unit, given the address of its `pos` (Height, Align's callers, Wreck) |
| `mission.GetGameType` | `[] -> int` | the rank pass and the last unit of a player, in a death, and the sort of the players in `AllocateUnitMemory` |
| `mission.GetMissionParams` | `[linear] -> void` | the sea's damage, in `UpdateUnitBody` |
| `orders.MissionTypeFromName` | `[linear] -> int` | the order type a unit type's `defaultmissiontype` names (`LoadUnitTypes`) |
| `network.SendNewUnit` | `[block] -> void` | every created unit |
| `network.SendBuilderLink` | `[block, block] -> void` | a structure created finished, and a finished construction |
| `network.SendUnitKilled` | `[block, int, int, int] -> void` | the death of a simulated player's unit |
| `network.SendAttach` | `[block, block, int, int] -> void` | an attach or a detach |
| `network.SendOwnershipTransfer` | `[block, block] -> void` | SEND |
| `network.SendActivateFlags` | `[block] -> void` | a change of a simulated player's unit's activation bits |
| `network.SendUnitStates` | `[block] -> void` | the units pass, for a player's whole slice, in a network game |
| `features.Place` | `[linear] -> int` | the wreck of a unit that died at or under the sea level |
| `features.FindOrLoadFeatureType` | `[linear] -> int` | the feature type of a unit type's corpse (`LoadUnitTypes`) |
| `weapons.FindWeaponByName` | `[linear] -> block` | the weapon definitions a unit type names (`LoadUnitTypes`) |
| `scripts.LoadScript` | `[block, linear] -> int` | a unit type's compiled script (`LoadUnitTypes`) |
| `movement.UpdateMotion` | `[block] -> void` | the units pass, a unit's movement step |
| `orders.GetOrderFlags` | `[block] -> int` | ATTACKED_SPEECH |
| `orders.RunOrders` | `[block] -> void` | the units pass, a unit's orders |
| `orders.RunSecondaryOrders` | `[block] -> void` | the units pass, a unit's secondary orders |
| `weapons.UpdateUnitWeapons` | `[block] -> void` | the units pass, a unit's weapons |
| `scripts.RunScripts` | `[block, int] -> void` | the units pass, a unit's script threads |
| `scripts.QueryScript` | `[block, linear, linear, linear, linear, linear] -> int` | the `"Killed"` script of a dying unit |
| `scripts.CreateObjectState` | `[linear] -> block` | the model state of a unit whose type has no script |
| `scripts.FreeObjectState` | `[block] -> void` | a dead unit's model state |
| `scripts.NewUnitScript` | `[block] -> void` | a new unit's script |
| `scripts.SetCob` | `[block, block] -> void` | a new unit's script, from its unit type |
| `scripts.CreatePlayerObjectState` | `[linear, block, block] -> block` | a new unit's model state, from its unit type |
| `scripts.SetObjectState` | `[block, block] -> void` | a new unit's script |
| `scripts.DeleteScript` | `[linear] -> void` | a dead unit's script |
| `economy.UpdateMetalExtraction` | `[int] -> void` | every created unit |
| `economy.RequestGranted` | `[int, int] -> int` | build and repair progress |
| `services.RandomInt` | `[int] -> int` | a new unit's heading and hover phase |
| `services.SimAlloc` | `[int] -> linear` | the factory index |
| `services.SimAllocTagged` | `[linear, int] -> linear` | the tables of the load: the model table, the category masks, the yard maps, the lists of what builders build, the download menus, the unit table (section 4, "The load slots") |
| `services.SimFree` | `[linear] -> void` | the factory index, when a vector grows and when it is freed |
| `services.LoadAlloc` | `[int] -> linear` | what the load keeps outside the block: files read whole, models, texts (ABI 18.4) |
| `files.FindFirst` | `[linear, linear, int, int] -> int` | listing the download files |
| `files.FindNext` | `[int, linear] -> int` | the next entry of that listing |
| `files.FindClose` | `[int] -> int` | ending it |
| `files.LengthByName` | `[linear] -> int` | the size of a file the load reads, and whether a file exists |
| `files.ReadAt` | `[linear, linear, int, int] -> linear` | reading a whole file into a buffer of the load region |
| `services.SchedPassDeliver` | `[int] -> void` | the units pass, before each step that reads what the events change |
| `services.RecordSimEvent` | `[int, int, linear, int] -> void` | the sim events of "Events" |
| `services.GetSlotDpid` | `[int] -> int` | a death: the network id of the killer's slot |
| `services.FindSlotByDpid` | `[int] -> int` | a death: the killer's slot again |
| `services.Emit` | `[linear, int] -> void` | every effect of "Effects" |

The recordings carry `Emit` as `services.Emit (<kind>,<field>,...) <size>`, the effect's kind and every field of its
payload in order, then its size (`kit:docs/replay-format.md`; for example `services.Emit (2,0,Unit#1,3,f32:0x4042f2ea,
f32:0x3f14c6db) 24` is an ECON_REQUEST), and a replay compares them all. `economy.RequestGranted`
as `services.ScheduleEconomyRequestGranted Unit#N <resources>` and `economy.UpdateMetalExtraction` as
`services.ScheduleMetalExtraction Unit#N` (ABI 9.3, "Routes in the recordings"); each passes the unit's block
offset, which the recordings name as the unit. `RecordSimEvent` is recorded as `services.RecordSimEvent <kind>
<flags> [<arguments>] <count>`, `QueryScript` as `scripts.QueryScript <script> "<name>" (<arg0>) (<arg1>) null
null = <result>` followed by `o arg0` and `o arg1`, the two words the import wrote, and `GetGroundHeight` as
`map.GetGroundHeight pos=(<x>,<z>) = <height>`.

### Hooks

`Apply`, `FindUnitType`, `FindUnitTypeId`, `CanLoad`, `CanReclaim`, `CanRepair`, the `UnitRef*` slots,
`UpdateUnitHead`, the factory index slots, `GetFactoriesInRadius` and the five load slots say "Hooks: none". The rest name a hook
(ABI 6, "Hook points"): `UpdateAllUnits` GameFrame; `KillUnit` and `UpdateUnitTail` UnitDestroyed; `CreateUnit`
UnitCreated; `AddBuildProgress` UnitFinished; `AddRepairProgress` RepairAmount; `UpdateUnitBody` SelfHeal; and
the inbox kinds FINISH_CONSTRUCTION (UnitFinished), REPAIR (RepairAmount), SFX_OCCUPY (UnitWaterState), KILL
(UnitDestroyed) and CAPTURE (UnitCreated). Milestone 3 decides how a module raises a hook. In a build without the
`mods` feature, and with the base set, the module keeps each of these as its own call or event, and raises none.

With the `mods` feature its mods build, the one that runs with a set other than the base set (`specs/mods.md`,
section 4.5), is its hooking build (`specs/hooks.md`, section 1): it raises seven hooks, as `specs/hooks.md`, section
4.9, defines them, and no other: `DeathWeapon` in Death and in `Apply`'s KILL (section 4, "The `DeathWeapon` hook"), `UnitCreated` in `CreateUnit` and in `Apply`'s CREATE (section 4, "The `UnitCreated` hook") and
`AllowReclaim`, which the kit's header doesn't name, in `CanReclaim` (section 4, "The `AllowReclaim` hook"). `GameFrame`,
`UnitFinished`, `UnitDestroyed` and `UnitTransfer` are section 4, "The event hooks". The hooking build's entry differs from the one above in these only:
`majors` has `hooks` 1; `imports` has `hooks.Raise`, of the kinds `[["int", "linear", "int", "linear"], "int"]`; `data` has `g_hookWords` last, after `g_modRegion`; and `raises` is `["UnitCreated", "AllowReclaim", "DeathWeapon", "GameFrame", "UnitFinished", "UnitDestroyed", "UnitTransfer"]`.

### Events

The module records these kinds through `services.RecordSimEvent` (`kit:docs/sim-events.md` has their arguments,
flags and phases; its Terms section, `kit:docs/sim-events.md`, Terms, defines the unit flags, activation bits, kill
types, damage kinds, player types and game types this spec uses):

- `SIM_EVENT_UNIT_SPEECH`: a unit that is alive and not dying says a line: when it is switched on (slot 3) or off
  (slot 4), cloaked (slot 14) or uncloaked (slot 15), by Bits; and when ATTACKED_SPEECH finds it was attacked
  (slot 2, with flag 0x0001).
- `SIM_EVENT_SELECTION_ORDERS_DIRTY`: a unit's activation bits change (Bits).
- `SIM_EVENT_DESELECT_IF_INELIGIBLE`: a unit is attached or detached (Attach).
- `SIM_EVENT_BUILD_MENU_UPDATE`: a builder finishes a construction (Finish).
- `SIM_EVENT_GUI_CHANGED_IF_SCREEN`: a structure of a simulated player is finished (Finish), with screen 0.
- `SIM_EVENT_REMOVE_UNIT_SPEECH`: a unit dies (Death).
- `SIM_EVENT_CD_ACTIVITY`: a credited kill whose killer slot is `Game.localPlayer` (Death).
- `SIM_EVENT_SCORE_FLASH`: a credited kill with a killer slot (Death).
- `SIM_EVENT_PLAYER_TOOK_LEAD`: the rank pass puts the killer first (Death).
- `SIM_EVENT_PLAYER_LEFT` and `SIM_EVENT_FORCES_DESTROYED`: the last unit of a player dies, in game type 3 and 2
  (Death).
- `SIM_EVENT_SMOKE`: a wreck is made with its smoke plume (Wreck).
- `SIM_EVENT_POP_TO_GAME_LAYOUT`: a simulated player's commander dies under the commander-death rule (Kill).

The names in parentheses are the definitions of section 4.

### Arguments outside the block

All in the caller's memory (`linear`), little-endian, read in place:

- **The event of `Apply`**: a `UnitsEventHeader` (`kind`, then `unit`, a block offset) and its kind's payload,
  `size` bytes. The payloads (`kit:interfaces/units.h`) and their sizes: SET_STATE_BITS, SET_FLAGS, SET_NET_DIRTY,
  REPAIR, SET_BUILD_STATE, SCRIPT_VALUE, DAMAGE_RECORD and SET_HEALTH 16; SET_WORK_TIME, FINISH_CONSTRUCTION,
  BUILD_DECAY, UNLINK, TURN, SET_MOVED, NOTIFY_REFS, KILL, SEND and RELOAD_TYPE 12; SET_POSITION 24; CREATE
  28; ATTACH_TO_PIECE 20; MOVE 20; SET_STANCE and SET_ANGLES 24; CHANGE_CELL 32; CAPTURE 48; SFX_OCCUPY,
  ATTACKED_SPEECH, MARK_DAMAGED, KILL_ALL and FORGET_ATTACKER the header alone (8). The recordings write the
  fields as `a event.<field>` and the size as `a size`.
- **`pos`** of `CreateUnit` and of `GetFactoriesInRadius`: a `Vec3` (three signed 32-bit words, x, y, z).
- **`out`** of `GetFactoriesInRadius`: an array of `capacity` 32-bit words, each written as a unit's block
  offset (a `Ref<Unit>`).
- **`name`** of `FindUnitType` and `FindUnitTypeId`: a NUL-terminated string.
- **What the module passes to imports**, in its own memory: a `MissionParams` (`kit:interfaces/mission.h`, 124
  bytes) that `mission.GetMissionParams` fills, of which the module reads `waterDoesDamage` and `waterDamage`;
  the name `"Killed"` (NUL-terminated) and two 32-bit words for `scripts.QueryScript`, its `arg0` and `arg1`, the
  last two pointers 0; the argument array of `RecordSimEvent`; every effect payload of `Emit`.
  `map.GetGroundHeight` is given the address of the unit's own `pos` in the block.

### Effects

Each effect is a payload of `kit:interfaces/<module>.h`, every byte written: a field not named is 0, a unit is its
block offset (0 for none), and a name is NUL-padded. Section 4 names them as below.

| Name in section 4 | Kind (value) | Payload, size | Fields |
| --- | --- | --- | --- |
| ECON_RESET(u) | ECONOMY_RESET (0) | `EconomyEventHeader`, 12 | `player` `u.playerIndex`, `unit` *u* |
| ECON_REQUEST(u, r, e, m) | ECONOMY_REQUEST (2) | `EconomyRequest`, 24 | `player` `u.playerIndex`, `unit` *u*, `resources` *r*, `energy` *e*, `metal` *m* (floats) |
| ECON_INCOME(u, m) | ECONOMY_INCOME (4) | `EconomyIncome`, 24 | `player` `u.playerIndex`, `unit` *u*, `resources` 2 (`ECON_METAL`), `energy` 0, `metal` *m* |
| PLACE(…) | FEATURES_PLACE (32) | `FeaturesPlace`, 48 | as Wreck gives them |
| TGT_RESET(u, w) | TARGETING_RESET (99) | `TargetingEventHeader`, 12 | `unit` *u*, `weapon` *w* |
| LOS_UPDATE(u), LOS_REMOVE(u), LOS_REVEAL(u), SIGHT_RESET(u) | LOS_RADAR_UPDATE_UNIT (128), LOS_RADAR_REMOVE_UNIT (129), LOS_RADAR_REVEAL_UNIT (130), LOS_RADAR_SIGHT_RESET (137) | `LosRadarUnit`, 8 | `unit` *u* |
| EYEBALL(u) | LOS_RADAR_ADD_EYEBALL (131) | `LosRadarAddEyeball`, 28 | `pos` *u*'s `pos`, `sightDistance` *d*.`range`, `eyeHeight` *d*.`modelMaxYHigh` (both sign-extended), `lifetime` 60 |
| MAP_ADD(u), MAP_REMOVE(u), MAP_CLEAR(u), UNLINK_BUCKET(u), PREPEND_BUCKET(u) | MAP_ADD_UNIT (160), MAP_REMOVE_UNIT (161), MAP_CLEAR_UNIT (162), MAP_BUCKET_UNLINK (165), MAP_BUCKET_PREPEND (166) | `MapEventHeader`, 8 | `unit` *u* |
| KILL_UNITS(p) | PLAYERS_KILL_UNITS (193) | `PlayersKillUnits`, 12 | `unit` 0, `player` *p* |
| CREATED(u), DIED(u) | PLAYERS_UNIT_CREATED (194), PLAYERS_UNIT_DIED (195) | `PlayersEventHeader`, 8 | `unit` *u* |
| SQUAD(u, s) | AI_SET_SQUAD (226) | `AiSetSquad`, 12 | `unit` *u*, `squad` *s* |
| DAMAGE(src, u, a, k) | WEAPONS_DAMAGE (256) | `WeaponsDamage`, 24 | `unit` *u*, `source` *src*, `amount` *a*, `damageKind` *k*, `direction` 0 |
| DETONATE(u, s) | WEAPONS_DETONATE (258) | `WeaponsDetonate`, 12 | `unit` *u*, `selfDestruct` *s*, or the *a* + 2 of the `DeathWeapon` hook (section 4) |
| RELEASE(u, w) | WEAPONS_RELEASE (259) | `WeaponsRelease`, 12 | `unit` *u*, `weapon` *w* |
| INIT_SLOTS(u), REMOVE_SHOTS(u) | WEAPONS_INIT_SLOTS (261), WEAPONS_REMOVE_PROJECTILES (262) | `WeaponsEventHeader`, 8 | `unit` *u* |
| STOCKPILES(u, a, b, c) | WEAPONS_SET_STOCKPILES (267) | `WeaponsSetStockpiles`, 20 | `unit` *u*, `stockpiles` *a*, *b*, *c* |
| STOP(u) | ORDERS_STOP (290) | `OrdersStop`, 12 | `unit` *u*, `all` 1 |
| BE_CARRIED(u) | ORDERS_BE_CARRIED (291) | `OrdersEventHeader`, 8 | `unit` *u* |
| STATUS(u, o, f) | ORDERS_STATUS_FLAGS (292) | `OrdersStatusFlags`, 16 | `unit` *u*, `order` *o*, `flags` *f* |
| MOVE_NEW(u), MOVE_DESTROY(u) | MOVEMENT_NEW (320), MOVEMENT_DESTROY (321) | `MovementEventHeader`, 8 | `unit` *u* |
| MOVE_MODE(u, m) | MOVEMENT_SET_MODE (323) | `MovementSetMode`, 12 | `unit` *u*, `mode` *m* |
| START(u, n, up) | SCRIPTS_START (416) | `ScriptsStart`, 76 | `unit` *u*, `form` 0 (`SCRIPTS_START_BY_NAME`), `name` *n*, `update` *up*; `index`, `callback`, `count` and `args` 0 |
| START_ARG(u, n, up, a) | SCRIPTS_START (416) | `ScriptsStart`, 76 | `unit` *u*, `form` 1 (`SCRIPTS_START_BY_NAME_WITH_ARGS`), `name` *n*, `update` *up*, `count` 1, `args[0]` *a* |

Writes the module makes before an `Emit` are in the block when the effect is delivered: a synchronous route
(`kit:data/routes.csv`, `delivery`) delivers the effect before `Emit` returns, and its subscriber's writes are in the
block when the module reads it again. The recordings carry a subscriber's writes that the module then reads as
`m` lines after the `Emit` (for example `m Unit#251.motion null` after MOVE_DESTROY; `kit:docs/replay-format.md`).

### Kit gaps

What this spec needs and the kit doesn't give; the maintainer routes them:

- **K6, the vector's words.** `kit:layout.json` gives `FactoryIndexEntry.factories` as 16 bytes of type
  `BlockVector<struct Ref<struct Unit> >` with no fields, and `kit:docs/replay-format.md`, "Vectors", names the
  first, last and end words without their offsets. Section 3 states the layout the engine slots read.
- **K8, the reload of a type.** RELOAD_TYPE reloads the type's definition through the load-class engine slot
  `ReloadUnitType`, which no import reaches; the module does the kills and not the reload. The case is
  unrecorded and load class. The reload leaves the custom keys as the match load made them (section 4, "The custom
  keys").
- **K9, raising a hook.** The kit gives no way for a module to raise a hook (section 2, "Hooks"); the `hooks` group
  that the hooking build imports is btm's own (`specs/hooks.md`).
- **K10, the table of category names.** `UnitTypeSetAddTypeOrCategory` (the console's and `ai.LoadProfiles`' lookup of a
  type or a category by name) and `FreeUnitCategories` are engine slots, and they work on the engine's own table of
  category names, which after this load holds nothing: the names and masks the load made are the module's own table
  (section 4, "The category names"). The masks are in the block and are judged; the names are not published. The
  maintainer decides whether the table is published (a block table), or the two slots move to the module.
- **K11, the texture words of a model.** The binding of textures to the faces of a model is not the module's (the maintainer's decision, 2026-12-13): the
  faces of a model keep the file's words, and the picture words that ABI 7.1 and 18.5 describe are the host's and
  presentation's. The recording's `bind` lines are the replayer's. Weapons' debris reads words 0 (fill colour), 16, 20 and 24 (the picture, kind and sequence; the one at 24 is `DebrisFace.texTeamSrc`) and 28 (flags) of a model's faces, and with the file's words left in place what it reads there, flags included, is not judged by any units recording.
- **K12, the inputs of a moved record.** `LoadUnitTypes` moves whole `UnitDef` records when it sorts, so the recording's
  `w` lines include `UnitDef.side` and `aiWeight` when a record's value changes by the sort (for example
  `w UnitDef#9.side "ARM"`; `maxThisUnit` has no such line in this recording). The reads of these three fields are in the recording of `reference-traces-v108`
  (an `r` line for each of the 279 records, record 0 included with `""`, `""` and 0, section 8): a module that starts from the recording's `r` lines has them, and
  a field whose value after the sort is the start's value has no `w` line. The other fields the sort moves are written as
  the recording says; their start values are the call's `r` lines.
- **K13, the engine frees what the module made.** `FreeMovementClasses` and `FreeUnitTypes` free the `name` of each
  movement class and each type's model, which after this load are addresses of the load region (ABI 18.4: never freed). The
  core makes them no-ops for an address of the region, or the entry moves the slots to the module.

Settled at `interfaces-v212` (once K14 and K15): the entry lists `orders.MissionTypeFromName`, `files.FindFirst`, `FindNext` and `FindClose`
(in its `imports`; `module_imports` is the replay schema's own list, which the manifest merges), and its `size_budget` is 48000. The load's readers
(the exact number parsing, the TDF and FBI text, the 3DO tree) count against it, and the module stays within it.

## 3. State

Field names are `kit:layout.json`'s; a name in `code` with no record is a field of the unit *u*, and *d* is
`u.def`, the unit's `UnitDef`. The recordings use some other names for the same bytes: `posX`, `posY`, `posZ`
are `pos.x`, `pos.y`, `pos.z`; `bank`, `heading` and `pitch` are the angles; `sfxOccupy` is the 32-bit word at
`unknown_10a` (bytes 266 to 269); `weapon0Stockpile` to `weapon2Stockpile` are `weapons[i].stockpile`;
`Feature#N.dead` and `FeatureHeap#N.dead` are `Feature.dead` of `Game.features[N]`; `UnitModel#N.model` is
`Game.types[N]`; `UnitDef.corpse` and `buildangle` are the same bytes as `corpseUnsigned` and
`buildangleUnsigned`; `PlayerInfo.flags` holds `bit6` as its bit 6; `Order#N.link` is a `PathOrderAttach`
inside an order, a reference like any other; `Cell#a+n.height` is a run of the `height` of *n* cells from *a*
(`kit:docs/replay-format.md`, "A table recorded as changed elements").

### Owned

**The unit table**: `Game.units`, `Game.poolCount` records of `Unit` (280 bytes), from `Game.units` to
`Game.unitsEnd` (the last record). Record *k* is the unit of id *k*, and its `id` holds *k*. Each player has the
slice `Player.unitsBegin` to `Player.unitsEnd` (both records of the slice, so the slice is closed); a unit's
`player` points at the player of its slice and `playerIndex` holds that player's index. `AllocateUnitMemory` lays the table out; the tick slots never change `id`, `player`, `playerIndex` or the slices. A record whose
`unitDefIndex` is 0 holds no unit.

The fields of a unit the module writes: `pos`, `angles`, `cell`, `footprint`, `carrier`, `cargo`, `cargoNext`,
`def`, `script`, `state`, `unitDefIndex`, `hoverBobPhase`, `group`, `workTime`, `killCount`, `netDirtyFlags`,
`owner`, `attacker`, `lastAttackerSlot`, `lastDamageType`, `healthPercent`, `prevHealthPercent`,
`transportPiece`, `recentlyDamagedTimer`, `postTransferHoldoff`, `unfinishedInitZero`, `buildLeft`, `health`,
the `sfxOccupy` word, `activateFlags`, `cobStateFlags`, `flags` and `zBufferFlag`. The bits of the words:

| Word | Bit (value) | `kit:layout.json` name | Meaning |
| --- | --- | --- | --- |
| `flags` | 0 and 1 (3) | `mode` | the movement mode: 1 on the ground, 2 in the air |
| | 2 and 3 | `unknown_110_2` | cleared at creation |
| | 4 (0x10) | `selected` | the unit is selected |
| | 5 (0x20) | `selectable` | the unit can be selected |
| | 8 (0x100), 9 (0x200) | `unknown_110_8`, `ownerIsLocal` | unit flags 0x300 of `kit:docs/sim-events.md`, Terms |
| | 10 (0x400) | `unknown_110_10` | cleared at creation |
| | 11 (0x800) | `cloakOn` | the cloak order |
| | 13 (0x2000) | `buildLeftChanged` | the build progress changed |
| | 14 (0x4000) | `killPending` | unit flag 0x4000, the unit is dying (Terms) |
| | 16 (0x10000) | `moved` | the unit moved: its height is set again (Height) |
| | 17 (0x20000) | `carriedNoPiece` | carried, at no piece |
| | 18 and 19 | `moveOrder` | the movement stance |
| | 20 and 21 | `fireOrder` | the fire stance |
| | 22 and 23, 24 and 25, 26 and 27 | `f22_23`, `f24_25`, `f26_27` | build menu state |
| | 28 (0x10000000) | `alive` | unit flag 0x10000000, the unit is alive (Terms) |
| | 29 (0x20000000) | `immobile` | unit flag 0x20000000, a structure (Terms) |
| | 30 | `cargoSelectable` | cargo of this unit can be selected |
| | 31 | `armed` | the unit is armed |
| `activateFlags` | 0 (1) | `activate_bit0` | activation bit 0, switched on (Terms) |
| | 2 (4) | `activate_bit2` | activation bit 2, cloaked (Terms) |
| | 3 (8) | `activate_bit3` | building |
| `cobStateFlags` | 0, 1, 2, 3 | `bit0` to `bit3` | script flags |
| `netDirtyFlags` | 2 (4) | `dirty` | the unit is dirty for the network |
| `zBufferFlag` | 0 | `zBufferBit0` | from the type |

**What the load writes.** These are written by the load slots only (section 4, "The load slots"), once while a
match loads, and the tick slots read them:

- **The unit types**: `Game.defs`, `Game.unitDefCount` and `Game.unitDefCountBits` (the number of bits of
  `unitDefCount`), the records of `UnitDef` (585 bytes) of which the load writes every field the load slots below
  name, `Game.unitDefEnumDirty` (1 at the end) and `Game.loadPctUnits` (100 at the end).
- **The movement classes**: `SimGlobals.g_movementClasses`, 32 `MovementClass` records of 16 bytes (`kit:layout.json`,
  `MovementClassTable`); a class with `name` 0 is undefined. `name` is a linear address of a NUL-ended copy in the
  load region (ABI 7.1 and 18.4), the other fields are numbers.
- **The model table**: `Game.types`, a block offset to `unitDefCount` 32-bit words; word *k* is the linear address
  of the loaded 3D model of the unit type *k* (word 0 is 0), as ABI 7.1 and 18.7 say.
- **The category masks**: each a `UnitTypeSet` of 64 bytes (16 words), a block allocation, that `UnitDef.categories`
  and `UnitDef.weaponCategories` point at (a block offset).
- **The lists of what builders build**: a type with `canbuild` has `UnitDef.ids` (a block offset to 30 16-bit unit
  type ids) and `UnitDef.count` (how many hold a type); other types have both 0. And `UnitDef.yardmap`, a block
  offset to `footprintx` times `footprintz` bytes for a type that does not move, else 0.
- **The download menus**: `Game.buildListCount` and `Game.buildLists`, a block offset to `buildListCount`
  `BuildMenuPage` records of 189 bytes (`count`, then 5 `BuildMenuEntry` of 37 bytes: `typeId` 16 bits, `page`,
  `slot`, then `name` of 33 bytes).
- **The unit table of the match**: `Game.poolCount`, `Game.unitsPerPlayer`, `Game.units`, `Game.unitsEnd`,
  `Game.list_1435f` (the hot units, 16-bit words), `Game.hotRadar` (the hot radar units, 10-byte `HotRadarSlot`
  records), `Game.focusUnitId`, bit 1 of `Game.autoFollowFlags_14373`, and in each `Unit` record, `id`, `def`,
  `player`, `playerIndex` and `group`; in each `Player` its slice (`unitsBegin`, `unitsEnd`, `firstIndex`,
  `lastIndex`).
- **The custom keys**, with the `mods` feature and a mod set other than the base set: the unit custom-key table,
  the custom-key lists and their texts in the custom-key area of the mod region, and the mod region's word `unitCustomKeys` (section 4, "The
  custom keys").
- **The module's own tables**, outside the block, which no other subsystem reads: the table of category names
  (below, "The category names"), the copies of the files the load reads (freed by no one), and the names of the
  movement classes.

**The players' counters**: `Player.unitCount` (unsigned 16-bit), `unitsCreated` (32-bit), `kills`, `losses`,
`commanderKills`, `commanderLosses` (signed 16-bit), `rank` (8-bit) and bit 0 of `flags`.

**`Game.f14353`**, the count of unit heads (32-bit; `UpdateAllUnits` makes it 0 and each head adds 1), bit 4 (0x10) of
`Game.flags_37ebe`, and `Player.syncTick` (32-bit; `UpdateAllUnits`, in a network game).

**The factory index**: `SimGlobals.g_factoryIndex`, a block offset to a `FactoryIndex` (240 bytes, 0 until the
first `CreateFactoryIndex`), whose `players[p]` (`FactoryIndexEntry`, 24 bytes) is player *p*'s: `live` (1 while
the player has an index), `lastTick` (the tick of its last refill, unsigned) and `factories`, a vector of unit
block offsets. The vector is 16 bytes: bytes 0 to 3 are 0, then three block offsets, *first* (the storage, 0 for
none), *last* (one past the last element) and *end* (one past the room), each 0 when there is no storage (K6).
Its storage is a `services.SimAlloc` allocation of 4 bytes per element of room. The recordings write a vector as
`[<length>/<room>] Unit#a,Unit#b`.

**References** (`PathOrderAttach`, 16 bytes, in memory the caller owns): `owner` (the unit it points at, or 0),
`next` (the next reference of that unit's list, or 0) and `value` (the order that listens, or 0). A unit's `head`
starts its list: `head`, then each reference's `next`, until 0. Bytes 0 to 3 are the class word, the entry `PathOrderAttach` of the class word table
(`kit:layout.json`, `class_words`; `kit:docs/module-abi.md`, section 7.1), which `UnitRefInit` writes.

**A unit's model state** (`ModelState`, made by scripts' imports): the module writes its `owner` (a unit
without a script) and its `bitmap` (made 0), and stores the state in `u.state`.

### Read

`Game`: `ticks`, `netGameFlags`, `players`, `width`, `height`, `seaLevel` (unsigned 8-bit), `mapFlags`, `playerIndex`, `localPlayer`,
`commanderDeath`, `windDirection`, `windSpeed`, `windEnabled`, `unitDefCount`, `defs`, `types`, `cells`,
`features`, `players_1b63` (the 11 `Player` records; `Game.players` is the first 10), `sideDefs`. `Player`:
`active`, `type`, `index`, `id`, `info`, `allied`, `shareVision`, the slice; of a unit also `script` and `motion`. `PlayerInfo`: `side`, `bit6`.
`SideDef`: `commander`. `UnitDef` (the type *d*): `unitname`, `id`, `hp`, `maxHealth`, `buildtime`,
`energyCost`, `metalCost`, `healtimeUnsigned`, `buildangleUnsigned`, `origin`, `footprintx`, `capacity`,
`transportcapacity`, `draft`, `range`, `modelMaxY`, `modelMaxYHigh`, `maxwaterdepth`, `minwaterdepth`,
`maxvelocity`, `mobile`, `maxThisUnit`, `corpseUnsigned`, `buildMenuPageCount`, `windgenerator`, `data` (the
unit type's script, load data), `ids`, `flags1`, `flags2`. `Cell.height`; `Feature.dead`; `UnitMotion.speed`
and `UnitMotion.lastMoveTick` of `u.motion` (movement's record); `Game.types[t]`, the unit type's model (an
`Object3do`, load data: `firstFace`, `vertices`, `faces`, and of the face `PieceFrame.indices`).

What the load reads, besides the files it names (section 4): `Game.defs` and `Game.unitDefCount` (the table the
engine's load of the unit files made, below), `Game.maxUnitsSetting` (unsigned 16-bit), `Game.players` (the 10 `Player`
records: `index` 8-bit, `id` 32-bit unsigned, `unitsBegin`, `unitsEnd`) and `Game.weapons` (the 256 `WeaponDef`
records, only the address of record 0, the block offset of the field itself). Before `LoadUnitTypes` the table of
unit types is as the engine's load of the unit files left it: `unitDefCount` is the number of unit files plus 1, record 0 is
the type `None` (`unitname` `None`, `flags1` 0x00800000, every other field 0) and record *i* from 1 holds the
`name`, `unitname`, `objectname`, `side`, `aiWeight`, `aiLimit` (texts), `id` *i*, `maxThisUnit` −1, `flags1`
0x00800000 (a type of 3.1c's version, or the load does not keep it) and `flags2` with `norestrict` and `wacky` as the
file says; the other fields are 0. The file's order of the records is that of a listing of the `units` directory.

The bits of the type's words that the module reads:

| Word | Value | Meaning here |
| --- | --- | --- |
| `flags1` | 0x3 (bits 0 and 1), 0xc (bits 2 and 3) | the type's movement and fire stances |
| | 0x10 | `initCloaked` |
| | 0x40, 0x200 | `canbuild` and bit 9: together, a factory with a pad |
| | 0x80, 0x200, 0x10000 | read into `zBufferBit0`, `cargoSelectable` and `armed` |
| | 0x800 | `flying` |
| | 0x1000 | bit 12: the unit floats (and, with its movement, hovers) |
| | 0x40000 | bit 18: switched on when finished |
| | 0x80000, 0x100000 | bits 19 and 20: the unit moves on the water, over the water |
| | 0x200000 | bit 21: can repair under the sea |
| | 0x800000 | bit 23: the type can be created |
| | 0x1000000 | bit 24: isfeature (Terms); and a wreck under the sea does not sink |
| `flags2` | 0x100 | can transport |
| | 0x200 | can repair |
| | 0x400 | can reclaim |
| | 0x1000 | cannot be reclaimed |
| | 0x80000 | cannot be loaded |

### Between ticks

Everything is in the block: the unit table, the players' counters, the factory index and its vectors, the
references. The module keeps nothing in its window between calls of the tick slots; what the load keeps (the table of category names, section 4) is written during the load alone, before the statics are hashed (ABI 12), in its statics, and read by the load's own slots (`LoadUnitTypes`). `rng.seed`, the state of
`services.RandomInt`, is the engine's.

## 4. Behaviour

Within one call, only the order of import calls is observable. The block writes are compared at the end of the
call, so the order they are listed in carries no meaning. Every `Emit` of this section is an import call and
keeps its place in the order.

### Definitions

- *u*, *t*, *b*: units; *d* is `u.def`; *P* is `u.player`. *P* is **simulated** when `P.active` ≠ 0 and `P.type`
  is 1 or 2 (player types 1 and 2, Terms). A unit is **alive** when `flags` has 0x10000000 and **dying** when it
  has 0x4000.
- **A unit offset is valid** when it is 0 or the block offset of a record of the unit table.
- **Cell(p, f)**, the cell of a position *p* for a footprint *f*: (`(p.x − f.x × 0x80000 + 0x80000) >> 20`,
  `(p.z − f.y × 0x80000 + 0x80000) >> 20`), each kept to its low 16 bits, signed; `f.x` and `f.y` are
  sign-extended and the arithmetic is 32-bit, wrapping, with arithmetic shifts.
- **Commander(u)**: `Game.sideDefs[P.info.side].commander` equals *d*.`unitname` with `_strcmpi` (case-insensitive,
  the kit's runtime `strcmpi`).
- **Speak(u, k)**, **Speak(u, k, f)**: when *u* is alive and not dying, `RecordSimEvent` of
  `SIM_EVENT_UNIT_SPEECH` with flags *f* (0 when not given) and the three arguments `u.id`, *k*, 0.
- **Event(kind, args)**: `RecordSimEvent` of the kind with flags 0 and the arguments.
- **Simulated(u)** below means *u*'s *P* is simulated.

**Bits(u, m, s)**, the activation bits under a mask: *o* = `activateFlags`; *n* = *o* with the bits of *m*'s low
byte set when *s* ≠ 0, cleared when *s* is 0; `activateFlags` becomes *n*. When *n* = *o* nothing else happens.
Otherwise, with *g* the bits gained and *l* the bits lost, in order:

1. *g* has 1: START(u, `"Activate"`, 0), then Speak(u, 3);
2. *l* has 1: START(u, `"Deactivate"`, 0), then Speak(u, 4);
3. *g* has 8: START(u, `"StartBuilding"`, 0);
4. *l* has 8: START(u, `"StopBuilding"`, 0);
5. *g* has 4: Speak(u, 14), then STATUS(u, r.`value`, 0x10000) for each reference *r* of *u*'s list whose `value`
   is not 0, in list order (each `next` read after the effect before it);
6. *l* has 4: Speak(u, 15);
7. Event(`SIM_EVENT_SELECTION_ORDERS_DIRTY`, [`u.id`]);
8. when Simulated(u): `network.SendActivateFlags(u)`.

**Height(u)**: when `flags` has 0x10000 or *d*.`flags1` has 0x1000: 0x10000 is cleared from `flags`; then, only
when `u.motion` is not 0 and `flags & 3` is 1:

| *d*.`flags1` | `pos.y` becomes |
| --- | --- |
| has 0x100000, and 0x1000 | max(*h*, `seaLevel` − *d*.`draft`) × 65536, *h* = `map.GetGroundHeight(&u.pos)` |
| has 0x100000, not 0x1000 | *h* × 65536, *h* = `map.GetGroundHeight(&u.pos)` |
| has 0x80000, not 0x100000 | (`seaLevel` − *d*.`draft`) × 65536 (no import) |
| neither | Align(u) (no import) |

**Align(u)**, putting a unit on the ground from its model: *M* is `Game.types[u.unitDefIndex]`, the address of
the unit type's model as the engine loaded and relocated it (load data outside the block: `kit:docs/replay-format.md`,
"Load inputs"), whose `vertices`, `faces` and `indices` are addresses in the module memory; when
*M*.`firstFace` < 0, nothing. Otherwise *F* is the face `M.faces[M.firstFace]` (32-byte `PieceFrame` records),
and for each corner *k* = 0 to 3, *v* is the `Vec3` `M.vertices[F.indices[k]]` (`indices` 16-bit unsigned):

- (*rx*, *rz*) = Rot(`heading`, *v.x*, *v.z*);
- *wx* = (*rx* + `pos.x`) >> 16 and *wz* = (`pos.z` − *rz*) >> 16, each kept to signed 16 bits and then
  sign-extended; *gx* = *wx* >> 4 and *gz* = *wz* >> 4 as unsigned 32-bit numbers, *fx* = *wx* & 15, *fz* = *wz* & 15;
- when *gx* ≥ `Game.width` − 1 or *gz* ≥ `Game.height` − 1 (unsigned), Align stops at once and writes nothing;
- with *H*(x, y) the `Cell.height` of the cell `y × width + x`: *A* = *H*(gx, gz) + ((*H*(gx+1, gz) − *H*(gx, gz))
  × *fx*) / 16 and *B* = *H*(gx, gz+1) + ((*H*(gx+1, gz+1) − *H*(gx, gz+1)) × *fx*) / 16; *h_k* = *A* + ((*B* − *A*)
  × *fz*) / 16;
- when *d*.`flags1` has 0x1000 and *u* is alive and not dying, *h_k* becomes max(*h_k*, `seaLevel`) + Bob(u, k).

Then, with *a* = (*h_0* + *h_1*) / 2 and *c* = (*h_2* + *h_3*) / 2: `pos.y`'s high 16 bits (`yWhole`) become (*a* +
*c*) / 2 (its low 16 bits stay), `pitch` becomes A(*c* − *a*, |*z_0* − *z_3*| >> 16) and `bank` A(*h_0* − *h_1*,
|*x_0* − *x_1*| >> 16), where *x_k*, *z_k* are corner *k*'s *v.x*, *v.z* before the rotation and the shifted value
is kept to signed 16 bits.

**Bob(u, k)**, the hover's bob: *p* = ((`Game.ticks` & 31) + 8*k*) × 2048 + `hoverBobPhase`, kept to 16 bits; *s* =
*d*.`maxvelocity` / 2; *q* = min(`u.motion`'s `speed`, *s*); *w* = (*q* × 65536) / *s*; *m* = 2 − ((2*w*) >> 16); *n*
= min(`Game.ticks` − `u.motion`'s `lastMoveTick`, 60), unsigned; *m* becomes *m* − (*m* × *n*) / 60, the product and
quotient unsigned; Bob is SC(*p*, *m*).

**Place(u, pos, mode)**: *c* = Cell(pos, `footprint`). When *c* = `cell` and *mode* = `flags & 3`: `pos` becomes
*pos*. Otherwise, in order: MAP_REMOVE(u); then `pos` becomes *pos*, `cell` *c*, and `flags`' bits 0 and 1 *mode*
& 3; then MAP_ADD(u), LOS_UPDATE(u). Either way `flags` then gains 0x10000, after the imports.

**Attach(u, t, piece, mode)**, *t* a unit or 0, *piece* and *mode* signed 8-bit: nothing unless *u* is alive,
`flags` lacks 0x20000000, `cargo` is 0, and *t* is 0 or (*t* alive, *t* ≠ *u*, `t.carrier` 0). Then, in order:

1. `network.SendAttach(u, t, piece, mode)`, both sign-extended;
2. when `carrier` is not 0, *u* leaves its carrier's list: the link that held *u* (the carrier's `cargo`, or the
   `cargoNext` of the unit before it) takes *u*'s `cargoNext`; when `carrier` is 0, UNLINK_BUCKET(u);
3. `transportPiece` becomes *piece*'s byte; with *t*: `carrier` becomes *t*, `cargoNext` *t*'s `cargo`, `t.cargo`
   *u*, and `flags` bit 17 is set when *piece* is −1 and cleared otherwise; without *t*: `carrier` and
   `cargoNext` become 0, bit 17 is cleared, and PREPEND_BUCKET(u);
4. MOVE_MODE(u, *mode*'s byte, 0 to 255);
5. when Simulated(u) and *t* is not 0 and `t.def.flags1` lacks 0x200: BE_CARRIED(u);
6. Event(`SIM_EVENT_DESELECT_IF_INELIGIBLE`, [`u.id`]).

**Finish(b, t)**, builder *b* (or 0) finishes *t*: nothing unless *b* is not 0 and alive, `b.def.ids` is not 0,
and *t* is alive. Then `t.state`'s `bitmap` becomes 0, `t.buildLeft` 0.0, `t.flags` gains 0x2000; and in order:

1. when Simulated(t): Event(`SIM_EVENT_GUI_CHANGED_IF_SCREEN`, [0]) when `t.flags` has 0x20000000; otherwise,
   when `t.carrier` is not 0, Attach(t, 0, −1, 1);
2. when `t.def.flags1` has 0x40000: Bits(t, 1, 1);
3. Event(`SIM_EVENT_BUILD_MENU_UPDATE`, [`b.id`]);
4. when `t.def.flags1` has 0x1000000: `t.lastDamageType` becomes 7 and `t.flags` gains 0x4000;
5. when Simulated(t): `network.SendBuilderLink(b, t)`.

Then, when `b.flags` or `t.flags` has 0x10, `Game.flags_37ebe` gains 0x10.

**Build(b, u, x)**, *x* a float, the result 0 or 1: with *L* = `buildLeft` (a float), *T* = *d*.`buildtime`, *D* =
*d*.`maxHealth`:

- *L* = 0.0: the result is 0, nothing written, no import.
- otherwise, when *x* ≥ 0, `netDirtyFlags` gains 0x8000; then *x* = 0.0 gives 0 and nothing else. Otherwise (the
  arithmetic is in section 5): *N* = the new build progress left, *S* = *L* − *N*, *E* = *d*.`energyCost` × *S*,
  *Mc* = *d*.`metalCost` × *S*, *hp* = Tr(*L* × *D*) − Tr(*N* × *D*).

| Case | Imports in order | Writes | Result |
| --- | --- | --- | --- |
| *x* < 0 | ECON_INCOME(u, −*Mc*); DAMAGE(u, u, 30000, 9) when *N* ≥ 1.0; then Finish(b, u) when *N* = 0.0 | `health` max(*hp* + `health`, 0), `buildLeft` *N*, `flags` gains 0x2000 | 0 |
| otherwise (*x* > 0, or a NaN), `economy.RequestGranted(b, 3)` gives non-zero | that call; ECON_REQUEST(b, 3, *E*, *Mc*); Finish(b, u) when *N* = 0.0 | `health` min(*hp* + `health`, *D*) (Q2), `buildLeft` *N*, `flags` gains 0x2000 | 1 |
| otherwise, it gives 0 | that call; ECON_REQUEST(b, 3, *E*, *Mc*) | nothing | 0 |

`netDirtyFlags`, when it is written (*x* ≥ 0, so not for a NaN), is written before every import; a row's other writes come after its first effect (ECON_INCOME,
or ECON_REQUEST) and before the rest. `health` keeps the low 16 bits of the value. ECON_REQUEST's `player` is
*b*'s `playerIndex`.

**Repair(b, u, x)**, the result 0 or 1, with *D* = *d*.`maxHealth` read as a signed 32-bit number and *T* =
*d*.`buildtime`: when `health` ≥ *D* (a signed comparison) the result is 0, with no import. Otherwise *n1* =
min(Tr(((*D* × *x*) − 1) / *T* + 1), 1) and
*n2* = min(Tr(((*d*.`energyCost` × *x*) − 1) / *T* + 1), 1) (section 5), and in order:
`economy.RequestGranted(b, 1)`; ECON_REQUEST(b, 1, float(*n2*), 0); when the request gave non-zero,
DAMAGE(b, u, *n1*, 10) and the result is 1; otherwise the result is 0. The module writes nothing. The damage
is of kind 10 (Terms), and the recordings show its subscriber's write as an `m Unit#N.health` line after it.

**Create(p, ty, pos, fin, mode, id)**, *p* a player index (0 to 255), *ty* a type index (0 to 65535), *id* a
unit id or 0, the result a unit or 0. *Pl* is `Game.players_1b63[p]` and *d* = `Game.defs[ty]`. The result is 0,
with nothing written and no import, when:

- *ty* is 0, or *d*.`flags1` lacks 0x800000;
- *d*.`maxThisUnit` is not −1 and the units of *Pl*'s slice whose `unitDefIndex` is *ty* number at least
  `maxThisUnit`;
- *id* is 0 and every record of *Pl*'s slice holds a unit;
- *id* is not 0 and record *id* is outside *Pl*'s slice, or holds a unit.

Otherwise *u* is the record *id*, or for *id* 0 the first record of *Pl*'s slice that holds no unit. *f* is
*d*.`origin`, *S* the address *d*.`data` holds, which is the unit type's compiled script in scripts' own layout (units
only tests it for 0; scripts reads it from the type, ABI section 18.7), and *M* the unit type's model, the
address `Game.types[ty]` holds (both load data, addresses of the shared memory: ABI section 7.1). The stages below come in
order; in each, the writes are made before its imports, so a synchronous subscriber of an effect sees the writes
of its stage and of the stages before it. A bit of `flags` not named keeps its value.

1. `unitDefIndex` *ty*, `def` `Game.defs[ty]`, `footprint` *f*, `pos` *pos*, `cell` Cell(*pos*, *f*);
   `buildLeft` 0.0 and `health` *d*.`hp` (the low 16 bits of `maxHealth`, which `kit:layout.json` gives at the same
   offset) when *fin* ≠ 0, else `buildLeft` 1.0, `health` 0 and
   `unfinishedInitZero` 0; `healthPercent`, `prevHealthPercent`, `activateFlags`, `workTime` and `pitch` 0;
   `cobStateFlags` bits 0 to 3 cleared; `zBufferFlag` bit 0 *d*.`flags1` bit 7; `flags`: bits 0 and 1 become 1,
   bit 28 set, bit 29 set when *d*.`mobile` is 0 and cleared otherwise, bit 14 cleared, bit 31 *d*.`flags1` bit 16,
   bit 30 *d*.`flags1` bit 9, bits 2, 3, 4, 10, 11 and 17 cleared, bits 5 and 16 set. Then
   `RandomInt(d.buildangleUnsigned)` gives *r1*.
2. `heading` *r1* + 0x8000 − *d*.`buildangleUnsigned` / 2 (low 16 bits), `bank` 0. SIGHT_RESET(u).
3. `recentlyDamagedTimer` and `postTransferHoldoff` 0; `flags` bit 9 set when `u.player.index` is
   `Game.playerIndex` and cleared otherwise, bit 8 cleared. For *w* = 0, 1, 2: TGT_RESET(u, w), RELEASE(u, w).
4. `netDirtyFlags`, `killCount` and `attacker` 0, `lastAttackerSlot` 10; `flags` bits 18 and 19 *d*.`flags1` bits 0
   and 1, bits 20 and 21 *d*.`flags1` bits 2 and 3, bit 11 *d*.`flags1` bit 4, bits 26 and 27 0, bits 22 and 23 3
   when *d*.`buildMenuPageCount` > 1 and 0 otherwise, bits 24 and 25 0; `owner` `Game.players[u.playerIndex]`.
   ECON_RESET(u).
5. `transportPiece` 255. `RandomInt(65536)` gives *r2*; `hoverBobPhase` *r2*. SQUAD(u, 0).
6. When *S* is not 0: `scripts.NewUnitScript(u)` (which writes `u.script`), `scripts.SetCob(u.script, d)`,
   `scripts.CreatePlayerObjectState(M, d, u)` (its result becomes `u.state`), `scripts.SetObjectState(u.script,
   u.state)`, START(u, `"Create"`, 1). When *S* is 0: `u.script` 0, `scripts.CreateObjectState(M)` (its result
   becomes `u.state`), and that state's `owner` becomes *u*. Either way the state's `bitmap` becomes 0 after these
   imports.
7. INIT_SLOTS(u), `economy.UpdateMetalExtraction(u)`; when *d*.`mobile` is 1, MOVE_NEW(u) (which gives the unit
   its `motion`), and then `heading` *d*.`buildangleUnsigned`.
8. `flags` bits 0 and 1 *mode* & 3. Height(u), with its import.
9. MAP_ADD(u), `network.SendNewUnit(u)`.
10. When *fin* ≠ 0, in order: `network.SendBuilderLink(u, u)` when *d*.`mobile` is 0; Bits(u, 1, 1) when
    *d*.`flags1` has 0x40000; `lastDamageType` 7 and `flags` gains 0x4000 when *d*.`flags1` has 0x1000000.
11. LOS_REVEAL(u); *Pl*'s `unitCount` and `unitsCreated` each add 1; CREATED(u).

The result is *u*.

**Death(u, k)**, unit *u* dies with kill type *k* (Terms), with the severity *v*, the wreck level *w* and the
network id *e* that Kill gives it. *A* is `u.attacker`, and *C* is Commander(u). In order:

1. EYEBALL(u) when `P.index` = `Game.playerIndex`;
2. `services.FindSlotByDpid(e)` gives *s*; `lastAttackerSlot` becomes *s* (its low byte);
3. DIED(u), STOP(u), Event(`SIM_EVENT_REMOVE_UNIT_SPEECH`, [`u.id`]), SQUAD(u, −1), REMOVE_SHOTS(u);
4. when `carrier` is not 0: Attach(u, 0, −1, 1);
5. while `cargo` is not 0: DAMAGE(*A*, `cargo`, 30000, 3 when *k* is 3, else 6), then Attach(`cargo`, 0, −1, 1);
6. MAP_CLEAR(u); LOS_REMOVE(u) when `Game.mapFlags` has 2;
7. the credit (below), with its writes and imports;
8. when *k* is 5 and *A* is not 0: ECON_INCOME(A, *Rm*) with *Rm* the metal of the finished part (section 5);
9. when *v* > 0 and `buildLeft` is 0.0: DETONATE(u, 1 when *k* is 3, else 0);
10. when *w* > 0: Wreck(u, w, *k* ≠ 7);
11. the references: while `head` is not 0, for the reference *r* at `head`: STATUS(u, r.`value`, 8) when
    `r.value` is not 0; then, when `r.owner` is still *u*, *r* is taken out of *u*'s list and its `owner` and
    `next` become 0. A reference whose `owner` is no longer *u* after the effect and that is still at `head`
    has no defined result in the reference (it is met again for ever); the module takes it out of the list as
    for any other, with no effect (ozgb/btm#25);
12. when `script` is not 0: `scripts.DeleteScript(script)`, then `script` becomes 0; when `state` is not 0:
    `scripts.FreeObjectState(state)`, then `state` becomes 0;
13. when `motion` is not 0: MOVE_DESTROY(u);
14. `unitDefIndex` becomes 0, `def` `Game.defs[0]` (its block offset), `flags` loses 0x10000000 and 0x30, and
    `P.unitCount` drops by 1; when it is now 0: `mission.GetGameType()`, then Event(`SIM_EVENT_PLAYER_LEFT`,
    [`P.id`]) when it gave 3; then `mission.GetGameType()` again, then Event(`SIM_EVENT_FORCES_DESTROYED`,
    [`P.index`]) when it gave 2.

`attacker` keeps *A*.

**The credit**, with *s* the slot above and *L* = `Game.players[s]` when *s* ≠ 10:

| *k* | Credited when | Writes |
| --- | --- | --- |
| 1, 6, and 5 when *s* ≠ 10 and *s* ≠ `u.playerIndex` | always | `P.losses` + 1; when *s* ≠ 10, `buildLeft` is 0.0 and `u.playerIndex` ≠ *s*: `L.kills` + 1; when *C*: `L.commanderKills` + 1 (when *s* ≠ 10) and `P.commanderLosses` + 1; when *A* is not 0, `buildLeft` is 0.0 and `u.playerIndex` ≠ *s*: `A.killCount` + 1 |
| 3 | `Game.players[Game.localPlayer].shareVision[P.index]` is 0 | `P.losses` + 1; when *C*: `P.commanderLosses` + 1 |
| any other (5 otherwise; 4, the damage of SEND and CAPTURE; 8, KILL_ALL and RELOAD_TYPE; 9, Build's full refund) | never | none |

The writes are made before the imports. Imports of a credited kill, in order: Event(`SIM_EVENT_CD_ACTIVITY`, [5, *s*, *s*]) when *k* is not 3 and *s* =
`Game.localPlayer`; then, when *s* ≠ 10: the rank pass, then Event(`SIM_EVENT_SCORE_FLASH`, [*s*, `P.index`]).

**The rank pass** runs when *L*.`active` ≠ 0, *L*.`type` is 1, 2 or 3, *L*.`index` ≠ 10, the game type is 3 or 2,
and *L*.`rank` > 0. The game type is `mission.GetGameType()`, called once when it gives 3 and a second time
otherwise; when *L* fails a test before it, there is no call (*L*'s tests are made in the order given and the
game type comes after `index`). With *K*(x) = x.`commanderKills` when `Game.commanderDeath` is 2 and x.`kills`
otherwise, *best* is the least of *L*.`rank` and the `rank` of each player 0 to 9 whose `type` ≠ 0, whose `info.bit6` is 0
and whose *K* is below *K*(L). When *best* < *L*.`rank`: each player 0 to 9 whose
`rank` is at least *best* and below *L*.`rank` (as it was) has `rank` + 1; *L*.`rank` becomes *best*; and when
*best* is 0, Event(`SIM_EVENT_PLAYER_TOOK_LEAD`, [*L*.`index`, *K*(L)]).

**Wreck(u, w, smoke)**: *f* = *d*.`corpseUnsigned`; *w* − 1 times, *f* becomes `Game.features[f].dead`, each step
made only when *f* is below 0xfffb before it (when it is not, nothing happens and no further `dead` is read).
When the final *f* ≥ 0xfffb, nothing happens. Otherwise *c* =
`los_radar.GetMapCell(cell.x, cell.y)` (sign-extended); when *c* is 0, nothing more. Otherwise
`map.GetGroundHeight(&u.pos)` gives *h*, and the placement *Q* is a `FeaturesPlace` with `x` and `z` the cell's
column and row (*i* mod `Game.width` and *i* / `Game.width`, *i* the index of *c* in `Game.cells`, 13 bytes a
cell), `feature` *f*, `flags` 3, `owner` `playerIndex`, `pos` `u.pos`, `rot` `bank`, `heading`, `pitch` (bank
and pitch sign-extended, heading zero-extended):

| *h* | Imports | Smoke |
| --- | --- | --- |
| ≤ `seaLevel` | *Q* with `flags` gaining 4 (`FEATURES_SINK`) unless *d*.`flags1` has 0x1000000, placed by `features.Place` with *Q*'s address | when *smoke* and `Place` gave 0 |
| > `seaLevel` | PLACE(*Q*) | when *smoke* |

`features.Place` is a synchronous call into features: the module writes *Q* (a `FeaturesPlace`, 48 bytes) into its own
memory and passes its address; the answer is 1 when the feature took a spot of the pool, else 0 (`kit:interfaces/features.h`).
The smoke is Event(`SIM_EVENT_SMOKE`, [`pos.x`, `pos.y`, `pos.z`, 15, 900, 9]), after the placement.

**Kill(u, k)**, the death of *u* with kill type *k*: nothing unless *u* is alive. *C* = Commander(u); when *C*,
`P.flags` loses bit 0. The severity *v* and the wreck level *w*:

| Case | *v*, *w* |
| --- | --- |
| *k* is 7 | 0 and 1 |
| *k* is 4, 5 or 9, or `health` > 0 | 0 and 0 |
| otherwise | *v* = clamp((Uq(−100 × `health`, *d*.`maxHealth`) + `prevHealthPercent`) / 2, 1, 100); then `scripts.QueryScript(script, "Killed", &v, &w, 0, 0)` with *w* 0, which may change *v* and *w*; its result is ignored; the call is made with `script` as it is, 0 included |

Uq(*a*, *b*) is the unsigned 32-bit quotient of *a* and *b*, read back as a signed number. Then *w* becomes 0 when
`buildLeft` is not 0.0. In order:

1. the `QueryScript` of the table, when it runs;
2. `services.GetSlotDpid(lastAttackerSlot)`, giving *e*;
3. when Simulated(u): `network.SendUnitKilled(u, v, w, k)`;
4. Death(u, k);
5. when *C*, `Game.commanderDeath` ≠ 0 and Simulated(u): Event(`SIM_EVENT_POP_TO_GAME_LAYOUT`, [1]), then
   KILL_UNITS(`playerIndex`).

### `Apply(event, size)`

The result is 0, with nothing written and no import, when *size* < 8; when `kind` is none of 352 to 367 and 384
to 398; when *size* is smaller than the kind's payload (section 2); for UNLINK, when `ref` is 0; for every kind
but UNLINK, CREATE, KILL_ALL and RELOAD_TYPE, when `unit` is 0; for SEND and CAPTURE, when `player` is 10 or more
(read unsigned). The limits of ozgb/btm#25 (the contract of `kit:docs/module-abi.md`, 9.3: a malformed argument
changes nothing and does not trap): the reference
has no defined result for the cases below, and the module's answer to each is outcome 0 with nothing written and
no import:

- a `unit`, `target`, `builder` or `attacker` that is not a valid unit offset, or a `ref` that is not the block
  offset of a reference in its `owner`'s list (when its `owner` is not 0);
- CREATE with a `player` (its low byte) above 10, or a `type` (its low 16 bits) at or above `Game.unitDefCount`;
- RELOAD_TYPE with a `type` at or above `Game.unitDefCount`;
- REPAIR with `builder` 0 when the unit's `health` is below its `maxHealth` (signed, as Repair compares them);
- any kind whose unit is not alive where the table below reads its `state` or its script (FINISH_CONSTRUCTION
  with a `state` of 0).

*u* is the event's `unit`. Otherwise, by kind:

| Kind | What happens | Outcome |
| --- | --- | --- |
| SET_STATE_BITS | Bits(u, `mask`, `set`) | 1 |
| SET_FLAGS | `flags` becomes (`flags` & ~`clear`) \| `set` | 1 |
| SET_NET_DIRTY | `netDirtyFlags` becomes (`netDirtyFlags` & ~`clear`) \| `set`, low 16 bits | 1 |
| SET_WORK_TIME | `workTime` becomes `until` | 1 |
| SET_POSITION | Place(u, `pos`, `mode`) | 1 |
| ATTACH_TO_PIECE | Attach(u, `target` or 0, `piece`'s low byte, `mode`'s low byte), both read signed | 1 |
| FINISH_CONSTRUCTION | Finish(`builder` or 0, u) | 1 |
| BUILD_DECAY | Build(u, u, *x*) with *x* the decay of section 5 | 1 |
| REPAIR | Repair(`builder`, u, `amount`) | 1 |
| UNLINK | the reference *r* at `ref`: when `r.owner` is not 0, *r* is taken out of that unit's list (the link that held it takes `r.next`), and `r.owner` and `r.next` become 0 | 1 |
| SET_STANCE | for each bit of `fields`: 1, `flags` bits 18 and 19 become `moveOrder` & 3; 2, bits 20 and 21 `fireOrder` & 3; 4, `group` becomes `group` | 1 |
| SET_ANGLES | for each bit of `fields`: 1, `bank` becomes `bank`'s low 16 bits; 2, `heading` `heading`'s; 4, `pitch` `pitch`'s | 1 |
| SET_BUILD_STATE | `buildLeft` becomes `buildLeft`; `health` `health`'s low 16 bits | 1 |
| TURN | `heading` becomes `heading` + `delta`, low 16 bits; `flags` gains 0x10000 | 1 |
| MOVE | `pos` becomes `pos`; `flags` gains 0x10000 | 1 |
| CHANGE_CELL | `pos` becomes `pos`; `cell` (`cell[0]`, `cell[1]`), each the low 16 bits; `flags` bits 0 and 1 `mode` & 3 | 1 |
| SET_MOVED | `flags` bit 16 becomes `moved` & 1 | 1 |
| SFX_OCCUPY | Occupy(u) (below) | 1 |
| SCRIPT_VALUE | by `which`: 1, Bits(u, 1, `value`); 5, 6 and 19, `cobStateFlags` bit 0, 1 and 3 become `value` & 1; 20, Bits(u, 2, `value`); any other, nothing; then, for every `which`, `netDirtyFlags` gains 4 | 1 |
| NOTIFY_REFS | STATUS(u, r.`value`, `event`) for each reference *r* of *u*'s list whose `value` is not 0, in list order (each `next` read after the effect before it) | 1 |
| ATTACKED_SPEECH | `orders.GetOrderFlags(u)` gives *o*; when *o* lacks 0x80 (order flag 0x80, Terms) and (`lastAttackerSlot` ≠ `playerIndex` or `lastDamageType` is 1): Speak(u, 2, 1) | 1 |
| MARK_DAMAGED | `recentlyDamagedTimer` becomes 240 | 1 |
| DAMAGE_RECORD | `lastDamageType` becomes `damageKind`'s low byte; when `attacker` is not 0, `lastAttackerSlot` becomes the attacker's `playerIndex` and `attacker` the attacker | 1 |
| SET_HEALTH | `health` becomes `health`'s low 16 bits; when `dying` is 1, `flags` gains 0x4000 | 1 |
| KILL | `selfDestruct` 0: DAMAGE(u, u, 30000, 3). Otherwise: DETONATE(u, 1), `flags` gains 0x4000, Kill(u, 3) | 1 |
| SEND | *T* = `Game.players[player]`; `flags` loses 0x10 and `postTransferHoldoff` becomes 150, then `network.SendOwnershipTransfer(u, T)` and DAMAGE(0, u, 30000, 4) | 1 |
| CAPTURE | Capture (below) | 1, or 0 |
| CREATE | Create(`player`'s low byte, `type`'s low 16 bits, `pos`, 1, 1, 0) | 1 when it gave a unit, else 0 |
| KILL_ALL | Kill(*x*, 8) for each record *x* from `Game.units` to `Game.unitsEnd`, in table order, whose `unitDefIndex` is not 0 when it is reached | 1 |
| RELOAD_TYPE | with *ty* = `type`'s low 16 bits read signed, when *ty* ≠ 0: Kill(*x*, 8) for each record *x* from `Game.units` to `Game.unitsEnd` whose `unitDefIndex` read signed is *ty*; then the type's reload, which is the engine's (K8) | 1 |
| FORGET_ATTACKER | `lastAttackerSlot` becomes 10, `attacker` 0, and `flags` gains 0x4000 (Q6) | 1 |

**Occupy(u)**, the water state: *y* = `pos.y`'s high 16 bits (signed), *s* = `seaLevel`, *o* = the `sfxOccupy`
word. When `flags & 3` is 1 or 2: when *y* > *s* the new state *n* is 4; otherwise *n* starts as *o*, becomes 1
when *y* − *s* > −5, then 2 when *d*.`draft` + *y* = *s*, then 3 when *d*.`modelMaxYHigh` + *y* < *s* (each later
test wins). When `flags & 3` is neither, *n* is 0. When *n* ≠ *o*: START_ARG(u, `"setSFXoccupy"`, 1, *n*) and the
word becomes *n*.

**Capture**: *T* = `Game.players[player]`. Create(`T.index`, `unitDefIndex`, `pos`, 1, `flags & 3`, 0) gives *n*,
with all its imports; when it gives 0 the outcome is 0 and nothing more happens. Otherwise *n*'s `flags` lose
bits 18 to 21, and:

| `present` | Writes to *n* | Imports after Create |
| --- | --- | --- |
| not 0 | `health` `hitPoints`' low 16 bits; `buildLeft` float(`buildPercent`); `bank`, `heading`, `pitch` the low 16 bits of `angles[0]`, `[1]`, `[2]` | STOCKPILES(n, the low bytes of `stockpiles[0]`, `[1]`, `[2]`) |
| 0 | `health`, the 32-bit word of `buildLeft`, and the three angles, copied from *u* | STOCKPILES(n, *u*'s `weapons[0]`, `[1]`, `[2]` `stockpile`), DAMAGE(0, u, 30000, 4) |

The writes come before those imports. Then Bits(n, *a*, 1) and Bits(n, ~*a*, 0), *a* being *u*'s
`activateFlags`. The outcome is 1.

### `UpdateAllUnits()`

The units pass (`kit:docs/schedule.md`, the passes `units.players` and `units`). It is a phase driver: the recordings
hold it whole, as one call, with the other subsystems' steps as imports (`kit:docs/replay-format.md`, "The phase driver").

`Game.f14353` becomes 0. Then for each player index *i* from 0 to 9 in order, *Pl* = `Game.players[i]`, unless
*Pl*.`active` is 0, *Pl*.`type` is not 1, 2 or 3, or *Pl*.`index` is 10 (these are read as the pass reaches the
player):

1. *last* = *Pl*.`unitsEnd`, read once. For each record *u* from *Pl*.`unitsBegin` to *last*, both included, one
   record after the other (each 280 bytes, 0x118), taking only those whose `unitDefIndex` is not 0 when the record
   is reached, in this order:
   1. `services.SchedPassDeliver(2)`; UpdateUnitHead(*u*).
   2. When *u*.`player`.`active` ≠ 0 and *u*.`player`.`type` is 1 or 2: `SchedPassDeliver(6)`, then
      `weapons.UpdateUnitWeapons(u)`.
   3. `SchedPassDeliver(2)`. When *u*.`script` ≠ 0: `SchedPassDeliver(13)`, then `scripts.RunScripts(u.script, 1)`.
   4. `SchedPassDeliver(2)`; *moved* = 0; UpdateUnitBody(*u*). When it answers non-zero: `SchedPassDeliver(3)`,
      `orders.RunOrders(u)`, `SchedPassDeliver(3)`, `orders.RunSecondaryOrders(u)`; then, when *u*.`motion` ≠ 0 (read
      after those two): `SchedPassDeliver(14)`, `movement.UpdateMotion(u)`, and *moved* = 1.
   5. `SchedPassDeliver(2)`; UpdateUnitTail(*u*, *moved*).
2. When `Game.netGameFlags` has bit 0, *Pl*.`active` ≠ 0 and *Pl*.`type` is 1 or 2: *Pl*.`syncTick` becomes
   `Game.ticks`, then `network.SendUnitStates(Pl)`.

`RunScripts` takes the unit's `script` (a block offset) and 1. Each `SchedPassDeliver(m)` runs the events queued for the scheduler module
*m* (the ids of `kit:docs/module-abi.md`, the table of the imports: units 2, orders 3, weapons 6, scripts 13, movement
14), and returns when its inbox is empty. For `SchedPassDeliver(2)` that is units' own inbox: each queued event goes
through this module's `Apply` (section 4, `Apply`) before the call returns, in the order they were published, as
`kit:docs/module-abi.md` (the nesting rule of a phase driver's delivery to its own inbox) says. The recording
carries each delivery as `i services.SchedPassDeliver <m>`, followed for `m` = 2 by one `c units.Apply
(<event>) <size> = <result>` line for each event it ran, and the other imports of this slot as `i
weapons.UpdateUnitWeapons Unit#N`, `i scripts.RunScripts CobScript#N 1`, `i orders.RunOrders Unit#N`, `i
orders.RunSecondaryOrders Unit#N` and `i movement.UpdateMotion Unit#N`. What the other subsystems' slots and
handlers write is in the block when the module reads it again; what they change in a unit's record is an `m` line, and a value an import returns through a pointer an `o` line, as for any
import. The step 2 import is recorded in no stored window (a network game), and `syncTick` is in no `w` line.

### `UpdateUnitHead(u)`

`Game.f14353` adds 1 (32-bit, wrapping). When *d*.`windgenerator` > 0.0 and `Game.windEnabled` ≠ 0, in order:
START_ARG(u, `"SetDirection"`, 0, `Game.windDirection`), START_ARG(u, `"SetSpeed"`, 0, `Game.windSpeed` << 4).

### `UpdateUnitBody(u)`

Writes: `recentlyDamagedTimer` and `postTransferHoldoff` each drop by 1 when not 0. When `flags` has 0x10 and
(`flags` lacks 0x20, or `buildLeft` ≠ 0.0, or `postTransferHoldoff` (as just written) ≠ 0, or `carrier` is not 0
and `carrier.flags` lacks bit 30), `flags` loses 0x10. When `Game.ticks` mod 30 is 0 (unsigned):
`prevHealthPercent` becomes `healthPercent`, and `healthPercent` becomes clamp(Uq(100 × `health`,
*d*.`maxHealth`), 0, 100) (Q1).

Then, when Simulated(u), in order:

1. `mission.GetMissionParams(&mp)`;
2. when *mp*.`waterDoesDamage` ≠ 0, *mp*.`waterDamage` ≠ 0, `Game.ticks` mod 30 is 0, `pos.y`'s high 16 bits
   (signed) ≤ `seaLevel` and *d*.`flags1` lacks 0x1000: DAMAGE(0, u, *mp*.`waterDamage`, 11);
3. when *d*.`healtimeUnsigned` ≠ 0, `health` < *d*.`maxHealth` (compared unsigned, Q3) and `Game.ticks` & 7 is 0:
   Repair(u, u, float((*d*.`healtimeUnsigned` × 8) / 30)), the division of integers truncating;

and the result is 1. Otherwise there is no import and the result is 0.

### `UpdateUnitTail(u, moved)`

When *moved* ≠ 0: Height(u). Then, when `flags` has 0x4000: Kill(u, `lastDamageType`).

### `KillUnit(unit, cause)`

Kill(`unit`, *cause*).

### `CreateUnit`

Create(*player*, *typeId*, `pos`, *finished*, *mode*, *id*), with the arguments' widths of section 2. The result
is the unit's block address, or 0. A *player* above 10 or a *typeId* at or above `Game.unitDefCount` has no
defined result in the reference; the module returns 0 with nothing written (ozgb/btm#25).

**The `UnitCreated` hook.** In a build with the `mods` feature, when `CreateUnit` returns a unit (not 0), it makes the
test of `specs/hooks.md`, section 4.1, for `UnitCreated`, with the new unit's type as the subject, after every other
import and write of the call. When the hook-active word and the type's bit are both set, it raises `UnitCreated` once (`specs/hooks.md`, section 4.9), with the new unit's unit number, its
`unitDefIndex` and its `playerIndex`; the raise changes nothing the slot returns or writes. `Apply` does the same
for a CREATE event whose Create gives a unit (not 0): the same test and raise, for the new unit, after every other
import and write of the event, and the raise changes nothing the event's outcome or writes. With the base set, a word
of 0 or the type's bit 0, `CreateUnit` and CREATE are exactly as above.

**The event hooks.** In a build with the `mods` feature, each of these places makes the test of `specs/hooks.md`, section 4.1,
and when it passes raises the hook once with the words of section 4.9 there. A raise changes nothing the place
returns or writes, and with the base set, a word of 0 or a subject's bit 0 each place is exactly as this spec states it.

| Hook | Place | Subject |
| --- | --- | --- |
| `GameFrame` | `UpdateAllUnits`, before its first write | `Game.ticks` modulo 30 |
| `UnitFinished` | Finish, at its end, when its first test passes: the unit finished and its builder | the finished unit's type |
| `UnitDestroyed` | Death, before its first step, with `u.attacker` and *k* | the dying unit's type |
| `UnitTransfer` | `Apply`'s CAPTURE, at its end, when Create gives a unit: the new unit, then the old | the new unit's type |

### `FindUnitType(name)`, `FindUnitTypeId(name)`

The search runs over the types 1 to `Game.unitDefCount` − 1 of `Game.defs`, by `unitname`, with `_strcmpi`
(section 5, "The search"). `FindUnitType` returns the block address of the type found, or 0; `FindUnitTypeId`
returns its `id` (unsigned 16-bit), or 0. Neither writes nor imports.

### `AddBuildProgress(builder, unit, amount)`, `AddRepairProgress(builder, unit, amount)`

Build(`builder`, `unit`, *amount*) and Repair(`builder`, `unit`, *amount*), with their results.

### `CanLoad(unit, target)`, `CanReclaim(unit, target)`, `CanRepair(unit, target)`

Queries, with no writes and no import; *u* is `unit` (its type *d*), *t* is `target` (its type *e*). The answer is 1
when every condition of its row holds, else 0:

| Slot | Conditions |
| --- | --- |
| `CanLoad` | *e*.`flags2` lacks 0x80000; *d*.`flags2` has 0x100; the units of *u*'s cargo list (from `cargo` along `cargoNext`) whose `carrier` is *u* number fewer than *d*.`transportcapacity` (a `char`, read as an unsigned byte); `t.motion` is not 0; *e*.`footprintx` ≤ *d*.`capacity`; `t.flags & 3` ≠ 2; *d*.`flags1` has 0x800 or *e*.`minwaterdepth` < 0; `t.pos.y` + *e*.`modelMaxY` > `seaLevel` × 65536 (32-bit, wrapping); `t.buildLeft` is 0.0 |
| `CanReclaim` | *d*.`flags2` has 0x400; `t.flags & 3` ≠ 2; *e*.`flags2` lacks 0x1000 |
| `CanRepair` | *t* is not 0; *d*.`flags2` has 0x200; `t.health` ≠ *e*.`maxHealth` (compared unsigned); `t.flags & 3` ≠ 2; when *d*.`flags1` has 0x800: *d*.`flags1` has 0x200000 or *Y* + *e*.`modelMaxYHigh` ≥ `seaLevel`; when it lacks 0x800: *Y* + *e*.`modelMaxYHigh` ≥ `seaLevel` − *d*.`maxwaterdepth` |

*Y* is `t.pos.y`'s high 16 bits, signed. `CanLoad` and `CanReclaim` read *t* without testing it for null; a
null `target` has no defined result in the reference, and the module answers 0 (ozgb/btm#25).

**The `DeathWeapon` hook.** In a build with the `mods` feature, each DETONATE(u, s) of Death (step 9) and of `Apply`'s KILL
makes the test of `specs/hooks.md`, section 4.1, for `DeathWeapon`, with *u*'s type as the subject. When the hook-active word and the
type's bit are both set, it raises `DeathWeapon` once (`specs/hooks.md`, section 4.9), with *u*'s unit number, *s*, *carried*
and *u*'s `unitDefIndex`, and the answer word the ID of the weapon that DETONATE(u, s) sets off, −1 when that is none. *carried*
is 1 when `u.carrier` was not 0 as Death or KILL began, and in Death also when *k* is 6, or *k* is 3 and `u.attacker` is not *u*:
the two that step 5 of a dying transport's Death gives its cargo, which that step then lets go. Cargo whose kill was pending already
takes no such damage, so in this build step 5 also writes 254 to the `transportPiece` of each cargo it lets go whose `flags` has 0x4000,
after the Attach, and *carried* is 1 for a unit with that value; only a carried unit's `transportPiece` is read as a piece. Then, with *a* the answer as `Raise` wrote it back:

- *a* = −1: nothing is published;
- *a* from 0 to 255 and not the engine's: DETONATE(u, *a* + 2), which weapons reads as weapon ID *a*
  (`specs/weapons.md`, "The hooks");
- any other: DETONATE(u, s).

**The `AllowReclaim` hook.** In a build with the `mods` feature, when `target` is not null, `CanReclaim` makes the
test of `specs/hooks.md`, section 4.1, for `AllowReclaim`, with *u*'s type as the subject, at the end of the call. When
the hook-active word and the type's bit are both set, it raises `AllowReclaim` once (`specs/hooks.md`, section 4.9),
with `unit`'s and `target`'s unit numbers and `unit`'s `unitDefIndex`, and one answer word, the engine's answer: 0
when `t.flags & 3` is 2; otherwise 2 when *d*.`flags2` lacks 0x400 or *e*.`flags2` has 0x1000; otherwise 1. The slot returns
the answer word `Raise` wrote back, 1 allowed or 0 refused, in place of its row above, so a handler's yes can
let a unit reclaim what the row's first or last condition forbids, and nothing lets it reclaim a unit that
`t.flags & 3` = 2 rules out. That raise is the slot's only import. With the base set, a word of 0, the type's bit 0 or
a null `target`, the answer is the row's.

### The references

*r* is the reference `ref`. Linking *r* to a unit *x* means: when *x* is not 0 and its `unitDefIndex` is not 0,
`r.owner` becomes *x*, `r.next` *x*'s `head`, and *x*'s `head` *r*; otherwise `r.owner` and `r.next` become 0.
Unlinking *r* means: when `r.owner` is not 0, *r* is taken out of its owner's list (the link that held it takes
`r.next`) and `r.owner` and `r.next` become 0. None of these slots imports.

| Slot | Effect |
| --- | --- |
| `UnitRefInit(ref, unit, value)` | bytes 0 to 3 of *r* become the word of the `PathOrderAttach` entry of the class word table; `r.value` becomes `value`; then *r* is linked to `unit` (whatever `r.owner` and `r.next` held before) |
| `UnitRefSetUnit(ref, unit)` | *r* is unlinked, then linked to `unit` |
| `UnitRefGet(ref)` | the result is `r.owner` as an address (0 for none) |
| `UnitRefSetValue(ref, value)` | `r.value` becomes `value` |
| `UnitRefUnlink(ref)` | *r* is unlinked |

### The factory index

*I* is the `FactoryIndex` at `SimGlobals.g_factoryIndex`, and *E* its `players[player]`. A `player` outside 0 to 9
has no defined result in the reference; the module does nothing, and `GetFactoriesInRadius` answers 0
(ozgb/btm#25).

- **`CreateFactoryIndex(player)`**: when `g_factoryIndex` is 0, `services.SimAlloc(240)` gives *I* (zeroed) and
  `g_factoryIndex` becomes its block offset. Then *E*'s vector is emptied (*last* becomes *first*; its storage
  and room stay), `lastTick` becomes 0 and `live` 1.
- **`FreeFactoryIndex(player)`**: when `g_factoryIndex` is 0, nothing. Otherwise *E*'s vector's storage is freed
  (`services.SimFree`, made even when the storage is 0) and its 16 bytes become 0, and `live` becomes 0; `lastTick` stays.
- **`RefreshFactoryIndex(player)`**: nothing when `g_factoryIndex` is 0, when `live` is 0, or when `Game.ticks` <
  `lastTick` + 30 (unsigned 32-bit). Otherwise the vector is emptied and refilled, in table order, with each record
  *x* from `Game.units` + 1 to `Game.unitsEnd` that is alive and not dying, whose `x.player.index` is the index of
  *O* = `Game.players[player]` and for which *O*.`allied[x.player.index]` ≠ 0, whose `buildLeft` is 0.0, whose
  type's `flags1` has 0x40 and 0x200, and whose `activateFlags` has 1; and `lastTick` becomes `Game.ticks`. Each
  element added when the vector is full grows it (Grow, section 5).
- **`GetFactoriesInRadius`** (its arguments in order: the player, `pos`, the radius, `out`, the capacity): over *E*'s vector in order, each unit *x* whose
  type's `flags1` has 0x40 and 0x200 and whose `activateFlags` has 1, and whose distance *D* (section 5) to `pos`
  is at most `radius`², counts; the *i*-th that counts is written to `out[i]` (its block offset) when *i* <
  `capacity`. The result is the count. The entries of `out` from the count (or from `capacity`) on are not
  written. A `g_factoryIndex` of 0 has no defined result in the reference; the module answers 0 (ozgb/btm#25).

### The load slots

`InitUnitCategories`, `LoadUnitTypes`, `LoadDownloadMenus`, `AllocateUnitMemory` and `GetMovementLimits` are load
slots (`kit:docs/module-abi.md`, section 18): the engine calls each once while a match loads, at steps 2, 7, 8, 9 and
12 of `kit:docs/schedule.md`, "The load", in that order of steps, and never in a tick. None of them takes an argument
but `GetMovementLimits`, and none returns anything but that one. They record no sim event, publish nothing with
`Emit`, draw nothing from the load stream and make no call of another subsystem but the imports named below. They
start from the block as the engine's earlier steps left it (the inputs of section 3, "Read") and write only the
fields section 3 names. Every address they store in a field that holds a pointer to load data is a linear address of
the load region (`kit:docs/module-abi.md`, section 7.1), made with `services.LoadAlloc` and never freed; every other
pointer they store is a block offset.

The load recording `orders-guard-reclaim` (`kit:tests/replay/loads.json`) opens with the five calls, and the gate
judges the block writes, the imports in order and the result of each (`kit:docs/replay-format.md`, "Load slots"). The
module reads files through the files service with the imports of section 2 and no other way. A file it reads is not
a line the gate compares: the gate answers a read of a name that one of the recording's `load` lines holds from that
line's bytes, and a read of any other name from the game directory (`kit:docs/replay-format.md`, "A module's own load"
and "The imports of a load"). The recording's `f` lines name each file the 3.1c code touched, including files it
looked for in a language directory and did not find: the module reads the plain directory only (section 6, Q9). The
files are those of the game directory the gate is given (`--game-dir`): the gate needs it for a load recording, and a kit read
without it holds none of the game's files, only the recording's `f` lines (size and hash).

**Paths.** The module builds each path in its own memory and makes no call of `services.BuildDataPath`. A path is
the directory, `\`, the name with the text from its last `.` on dropped (when it has a `.`), then `.` and the
extension: `units\ARMAAP.FBI`, `objects3d\ARMAAP.3DO`, `scripts\ARMAAP.COB`, `guis\ARMAAP1.GUI`,
`download\CORTOAST.TDF`, `gamedata\moveinfo.TDF`. The extension is given in upper case below, and the name keeps
the case it has in the field or the directory entry. A file *exists* when `files.LengthByName(path)` is not 0.
A file that is read whole is read with one `files.LengthByName(path)` and one `files.ReadAt(path, buffer, 0, size)`
into a buffer of `LoadAlloc` memory that is never freed (a size of 0 or a read that returns 0 is a file that is not
there); the module keeps no other copy.

**The TDF text.** The FBI, TDF files and `gamedata` files are read with the TDF reading (`kit:docs/files-gate.md`, "The
TDF reading"). What the load needs of it: comments (`//` up to the end of the line and `/*` up to the
next `*/`) are read as blanks wherever they stand; a blank is a space, a tab, a carriage return or a line feed. A
section is `[`, its name, `]`, then `{`, its fields and sections, and `}`; a section's name is the text between `[` and
the next `]` without its leading and trailing blanks. A field is a key, `=`, a value and `;`: the key is the text up to
the first `=` and the value the text after it up to the next `;`, each without its leading and trailing blanks (a value
may hold `=`, brackets and inner blanks, and may be empty). **A lookup of a field name, without regard to case, finds the last field of that name in the section the lookup is made in** (the fields of nested sections are not seen). A *section lookup* by name finds the first child section, in
the file's order, whose name equals the name without regard to case. Text that does not follow this is a fatal error
in the game and outside the contract. In this section:

- *text*(*k*, *n*) is the value of the field *k* copied to at most *n* − 1 bytes (a longer value is cut), and "found"
  when the field exists; when it does not, the result is the default text and "not found". A field with an empty
  value is found.
- *int*(*k*, *d*) is the C `atoi` reading (`kit:runtime/vectors/README.md`, "Bytes above 127") of the value of *k* (*d* when the field is absent), *dbl*(*k*, *d*) its
  `atof` reading (`kit:runtime/vectors/README.md`, "Text to a number"), and *fixed*(*k*, *d*) its 16.16 reading (the `atof` value times
  65536, converted as the kit runtime's `ftol`, the low 32 bits of the 64-bit truncation toward zero; *d* when
  absent). A narrow target keeps the low bits of the integer (a signed 8-bit field is the low 8 bits as signed, and
  so on: section 5).
- *float*(*x*) rounds a double or an integer to the nearest 32-bit float, ties to even.

**Imports and their order.** The only calls of other subsystems are those each slot's text below names. They keep the order in which that text
makes them, and the recording carries each as the slot's text writes it, except the calls of `files` (`LengthByName`, `ReadAt`, `FindFirst`, `FindNext`, `FindClose`), which leave no line in a load (`kit:docs/replay-format.md`, "The imports of a load").

### `InitUnitCategories()`

**The table of category names** (below, "The category names") is the module's own, and this slot empties it (`kit:interfaces/units.h` says the slot builds the table and the schedule says the engine's slot does nothing). It writes nothing in the block and makes no import. In the recording it is a call with no line.

### `LoadUnitTypes()`

Imports in order: `services.SimAllocTagged("MODEL PTRS", 4 × unitDefCount)` once (step 4 below); then, for each unit
type *u* from 1 to `unitDefCount` − 1 in order, the calls of "A type" (step 5); then, after the last type,
`services.SimAllocTagged("CANBUILD <unitname>", 60)` for each builder in order (step 6). The steps:

**What the recording judges of the call.** Every field of every record from 0 to `unitDefCount` − 1 that the slot writes has
a `w` line, record 0 included and a 0 included (an unwritten field of the zeroed block is 0, so a module that leaves a field at 0 satisfies a `w` line of 0, and one that writes it satisfies it too), except a field with an `r` line whose start value (the call's `r` lines give the start value of every field the load reads: 0 where "State" says the other fields
are 0, and `side`, `aiWeight` and `maxThisUnit` of each of the 279 records) is the value it ends with; a mask's
bits are judged only for the masks a type's fields point at, and a mask with no bit set has no line. The 52 other masks
are judged by their `services.SimAllocTagged` calls alone. Fields that 3.1c prints unsigned in the recording are written
unsigned (`corpse` and `buildangle` as 16-bit numbers). After each non-null `weapons.FindWeaponByName` the recording has one
`o weapondef#K.flags` line: it is the replayer's record of the weapon definition the import returns, and the module
does not write it. `MovementClass#N.name` is the address of the copy in the load region, which the replayer names
`alloc#N`; only that the field is written is judged.

**1. The movement classes.** The module reads `gamedata\moveinfo.TDF` (a file that does not exist or is empty stops the game: outside the contract). For *i* from 0 to 31: the section lookup of the name `CLASS<i>` (decimal,
no leading zeros) at the root; when it is found, `MovementClass` *i* of `SimGlobals.g_movementClasses` gets `name` the
address of a NUL-ended copy of *text*(`name`, 100) (default empty) in the load region, and **the class reading** on that
section, on the class's existing fields (the call's `r` lines give the start of each of the 32 classes, `r MovementClass#<i>.<field>`, the block's values as 3.1c's constructor leaves them, and a module reads them in the block: `footprintX` 0,
`footprintZ` 0, `maxWaterDepth` 10000, `minWaterDepth` −10000, `maxSlope` 255, `badSlope` 255, `maxWaterSlope` 255,
`badWaterSlope` 255, `name` 0; a field whose value after the call is its start value has no `w` line, which is why `MovementClass#0` has no `maxWaterSlope` line). A class whose section is not found is not touched (its `name` stays 0).

**The class reading(*r*)**, on a record *r* of the file and a class *c*, in this order (each int kept to the field's
width: `footprintX`, `footprintZ`, `maxWaterDepth` and `minWaterDepth` signed 16-bit, the others unsigned 8-bit):

1. `footprintX` is *int*(`FootPrintX`, 0) and `footprintZ` is *int*(`FootPrintZ`, 0);
2. `maxWaterDepth` is *int*(`maxwaterdepth`, `maxWaterDepth`) and `minWaterDepth` is *int*(`minwaterdepth`, `minWaterDepth`),
   the defaults being the class's current values;
3. `maxSlope` is *int*(`maxslope`, `maxSlope`) and then `badSlope` is *int*(`badslope`, `maxSlope` ÷ 2), the new `maxSlope`
   divided by 2 as an unsigned number;
4. `maxWaterSlope` is *int*(`maxwaterslope`, `maxWaterSlope`) and then `badWaterSlope` is *int*(`badwaterslope`,
   `maxWaterSlope` ÷ 2), the new `maxWaterSlope` divided by 2;
5. then, in order, when `maxSlope` > `maxWaterSlope`, `maxSlope` becomes `maxWaterSlope`; when `badSlope` > `maxSlope`,
   `badSlope` becomes `maxSlope`; when `badWaterSlope` > `maxWaterSlope`, `badWaterSlope` becomes `maxWaterSlope`.

The same function makes the movement of a type that names no class (step 5): there *c* is a fresh class with the
values above (`name` aside) and *r* is the type's FBI record. Example (section 7, Example 10).

**2. Filter, sort and number.** The types are `Game.defs[1]` to `Game.defs[unitDefCount − 1]`. A type whose `flags1` lacks
0x00800000 is dropped: the later types move down to close the gap, in order, `unitDefCount` falls by one for each, and
each moves whole (all 585 bytes of its record). The recording keeps all 278 types of the game. The vacated records at the end of the table are not cleared (their old contents stay; no type is dropped in the recording). The remaining types are
sorted into ascending order of `unitname` compared with `_strcmpi` (case-insensitive, the kit runtime's `strcmpi`), each
record moving whole, and **a type's `id` becomes its new index** (type *k* of the table has `id` *k*, and record 0 keeps 0).
The order of two types whose names compare equal is outside the contract (the game's data has none). Then
`Game.unitDefCountBits` becomes the number of bits of `unitDefCount`: the count of right shifts by 1 that bring it to 0
(279 gives 9).

**3. The sound categories.** The module reads `gamedata\sound.TDF` (when it does not exist or is empty there are no
categories). The *sound category names* are the names of the file's root sections, in the file's order, each cut to its
first 63 bytes; category *j* is the *j*-th (from 0).

**4. The model table.** `services.SimAllocTagged("MODEL PTRS", 4 × unitDefCount)` gives the block allocation that
`Game.types` becomes the offset of; word *k* is the linear address of the type *k*'s model (step 5), and word 0 stays 0.

**5. A type** *u*, for each *u* from 1 to `unitDefCount` − 1 in order. `Game.loadPctUnits` takes (*u* × 100) ÷ `unitDefCount` as
an unsigned 8-bit number, and the type's `id` is *u*. A type's imports, in this order (an import that a field's absence or the type's kind leaves out is not
made): `orders.MissionTypeFromName`; `services.SimAllocTagged("CATEGORY MASK", 64)` for each category text met for the first
time (the four category fields, then the category words, then `ALL`); `features.FindOrLoadFeatureType`; the five
`weapons.FindWeaponByName`; `services.SimAllocTagged("BUILDING YARD", …)`; `scripts.LoadScript`. The model and the gui files
make none, and a type whose FBI is not read makes only `scripts.LoadScript`. Then in this order:

- **The FBI.** The file is `units\<unitname>.FBI`, with `unitname` as the record holds it. When it exists, it is read
  whole and the **FBI rules** below are applied to it; when it does not exist (or its text has no `UNITINFO` section: a
  section lookup of `UNITINFO` at the root), none are and the record keeps its fields as they stand.
- **The model.** The model's file is `objects3d\<objectname>.3DO`, `objectname` cut to its first 31 bytes. The module reads
  it whole and **makes the model** (below); a model that does not exist is outside the contract (the game stops).
  `Game.types[`*u*`]` becomes the model's address, `modelMinY` becomes 0, `modelMaxY` the model's height (`modelMaxYLow` and `modelMaxYHigh`
  are the two 16-bit halves of the same four bytes, so the load sets them with it) and `modelSizeY` their difference.
- **The gui files.** With *base* the `unitname` cut at its last `.` (the whole name when it has none): `gui` (bit 31 of
  `flags1`) becomes 1 when the file `guis\<base>0.GUI` exists and 0 when it does not. Then *n* is 1, and while the file
  `guis\<base><n>.GUI` exists *n* grows by 1; `buildMenuPageCount` becomes *n* when at least one such file exists, else 1
  when `gui` is 1, else 0 (so a type with `…1.GUI` and `…2.GUI` and no `…3.GUI` has 3, a type with only `…0.GUI` 1, a
  type with only `…1.GUI` 2).
- **The script.** `scripts.LoadScript(`*type*`, "scripts\<unitname>.COB")`: the first argument is the type's block
  offset, the second the address of the path text in the module's memory (a file that does not exist is scripts' to
  refuse). The result is not used.

**6. What builders build.** The module reads `gamedata\sidedata.TDF` (a file that does not exist or is empty stops the
game: outside the contract). The list of a builder holds at most 30 ids (a builder with more names is outside the contract). For each type *u* from 1 to
`unitDefCount` − 1 in order, `count` and `ids` become 0, and when `canbuild` (bit 6 of `flags1`) is set:

- when the file has a root section named `CANBUILD` (section lookup) that has a child section named like the type's
  `unitname` (section lookup), then for *k* = 1, 2, … while the child has the field `canbuild<k>` (decimal *k*): its
  *text* (32) is looked up by the search of section 5 ("The search", on the table as sorted), and the id found
  is appended to the temporary list when it is not 0 (a name that is no type, or the type `None`, adds nothing; the
  field numbering must have no gap); `count` becomes the number of ids appended;
- `services.SimAllocTagged("CANBUILD <unitname>", 60)` gives `ids`; its first `count` 16-bit entries are the list's.
  The rest of the 60 bytes is not judged (the module may leave it 0). A type with `canbuild` and no child section of `CANBUILD` named like it has `count` 0 and
  still gets `ids`.

Last, `Game.loadPctUnits` becomes 100 and `Game.unitDefEnumDirty` 1. The call returns nothing.

**The FBI rules.** With *r* the `UNITINFO` section (a section lookup at the root) and *f* the type's record. The table
lists each field written, in the order the module may write them, with its key and reading; a numeric field keeps the low
bits of the integer it names. Where a row says "default", the reading's default is used when the field is absent.

| Field written | Key | Reading | Value stored |
| --- | --- | --- | --- |
| `unitname` | `unitname` | *text*(…, 32), default empty | the text |
| `name` | `name` | *text*(…, 32), default empty | the text |
| `description` | `description` | *text*(…, 64), default empty | the text |
| `defaultmissiontype` | `defaultmissiontype` | *text*(…, 100), default empty | `orders.MissionTypeFromName` of the text, low 8 bits (the first import of the type, made with the empty text when the field is absent) |
| `weaponCategories`[0] | `wpri_badTargetCategory` | *text*(…, 100), default `none` | the category mask of the text (below) |
| `weaponCategories`[1] | `wsec_badTargetCategory` | same | same |
| `weaponCategories`[2] | `wspe_badTargetCategory` | same | same |
| `categories` | `noChaseCategory` | same | same |
| `objectname` | `objectname` | *text*(…, 32); when absent | the text; when absent, `unitname` |
| `energyCost`, `metalCost` | `buildcostenergy`, `buildcostmetal` | *int*(…, 0) | *float*(the integer) |
| `maxvelocity` | `maxvelocity` | *fixed*(…, 0) | the value |
| `brakerate`, `acceleration` | `brakerate`, `acceleration` | *fixed*(…, 0) | the value |
| `bankscale`, `damagemodifier` | `bankscale`, `damagemodifier` | *fixed*(…, 0x10000) | the value |
| `pitchscale` | `pitchscale` | *fixed*(…, 0) | the value |
| `moverate1`, `moverate2` | `moverate1`, `moverate2` | *fixed*(…, 2 × `maxvelocity`), 32-bit wrapping, the `maxvelocity` just stored | the value |
| `turnrate` | `turnrate` | *int*(…, 0) | 16 bits, signed |
| `draft` | `waterline` | *int*(…, 0) | 8 bits |
| `capacity` | `transportsize` | *int*(…, 0) | 8 bits |
| `transportcapacity` | `transportcapacity` | *int*(…, 0) | 8 bits |
| `energymake`, `energyuse`, `metalmake` | `energymake`, `energyuse`, `metalmake` | *dbl*(…, 0.0) | *float*(the double) |
| `extractsMetal` | `extractsmetal` | *dbl*(…, 0.0) | *float* |
| `makesMetal` | `makesmetal` | *int*(…, 0) | 8 bits |
| `windgenerator`, `tidalgenerator` | `windgenerator`, `tidalgenerator` | *dbl*(…, 0.0) | *float* |
| `energystorage`, `metalstorage` | `energystorage`, `metalstorage` | *dbl*(…, 0.0) | *float* |
| `buildtime` | `buildtime` | *int*(…, 0) | the integer |
| `buildRate` | `workertime` | *int*(…, 0) | 16 bits |
| `healtimeUnsigned` | `healtime` | *int*(…, 0) | 16 bits |
| `maxHealth` | `maxdamage` | *int*(…, 0) | the integer |
| `range` | `sightdistance` | *int*(…, 0) | 16 bits |
| `radardistance`, `sonardistance`, `radardistancejam`, `sonardistancejam` | `radardistance`, `sonardistance`, `radardistancejam`, `sonardistancejam` | *int*(…, 0) | 16 bits |
| `mobile` | `bmcode` | *int*(…, 0) | 8 bits |
| `cloakcost` | `cloakcost` | *int*(…, 0) | *float* |
| `cloakcostmoving` | `cloakcostmoving` | *int*(…, *c*), *c* the integer part of `cloakcost` (truncated) | *float* |
| `mincloakdistance` | `mincloakdistance` | *int*(…, 0) | 16 bits |
| `buildangle` | `buildangle` | *int*(…, 0) | 16 bits |
| `buildRange` | `builddistance` | *int*(…, 0) | 16 bits |
| `sortbias` | `sortbias` | *int*(…, 0) | 16 bits |
| `altitude` | `cruisealt` | *int*(…, 0) | 16 bits |
| `maneuverleashlength` | `maneuverleashlength` | *int*(…, 0) | 16 bits |
| `attackrunlength` | `attackrunlength` | *int*(…, 0) | 16 bits |
| `kamikazedistance` | `kamikazedistance` | *int*(…, 0) | 16 bits |

The module makes no read of a language-prefixed key (`frenchname`, `germandescription` and the like): the module reads
the plain key only (section 6, Q9). Then, in this order:

- **The flags** (below).
- **The self-destruct countdown**: `selfdestructcountdown` (bits 20 to 22 of `flags2`) takes the low 3 bits of
  *int*(`selfdestructcountdown`, 5), 5 when the field is absent.
- **The categories.** *text*(`category`, 100) (default empty) is split into words at blanks (any run of space, tab,
  carriage return and line feed; a word has at most 99 bytes, the text being read into 100); for each word in order, and then for the word `ALL`,
  bit (*id* & 31) of word (*id* >> 5) of the word's category mask is set, *id* the type's `id` (below, "The category
  names"). **A text of two or more words can have extra words.** Let *k* be the number of bytes from the start of the
  second to last word to the start of the last word (the second to last word's length and the blanks after it). When the point *k* bytes after the start of the last word is
  before the end of the text (it is inside the last word, which has no blank), the text from that point to the end is read as
  one more word, after the last word and before `ALL`; and the same step is taken again from the start of that rest with the same *k* (it is not recomputed from the extra word), until
  the point reaches or passes the end of the text (a rest read at or past byte 100 of the text buffer is outside the contract); a last word of 17 bytes after a word of 6 bytes and one blank (*k* = 7)
  would give the rests from its byte 7 and from its byte 14 (derived from the rule; the recording has only `E`). A text of one word is outside the contract (the game's data has none). 3.1c
  does this (the game's data has it for `ARMVADER` and `CORROACH`, whose last word `KAMIKAZE` is 8 bytes long and follows a
  6-byte word and one blank, so *k* is 7 and the rest is `E`: a category `E`, with its own mask, made at `ARMVADER`, the first
  type to read it).
- **The sound category.** The field `soundcategory`: when it is absent, `soundcategory` is 0; otherwise *text*(…, 100)
  is compared with each sound category name from step 3 in order, without regard to case, and `soundcategory` is the
  number of the first that equals it, else the `atoi` reading of the text as a signed 16-bit number.
- **The corpse.** `corpse` is 0xffff (−1). When the field `corpse` is found: `features.FindOrLoadFeatureType(`*text*(`corpse`,
  100)`)`, and `corpse` is its result's low 16 bits.
- **The movement class.** `movementclass` is 0. When the field `movementclass` is found, with its text read as *text*(`movementclass`, 100), `movementclass` is the block
  offset of the first class (index 0 to 31 in order) that has a `name` and whose name equals the text without regard to case
  (when there is none it stays 0). *c* is that class, or, when `movementclass` is 0, a fresh class made by the class reading on *r*
  (above). `footprintx`, `footprintz`, `maxwaterdepth`, `minwaterdepth`, `maxslope` and `maxwaterslope` become *c*'s
  `footprintX`, `footprintZ`, `maxWaterDepth`, `minWaterDepth`, `maxSlope` and `maxWaterSlope` (`footprintx` and
  `footprintz` are the two halves of the 32-bit `origin`: `origin` is (`footprintx`, `footprintz`)), and `maxslopevelocity` is
  (`maxvelocity` × 65536, as 64 bits) ÷ ((`maxslope` + 1) × 65536), truncated toward zero, kept to 32 bits.
- **The weapons.** For the keys `Weapon1`, `Weapon2`, `Weapon3`, `explodeas`, `selfdestructas` in this order,
  `weapons.FindWeaponByName(`*text*(*key*, 128)`)` (the empty text when the field is absent; the import is made for an
  empty text too). The result is the block offset of a weapon definition, or 0; `weapons[0]` to `weapons[2]`, `explodeas` and
  `selfdestructas` become the result, or, when it is 0, the block offset of the first weapon definition `Game.weapons[0]` (the
  address of the field `Game.weapons` itself). Then bit 16 of `flags1` is cleared when `weapons[0]`, `weapons[1]` and
  `weapons[2]` all are `Game.weapons[0]`, and set otherwise.
- **The yard map.** `yardmap` is 0. For a type with `mobile` 0 (it does not move): *y* = *text*(`YardMap`, 1024) (default
  empty), `services.SimAllocTagged("BUILDING YARD", footprintx × footprintz)` gives `yardmap` and its cells are set as
  follows. The cells are in row order (`footprintz` rows of `footprintx`); the cursor starts at the first character of *y*;
  for each cell, characters that are none of `.`, `f`, `o`, `c`, `O`, `w`, `C`, `y`, `Y`, `G` (blanks and everything else)
  are skipped; the cell takes the code of the character the cursor is on: `.` 0x00, `f` 0x6f, `o` 0x2f, `c` 0x2d, `O` 0x2b,
  `w` 0x37, `C` 0x35, `y` 0x29, `Y` 0x31, `G` 0x8f (case matters); then the cursor moves to the next character,
  except that it stays when the character it is on is the last of *y*, so the last character fills every cell that is left.
  A text with no character of the table, or whose last character is not one, leaves the cells past the last matching
  character undefined, and is outside the contract.
- **The model's size.** `modelMinX`, `modelMinZ` are `footprintx × −0x100000` ÷ 2 and `footprintz × −0x100000` ÷ 2 (divisions
  truncate toward zero), `modelMaxX`, `modelMaxZ` are (`footprintx` × 0x100000) ÷ 2 and (`footprintz` × 0x100000) ÷ 2;
  `modelSizeX`, `modelSizeY` and `modelSizeZ` are the three differences `modelMax` − `modelMin` (`modelMinY` and `modelMaxY` as
  they stand, then); `radius` is (`modelSizeZ` + `modelSizeX`) ÷ 3, truncated toward zero. All in 32-bit wrapping arithmetic.
- **The cloak distance.** When `flags2` has 0x2000 and `mincloakdistance` is 0, `mincloakdistance` becomes 80.

**The flags.** `flags1` and `flags2` keep every bit not named here. Each *x* is *int*(*key*, *d*); a bit field takes the
low bits of the integer.

| Word | Bits | Key (default) |
| --- | --- | --- |
| `flags1` | 0 and 1 | `standingmoveorder` (2) |
| | 2 and 3 | `standingfireorder` (2) |
| | 4 | `init_cloaked` (0) |
| | 5 | `downloadable` (0) |
| | 6 | `builder` (0) |
| | 7 | `zbuffer` (0) |
| | 8 | `stealth` (0) |
| | 9 | `isairbase` (0) |
| | 10 | `istargetingupgrade` (0) |
| | 11 | `canfly` (0) |
| | 12 | `canhover` (0) |
| | 13 | `teleporter` (0) |
| | 14 | `hidedamage` (0) |
| | 15 | `shootme` (0) |
| | 17 | `armoredstate` (0) |
| | 18 | `activatewhenbuilt` (0) |
| | 19 | `floater` (0) |
| | 20 | `upright` (0) |
| | 21 | `amphibious` (0) |
| | 24 | `isfeature` (0) |
| | 25 | `noshadow` (0) |
| | 26 | `immunetoparalyzer` (0) |
| | 27 | `hoverattack` (0) |
| | 28 | `kamikaze` (0) |
| | 29 | `antiweapons` (0) |
| | 30 | `digger` (0) |
| `flags2` | 0 | `mobilestandorders` (0) |
| | 1 | `firestandorders` (0) |
| | 2 | `onoffable` (0) |
| | 3 | `canstop` (0) |
| | 4 | `canattack` (0) |
| | 5 | `canguard` (0) |
| | 6 | `canpatrol` (0) |
| | 7 | `canmove` (0) |
| | 8 | `canload` (0) |
| | 9 and 10 | `canreclamate` (0): both bits get its bit 0 |
| | 11 | `canresurrect` (0) |
| | 12 | `cancapture` (0) |
| | 13 | 1 when `cloakcost` is above 0.0, else 0 |
| | 14 | `candgun` (0) |
| | 15 | `norestrict` (0) |
| | 17 | `showplayername` (0) |
| | 18 | `commander` (0) |
| | 19 | `cantbetransported` (0) |

Bits 22 and 23 of `flags1` and bit 16 of `flags2` stay as they were; bit 16 of `flags1` is set by the weapons above and bit
31 (`gui`) by the gui files; bit 23 is the "kept" mark that step 2 reads and the load leaves set.

**The custom keys** (#196). This paragraph applies only in a build with the `mods` feature and with a mod set
that has a custom-key area (`specs/mods.md`, section 3.4: a mod of the set has `data_keys`). Otherwise, the base set
included, the load keeps no custom key, makes no allocation for one and writes no word of the mod region, whatever the
files hold. A *custom key* of a type is a field of its `UNITINFO`
section *r* (not of a section nested in it) whose key, without regard to case, is none of the keys this section names:
the keys of the FBI rules' table and of the flags table, `selfdestructcountdown`, `category`, `soundcategory`, `corpse`,
`movementclass`, `Weapon1`, `Weapon2`, `Weapon3`, `explodeas`, `selfdestructas`, `YardMap`, and the eight keys of the
class reading (`FootPrintX`, `FootPrintZ`, `maxwaterdepth`, `minwaterdepth`, `maxslope`, `badslope`, `maxwaterslope`,
`badwaterslope`), whether or not the type reads them. A language-prefixed key (`frenchname` and the like) is a custom
key. For each type whose FBI is read, the load keeps its custom keys, each as a *name* and a *value*:

- the name is the field's key with the ASCII letters `A` to `Z` mapped to `a` to `z`, every other byte kept;
- the value is the field's value as the TDF text gives it (comments read as blanks, leading and trailing blanks
  dropped), every other byte as the file has it: it is not cut and not read as a number, and an empty value is kept;
- a name that comes more than once in *r* is kept once, with the value of the last field of that name in the file,
  the one a lookup finds.

**A custom-key list** is one allocation from the custom-key area (`specs/mods.md`, section 3.4), never from the load
region, made when the load reads the type's FBI, after the table and before the copies of its keys: a 32-bit count *n*, then *n* entries of 16 bytes, each four
32-bit words: the address of the name, the name's length in bytes, the address of the value, and the value's length.
The entries are in ascending order of name, compared byte by byte as unsigned bytes, a name that is the start of a
longer one coming first. Each name and each value is a copy, allocated from the area, followed by a NUL byte that its
length does not count. The copies are allocated after the list, key by key, the name's copy and then the value's, in
the order of the fields that give the kept values in the file (for a name that comes more than once, the place of its
last field); the types' lists and copies come in the order the load reads their FBI files. An allocation that doesn't
fit in the area traps (`specs/mods.md`, section 3.4, gives the core's message). Every address is a linear address of the shared memory and every word is little-endian. A type with no custom key has no list.

**The unit custom-key table** is one allocation from the area of 4 + 4 × `unitDefCount` bytes, made after step 2: the
word `unitDefCount`, then for each type *k* from 0 the address of its list, or 0 when it has none (type 0, a type
whose FBI is not read and a type with no custom key). Its address is the mod region's word `unitCustomKeys`
(`specs/mods.md`, "The mod region"), which this slot writes and nothing writes after the load. A reload of a type (K8)
is the engine's `ReloadUnitType`, which this module doesn't run, and it doesn't touch the custom keys: the table, the
lists and `unitCustomKeys` keep what the match load made, so a reloaded type keeps the custom keys of its first load.

**Reading them.** A module, and the Lua runtime (`specs/lua.md`, which gives the Lua view), reads a type's custom keys only
through this table, reading a type's word each time it looks the type up, and never writes it. A type *k* at or above the table's count, or whose word is 0, has none. To find
a key, the reader maps its name as above and looks for an entry whose name equals it byte for byte; the order of the
entries allows a binary search. The table, the lists and their texts are in the custom-key area of the mod region: no trace,
recording or sync hash covers them, and making them calls no `services.LoadAlloc`, so every address of the load region,
and every recording, is the same whether the unit files hold custom keys or not. The mod-set digest covers the bytes of every
data file (`specs/mods.md`), so two players whose custom keys differ cannot start a match together.

**The category names.** The module keeps a table of category names, empty after `InitUnitCategories`: pairs of a text and a
mask, compared without regard to case. The **category mask of a text** is the mask
the table holds for it; when it holds none, `services.SimAllocTagged("CATEGORY MASK", 64)` gives a new mask (64 zero bytes, all
types absent) which the table then holds for the text, and the new mask is the result. The masks are made in the order of
first use: for each type, its four category fields in the order of the table above (a field that is absent uses the text
`none`, so the mask of `none` is the first mask made), then its category words in the order they come (and the extra words a text can have, section 4, "The categories"), then `ALL`. A
type's mask fields hold the block offset of the mask. The masks are the only state of the table that anyone judges, by
which fields share one and by the bits each holds at the end of the call (a mask holds the ids of the types whose
`category` words, or `ALL`, name it). The table itself is the module's (section 8, K10): it holds at least 64 texts of at most 99 bytes each (the unit files name 57; a module may hold more), in
the module's statics (written during the load alone, ABI 12).

**Making a model.** The file read whole is the model's data, a tree of nodes (`kit:docs/files-gate.md`, "COB, GAF and 3DO", gives
the layout; ABI 7.1 gives it as 3.1c holds it). With the file's base address *b*, the node at offset 0 is the model (a node's `vertexCount` is its word at byte 4, `faceCount` at byte 8 and `firstFace` at byte 12), and:

1. **Relocation**, for each node, its siblings and its children, each node's work done in this order: the word at byte 28 (`name`)
   and the word at byte 32 (`active`) each become *b* plus the word when not 0; the word at byte 36 (`vertices`) and the word at
   byte 40 (`faces`) each become *b* plus the word whatever it holds; the word at byte 44 (`sibling`) and the word at byte 48
   (`child`) each become *b* plus the word when not 0, and a node so reached is made the same way, `sibling` first; then each of the node's `faceCount` faces (the
   32-byte records at `faces`) gets its word at byte 8 and its word at byte 16 made *b* plus the word when not 0 and its
   `indices` (byte 12) made *b* plus the word; then the node's faces are sorted (2).
2. **Sorting the faces** of a node: when `firstFace` (byte 12) is not −1 and the node has faces, face 0 and face `firstFace`
   exchange places (whole 32-byte records) and `firstFace` becomes 0. Then the faces from the second on are put in
   order by the passes the files gate states ("The game reorders each piece's primitives"): a pass compares each face
   *i* from 1 to `faceCount` − 2 with face *i* + 1 and exchanges the two when the first's height is greater, and passes repeat
   until one exchanges nothing (the faces from the second on end in ascending order of height, faces of equal height keeping
   their order); a face's height is the sum of its vertices' `y` (the vertices of its indices in the node's vertex array)
   divided by its vertex count (the face's word at byte 4), truncated toward zero; a face with no vertex is outside the contract.
   The first face never moves in this sort.
3. **Mirroring**, for each node, sibling and child: the `x` and the `z` of each of its `vertexCount` vertices, and the box words
   at bytes 16 and 24, are negated (32-bit).

The model is then in the form ABI 7.1's table gives, and its address is *b*. The **height** of the model is *H*(model): for the node
and each of its siblings in order, for each vertex the value `y` + the node's box `y` (the word at byte 20), and, when the node
has a child, *H*(child) + the node's box `y`; *H* is the greatest of these and 0, as a signed 32-bit number. The texture words
of the faces are not made: the faces keep the file's words and presentation reads textures through the
files service (section 8, K11).

### `LoadDownloadMenus()`

Reads the download menus, one file each. Imports in order: `files.FindFirst` of the pattern `download\*.TDF` (state −1,
recursive 1, with a 280-byte find record in the module's memory at the second argument; the name starts at byte 20 of the
record, `kit:docs/module-abi.md`, section 17), `files.FindNext` until it returns −1, `files.FindClose` (when `FindFirst` returns −1 the directory has no entry, and there is no `FindNext` and no `FindClose`); the entries named `.` and `..` are left
out, a directory is an entry like any other, and the entries are in the order the files service gives them (the module
does not sort them), which is the order of the lists below. Then `services.SimAllocTagged("DOWNLOADMENU", 189 × n)`, *n* the number of entries, gives
`Game.buildLists` and `Game.buildListCount` becomes *n* (the allocation is made after the listing and before any file
is read; the files read are no imports). Then:

1. **The lists.** For each entry *i*, its path is `download\` + the entry's name with the text from its last `.` dropped + `.TDF`;
   the file is read whole. When it does not exist or is empty, list *i* stays zero. Otherwise for each child section *j* of the
   file's root (0, 1, … in the file's order), list *i*'s `count` becomes *j* + 1, and the section's field `UNITMENU`
   (*text*(…, 32)): when it exists, the type *t* is the type of the table whose `unitname` equals the text without regard to
   case (none when no type equals it; the game's type names are all different, and which of two equal names is found is outside the contract, so any search of the table finds the type); when there is one, entry *j* of list *i* is
   set: `typeId` *t*, `page` the low 8 bits of *int*(`MENU`, 0), `slot` the low 8 bits of *int*(`BUTTON`, 0), `name` *text*(`UNITNAME`, 32)
   (default empty). A section with no `UNITMENU`, or one that names no type, leaves its entry zero. More than 5
   sections in a file is outside the contract.
2. **The page counts.** For each type *t* from 0 to `unitDefCount` − 1, for each list in order, for each entry *d* below the
   list's `count` in order: when the entry's `typeId` is *t* and `buildMenuPageCount` of *t* is below the entry's `page`,
   `buildMenuPageCount` becomes `page`.
3. **The download flag.** For each type *t* from 0 up, for each list in order: when `entries[0].name` equals *t*'s `unitname` without
   regard to case and bit 5 (`downloadable`) of `flags1` is 0, it is set.
4. **What builders also build.** For each type *a* from 0 up that has `ids` (not 0), for each list *b*, for each entry *c* below
   its `count`, in order: when the entry's `typeId` is *a* and `count` of *a* is at most 30, *id* is the search of section 5 ("The search") for the
   entry's `name`; when *id* is not 0, `ids[count]` becomes *id* and `count` grows by 1 (duplicates are kept). A `count` of 30 at
   this test writes past the 30 entries, and is outside the contract.

### `AllocateUnitMemory()`

Builds the unit table of the match. In order: `Game.focusUnitId` becomes 0, bit 1 of `Game.autoFollowFlags_14373` is cleared,
`Game.unitsPerPlayer` becomes `maxUnitsSetting` and `Game.poolCount` becomes `maxUnitsSetting` × 10 + 1, as 16 bits. Then three
imports: `services.SimAllocTagged("UNIT MEMORY", poolCount × 280)` (`Game.units`; the product uses the 16-bit `poolCount`), `services.SimAllocTagged("HOT UNITS",
maxUnitsSetting × 20)` (`Game.list_1435f`) and `services.SimAllocTagged("HOT RADAR UNITS", maxUnitsSetting × 100)` (`Game.hotRadar`);
`Game.unitsEnd` is the last of the `poolCount` records. In the recording `maxUnitsSetting` is 250: 2501 records, 700280, 5000 and
25000 bytes. Then:

- for each record *n* from 0 to `poolCount` − 1: `id` is *n* and `def` is `Game.defs` (the block offset of type 0);
- record 0 has `playerIndex` 255 and `player` 0;
- the 10 players (`Game.players`) are put in an order by a **sort** that calls `mission.GetGameType()` once for each comparison it
  makes (the sort orders a list of the ten players, the `Player` records themselves do not move; in a comparison *p* is the element being placed and *q* the one it is compared with): the comparison of players *p* and *q* is "*p* before *q*" when `GetGameType()` is 3 and `p.id` < `q.id` (both as unsigned numbers), else
  when `GetGameType()` is not 3 and *p*'s record is below *q*'s in the block. The calls are what the replay compares, and the final order gives the slices; they are those of an insertion sort of a list *L*[0] to *L*[9] that starts as the players in the block's order: for *i* from 1 to 9 in
  order, with *e* = *L*[*i*]: first *before*(*e*, *L*[0]) is asked (one call); when it holds, *L*[0] to *L*[*i* − 1] move up to *L*[1] to *L*[*i*]
  and *e* becomes *L*[0]; when it does not, *j* starts at *i* and, while *before*(*e*, *L*[*j* − 1]) holds (one call each, the call against *L*[0] included), *L*[*j*] becomes *L*[*j* − 1] and *j* falls by 1, and
  at the first call that does not hold *e* becomes *L*[*j*]. With game type 2 the order is the players' own, nothing holds, and
  every *i* makes two calls (*e* against *L*[0], and *e* against *L*[*i* − 1]): 18 calls, as the recording shows. With game
  type 3 the order is ascending `id`, and the calls follow from the rule above (the recording has game type 2);
- the player at position *i* (0 to 9) of that order gets the slice *i*: with *c* = `maxUnitsSetting` × *i* + 1, `unitsBegin` is
  record *c*, `unitsEnd` is record *c* + `maxUnitsSetting` − 1, `firstIndex` and `lastIndex` are those two records' ids;
  each record of the slice has `player` that player, `playerIndex` its `index`, and `group` −1.

All other fields of the records are 0, the allocation being zero.

### `GetMovementLimits(out, capacity)`

Copies the limits of the defined movement classes into the buffer `out` (the module's memory, 16 bytes per entry). For each class
index *i* from 0 to 31 in order, while fewer than `capacity` have been written, the class whose `name` is 0 is passed over, and
another writes the 16 bytes at `out` + 16 × *count*: `index` *i* (32-bit), then `footprintX`, `footprintZ`, `maxWaterDepth`,
`minWaterDepth` (16 bits each, signed), then `maxSlope`, `badSlope`, `maxWaterSlope`, `badWaterSlope` (bytes), the layout of
`MapMoveLimits` (`kit:interfaces/map.h`). The result is the number of entries written (15 for the recording's 32 classes).
The call writes no field of the block and makes no import.

## 5. Exactness

**Notation.** f32(*x*) rounds a real *x* to the nearest 32-bit float and f64(*x*) to the nearest 64-bit float,
ties to even. Tr(*x*) is the kit runtime's `ftol` of a double: truncated toward zero to 64 bits, of which it is
the low 32 bits. Comparisons are of the exact values. Integer arithmetic is 32-bit and wraps, with `/` truncating
toward zero and `>>` arithmetic, unless a line says unsigned. A narrow field is sign-extended when signed and
zero-extended when unsigned (section 3 gives each type), and a write keeps the field's low bits.

- **Random draws:** `services.RandomInt` only (the generator of `rng.seed`, not a game logic stream), two per
  created unit: `RandomInt(d.buildangleUnsigned)` first, then `RandomInt(65536)`, as Create orders them. A range
  below 2 gives 0. No other slot draws. The load slots draw nothing, from either stream.
- **The build step** (Build): *N* = f32(min(max(f64(*L* − f64(*x* / *T*)), 0), 1)), *T* converted exactly; *S* =
  f32(*L* − *N*); *E* = f32(*d*.`energyCost` × *S*) and *Mc* = f32(*d*.`metalCost` × *S*); *L* × *D* and *N* × *D*
  are f64 products (*D* converted exactly) given to Tr. −*Mc* is *Mc* with its sign flipped. max(*hp* + `health`, 0)
  is signed; min(*hp* + `health`, *D*) compares the sum, read unsigned, with *D* (Q2).
- **The decay** of BUILD_DECAY: *x* = −f32(f64(*T* × `ticks`) / *d*.`energyCost`), the product of integers being
  32-bit and wrapping.
- **The repair** (Repair): *D* × *x* and *d*.`energyCost` × *x* are f64 products; − 1, / *T* and + 1 are f64
  operations in that order; Tr gives *n1* and *n2*, each then made at most 1 (signed). float(*n2*) is exact.
- **The self-repair amount**: (`healtimeUnsigned` × 8) / 30 is an integer, converted exactly to a float.
- **The health percentage** (Q1) and Kill's severity: Uq(*a*, *b*) converts *a* to unsigned 32 bits and divides
  by *b* (unsigned 32-bit), truncating; the quotient is read back as a signed number before the clamp. `health`
  is sign-extended before × 100 and × −100.
- **The reclaimed metal** *Rm* of Death: f32(f64((1 − `buildLeft`) × *d*.`metalCost`)), the difference being
  exact.
- **Rot(a, x, z)**: the kit runtime's `rotate_point` (`kit:runtime/vectors/README.md`, "Rotating a point") of the
  angle *a* (16 bits) and the point.
- **A(x, z)**: the kit runtime's `angle_of_vector` ("Angle of a vector"), kept to its low 16 bits.
- **SC(a, s)**: the kit runtime's `scaled_cosine` ("Scaled sine and cosine") of the 16-bit angle *a* and the scale
  *s*.
- **Align's numbers**: the four averages and every `(… × fx) / 16` divide truncating toward zero; |·| of a 32-bit
  difference wraps (|−2³¹| is −2³¹); `yWhole`, `pitch` and `bank` keep the low 16 bits. In Bob, *w* = (*q* × 65536) /
  *s* is a 64-bit signed quotient kept to 32 bits, (2*w*) >> 16 is a 64-bit shift kept to 32 bits, and *m* × *n* /
  60 is unsigned; *s* of 0 (a `maxvelocity` below 2) has no defined result in the reference, and the module takes
  Bob as 0 (ozgb/btm#25).
- **Height's products**: × 65536 is a 32-bit shift left by 16, wrapping; (`seaLevel` − `draft`) are integers.
- **The search** (`FindUnitType`, `FindUnitTypeId`): with *lo* = 1 and *n* = `Game.unitDefCount` − 1 (signed),
  while *n* > 0: *h* = *n* / 2; when `_strcmpi(defs[lo + h].unitname, name)` < 0, *lo* becomes *lo* + *h* + 1 and *n*
  becomes *n* − *h* − 1; otherwise *n* becomes *h*. The type found is `defs[lo]` when *lo* < `unitDefCount` and
  `_strcmpi(name, defs[lo].unitname)` is 0, else none. On a table sorted by `_strcmpi` this is the first type
  whose name equals *name*. The search reads names only, so the order of its reads is not compared; its answer
  on a table that is not sorted is the one this bisection gives.
- **D**, the distance of `GetFactoriesInRadius`: hi(*dx* × *dx*) + hi(*dz* × *dz*), *dx* = `pos.x` − `x.pos.x`, *dz* =
  `pos.z` − `x.pos.z`, hi being the high 32 bits of the signed 64-bit product (the runtime's `mul_hi`); `radius`² is
  32-bit and wraps; the comparison is signed.
- **Grow**: a full vector of length *n* gets room for 1 when *n* is 0, 2 when *n* is 1 and 2*n* otherwise: in order,
  `services.SimAlloc(4 × room)` for the new storage, the elements copied, the old storage freed (`services.SimFree`,
  made even when the old storage is 0, the first growth); *first*,
  *last* and *end* then point into the new storage.
- **Cell(p, f)**, Place and Wreck's indices: as section 4 states them.
- **The load's readings.** *int* is the C `atoi` (MSVC 5's, which wraps on overflow), *dbl* the C runtime's `atof` (`kit:runtime/vectors/README.md`, "Text to a number", the `double_text` vectors; the value to match is that
  scanner's, whatever the digits' correct rounding; `kit:docs/files-gate.md`, "The TDF reading" has fixture values),
  and *fixed* the `atof` double times 65536.0 converted by the kit runtime's `ftol`. *float* of an integer or of a double rounds to nearest, ties to even.
  A narrow field keeps the low bits of the value (section 4, "The load slots"); the 8-bit and 16-bit fields `draft`,
  `capacity`, `makesMetal`, `mobile` take the value's low byte or word, the signed ones (`transportcapacity`, `turnrate`,
  `range`) read it signed.
- **The load's arithmetic**: the default of `moverate1` and `moverate2` 2 × `maxvelocity` wraps in 32 bits; `maxslopevelocity` is the
  64-bit quotient `(maxvelocity × 65536) / ((maxslope + 1) × 65536)` truncated toward zero, kept to its low 32 bits; the
  model's extents and `radius` are 32-bit wrapping integers with `/` truncating toward zero; `loadPctUnits` is the
  unsigned 8-bit `(u × 100) / unitDefCount`; a face's height in the model's sort is the 32-bit sum of `y` divided by the
  count, truncating toward zero, and a model's height is a signed 32-bit maximum.

## 6. Quirks

- **Q1**: the health percentage divides 100 × `health` by `maxHealth` unsigned; a negative `health` gives 100.
- **Q2**: Build's cap compares `health` plus the gain with `maxHealth` unsigned; a negative sum gives
  `maxHealth`.
- **Q3**: the self-repair's test `health` < `maxHealth` is unsigned; a unit with negative health does not repair
  itself.
- **Q4**: Repair adds at most 1 point of health and asks at most 1 unit of energy per call, whatever the amount.
- **Q5**: Kill clears bit 0 of the player's `flags` when the unit is the commander, whether or not the player is
  simulated and whatever the commander-death rule.
- **Q6**: FORGET_ATTACKER sets bit 14 of `Unit.flags`, the dying flag; the next unit pass kills the unit with its
  `lastDamageType`.
- **Q7**: a SEND sends the unit and then damages it with 30000 of damage kind 4; a CAPTURE without `present`
  damages the captured unit the same way after its copy is made.
- **Q8**: KILL with `selfDestruct` 0 is a damage of 30000 of kind 3 from the unit to itself; with `selfDestruct` 1
  the unit detonates and dies at once.
- **Q9**: the load reads each file from its plain directory (`units`, `objects3d`, `scripts`, `guis`, `gamedata`,
  `download`). 3.1c first looks in the directory of the player's preferred language (`units-english`) and reads the
  language's variants of `name` and `description` (`frenchname`), which no import gives a module; a language directory and
  the language keys are outside the contract (the recording's `f` lines for the language directories, `units-english\...`, and
  for the listing `download-english\*.TDF`, show size 0).
- **Q10**: `buildMenuPageCount` is the number of consecutive gui files `<base>1.GUI`, `<base>2.GUI`, … plus 1, so a type
  with `<base>1.GUI` and `<base>2.GUI` has 3 and one with only `<base>1.GUI` has 2; with none it is 1 when `<base>0.GUI`
  exists and 0 when not. The download menus then raise it to the highest `page` of an entry that names the type.
- **Q11**: a type's `count` of what it builds counts only the names that are types, in the order of the fields; a
  `canbuild<k>` that is no type adds nothing and a gap in the numbering ends the list. The ids that
  `LoadDownloadMenus` appends can repeat an id the list has.
- **Q12**: the yard map's last character fills every cell the text does not reach, and the characters of the text that are not
  codes (blanks included) are skipped.
- **Q13**: the category `none` is a category like any other and has a mask: a type whose category field is absent points at
  the mask of `none`, and a type may also be a member of it by a category word `none`.
- **Q14**: the sort of the types orders by name only; two types whose names differ only in case, or are equal, have no
  defined order (the game's data has none). A type's `id` is its index after the sort, so every `ids` list and every category
  mask names types by their new index.
- **Q15**: a record of a download file with no `UNITMENU` field, or one that names no type, still raises the list's `count`,
  and an entry of such a record is zero (`typeId` 0, the type `None`).
- **Q16**: the extra category words a text can have (section 4, "The categories") is 3.1c's, kept as it is: the recording has the mask it makes (57 masks, not 56). A point at or past the end of the text reads nothing and ends
  the step (ARMVADER's does, after `E`); a point beyond the 100 bytes the text is read into is outside the contract.

## 7. Examples

Each is a call of the kit's recordings; the inputs are the values the recording gives at the call (its `r`
lines, or the last value an earlier line gave).

1. **Build progress.** `kit:tests/replay/units/orders-build-patrol.txt`, tick 148, `AddBuildProgress(Unit#1,
   Unit#2, 10.0)`. `Unit#2` is a `UnitDef#112` (`buildtime` *T* 2495, `maxHealth` *D* 326, `energyCost` 760.0,
   `metalCost` 145.0) with `buildLeft` *L* 0x3f2ff7e6 (0.68737638) and `health` 102. *x* / *T* = 0.0040080160...;
   *N* = f32(0.68336836...) = 0x3f2ef13b; *S* = f32(*L* − *N*) = 0x3b835580 (0.0040079951); *E* = 0x4042f2ea
   (3.0460763), *Mc* = 0x3f14c6db (0.58115929); *hp* = Tr(224.08470) − Tr(222.77809) = 224 − 222 = 2. Imports:
   `ScheduleEconomyRequestGranted Unit#1 3 = 1`, then `Emit (2,0,Unit#1,3,f32:0x4042f2ea,f32:0x3f14c6db) 24` (ECON_REQUEST:
   player 0, builder, resources 3, *E*, *Mc*). Writes:
   `netDirtyFlags` −32768 (0x8000), `health` 104, `buildLeft` 0x3f2ef13b; result 1.
2. **Repair.** `kit:tests/replay/units/orders-air-repair.txt`, tick 848, `AddRepairProgress(Unit#2, Unit#4, 6.0)`.
   `Unit#4` is a `UnitDef#29` (`maxHealth` 280, `buildtime` 8844, `energyCost` 4320.0) with `health` 276. *n1* =
   Tr((1680 − 1) / 8844 + 1) = Tr(1.18985...) = 1; *n2* = Tr((25920 − 1) / 8844 + 1) = Tr(3.93068...) = 3, made 1.
   Imports: `ScheduleEconomyRequestGranted Unit#2 1 = 1`, `Emit (2,0,Unit#2,1,f32:0x3f800000,f32:0x00000000) 24` (ECON_REQUEST with energy 1.0),
   `Emit (256,Unit#4,Unit#2,1,10,0) 24` (DAMAGE of 1, kind 10, from the builder), after which the recording gives `m Unit#4.health 277`; result 1.
3. **Creation.** `kit:tests/replay/units/orders-factory.txt`, tick 19, `CreateUnit(0, 68, (41943040, 65536,
   16777216), 0, 1, 0)`. `UnitDef#68` has `origin` (6, 6), `buildangle` 4096, `mobile` 0, `flags1` 0x008000c9 and a
   script. The first free record of `Player#0`'s slice is `Unit#2`. Cell: (41943040 − 3145728 + 524288) >> 20 = 37
   and (16777216 − 3145728 + 524288) >> 20 = 13. `RandomInt 4096 = 3957` gives the heading 3957 + 32768 − 2048 = 34677;
   `RandomInt 65536 = 39223` the `hoverBobPhase`. The imports are those of Create, in its order: the draw,
   `Emit (137,Unit#2) 8` (SIGHT_RESET), three pairs of `Emit (99,Unit#2,w) 12` and `Emit (259,Unit#2,w) 12` (TGT_RESET
   and RELEASE, *w* 0 to 2), `Emit (0,0,Unit#2) 12` (ECON_RESET), the draw, `Emit (226,Unit#2,0) 12` (SQUAD),
   `NewUnitScript`, `SetCob` (with *d*, `UnitDef#68`), `CreatePlayerObjectState` (with *M*, the
   address of `UnitModel#68.model`, then `UnitDef#68`), `SetObjectState`, `Emit (416,Unit#2,0,0,"Create",null,1,0,0,0,0,0) 76` (START
   `"Create"`), `Emit (261,Unit#2) 8` (INIT_SLOTS), `ScheduleMetalExtraction`, `Emit (160,Unit#2) 8` (MAP_ADD),
   `SendNewUnit`, `Emit (130,Unit#2) 8` (LOS_REVEAL), `Emit (194,Unit#2) 8` (CREATED); no MOVE_NEW (`mobile` 0) and
   no Height import (`motion` 0). `flags` becomes 0x30e40221: mode 1, bits 5, 9, 18, 21, 22, 23, 28 and 29 (bit 16
   was set and Height cleared it); `buildLeft` 1.0; `Player#0.unitCount` and `unitsCreated` become 2.
4. **A death.** `kit:tests/replay/units/console-units.txt`, tick 150, `UpdateUnitTail(Unit#251, 1)`. `Unit#251` is
   `Player#1`'s commander (`CORCOM`, `UnitDef#167`, `maxHealth` 3000) after a self-destruct: `flags` 0x90e44021
   (dying), `health` −27000, `lastDamageType` 3, `lastAttackerSlot` 1, `attacker` itself, `prevHealthPercent` 100.
   Height does nothing: `flags` lacks 0x10000 and the type's `flags1` lacks 0x1000. Kill(u, 3): *v* = clamp((Uq(2700000, 3000) + 100) / 2, 1, 100) =
   clamp(500, …) = 100; `QueryScript … "Killed" (100) (0)` leaves 100 and 0. `GetSlotDpid 1 = 1`; `Player#1` is
   active of type 2, so `SendUnitKilled Unit#251 100 0 3`; `FindSlotByDpid 1 = 1`. Death: no EYEBALL
   (`playerIndex` is 0); DIED (8), STOP (12), REMOVE_UNIT_SPEECH `[251]`, SQUAD (12), REMOVE_SHOTS (8), MAP_CLEAR
   (8), LOS_REMOVE (8, `mapFlags` 15). The credit of kill type 3: `Player#0.shareVision[1]` is 0, so `losses` and
   `commanderLosses` of `Player#1` become 1; the rank pass (`Player#1` active, type 2, rank 1): `GetGameType = 2`
   twice, no player below, no change; SCORE_FLASH `[1,1]`. DETONATE (12, `selfDestruct` 1: `Emit (258,Unit#251,1) 12`; *v* 100 and `buildLeft` 0). No wreck
   (*w* 0). `DeleteScript`, `FreeObjectState`, MOVE_DESTROY (8, then `m Unit#251.motion null`). `unitCount` 2 → 1.
   The commander rule (`commanderDeath` 1): POP_TO_GAME_LAYOUT `[1]`, KILL_UNITS (12). Writes: `script`, `state`
   null, `unitDefIndex` 0, `def` `UnitDef#0`, `flags` 0x80e44001, `Player#1.flags` 0.
5. **Repair query.** `kit:tests/replay/units/orders-air-repair.txt`, tick 852, `CanRepair(Unit#4, Unit#1)` is 0:
   `Unit#1`'s `health` 3000 is its `maxHealth`. `CanRepair(Unit#4, null)` is 0.

6. **Reclaim and load queries.** `kit:tests/replay/units/orders-guard-reclaim.txt`, tick 250, `CanReclaim(Unit#1,
   Unit#2)` is 1: `UnitDef#34.flags2` 0x0056f6fb has 0x400, `Unit#2.flags` 0x30282321 has mode 1, and
   `UnitDef#112.flags2` 0x00500004 lacks 0x1000. `kit:tests/replay/units/units-transport.txt`, tick 4100,
   `CanLoad(Unit#3, Unit#1)` is 1: the target's `UnitDef#34.flags2` lacks 0x80000; the transport's
   `UnitDef#122.flags2` 0x005001e8 has 0x100; `Unit#3.cargo` is null, so 0 units against `transportcapacity` 5;
   `Unit#1.motion` is set; `footprintx` 2 ≤ `capacity` 3; `Unit#1`'s mode is 1; `UnitDef#122.flags1` 0x008090a9
   lacks 0x800 but the target's `UnitDef#34.minwaterdepth` is −10000; `posY` 65536 plus the model height is above 0 (`seaLevel` 0);
   `buildLeft` 0.0.
7. **A detach.** `kit:tests/replay/units/orders-air-repair.txt`, tick 852, `Apply` of ATTACH_TO_PIECE (size 20) with
   `unit` `Unit#4`, `target` 0, `piece` −1, `mode` 2. `Unit#4` (`flags` 0x10e40020: alive, not a structure, no
   cargo) is carried by `Unit#2`, whose `cargo` is `Unit#4`. Imports: `network.SendAttach Unit#4 null -1 2`; the
   unit leaves its carrier's list (`Unit#2.cargo` takes `Unit#4.cargoNext`, null); `transportPiece` 255, `carrier`
   and `cargoNext` 0, then PREPEND_BUCKET (8), after which the recording gives `m Unit#4.cargoNext Unit#2` (map's
   write, which stands); MOVE_MODE (12) with mode 2; no BE_CARRIED (no target); DESELECT_IF_INELIGIBLE `[4]`.
   Writes: `Unit#4.transportPiece` 255, `Unit#4.carrier` null, `Unit#2.cargo` null; outcome 1.
8. **The units pass.** `kit:tests/replay/units/orders-air-fights.txt`, tick 8, `UpdateAllUnits()`: `Player#0` and `Player#1`
   are active, of type 1, with index 0 and 1; each holds one unit (`Unit#1` and `Unit#251`, both with a script and a
   `motion`, both of players of type 1); the other players are inactive. `Game.f14353` becomes 0, and each head adds 1
   (2 at the end, the value it read). For `Unit#1`, in order: `SchedPassDeliver 2`, `SchedPassDeliver 6`,
   `UpdateUnitWeapons Unit#1`, `SchedPassDeliver 2`, `SchedPassDeliver 13`, `RunScripts CobScript#1 1`,
   `SchedPassDeliver 2`, `GetMissionParams` (the body, which answers 1), `SchedPassDeliver 3`, `RunOrders Unit#1`,
   `SchedPassDeliver 3`, `RunSecondaryOrders Unit#1`, `SchedPassDeliver 14`, `UpdateMotion Unit#1`, and
   `SchedPassDeliver 2` before the tail, which runs one event through `Apply`: `c units.Apply (385,Unit#1) 8 = 1`
   (SFX_OCCUPY). `Unit#251` runs the same sequence and the same delivery (`c units.Apply (385,Unit#251) 8 = 1`).
   The network step is made only in a network game, which no recording holds.

9. **A type's load.** `kit:tests/replay/units/orders-guard-reclaim.txt`, `LoadUnitTypes`, `UnitDef#1` (`ARMAAP`, after the
   sort), from `units\ARMAAP.FBI` (the name keeps its case, section 4, "Paths"): `SoundCategory=AIRPLANT`, `ExplodeAs=LARGE_BUILDINGEX`, `Category=ARM PLANT CTRL_F LEVEL2
   NOWEAPON NOTAIR NOTSUB ` (the blank before the `;` is not part of the text read: no extra word, *k* is 7 and `NOTSUB` has 6 bytes), `YardMap=ooooooo ooooooo occccco occccco occccco occccco;`,
   `Corpse=armaap_dead`, `BMcode` 0 (so `mobile` 0), `FootprintX` 7 and `FootprintZ` 6. The type's imports: `orders.MissionTypeFromName
   ""` (the field is absent), `services.SimAllocTagged("CATEGORY MASK", 64)` for each category text not met before,
   `features.FindOrLoadFeatureType "armaap_dead"` (the recording answers 7, so `corpse` 7), the three `weapons.FindWeaponByName ""`
   (null: `weapons0`, `weapons1` and `weapons2` are the default weapon, `weapondef#0`), `FindWeaponByName "LARGE_BUILDINGEX"`
   (`explodeas` `weapondef#208`) and `"LARGE_BUILDING"` (`selfdestructas` `weapondef#202`), `services.SimAllocTagged("BUILDING YARD", 42)`
   (the 7 by 6 cells: `o` is 0x2f and `c` is 0x2d), and `scripts.LoadScript
   UnitDef#1 "scripts\\ARMAAP.COB"`. Writes: `flags1` 0x008000c9 (bits 0, 3, 6, 7, 23) and `flags2` 0x005000cb, `soundcategory` 40
   (`AIRPLANT` is the 41st root section of `gamedata\sound.TDF`, index 40), `radius` 4543829 (`modelSizeZ` 6291456 plus `modelSizeX` 7340032, over 3),
   `modelMinX` −3670016, `modelMaxX` 3670016, `modelMinZ` −3145728, `modelMaxZ` 3145728, `modelMaxY` 4883087 (the height of the
   model of `objects3d\ARMAAP.3DO`), `modelMaxYHigh` 74, `origin` (7, 6), `energyCost` f32:0x458d4800, `metalCost` f32:0x450a2000,
   `maxHealth` 2100, `buildtime` 17376, `yardmap` `[42] 0:2f2f2f2f2f2f2f2f2f2f2f2f2f2f2f2d2d2d2d2d2f2f2d2d2d2d2d2f2f2d2d2d2d2d2f2f2d2d2d2d2d2f`,
   then the `canbuild` step `count` 5 and `ids` `[5] 0:03001a005d0045003f00`, and `LoadDownloadMenus` appends the id 0x17 (23, `ARMAWAC`,
   from `download\ARMAWAC.TDF`: `UNITMENU=ARMAAP; MENU=3; BUTTON=0; UNITNAME=ARMAWAC;`) to give `count` 6, `ids` `[6] ...1700` and
   `buildMenuPageCount` 3 (it was 2 from the gui files).
10. **A movement class.** In the same call, `gamedata\moveinfo.TDF` has `[CLASS0] Name=KBOTSS2; FootprintX=2; FootprintZ=2;
   MaxWaterDepth=12; MaxSlope=32;`: `MovementClass#0` is `footprintX` 2, `footprintZ` 2, `maxWaterDepth` 12, `minWaterDepth` −10000,
   `maxSlope` 32, `badSlope` 16, `maxWaterSlope` 255, `badWaterSlope` 127. `[CLASS9] Name=BOATS4; FootprintX=4; FootprintZ=4;
   MinWaterDepth=3;` is `MovementClass#9` with 4, 4, `maxWaterDepth` 10000, `minWaterDepth` 3, `maxSlope` 255, `badSlope` 127, `maxWaterSlope`
   255, `badWaterSlope` 127. `UnitDef#2` (`ARMAAS`, `MovementClass=BOATS4`) has `movementclass` `MovementClass#9`, `footprintx` 4 and `maxwaterdepth` 10000.
   `GetMovementLimits` writes the 240 bytes of its output buffer and returns 15, the number of classes the file defines.
11. **A category word nobody asked for.** `ARMVADER` (`UnitDef#131`) has `Category=ARM KBOT WEAPON LEVEL2 NOTAIR NOTSUB KAMIKAZE`, *k* is 7 (`NOTSUB ` is 7 bytes and `KAMIKAZE` has 8), so after `KAMIKAZE` the text from byte 7 of `KAMIKAZE`, `E`, is one more
   word, and its mask is made at this type (the mask import of this type is the only one: every other word of the type is known). The call makes 57 masks. `CORROACH` has the same last words and finds the mask of `E`.
12. **The unit pool.** Same recording, `AllocateUnitMemory`: `services.SimAllocTagged("UNIT MEMORY", 700280)` (2501 records of 280
   bytes), `("HOT UNITS", 5000)`, `("HOT RADAR UNITS", 25000)`; `Game.poolCount` 2501, `Game.unitsPerPlayer` 250,
   `Game.unitsEnd` `Unit#2500`; `Player#0` owns `Unit#1` to `Unit#250` (`firstIndex` 1, `lastIndex` 250), and the sort of the 10 players
   by `GetGameType` makes 18 `mission.GetGameType` calls.

Not covered by any recording: `UpdateAllUnits`'s network step (the units of a network game), `KillUnit`, `FreeFactoryIndex`, `GetFactoriesInRadius`,
`UnitRefUnlink`; `Apply` of FINISH_CONSTRUCTION, BUILD_DECAY, REPAIR, SET_STANCE, SET_BUILD_STATE, SEND,
CAPTURE, FORGET_ATTACKER, KILL_ALL and RELOAD_TYPE; the water damage, the selection reset, the self-repair and a
result of 0 of `UpdateUnitBody`; the wind of `UpdateUnitHead`; `FindUnitType` and `FindUnitTypeId` with a name
that is no type; a wreck that is placed (both rows of Wreck; the chain of `dead` that ends with no placement is
recorded, `mission-victory` tick 181); Height's rows with 0x100000 and with 0x80000, and Align on a unit that does
not hover, with `firstFace` below 0 or stopped at the map's edge; Place with a change of cell; Attach with a
target, from a carrier's list past its first unit, or with no carrier; Finish, in every slot that reaches it;
Create with no script, with an `id`, with a `maxThisUnit`, with an isfeature type, and its refusals; the credit
of kill types 5 and 6, and of kill type 1 with a killer slot (the one recorded has slot 10); a rank change and
PLAYER_TOOK_LEAD; the last unit of a player; a death with cargo or a carrier; Kill with a `script` of 0; a vector
that grows, and a refill that admits a unit; Build with a negative amount and a refused request; a refused
Repair; the activation bits 2 and 3 and the loss of bit 1 (Bits); Occupy's states 1, 2 and 3; SCRIPT_VALUE with
`which` 1, 19 or 20; KILL with `selfDestruct` 1; NOTIFY_REFS with references; `CanLoad` and `CanReclaim`
answering 0, and `CanLoad` with cargo; the faces, vertices and mirroring of a model (no units recording reads them; only the height of each model is judged, through `modelMaxY` and its sizes); `LoadUnitTypes` for a type whose `flags1` lacks 0x00800000 (dropped), a `soundcategory` that is absent or a number, a `<base>0.GUI` that exists (every `<base>0.GUI` probe of the recording has size 0, so `gui` is 0 for all 278 types), a `sidedata.TDF` with no root `CANBUILD` section, or a name that is no type (a builder with no child section named like it is covered: eight of the 53 builders) `GetMovementLimits` with a `capacity` below 15, and `LoadDownloadMenus` with `FindFirst` returning −1; `AllocateUnitMemory` with game type 3 (the sort of the players; the recording has game type 2); the unit record fields no `w` line judges (`Game.types`, `Game.units`, `Game.list_1435f`, `Game.hotRadar`, `Game.buildLists`, the entries of a list: `typeId`, `page`, `slot` and `name`); `LoadUnitTypes` for a type with no FBI file or no `UNITINFO` record (every type of the recording has both), a Category text of one word, a `download` file listed under another order, and a refusal of any of the five load slots (the game's data holds no refusal). Some writes are in no `w` line, so a replay does not compare them:
Create's `heading`, `bank` and `pitch`, `UnitRefInit`'s `value`, and a death's reset of its references (for
example `Order#N.link.owner`).

## 8. Kit version

Kit `interfaces-v212` and `reference-traces-v108`.

The NaNs rule and the manifest entry's budgets of section 2 are stated at `interfaces-v237`, the first kit that has the
canonical-NaN rule (ABI section 3.3). The pin above holds for the rest of this spec.

The units interface is version 7.2 (`UNITS_VERSION_MAJOR` 7, `UNITS_VERSION_MINOR` 2), and the imports are against
`scripts` 4 (4.0 makes `SetCob` and `CreatePlayerObjectState` take the unit type, and `scripts.LoadScript` loads a
type's script from units' load).

**The pin.** This spec is judged at `interfaces-v212` and `reference-traces-v108`, the first tags that carry the change of
#1753: the entry of `units` lists the five load slots, with `files` among its majors; its `imports` include
`orders.MissionTypeFromName` (the lookup of the `defaultmissiontype` text is a seam call of orders, not units' read of
orders' table: the maintainer's decision of 2026-12-13) and so do `files.FindFirst`, `FindNext` and
`FindClose` (the download listing); the reads of `UnitDef.side`, `aiWeight` and `maxThisUnit` of `LoadUnitTypes` are
recorded, and the recording `orders-guard-reclaim` is recorded again; the entry's `size_budget` is 48000; and a replay reads
a field of the `alloc` kind that holds an address of the load region as `?load`.

**What `interfaces-v212` settles.** The load slots (ABI 18): `LoadAlloc` for what the load keeps; a code field is the
entry's number plus 1 and 0 for none; a pointer to load data is a linear address (ABI 7.1) and a block pointer is an
offset; the `find` record tells an entry of an archive (last write time 0) from one on the disk, which the download files
do not need (the load reads a download file wherever the files service finds it); the load takes the branch of no saved
game (the maintainer's decision of 2026-12-13: `Game.pendingSaveStore` is outside the contract); and the sound
categories are read by the module from `gamedata\sound.TDF` (the same decision: `Game.entries_37e13` is not an input).

**Where the ABI sections differ.** ABI 7.1 says the engine loads or makes a frame table or a model before the match
starts and the host copies them into the region; ABI 18.4 and 18.7 say a module that loads its own data makes them
itself, in 3.1c's layout. This spec follows 18.4 and 18.7: units owns the unit types' models and makes them as "Making a
model" says.

The kit gaps of section 2 (K10 to K13) are the maintainer's to route.
