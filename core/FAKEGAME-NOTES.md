# The synthetic game directory (`tools/fakegame.py`) and what running the core on it found

For tests that need neither retail data nor the kit, the crate `made-data` makes a smaller game directory with invented names
(`cargo run -- DIR` in `made-data`); `core/tests/made_data.rs` plays matches on it. What follows is about the script.

There is no retail data on this machine. `tools/fakegame.py` builds a small, format-correct game directory so that
`core play --game DIR /data/reference/scenarios/NAME.txt --out OUT` can be run end to end.

```sh
python3 -I /work/core/tools/fakegame.py /tmp/game                 # The Pass only (skirmish2 and every scenario on The Pass)
python3 -I /work/core/tools/fakegame.py /tmp/game --all-maps      # a map for every name the reference scenarios use
python3 -I /work/core/tools/fakegame.py /tmp/game --loose         # everything loose except the weapon files (see below)
/work/core/target/release/core play --game /tmp/game /data/reference/scenarios/skirmish2.txt --out /tmp/out
```

The output is `DIR/fake.hpi` (one archive, written with `/data/tools/filesfixtures.py`'s `archive`, stored not
compressed; about 0.5 MB for one map, 6 MB for all 37). The data is *made up*: names and stats are plausible, the unit names
are the retail names the scenarios spawn (164 unit types, both sides), nothing is retail bytes.
`--all-maps` reads `/data/reference/scenarios` to size each map so that every position a scenario uses lies on it, to
find where each player starts (the first order of its commander), to keep those places dry/clear, and to put a small
reclaimable feature where a scenario reclaims.

Debug aids added to the core (all off unless the variable is set):

| variable | what |
| --- | --- |
| `CORE_FILELOG=1` | every name a module looks up through the files imports (`LengthByName`, `ReadAt`, `OpenRead`, `FindFirst`, and `TdfFile_LoadFile`) with the result, on stderr (`files_svc::flog`) |
| `CORE_CALLLOG=1` / `all` / `pub` | `1`: every slot call of the load; `all`: every slot call with arguments and results of the calls modules make, and every event delivered to an `Apply`; `pub`: the published effects (publisher, kind, size, tick) and the `Apply`s |
| `CORE_DEBUG=1` | the load step that failed and the phase of `run_inner` |
| `CORE_NOPRES=1` | the core's own loop without the presentation module (lead's switch); the next three apply to it |
| `CORE_DUMP=N` | every N ticks the alive units (type, group, position, flags, orders) and the players' stores |
| `CORE_CELLS=x,y`, `CORE_GRID=x,y`, `CORE_VIS=x,y` | with `CORE_DUMP`: the map cells, the height grid cells and the explored/visibility words around a point |
| `CORE_PROFILE=1` | at the end, the time per module slot (self time without the nested slot calls and imports), per host import, the tick logic and the state hash |

## What each module needed of the data (the "load")

* **sidedata** (`gamedata\sidedata.tdf`): read twice, by the core (`setup::load_sides`: *every* root section, up to five, is a
  side: its `name`, `nameprefix`, `commander`) and by `units` (`CANBUILD`, a root section with one child per builder holding
  `canbuild1..n`, no gap). So the `CANBUILD` section must come *after* the sides, or it counts as a side (doubtful, see below).
  A builder needs its list *in the file* even for the commander: with no `CANBUILD` child `count` is 0 and the AI never builds.
* **units** (`units\*.FBI`, `objects3d\<objectname>.3DO`, `scripts\<unitname>.COB`, `gamedata\moveinfo.tdf` (`CLASS0..31`, `Name`,
  `FootprintX/Z`, `MaxWaterDepth`, `MinWaterDepth`, `MaxSlope`, `MaxWaterSlope`), `gamedata\sound.tdf` (only the root section names
  are read: a unit's `SoundCategory` is the number of its section), `guis\<name>0.GUI` (absent is fine), `download\*.TDF`
  (absent is fine)). A unit needs a model whose base piece has a *selection primitive* (`Piece(selection=0)`): the ground height of a
  unit is computed by `Align` from that face; with `selection` -1 a unit stays at `y = 0` (below the sea level: the commander could not
  see anything, builds were refused as "not visible"). The model's pieces must be named like the script's piece list
  (`base turret barrel flare pad`).
* **scripts** (`scripts\<unitname>.COB`): any valid COB. The scripts here (`cob_for`) are assembled from a handful of opcodes and give
  every unit what the modules ask for by name: `Create`, `StartMoving`, `StopMoving`, `SweetSpot`, `Killed`, `QueryNanoPiece`,
  `Activate`/`Deactivate`, `QueryPrimary`/`AimFromPrimary`/`AimPrimary`/`FirePrimary` (and the other two weapons), `StartBuilding`/
  `StopBuilding`, `QueryBuildInfo`, `QueryLandingPad`, `QueryTransport`. **A factory's `Activate` must open the yard and set
  INBUILDSTANCE (unit value 5)** as the retail factory scripts do: orders' `BuildingBuild` state 1 waits for it for ever. And
  `QueryBuildInfo` must answer a piece that lies *outside* the factory's footprint (the `pad` piece), or the footprint test refuses
  every site.
* **weapons**: `Weapons\*.tdf`, **read from archives only** (a loose file has a nonzero write time and is skipped: weapons.md Q12), so
  `--loose` still puts `weapons/WEAPONS.TDF` in the archive. `gamedata\allsound.tdf` (sections with `sound=`), `anims\<explosiongaf>.GAF`
  with the `explosionart` sequence for every weapon (also `waterexplosion*` / `lavaexplosion*` according to the map's `lavaworld`).
  Weapons are by role (`LASER`, `CANNON`, `DGUN`, `NUKE`, `ANTINUKE`, `TORPEDO`, ...), ids 1 to 31, the explosion weapons `*_UNITEX`,
  `*_UNIT`, `COMMANDER_BLAST`, `COMMANDER_SELFD`, the meteor weapon `METEOR` (id 30).
* **features**: every `*.tdf` below `features\` (the walk goes into sub-directories; the order of the files is the order of the archive).
  Sprite features need `anims\<filename>.GAF` with the `seqname*` sequences; model features `objects3d\<object>.3DO`. Every unit type
  needs its `corpse` feature (`<UNIT>_DEAD`) and each feature its `featuredead` chain.
* **los_radar**: `Maps\<name>.TNT` (version 0x2000, 4-byte cells), **`gamedata\los.tdf`** (`TABLEINFO numtables`, `TABLE<n>`,
  `numlines`, `line<i>` = "n, p1, q1, p2, q2 ...", the four modes of a line being the line turned by 0/90/180/270 degrees: the table for
  radius k must hold one ray to each cell of a quarter of the square's edge; a table of a few rays makes a unit see 9 cells and every
  `build` refused as "not visible"), the sight masks `anims\vismasks.gaf` (10 frames, mask *i* is (2(i+5)+1) square, `Game.losTable`, loaded by
  `gaf_tables.rs` of the lead), and the explosion sequences of `anims\fx.gaf` that `gaf_tables.rs` names (`Explode2` ... `Nuke1`).
* **mission** (`Maps\<name>.OTA`): `GlobalHeader` with `Schema 0..3` of `Type=Network 1..4`; the schema chosen for *P* players is
  the one whose number of `StartPosN` specials is *P* (else the largest): The Pass has 2, 4, 8 and 10 positions. Also `aiprofile`,
  `SurfaceMetal`, `HumanMetal` ..., `[features]`.
* **ai**: `ai\default.txt` (lines `plan any hard`, `weight`, `limit`). **The AI only builds extractors (metal rating) while energy is
  low and only on a metal feature**: the map has indestructible `MetalSpot` features (metal 80) around every start position, which is
  what `ai.RebuildFeatureCells` caches. A unit type without a `CANBUILD` list is never chosen. (A computer player starts with 1000 metal and
  energy; the fake commander makes 300 energy and 10 metal a second so that the AI gets past its first minutes.)
* **wind_meteors**: `gamedata\meteor.tdf` `[Default]` (`MeteorWeapon`, `MeteorRadius`, `MeteorDensity`, `MeteorDuration`, `MeteorInterval`), all
  nonzero, and the weapon it names must exist.
* **presentation** (the lead's, default since `session.rs`): reads `palettes\palette.pal`, `palettes\guipal.pal`, `fonts\console.fnt`,
  `bitmaps\loadgame2bg.PCX` among others; made here (a 6x8 box font, a 64x48 picture, the 1024-byte palette). Missing files are tolerated
  (`CORE_FILELOG` shows them). Not made: sounds (`sounds\*.wav`), the other fonts and pictures of the menus, `camps\*.tdf` (campaign
  scenarios, game type 1), `guis`.

## Bugs found in the core (fixed unless said)

1. `machine.rs`, `invoke_raw` / `apply_event` (fixed): `apply_event` and `call_i` always asked for one result; a slot that returns
   nothing (`wind_meteors.Apply`, every `[linear,int] -> void` Apply) made wasmi fail with "encountered an incorrect number of
   results" at the first event delivered to such a module (found at the first `FEATURES_PLACE`/wind event of the load). `invoke_raw` now
   calls with the function's own result arity and copies the results it has.
2. `load.rs`, new `init_movement_classes` (fixed): the 32 `MovementClass` records of `SimGlobals.g_movementClasses` must start as 3.1c's
   constructor leaves them (`maxWaterDepth` 10000, `minWaterDepth` -10000, the four slopes 255; units.md "The movement classes"),
   because `units.LoadUnitTypes` reads each field as the default of the class reading. They were left 0: every ground unit had
   `minwaterdepth` 0 and `maxwaterdepth` 0, `CanPlaceUnitFootprint` ("`Cell.high` > sea - `minwaterdepth`") refused every cell above the
   sea, no factory ever put a unit on its pad (the order stayed in `BuildingBuild` state 2 for ever) and no mobile unit could be placed.
3. `machine.rs`, `apply_event` (fixed): `ORDERS_GROUP_COMMAND` (297) and `ORDERS_GROUP_BUILD` (298) were delivered to orders' `Apply`,
   which refuses them (orders.md "Apply", check 2). They are consumed by `orders.ExpandGroupCommand` (docs/schedule.md, Routes, "as
   published"), which nothing called: **every scripted `order` line (move, attack, build, ...) was silently ignored.** Now routed to
   `ExpandGroupCommand`.
4. `run.rs`, `write_out` (fixed): the `--out` directory was not created.
5. `session.rs` / `run.rs` (open, lead's files): `load-*` scenarios (`load save-camera`) end with `no map named ""`: a scenario that loads a saved
   game is not supported yet. `frontend-*` scenarios end with "needs the presentation module" when run with `CORE_NOPRES`.

Doubtful behaviours (not changed):

* `setup::load_sides` takes every root section of `sidedata.tdf` as a side (up to five). A `CANBUILD` section placed first would be side 0.
  The generator puts the sides first.
* `ai.ParseDownloadableAiWeightScripts` sets `g_aiCommandsEnabled` to 1 for each computer player, so a profile's last `plan` line
  does not switch the commands off for computer players (as the spec says; noted because `plan` then has no effect on them).
* The build order of a scenario (`order ... build TYPE x z`) is refused with "the build site is refused" when the commander
  cannot see the site (the visibility mask): with a fake map this is the first thing that breaks if a unit's sight or the line of sight
  tables are wrong.

## Timing and profile (see the end of this file for the numbers measured)

