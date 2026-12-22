# Local test infrastructure of the presentation module

A faithful local host of `presentation/module.wasm`, a fake game directory for The Pass, and a comparer for the stored
display lists, sound logs and UI logs. The real gate (`docs/presentation-gate.md`) is not available here; this is the loop
to use instead. Everything runs with node and `python3 -I`; nothing here needs the game's own files.

    ./run_scenario.sh ui-click-select --scope battle           # export, fake game, host, compare
    ./run_scenario.sh orders-factory --frames 100-140 --sets    # a range, with the items only one side has
    python3 -I fake/build_all.py /tmp/work/game                # the fake game directory alone

`run_scenario.sh SCENARIO [--frames A-B] [--scope battle|interface|all] [--sets] [--area] [--max N] [--module FILE] [--game DIR]`
exports the recording to `$BINS/SCENARIO.bin` (default `/tmp/work/bins2`, cached), builds `$GAME` (default `/tmp/work/game`)
when it is missing, runs `harness2.js` with `presentation/module.wasm` (or `--module`), writes `$OUT/SCENARIO.*`
(default `/tmp/work/out`) and compares with `cmplist.py` (display, per-frame counts, sound log, UI log). Other arguments go to
`harness2.js`. (`/tmp/work/bins` holds the old `export.py` files of the sound harness; the new files go to `bins2`.)

## The tools

| File | What it does |
|---|---|
| `export2.py SCENARIO OUT.bin` | A recording in the form `harness2.js` reads, with the **complete view** (below), and `OUT.bin.json` (the stored `scopes.txt` lines, tail and sound log). |
| `harness2.js MODULE BIN GAMEDIR [options]` | The host: loads the module, hosts `Load` and every `Frame`, records what the module draws, plays and sends. |
| `cmplist.py PREFIX SCENARIO [options]` | Compares the host's output with the stored display list, scope counts, sound log and UI log. |
| `check_view.py SCENARIO FRAME...` | Round trip of the exporter: the `PlayerView` in the module's memory against the recording's view, field by field. |
| `learn_sizes.py` | Writes `fake/picsizes.json` (picture sizes) and `fake/fonts.json` (text metrics) from the 14 stored lists. |
| `learn_game.py` | Writes `fake/learned.json` (unit types, heights, features, start positions, radar picture, GAF entries) from the lists and recordings. |
| `fake/build_all.py GAMEDIR` | Writes the fake game directory with every plug-in `fake/<name>.py`. `fake/_selfcheck.py GAMEDIR` reads it back as the spec says the module does. |
| `run_scenario.sh` | The loop above. |
| `harness.js`, `export.py`, `gen_files.py`, `calib.py`, `runall.sh` | The old sound-only harness, left as it was (`bins/*.bin` of `export.py`; not used by the new tools). |

## export2.py and the recording file

`OUT.bin` (little endian): `PR2\0`; `viewSeed width height crtSeed fromSave cameraX cameraZ` (7 x i32); the map name (256 bytes);
`interfaceType pageBitCount difficulty side` (4 x i32); `pageBitCount` x (unit, bits). Then per frame ten u32 (`frame tick steps
matchEvent hasView nInputs nEvents nRadar nPoses nRuns`), the inputs (12 bytes each), the events (32: tick and `ViewMessage`),
the radar snapshots (`tick`, `kind`, `size`, bytes), the poses (16 each) and `nRuns` runs `(offset in PlayerView, length, bytes)`.

The recording's view is the compact serialisation S (`viewblock.py`). The exporter cuts S into its parts (the header, `players`,
each table up to its count, the sight grid, the tail `baseWidth..cellCount`, `unitsMore`, `orderFlags`, `cells`, the trailer
`chatNames..`), puts each part at the struct offset of its table (`viewblock.layouts()` of `interfaces/view.h`), and writes only the
256-byte blocks of a part that differ from the previous frame (a part that is equal is skipped). `hasView` 0 is a frame with no view
(the frame input's `view` is 0 then, and the region keeps the last view, as the gate says).

## harness2.js

    node harness2.js MODULE.wasm BIN GAMEDIR [--out PREFIX] [--frames A-B] [--dump-input] [--dump-view N:FILE]
                     [--trace-files] [--no-pictures] [--quiet] [--picsizes F] [--fonts F]
    node harness2.js --replay-list LIST.txt[.xz] --out PREFIX     # feeds a stored list through the display calls (self test)

- **Memory and instance.** 6426 pages (end 421134336, so `presentation_memory` starts at 0x151a0000), a 560-entry table, the
  `env.memory` and `env.__indirect_function_table` imports, all 70 calls of the five groups (`display`, `sound`, `interface`,
  `commands`, `files`). `__fuel_set(2^31-1)` before `Load`, each `Frame` and `Shutdown`; the largest fuel use is printed.
  A trap or an error of an import (an unknown target, a `FrameBegin` inside a frame, ...) prints the frame and stops with status 2
  after writing the output so far.
- **Inputs, as the gate lays them out.** `PresentationLoad` at the scratch base 720896 (`viewSeed ... cameraZ`, `map` at 28,
  `interfaceType` 284, `pageBitCount` 288, `pageBits` pointer 292, `difficulty` 296, `side` 300, the page bits at +304), and for each
  frame `PresentationFrameInput` (13 ints), then `inputs`, `events`, the `radar` array (16 bytes: tick, kind, size, pointer), the
  snapshot bytes and `poses`, one after the other; more than 327680 bytes ends the run. The view is at 0x14100000 (the whole
  `PlayerView`, 17393792 bytes). `--dump-input` prints each frame's input; `--dump-view N:FILE` writes the view region after frame N.
- **The files.** A directory, case-insensitive, `\` and `/` alike. Every file counts as being in an archive: `Seek` returns 0 (and
  moves the position, -1 is the end), `FindFirst(path, fd, -1, 0)` (the disk alone) finds nothing and returns -1, `recursive` not 0
  (or an archive `state` 0) finds the matching files and directories, sorted by lower-case name, in the 280-byte record (attributes
  0x01 for a file, 0x11 for a directory, size at 16, the name at 20). `*.*` reads as `*`. At most 16 searches. `ReadAt`,
  `LengthByName`, `MatchWildcard`, `CountDirectoryEntries` as in `files.h`. `--trace-files` prints each open and search with its
  result on stderr: use it to see which file a module misses.
- **The recorder** writes `PREFIX.display.txt` in the format of `docs/display-log.md` (the same lines as the stored lists):
  the frame line (the palette hash is that of the last `Palette` call), `picture` lines (the first time a name and offsets are
  given), the items, the cursor line. Names are escaped as the log says (`%XX` for bytes below 0x21 or above 0x7e and `% , #`);
  a picture name keeps the comma of its `:<xo>,<yo>` suffix. Targets: `screen` (640x480 from the load) is the target of each frame
  with its whole surface as the clip; `TargetCreate` makes a surface (a second live one of a name is `name#2`, ...), `Target`
  selects the latest live one of a name and fails on an unknown name, `Clip` is cut to the surface, `TargetFree` frees. The fields
  of every kind are printed as the stored lists print them: `model`/`cargo` from the `DisplayModelItem` (88 bytes) and its pieces
  (60 bytes each, in the array's order; floats as 8 hex digits, draw letters `smtzunhv`, key `f<spot>` for a feature, cache `-nk`),
  `projectile` (`- - -` without a turn), `debris`, `shard` (`#<colour>` without a picture), `quad` (`-` without a source),
  `polygon`, `text`, `pixels`, `terrain`, `blit`, `copy`.
- **Areas** follow `docs/display-log.md`: the clip for `model cargo projectile debris shard`; the whole surface for `clear`; the box of
  the fields for `fill fade gray dither outline outline_lit line pixel circle circle_dashed polygon quad terrain blit copy`, cut to the clip
  and left out when empty. A sprite's area needs the picture's size: `fake/picsizes.json` (learned from the stored lists:
  an edge counts when it is not one of the clip edges 0/128/640 and 0/32/448/480), the size of a `@name:WxH:hash` picture, the
  `Picture` call's own size, or the size of a `target:` picture. A picture of an **unknown size** prints `? ? ? ?`, and is dropped
  only when its origin is more than 400 pixels outside the clip (the log drops it when its area is empty). A `text`'s area needs
  `fake/fonts.json` (the 13 characters `+-.0123456789` of font `console`, height 11, are known; the others print `? ? ? ?`).
- **Scope of an item** (`PREFIX.scope.txt`, one letter for each item of a frame, `b` battle, `i` interface, `f` frontend, and
  `PREFIX.scopes.txt`: `frame tick bc bq ic fc sounds`, `bq` of the `bc` items have an unknown area): an item on `screen` whose
  clip at the time is inside `128 32 640 448` is `battle` in a frame with a view; every other item of such a frame is `interface`;
  a frame with no view is `frontend` (`docs/presentation-recordings.md`, "The rule").
- **Sounds** `PREFIX.sound.txt`: `<tick> <kind> <name> <volume> <x> <y> <z>` as the sound log (the frame's tick; stored stamps may
  be one tick before). **UI** `PREFIX.ui.txt`: `<tick> scroll x z`, `<tick> view n` (the call's own tick), `select`, `group`, `groupsel`
  (the frame's tick, units ascending). `PREFIX.cmd.txt`: `Pause`, `Console`, `StartMatch` (refused: returns 1) and `Send`.
- **The self test** `--replay-list` makes the display calls a stored list implies (each item line turned back into its call, with
  the structs written into memory) and writes the list the recorder makes of them: `cmplist.py --area` then finds every frame of
  12 of the 14 lists equal in every frame (about 1.2 million items, all kinds that occur, areas included). `ui-dialogs`
  (117 of 124 frames) and `ui-share-chat` (56 of 58) differ only in the `#n` number of a dialog's `SAVE UNDER` surface (the replay
  does not know when a surface is freed) and in the size of a surface the replay has to guess; `lens`, `sprite_opaque` and `copy` occur in no list and are not covered.

## cmplist.py

    python3 -I cmplist.py PREFIX SCENARIO [--frames A-B] [--scope battle|interface|all] [--scopes [--all-scopes]]
                          [--sound] [--ui] [--sets] [--area] [--max N]

Frame by frame, item by item (picture lines left out): the first differing item of each differing frame with both lines, the
numbers of items on one side only (`--sets` lists them), "the same items in another order", and the summary (frames equal,
items matched before each frame's first difference). Areas are ignored unless `--area` (a `?` is a wildcard on either side).
`--scope battle` keeps the items on `screen` of kind `terrain model cargo projectile debris shard` or with an area inside
`128 32 640 448` that are not `blit` (checked against the stored `bc` of every frame of five lists: equal in all frames;
including `blit` is wrong in 22 frames of `ui-dialogs`); on the host's side the clip-based letters of `PREFIX.scope.txt` are used.
`--scopes` compares the host's `bc` with the stored `bc` of every frame (`--all-scopes`: `ic`, `fc`, sound count). `--sound` and
`--ui` compare with `reference/sounds` (a stamp may be one tick off) and the scroll/view/select/group records of `reference/ui`.
Exit status 1 when anything differs.

## The fake game directory (`fake/`)

`build_all.py GAMEDIR` writes plain files (the directory needs no marker to be created; an existing one is replaced only when it
holds `.fakegame`). It runs every plug-in `fake/<name>.py` found by glob (`base` first, then alphabetical order; names starting
with `_` are not plug-ins): all `build(ctx)`, then all `finish(ctx)`, then the framework writes what the registries hold.
**Another agent adds a plug-in by adding a file; nothing here is edited.** `fake/_example.py` shows the calls.

`ctx` offers:

| | |
|---|---|
| `ctx.write(path, data, overwrite=False)` | writes a file (str is Latin-1 text); a path another plug-in wrote needs `overwrite=True` |
| `ctx.learned`, `ctx.picsizes`, `ctx.reference` | the learned tables of `learn_game.py` / `learn_sizes.py`, paths of the stored data |
| `ctx.unit(index, NAME, objectname=, pieces=, cobn=, footprint=, height=, box=, fbi={})` | unit definition number `index` (`unitDefIndex`): its FBI (`Version=3.0`, `Copyright=...1997...`, `UnitName`, `ObjectName`, `Name`, `Category`, `SoundCategory=CAT<index>`, `FootprintX/Z`, `ZBuffer`, more keys in `fbi`), its 3DO (a chain whose walk order is `pieces`; the root piece has the box vertices `+-box`, the second piece a vertex `height` high) and, when `cobn` > 0, `scripts/<name>.cob` with the first `cobn` pieces. The names must sort by index (checked) |
| `ctx.model3do(name, pieces, box, height)` | an extra 3DO (a weapon's model, debris) |
| `ctx.weapon(id, name, **keys)` | a record of `weapons/fake.tdf` with `ID=id` (merged by id) |
| `ctx.gaf_entry(file, entry, frames, loop, duration, sizes)` | an entry of a GAF file (`anims/fx.gaf`, `textures/x.gaf`); sizes from `picsizes.json` when not given; replaces an entry of the same name |
| `ctx.map(name, w, h)` | a `MapSpec`: `heights[z][x]`, `feature_names`, `feature_cells {(x, z): index}`, `sea`, `minimap (W, H, bytes)`, `ota` text, written as `maps/<name>.tnt/.ota` |
| `ctx.tdf(items)`, `ctx.cob`, `ctx.gaf`, `ctx.model`, `ctx.Piece`, `ctx.Frame`, `ctx.tnt`, `ctx.palette()` ... | the writers of `fake/common.py` (GAF with frames, durations, kind byte and 24-byte frame records, uncompressed; 3DO piece trees; COB with piece tables; TNT 0x2000 with the attribute table and minimap block; TDF text) |

**What `base` writes.**

- `palettes/palette.pal` (256 different colours), `guipal.pal` (so that `UiColour[0..15]` comes out as `0 4 2 6 213 5 203 85 90 9 233
  32 211 253 194 255`), `palette.alp` (`ALP[a << 8 | b] = a`, which with the minimap block below gives the stored `RADAR PICTURE`).
- `gamedata/allsound.tdf` (42 named sounds), `weapons/00sound.tdf` (59 records `ID=10042..`: the sound indices 42 to 100 of the
  stored sound logs, as the earlier `gen_files.py` made them), `gamedata/sound.tdf` (one category `CAT<n>`, all 23 speech kinds,
  for each of 400 definitions), `gamedata/sidedata.tdf` (`[SIDE0..4]`: `name`, `commander`, `font=console`), `gamedata/moveinfo.tdf`.
- `units/*.fbi`: 400 definitions sorted by `UnitName`. The index of every type a stored list names is the stored one (34 `armcom`,
  68 `armlab`, 71 `armllt`, 95 `armpw`, 112 `armsolar`, 144 `corak`, 167 `corcom`, 185 `corfmd`, checked by `_selfcheck.py`); the
  others (29, 32, 51, 123, which stored views use but no stored list shows) are fillers named so that they sort in between.
  `scripts/<type>.cob` and `objects3d/<type>.3do` for the 8 types, with the piece lists of the stored `model` items (the COB has the
  number of pieces the view gives: `pieceCount`), `objects3d/missile.3do` (pieces `missile`, `missile flare`), the `armsolar` debris
  pieces `dish1..4`. The root piece spans +-1048576 in x and z (the spec's `armcom` example; the stored selection boxes of `armcom`
  and `armpw` are +-16 pixels).
- `maps/The Pass.tnt` (224 x 102 cells; features: the first view's 550 rows of the 14 recordings, names `RockMetal3 Tree1 Tree2 Tree3
  Tree4 Tree6 Tree5`; minimap block 252 x 252) and `The Pass.ota` (one schema `Network 1` with the start positions of the two
  commanders of the recordings (560, 240) and (3376, 1408); `lavaworld=0`).
- `anims/*.gaf` and `textures/*.gaf`: every entry the stored lists name (frame count = highest frame seen + 1, kind byte 1, duration
  3, sizes and offsets from `picsizes.json` or 16x16), the two `hattfont` files with 256 glyph frames (widths, offsets from the names
  of the stored glyph sprites, frame y = name offset + height of frame 73), `radlogo`, `radlogohigh`, `nuclogo` in `fx.gaf`.

**The plug-ins of the integration pass** (each learns from the stored lists through a script that writes a git-ignored `fake/*.json`,
which `build_all.py` runs when the file is missing):

| Plug-in | Learner | What it makes |
|---|---|---|
| `features` | `learn_features.py` | `features/trees.tdf`, `rocks.tdf`, `smudges.tdf`: the picture group of each feature index of the views (found by the rule of 4.B.4 from the rows and the items), the unit types' `Corpse` keys that put `Smudge01` at index 231 (4.B.2 step 3), and a map height grid whose 2x2 sums give every shade the lists imply (and keep the other features out of the view) |
| `boxes` | `learn_boxes.py` | the root piece's box of `armcom`, `armpw`, `armlab` and `corfmd` from the stored selection boxes (exact: every observed point is reproduced, with the view's angles, not the pose angles of the model item) |
| `palette` | `learn_gray.py` | a `palette.pal` whose gray table (4.E.11) is the stored one for the 11 picture indices the lists show |
| `radlogo` | | the 4 by 4 minimap picture of a unit (ring 89, inside 227 for colour 0, 212 for colour 1) read from the `picture @RADAR FINAL` lines |
| `cursors` | | the marker entries of `cursors.gaf` (`cursormove` 8 frames of duration 8, the spec) |
| `names` | | `Name` keys for the log lines (`Commander`, `Solar Collector`, `L.L.T.`) |
| `fillers` | | a one-piece model and script for the unit types no list names, so that their units are drawn |

`harness2.js` spells a `Pixels` item's picture `@<name>:<w>x<h>:<HB>` itself (4.E.9), so the three radar pictures are compared by
their pixels (`RADAR PICTURE`, `RADAR MAPPED`, `RADAR FINAL` are equal in all 14 lists but where the hover and rings of the interface's
selection are missing), and a fog tile's unknown-size picture to the right of or below the clip is left out as the host does.

**What is not there** (plug-ins add it): weapon records of the battle chapters (`ctx.weapon`), explosion and effect
GAF entries a scenario outside the 14 lists needs, other maps.

**What is made up, and so is only as right as the list that was learned from.** The footprints and heights of the unit types (4.C.3: a
unit near the edge of the view is drawn or not by them; `base.GUESS`; no stored frame constrains them: at most one unit of a type is
near an edge), the pictures' sizes where no list showed an unclipped edge,
`hattfont` glyph widths of characters no stored text drew, every pixel of every picture, `palette.alp` outside the radar picture
(a blend the game makes differently), the terrain heights away from where a unit stood (nearest known cell), the model geometry
(only the root box and the height; a `shard` is made from a face of a piece, which is not learned: the 3DO has no faces), the speech
kinds a sound category lacks (the old `calib.py` found them with a harness that no longer exists), unit types that no stored list
shows, and the GAF durations (all 3 ticks).

## Validated and not

Validated: the exporter by `check_view.py` (every field of S of 7 frames of 2 scenarios, whole and delta frames, equal to the
module's memory); the frame input by `--dump-input` (counts, events, poses, view header); the display recorder by `--replay-list`
on 14 lists (above); the scope rule against the stored `bc` (five lists); the fake files by `_selfcheck.py` (unit indices, piece
lists through the 3DO walk and the COB swaps, the TNT header, features and radar picture, the OTA, `UiColour`, every GAF entry);
the harness hosts the current `/work/presentation/module.wasm` on `ui-click-select` and `orders-factory` without trapping.

Not validated: the file service against the real host's order of a listing (sorted by lower-case name here); `Pause`, `Console`,
`StartMatch`, `Send` (recorded, never driven); the recorder's `copy`, `lens`, `sprite_opaque`; a `Picture` call's pixels (printed,
not compared); texts outside the 13 known characters; the 96 recordings that have no stored list (the host runs them, with the
files of The Pass: other maps are missing).

Known gaps: no display digests (`ordered`, `set`) are computed, only the per-frame count of the battle scope; areas of sprites and
texts are `?` where a size is unknown; the `--scopes` count of a frame is exact only when no item of it has an unknown area
(`bq` of the host's line says how many).
- `export.py SCENARIO OUT`: the frames of a recording (inputs, sim events, the view's header, units and orders) and the
  stored `scopes.txt` counts and sound log, in a form `harness.js` reads. Needs the kit's `tools/presentationrec.py`.
- `harness.js MODULE BIN FILES [--files] [--nospeech] [--dump]`: hosts the module on the frames like the gate does
  (the input at the scratch base, the view at the view region, the sound calls logged and stamped with the frame's tick)
  and compares the log with the stored one (a stamp may be the frame's tick or the tick before) and the count of each frame.
- `gen_files.py`: the game files, made up (the kit has none): the named sounds, a weapons file that gives the stored
  indices, one sound category and unit definition for each of 400 unit definitions.
- `calib.py`: drops the speech kinds a category lacks (found from the stored logs) from the made-up `sound.tdf`. It needed
  a build that logged speech lines with `Wav`; that feature was removed (the spec says the module never makes `Wav`), so calib.py no longer runs.
  The made-up files are only as right as that.

## Chapter 4.D (particles, projectiles, explosions)

`d_*` check the draw counts (`View` records) and the items of `src/d.rs` against the stored ui logs and display lists. They need a
test build: a copy of the crate whose `e.rs` shakes, adds the speech draw at `0x1008` and reads the scroll from `0x1000`, and whose
`a::draw_frame` calls the `d::` stages (`tools/bins/` is not committed).

    python3 -I d_export.py combat-deaths bins/combat-deaths.bin     # frames, view tables, stored view counts and items
    python3 -I d_files.py combat-deaths bins/files-cb.json          # made-up textures, unit models, weapons the list names
    python3 -I d_run.py bins/dtest/module.wasm bins/combat-deaths.bin bins/files-cb.json
    python3 -I d_shadow.py 1402                                     # the shadow pictures' hashes (7.D E6)
    python3 -I d_synth.py bins/synth.bin                            # made-up events of the kinds no recording has


## Added in the third battle session

- `NOPIECES=1 python3 -I cmplist.py ...` leaves the `pieces` of `model` and `cargo` items out of the comparison (the made-up scripts of
  `fake/` do not know the visibility a script gives a piece), so a list compares equal when its items and their other fields do.
- `fake/mkreal.py` writes `fake/real_palette.bin` (the retail palette, from a stored frame of the kit) and `fake/real_alp.bin` (the blend
  table, made as `specs/host-display.md` 4.1 says and checked against its SHA-256); `fake/palette.py` uses them when they exist, so the
  made-up game has the retail palette and its blend table. The module's shade table is checked with `harness2.js --dump-tables FILE`
  (`FILE.blend`, `FILE.shade`, the two tables of `src/rast.rs`; their SHA-256 are in the spec).
- `harness2.js --gametype N` sets the view's game type for the whole run; `FAKE_MISSION=1 python3 -I fake/build_all.py DIR` writes the
  made-up The Pass with a use-only list (`camps/useonly/ALLUNITS.tdf`) and an `Easy` schema, so that the game type 1 path (the schema, the
  use-only table, the start position) runs on made-up files.
- `TEXTLOG=1 node harness2.js ...` prints each `Text` call with the clip and the target it was made on.
- `fake/weapons.py` has the shots of `view-bars-builds` and `view-los-off-shots` (guessed from their items), `fake/base.py` the footprint of
  `armsolar` (5 by 5), the builders `armck` and `armca` and the `MaxDamage` of the units of `view-bars-builds`; `lists.py` names the six
  new lists on The Pass.


## rastcheck (kept and shadow pictures against the `raster-made` frames)

`rastcheck.patch` adds a temporary `rastcheck` feature (not in the delivered module): `rc_run` runs the module's kept picture
(`pic::kept_mask`) and shadow picture (`pic::shadow_len`) on a made `model` item. Apply it with `git apply tools/rastcheck.patch`, build with
`CARGO_FLAGS="--features rastcheck" sh build.sh`, make the game directory with `python3 -I /data/tools/rastermade.py build DIR`, decompress
`reference/rastermade/frames/<case>/20.bin.xz` and run `node harness2.js module.wasm ANY.bin DIR --rc DIR/lists/<case>.txt,FRAME.bin`: each
`model` item with `s` in its `draw` prints how many pixels of the picture and of the shadow equal the frame's.

## The frontend's tools (the menus, the loading and the end-of-game frames: no view)

| File | What it does |
|---|---|
| `synth_menus.py OUT.bin N "frame:kind,a,b;..."` | a recording of a session at the menus that never starts a match: N frames with no view and the given input events (kinds of `docs/ui-log.md`), to reach a screen no stored scenario reaches |
| `fake/gui_front.py` (and `gui_camp.py`, `gui_opt.py`, `gui_mp.py`, `gui_save.py`) | the made-up `.GUI` files, GAF entries, PCX pictures, maps (OTA, TNT) and files of the frontend's screens; positions, sizes and texts are the spec's, pixels are made up |
| `recon.py PREFIX GAMEDIR SCENARIO 1 [SIZES.json]` | the size (`[w, h, xo, yo]`) of every picture a list names, read from the made-up game's GAF files, to hand `harness2.js` as `--picsizes` so that every sprite has its area |
| `recon_digest.py PREFIX SCENARIO FRAME...`, `recon_all.py PREFIX SCENARIO LAST [FIRST]`, `recon.sh SCENARIO FRAME...` | rebuild the display digest of frames of the module's output (`tools/displaylog.py` of the kit) and compare it with `reference/display/<scenario>.txt`: the item lines, with the areas, the frame line and the cursor line are all the digest holds, so a frame whose texts and pictures have the real sizes reproduces the stored digest exactly. `recon_digest.py` patches what the made-up data cannot have (the palette hash of the frame line by range of frames, the colour of the underlines, the hash fields of the pictures that the spec names); set `SCEN=end` for `frontend-endgame` |
| `fit_glyph_comma.py`, `fit_glyph_apos.py` | how the small font's `,` and `'` (no stored list shows them) were found: the glyph's `(w, h, xo, yo)` that makes frame 125 and frame 222 equal to the stored digest (4 by 5, offsets 0 -6 and 0 -1); `fake/_guikit.py` holds them |
| `perm_frame.py` | tries every order of the groups of a frame against the stored digest (it showed that the order of the groups was right and the wrapped label was not) |

In a local run on the made-up data, 274 of the 275 menu frames of `frontend-skirmish` and of `frontend-endgame` (all but the loading frame with the
match's own minimap) and the 126 end-of-game frames of `frontend-endgame` reproduce the stored digests.
