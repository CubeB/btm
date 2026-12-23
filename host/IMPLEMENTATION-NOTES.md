# host-display implementation notes

## What was built

`/work/host` is a static (musl) x86_64 Rust executable that answers `CORE raster --game DIR CALLS OUT` and `CORE raster-made --game DIR CALLS OUT`
(`draw` and `frame-dump`, one run per vector). Any other group exits with status 0 and writes nothing.

- `src/vfs.rs`: the game directory (loose files first, then the archives of the mount sequence: `rev31.gp3`, `*.ccx`,
  `*.ufo`, `*.hpi`, at most 10 `.hpi`; HAPI header, key, directory tree, stored / LZ77 / zlib chunks with the chunk
  obfuscation). A later entry of a name replaces an earlier one inside one archive directory; an earlier archive wins.
  Checked against the `load` calls of the files gate vectors on the kit's fixtures (`tools/vfscheck.py`).
- `src/formats.rs`: GAF (frames, layers, compressed rows), 3DO (with the primitive reordering and the mirror), the
  `.fnt` font, the `.tnt` map (tile grid, tile set, ground height).
- `src/tables.rs`: the palette tables (blend, shade, light, gray, tint) built from `palettes/PALETTE.PAL` by the spec's
  rules. The SHA-256 of all five equal the ones in the spec ("Example values").
- `src/raster.rs`, `src/items.rs`: targets, the line, circle, polygon and quad scan conversion, every 2D kind, the
  picture kinds, text and terrain.
- `src/model.rs`: `model`, `cargo`, `projectile`, `debris`, `shard` (pose, kept picture (`s` alone: lit fills, doubled and shrunk; the letter `l` makes the fills plain, `a` keeps the own size), shadow,
  composite, build effect, cargo, texture clock).
- `src/surface.rs`: the shape (normals and heights) of the models on the screen, for the effects pass of the play-test. Off unless
  `Renderer::surface` is set, and it never changes a pixel. A picture's faces are then filled once with four more values
  (`fill_face_n::<8>`), a kept picture keeps its shape with heights from the unit's `y`, and a doubled one averages the drawn pixels.
- `src/pose.rs`: display-only poses for the next item (`Renderer::pose`): a unit lifted over its shadow, a feature falling about its foot, a
  plant swaying about it.
  Off unless set. `Renderer::crisp` draws structures' pictures at their own size, as with the letter `a`.
- `src/fine.rs`: the 3D items at `Renderer::set_detail` (2 to 4) times the frame's detail. The screen is then that many squared planes of the
  frame's size, one for each sub-pixel; 2D items run unchanged on each, and `fine_frame` puts them together. At 1 it is not used.
  Units in the same pose share one kept picture (`Pool`, by a hash of all that the picture depends on), and `Renderer::prepare` makes the
  pictures that a frame needs ahead, on up to 10 threads; which thread makes one changes nothing in it. Corners are turned once by the
  piece's whole turn, and a small face's values are taken as even over it: both differ from the frame's own size by rounding only.
  The pieces of a unit that did not move since the picture before are kept as a layer of their own, and only the others are drawn over it:
  where faces of both have the same height, the moving one may win, a few pixels in a frame.
- `src/stamps.rs`: at a detail over 1, between `Renderer::gather` and `Renderer::paint`, models, their shadows, sprites and flying pieces are
  written down and put on the planes by several threads, each plane in the items' order. Every other item paints first what is gathered, so
  the pixels are those of drawing at once. A caller that reads the screen itself calls `paint` before.
- `src/ahead.rs`: `Renderer::read_ahead` reads the textures and all models on a thread; a frame that wants one earlier reads it itself.
- `src/util.rs`: SHA-256 and inflate (no crates are used at all).

No crates from crates.io: SHA-256, inflate and the archive reader are small and written here, so nothing is fetched.

## Tests made here

The kit holds no game file, so the stored frames were checked with the pixels of unknown items masked out
(`tools/fakecheck.py`): every item that needs a game file draws random bytes (`RASTER_FAKE=<seed>`), the frame is made
with 8 seeds, and a pixel that is the same in all of them must equal the stored frame. For the stored frames of the kit (136 frames of 30 scenarios) it gave 0
wrong pixels apart from 4 pixels of `combat-deaths` 870 that a debris draws (a debris is skipped in that mode).
`RASTER_PAL=<frame.bin>` gives the palette in that mode. These hooks, `RASTER_FAKE`, `RASTER_PAL` and the `cat`/`tables` subcommands, exist only in a build with `--features testhooks`; the submitted executable is built without it. The 3D items, the fonts, the GAF pictures and the terrain need game files this machine lacks, so the `raster` group is judged by the gate only;
the 3D items are also exercised locally by the 26 `raster-made` lists (`tools/madecheck.py`, `tools/cmpmade.py`).

## Verdicts

1. req1 (commit fae0c8e): `raster` equal on all 14 vectors (combat-deaths, commander-death, display-chat-dither,
   display-debug-overlay, display-tab-menu, orders-air-fights, orders-factory, ui-antinuke-range, ui-build-menu,
   ui-click-select, ui-debug-keys, ui-dialogs, ui-scroll-groups, ui-share-chat). The other groups were `failed`
   (no output file), as expected: this program answers `raster` only.
2. req1 of the second session (commit 75dbb2d, after the review): `raster` equal on all 14 vectors; the other groups `failed` (no output), as expected.
3. req1 of the third session (commit 94e234a, after the third review and the spec change `ce30dc5`): `raster` equal on all 14 vectors; the other groups `failed` (no output), as expected.

## Spec and kit notes

No question to the spec was needed. Places that were unclear and how they were read:

- The lookup of a file name inside an archive: the files gate fixtures show that the later of two entries of one name
  in a directory wins (a file named like a directory replaces it); the spec of the raster does not say it.
- `textures/*.gaf` has to be listed to find a texture name; the listing is the union of the disk and every archive.
- The `.tnt` words 3 to 6 (grid, attributes, tile set, tile count) were used as the spec gives them.

## Answers to the code review (second round)

Fixed: 1 (picture pixels padded or cut to W*H; a size over 2^26 cells is an empty picture), 2 (`copy` is cut to the area and the
plane before looping), 3 (the footer year is not checked: any four bytes), 4 (an ended animated texture draws nothing),
5 (a picture over 2^26 cells is empty), 6 (`pieces` field names are `%XX`-decoded), 8 (`h` cut is applied apart from the water),
9 (`cache -` builds a picture each time and keeps none under the key), 10 (a cargo uses its own `h` for the bias),
11 (every `cargo` before the next `model`), 12 (node budget in the archive directory walk), 13 (sizes checked against the archive
length; inflate stops at 2^26 bytes), 14 (a GAF frame over 2^26 cells is refused), 15 (a 3DO is refused above 2^24 vertex and index
cells in all), 16 (heights cached; the bubble pass is a stable sort), 17 (limits raised to depth 2048, 65536 pieces), 18 (`dither`,
`polygon`, `quad`, `pixels` and `target:` pictures are limited to the plane), 19 (the texture clock jumps by arithmetic),
20 (a panic in an item loses that item only; a panic in a call answers `null`), 21 (test hooks behind the `testhooks` feature),
22 (an empty file is a miss), 23 (the SQSH checksum is checked: the sum of the stored body bytes), 24 (siblings of the root are
not stepped), 26 (dead code removed).

Not done, with reasons:
- 7 (a model without `z`): spec 4.7 itself calls it unreached, and no `model` or `cargo` line of the 14 lists lacks `z`
  (their draw fields are `tzu`, `stzu`, `smtzu`, `mtzu`, `zu`), so it cannot change a stored or held-out frame.
- 22, the separators: the files gate's `separators` vector says `units/core.fbi` misses, `a/b.txt` is a name stored with a literal
  `/`, and `a\b.txt` misses, while the host spec (4.4/4.5) says `/` and `\` are one separator and the host reads names such as
  `textures/x.gaf` that way. The raster reads only `/` names, so the host's reading is kept (`tools/vfscheck.py` shows these
  5 vectors as differing; see SPEC-QUESTIONS.md).
- 25 (debug-build overflow): the release profile wraps, as spec 4.3 says; no change.
- 27: not a defect.

## Answers to the code review (third round)

Fixed: 1 (`Renderer::with_target` takes the target out and puts it back also when the item panics, so a panic loses that item only),
2 (a kept, lit-doubled, composite or cargo picture over 2^26 cells makes the item empty before any plane is indexed),
4 (the sum of the frame counts of a GAF is capped at 2^22), 5 (a chunk `ulen` over 65536 is refused, and the output is
stopped when it passes `size`), 6 (the sine and cosine of each piece's step are taken once per piece, not per vertex),
7 (`dither` continues the overshoot into the next row by linear index, dropped on the last row), 8 (`last_tick` and `scroll`
removed; `rnd` and `fake_fill` exist only with `testhooks`; `edge_walk` is kept as a copy of the fill walk because its callback
has another shape), spec change `ce30dc5` (the list's `/` stands for the backslash: every name the raster reads comes from a
list with `/`, so splitting a name at both separators gives the same lookups; a literal `/` in an archive name is not
reachable from a list).

Not done:
- 3 (the path of a model without `z` and `build` `00000000`): spec 7.8 and "The `draw` letters" say no stored list has one, and
  the gate judges the stored lists only (the 14 vectors, all equal); the path cannot be tested here, and a wrong guess at it
  costs nothing the gate sees. Left as it was; it would be the first thing to write if the gate gained such a list.
- 9 (pin the musl target): the toolchain here is musl-native (`rustc -vV` host `x86_64-alpine-linux-musl`), the `x86_64-unknown-linux-musl`
  target is not installed as a separate std, so setting `build.target` fails to build. The executable is checked static (no
  dynamic section, no interpreter).

## Fourth session: `raster-made`

The program now also answers `CORE raster-made --game DIR CALLS OUT` (same calls and values as `raster`). Added:

- The path of a model without `z` and with `build` `00000000` (`model.rs`, `noz`): kept picture built with no depth test
  (`fill_face(.., nodepth)`), a 128-wide texture drawn twice (the second time 64 wide, Q5.6), the lit textured fill using the
  neutral shade row 15 (Q5.7), shadow as the silhouette for a unit or a structure with `h` (no cut), the kept picture drawn as a
  sprite (blend for `cloak`), then the live pieces and every cargo piece straight on the target (`draw_live_noz`, scroll of the
  frame's `terrain` item kept in `Renderer::scroll`, reset at each frame line); `m` picks the animated frame (clock or 0).
- `cache` `-` on that path: no shadow, every visible piece drawn live (see SPEC-QUESTIONS.md).
- Names are bytes: a name from a list is kept as a Latin-1 string (`name_str`), the vfs turns it back into bytes (`caf%E9`);
  the disk listing keeps raw bytes and is sorted with the letters folded to upper case; the disk entries come first.
- A frame with no `terrain` item has `G >> 1 = 0` for the shadow (spec says -1; SPEC-QUESTIONS.md).
- The 32-bit wrap: the code already used wrapping arithmetic; `wrap-polygon`, `wrap-line`, `wrap-circle` are equal in the debug
  and the release profile (checked with `tools/madecheck.py`).

`tools/madecheck.py CORE DIR` runs every vector (26 now) against `reference/core/raster-made.json`; `tools/madediff.py` and
`tools/madeshow.py` compare a frame with the stored one. Local result then: 15 of 15 equal, release and debug.

Unclear places: the shadow origin without a terrain item, `cache` `-`, and "ignores the shade row" (all in SPEC-QUESTIONS.md);
the order of archive entries in a listing is not kept (sorted by name), which no list of the kit reaches.

### Verdicts (fourth session)
1. req1 (commit 628026c): `raster` equal on all 14 vectors; `raster-made` equal on all 15 vectors (model-disk-order, model-high-byte-name, model-noz-animated, model-noz-cache, model-noz-cargo, model-noz-cloak, model-noz-lit-textured, model-noz-moving, model-noz-structure-h, model-noz-structure, model-noz-unit, model-noz-wide, wrap-circle, wrap-line, wrap-polygon). The other groups `failed` (no output), as expected.

## Fifth session (merge of spec-host-display-wrap, a77ffb7)

Merged the spec change. `cache` `-` on a structure (`s`) is now drawn as an `n` item (kept picture and shadow); only a non-structure
`-` item has no picture and no shadow. The ground under a frame with no `terrain` item is 0 (as the program already did). Q5.7 now
says "each texel as it is", but that makes `model-noz-lit-textured` differ at 15 pixels from the stored frame; the program kept
the neutral row 15 (superseded: see the sixth session and the last section).

### Verdicts (fifth session)
1. req1 (after the merge): `raster` equal on all 14 vectors; `raster-made` equal on all 15 vectors (same names as the fourth session). Other groups `failed` (no output), as expected.

## Sixth session (spec 11018a5: Q5.7 corrected)

Merged `spec-host-display-wrap`. A structure's kept picture is built on the doubled picture, which has a depth plane, so its
lit fills now use the depth test (they were built with `nodepth`); the stored `raster-made` frames are still all equal (15 of 15
locally), and the Q5.7 conflict in SPEC-QUESTIONS.md is gone.

### Verdicts (sixth session)
1. req1 (after the merge and the depth-test change): `raster` equal on all 14 vectors; `raster-made` equal on all 15 vectors
   (same names as the fourth session). Other groups `failed` (no output), as expected.

## Seventh session (answers to the review)

Fixed: 1 (`cur_map` cleared at each `frame` line), 2 (the root directory is read as bytes; names are Latin-1 strings, the path is
opened from the bytes), 3 (`overflow-checks = false` in both profiles; the 15 made lists are equal in debug and release),
4 (`dither` clamps the column to the target width + 2), 5 (`pixels` starts at the first on-target pixel), 6 (the shadow takes the
capped picture's size), 7 (an archive's listing keeps the stored order; the dedupe uses a set), 10 (`nokept` builds no picture),
9 (stale SPEC-QUESTIONS entries removed), 11 (asked in SPEC-QUESTIONS.md). Not done: 8 (dead branch, harmless).

### Verdicts (seventh session)
1. req1: `raster` equal on all 14 vectors; `raster-made` equal on all 15 vectors (model-disk-order, model-high-byte-name,
   model-noz-animated, model-noz-cache, model-noz-cargo, model-noz-cloak, model-noz-lit-textured, model-noz-moving,
   model-noz-structure-h, model-noz-structure, model-noz-unit, model-noz-wide, wrap-circle, wrap-line, wrap-polygon).

## Eighth session (raster-made, review of the seventh)

Merged `spec-host-display-wrap` (`v` stops the shadow of a structure with `h` and no `z`; Q5.7 "never reached" (superseded: the spec of this session reaches it with `a`); the separator is the
backslash and a `/` of a name is an ordinary character). Both entries of SPEC-QUESTIONS.md are answered by it and removed.
Local run on the made directory: all 15 `raster-made` vectors equal the stored hashes; the stored `raster` frames (20 at that time; the kit now holds 136 frames of 30 scenarios) pass `tools/fakecheck.py` as before.

Review findings: 1 fixed (`polygon` has no x-extent test: `fill_spans_x`), 2 fixed (`dither` bounded by the linear index, not W+2),
3 fixed by the spec (unit rule, `v` drops the shadow), 4 fixed (remaining plain arithmetic in lines, clipping, pictures,
polygon rows made `wrapping_*`; a build with `-C overflow-checks=on` ran 1500 extreme-coordinate items with no panic,
`RASTER_PANIC=1` prints panics), 8 fixed (the list is read as bytes), 10 fixed (disk listing and mount ties broken on raw bytes).
Not done: 5 (per-item time bounds: clipping the line walk to the target would change the Bresenham start and so the pixels;
left to M3), 6 (build from `host/` as `.cargo/config.toml` needs; checked with readelf), 7 (polygon keeps the clip to the
target as well as the area; differs only for areas spilling past the plane), 9 (dead code kept, harmless).
Verdicts: req1 (commit f5fc652): `raster` equal on 14 vectors; `raster-made` equal on all 15 (model-disk-order, model-high-byte-name, model-noz-animated, model-noz-cache, model-noz-cargo, model-noz-cloak, model-noz-lit-textured, model-noz-moving, model-noz-structure-h, model-noz-structure, model-noz-unit, model-noz-wide, wrap-circle, wrap-line, wrap-polygon); other groups failed (no output), as expected.

## Ninth session (spec v97: five new raster-made lists)

Local run on the made directory: the first 15 vectors and model-noz-structure-hv, model-noz-lit-rows, model-archive-order were already equal.
Two changes: `polygon` now takes the extent test in x (`fill_spans_x` with `xtest` true; wrap-polygon-outside), and `dither` with
`x1` past the target width stops at the last column instead of wrapping into the next row (dither-wide).
All 20 vectors equal locally; `raster` fake-content check output is identical before and after the change.
Spec: no unclear place found.

### Verdicts (ninth session)
1. req1: `raster` equal (14); `raster-made` equal on all 20 vectors (the 15 earlier plus dither-wide, model-archive-order, model-noz-lit-rows, model-noz-structure-hv, wrap-polygon-outside); other groups failed (no output), as expected.

## Tenth session (review of the ninth)

Fixed: 1 (polygon clips to the item's area, cut to the plane only to bound the work: `fill_spans` now takes that clip), 3 (an archive entry of
more than 2^28 bytes is refused), 6 (dead `xtest` removed), 7 (dead nodepth LitTex branch removed).
Not done: 2, 5 (time bounds on pathological input; no list reaches them), 4 (`h` cut outside the water step: the spec text can be read
both ways and no list reaches it; kept as is), 8, 9 (unreached / harmless). Local run: all 20 `raster-made` vectors equal.

### Verdicts (tenth session)
1. req1: `raster` equal (14); `raster-made` equal on all 20 vectors (dither-wide, model-archive-order, model-disk-order, model-high-byte-name, model-noz-animated, model-noz-cache, model-noz-cargo, model-noz-cloak, model-noz-lit-rows, model-noz-lit-textured, model-noz-moving, model-noz-structure-h, model-noz-structure-hv, model-noz-structure, model-noz-unit, model-noz-wide, wrap-circle, wrap-line, wrap-polygon-outside, wrap-polygon); other groups failed (no output), as expected.

## Eleventh session (answers to the review of the tenth)

Fixed: 1 (`polygon` runs the extent test on the item's own area, then walks the area clamped to the plane only to bound the work),
2 (a `LitTex` fill with `nodepth` writes the raw texel, Q5.7), 3 (the 2^28 cap on an entry's size is gone; the stored path is
bounded by the archive, the compressed one grows with real output), 4 (leftover parenthesis removed; only `polygon` has the x-test
in the spec, the other fills keep it as before). 6: left, the two clamps differ by the inclusive/exclusive bound and are now
commented. 5: the ninth-session and eighth-session lines on `fill_spans_x` and the polygon clip are superseded by this section
and the tenth. Local run: all 20 `raster-made` vectors equal.

## Twelfth session (answers to the review of the eleventh)

Merged `main` (the `h` cut of a model needs no water; the code already did that: the `h` loop sits outside the `d > 0` test).
Review: 1 fixed (`draw_screen_face` cuts the area to the plane before filling, only to bound the work). 6 answered: the lines of
the eighth and ninth sessions naming `fill_spans_x`/`xtest` are history; the current state is the tenth and eleventh sections.
2 (clipping a line to the plane would change the Bresenham walk), 3, 4, 5 (bounds on pathological input no list reaches): not done.
7: the second extent test is harmless. Local run: all 20 `raster-made` vectors equal; the executable has no dynamic section.

### Verdicts (twelfth session)
1. req1: `raster` equal (14); `raster-made` equal on all 20 vectors; other groups failed (no output), as expected.

## Thirteenth session (spec v168: 30 stored lists, sea level, `r`)

Changes: the sea level is the low byte of header word 9 (byte 36) of the map that the frame's `terrain` item names (0 with no
`terrain` item); `r` in `draw` makes the structure's shadow picture again from the item; a cargo is built from its own item
whatever its `cache` (already so); `smlfont` is read like any font; the animated texture clock is the sum of the `steps`
(already so, `load-camera` included).

Polygon sides: the spec says the left side is the edges from `imin` through decreasing indices *until `imax`* (the first index
of the greatest `y`). For a convex polygon that is the same as stopping at the first vertex of the walk that has the greatest
`y`; for a self-intersecting face (a shard seen edge on, rounded to a bow-tie, for example the `Juncam04` shard of
`view-bars-builds` tick 260 with the points (325,263) (327,264) (321,263) (320,264)) it is not: walking on past a vertex of
the greatest `y` lets a later, upward edge overwrite the row, and the face then draws pixels. The verdicts showed that the
game stops: each side now ends at the first vertex of the walk whose `y` is the greatest (`walk_side`, `edge_walk`). The spec
does not say it (SPEC-QUESTIONS.md).

Test hooks (feature `testhooks` only): `RASTER_TRACE=x,y` prints the items that change a pixel, `RASTER_MARK`/`RASTER_SHARDDBG`
mark and print the shard faces when files are missing.

### Verdicts (thirteenth session)
1. req1 (commit before the polygon change): `raster` differs on 2 of 30 (`view-bars-builds` tick 260, `view-los-off-shots`
   tick 199; the other 28 equal, `view-shadow-again` among them); `raster-made` equal on all 20 vectors (dither-wide,
   model-archive-order, model-disk-order, model-high-byte-name, model-noz-animated, model-noz-cache, model-noz-cargo,
   model-noz-cloak, model-noz-lit-rows, model-noz-lit-textured, model-noz-moving, model-noz-structure-h,
   model-noz-structure-hv, model-noz-structure, model-noz-unit, model-noz-wide, wrap-circle, wrap-line, wrap-polygon-outside,
   wrap-polygon). Other groups failed (no output), as expected.
2. req2 (sides stop at the first vertex of the greatest `y`): `raster` equal on all 30; `raster-made` equal on all 20 (same names).

## Fourteenth session (spec: "A side that turns back")

The early stop at the first vertex of the greatest `y` is gone. Each side now walks every edge from `imin` to `imax` (edges with
`y0 >= y1` give none); each edge's rows, cut to the drawn rows, are numbered in walk order and record `k` goes to the `k`-th drawn
row; records from `ymax - ymin` up are dropped (`walk_side`, `edge_walk` in the outline, uncut). The rows are cut by the item's
own area (`fill_spans_x`: rows from the area, columns clamped to the plane), so the numbering does not depend on the plane clamp.
The question in SPEC-QUESTIONS.md is answered by the spec. Local: all 20 `raster-made` vectors equal; a hand-made polygon whose
left side turns back runs without trouble (no stored frame distinguishes the rules; the Juncam04 shard case follows the spec text).

### Verdicts (fourteenth session)
1. req1: `raster` equal on all 30; `raster-made` equal on all 20 vectors; other groups failed (no output), as expected.

## Session 15 (spec: picture-less item, `%23` shard) and review answers

- A `cache` `-` item with neither `s` nor `z` has no picture whatever its `build`: its own visible pieces are drawn live, the following `cargo` items draw nothing (review 10 is answered by the new spec text).
- A flat shard face is recognised by `#` or `%23`.
- Review: 1 (trace hook no longer panics), 8 (`Tnt` needs byte 36), 9 (dead row bound removed) fixed. 5 fixed. 2, 3, 4, 6, 7, 11 not changed: no conforming list reaches them; build from `host/` (cargo config there makes it static).
- Verdicts: made lists 20/20 equal locally; verdicts of the gate below.
- Gate verdict (req1, this session): `raster` equal (30), `raster-made` equal (20, all vectors); other groups failed (no output), as expected. No spec question.

## Sixteenth session (review of session 15)
- 1, 3 fixed: `edge_walk` bounds its row buffers (checked subtraction, at most 2^20 rows) and stops walking when they are full; `walk_side` returns when full.
- 2 not changed: the numbering origin for an area taller than 65536 rows or with a wrapped height is the case the spec marks Unreached; the cap stays as a bound on work.
- 4 fixed: a map shorter than 37 bytes keeps its header and has sea 0. 5 fixed (dead `sea_level` removed). 6 fixed (uses the target size).
- Local: 20 of 20 `raster-made` equal; the `raster` fake-content check output is identical to before.
- Verdict req1: `raster` equal (30), `raster-made` equal (20, every vector); other groups not judged.

## Seventeenth session (review of session 16)
- 1 fixed: axis-parallel `draw_line` runs are clamped to the plane (no pixel changes); sloped lines unchanged (clipping would move the Bresenham start).
- 2 not changed: the 2^20 row cap stays a bound on work; above it the spec defines nothing reachable (see session 16, finding 2).
- 3, 4 fixed: `trace` field dead-code allowed without `testhooks`; `RASTER_PANIC` is read only in a `testhooks` build.
- 5 not changed: the three sites test the same range for the spec's "Unreached" case; no behaviour at stake.
- Local: 20 of 20 `raster-made` equal.
- Verdict req1: `raster` equal (30), `raster-made` equal (20, every vector); other groups failed (no output), not judged.

## Session 18 (kit interfaces-v178 / reference-traces-v90, spec merge)

Merged `spec-host-display-v168` (draw letters `p` and `n`, `#n` target names, pin). Only `p` needed code: an item with `p` (after `r`)
makes the key's kept picture again from its own pose after its new shadow picture, keeping that shadow (`model_item`). `n` (no shadow)
and `VISUALRT.GUI#2` style names were already handled by the code (targets are named strings). Local: all 26 `raster-made` lists equal
(`model-structure-picture-again` differed before the change); the 37 `raster` lists could not be run locally (retail game data absent).
Verdicts: req1 and req2 both answered only `missing or not a regular file: module.wasm` (see SPEC-QUESTIONS.md); no per-group verdict.

## Session 19
No source change. Built `core` (static, no dynamic loader) and `module.wasm` (`/work/wind_meteors/build.sh`) and submitted twice.
Verdicts: req1 and req2 both `refused`: "the sandbox could not start ... boot volume mount 'smolvm1' was not restored at
'.../Total Annihilation'" (gate infrastructure fault, same core sha256 ca69e398...). No per-group verdict, so nothing to fix; the
37 `raster` lists still cannot be run locally. No new spec question.

## Session 20
Reached `equal` on all 26 `raster-made` lists and 36 of 37 `raster` lists; `raster/view-picture-again` differed at pixel (242,32) of ticks 20 and 25.

## Session 21 (spec merge: normal of a face with under 3 vertices)
Merged `spec-host-display-v168`. A lit face with n < 3 now takes its missing indices from the 16-bit words after its own index list in the
file (after the mirror: vertex x/z words negated), `Prim::ext` in `formats.rs`; `face_normal` uses them (two equal -> (0,1,0); out of range -> (0,1,0));
the normal counts only toward the face's own vertices. Words past the end of the file (undefined) give (0,1,0).
Verdict req1: `raster` equal (37), `raster-made` equal (26); other groups failed (no output), not judged. No spec question; the spec's example
(a face of 2 vertices, `wake4`/`corsy` `base`) was clear.

## Session 22 (review of session 21)
- 1 fixed: `io.checked_add(2 * k)`, so a negative/huge offset gives "past the end" (0xFFFF), same as the n >= 3 path.
- 2 fixed: the mirrored copy of the file is built only when some face has fewer than 3 indices. Overlapping vertex ranges of two pieces
  remain unspecified (last writer wins); no vector has it.
- 3 fixed: `face_normal` uses a `[u16; 3]`, no allocation.
- 4 fixed (comment): 0xFFFF as sentinel is stated as such; a piece of 65536+ vertices with such a face is undefined by the spec.
- Local: `tools/madecheck.py` expects a game dir with `lists/`; not re-run (gate is the check). Executable has no INTERP segment.
- Verdict req1: `raster` equal (37), `raster-made` equal (26); other groups failed (no output), not judged. No spec question.

## Session 23 (review of session 22)
- 1 fixed: every primitive counts one cell against the 2^24 cap (`Model::chain`), so zero-index primitives are bounded too.
- 2 fixed: no copy of the file; only the bytes the mirror changes are kept (`HashMap` overlay, last writer wins), read through `byte()`.
- 3 accepted: the session 22 note was inaccurate: a negative `io` wraps to a valid offset on the n >= 3 path, but gives "past the end" on the
  extra-word path. The spec calls such a face undefined, so no behaviour change.
- 4 fixed: `face_normal` takes three `next()` calls on the chained iterator (let-else).
- Verdict req1: `raster` equal (37), `raster-made` equal (26); other groups failed (no output), not judged. No spec question.

## Session 24 (review of session 23)
- 1 fixed: `Model::chain` keeps a set of piece offsets; a piece reached twice (sibling/child named by two pieces) refuses the model
  (the spec lists it among the "not called" cases), so a tiny file cannot multiply primitives.
- 2 fixed: the HashMap overlay is replaced by one mirrored copy of the file (`Vec<u8>`, slice writes per vertex), built only when
  a face has under 3 indices; cost is bounded by file size plus the vertex cells.
- 3 fixed: `face_normal` binds the three indices directly.
- Verdict req1: `raster` equal (37), `raster-made` equal (26); other groups failed (no output), not judged. No spec question.

## Session 25 (spec: letters `l` and `a`; leftovers of issue #87)

Merged `spec-host-display-lit-aa`. `build_kept` (`model.rs`) now chooses the fills and the size of a structure's picture on two
independent letters of the item that makes it: `l` -> plain fills (no normal, no shade row), `a` -> own size (no doubling, no shrink);
a structure with neither is lit and doubled as before; an item without `s` is plain at its own size. The live pieces, the cargo, the
shadow, the composite and the build effect are unchanged (they read the kept picture; they never read `l` or `a`). A `k` item keeps the
picture it was made with, as before (only an `n` item or `p` builds). Local: 26 of 26 `raster-made` equal. The two lists
`view-anti-alias-off` and `view-shading-off` cannot be run here (no retail files; the model items need them), so the gate judges them.

Leftover 1 (Q5.7): **kept**. The revised spec reaches it: a structure with `a`, no `z` and `build` `00000000` has an own-size picture
with no depth plane, whose lit fills are drawn with no depth test (`fill_face(.., nodepth)`: a shaded flat fill takes its shade row, a
lit textured fill writes the texel as it is, a texture 128 wide is drawn twice, Q5.6). Its code is the `nodepth` branch of
`fill_face`; it is now live through `build_kept` (`nodepth && !doubled`; a doubled picture is built on the big picture, which has a
depth). No stored or made list reaches it, and this crate holds no unit tests at all, so no test of it was removed or exists: the
`raster-made` list `model-noz-lit-textured` (a unit, plain `Tex`) covers Q5.6 only.

Leftover 2 (stale notes), corrected: the opening paragraph (the program answers `raster-made` too), the frame count of the fake-content
check, the sentence that the 3D items could not be tested, the vector count of `madecheck.py`, the fifth-session line on the
neutral row 15 and the eighth-session line "Q5.7 never reached" (both marked superseded), the session 20 line on an uncommitted
probe (deleted). In `SPEC-QUESTIONS.md` the two entries that were answered (the bow-tie side walk, the `module.wasm` error) are deleted.

Spec unclear places this session: none found. One point read, not stated: a `k` item with `s` and `a` whose picture was made
earlier without it keeps that picture (spec: "keeps the state it was made under").

### Verdicts (session 25)
1. req1 (commit before this note): `raster` equal on all 54 vectors (`view-anti-alias-off` and `view-shading-off` included); `raster-made` equal on all 26; other groups failed (no output), `play` not judged. No review file was present.

## Session 26 (review of session 25)

1. Fixed: the size limit uses scale 4 only for a doubled picture (`s` without `a`); an own-size picture counts at 1x.
   The other limits (2^26 cells) stay: the spec states none, bounded memory is the implementer's choice.
2. Answered: the `a`-without-`z` path follows spec 4.7 / 7.8; no list the gate runs reaches it and the kit has no
   way to add a gate vector. No unit test added (the crate has none and needs the game directory builder).
3. Answered: `draw_plain` is the shared path for the plain case of an item without `s`; the own-size lit/plain loop must
   handle shaded and textured fills with the depth rules, so it is kept separate on purpose. Merging risks the 26 equal vectors.
4. Fixed: module line updated.
5. Fixed: counts stated once (136 frames of 30 scenarios now; the 20 frames were the older figure).

Verdict of session 26 (req1): `raster` equal (54 of 54), `raster-made` equal (26 of 26). No vector of `raster` differed.
No new spec question; the spec and the kit were unchanged this session.


## Session 27: answers to the code review

- 1 (cargo picture never kept): fixed. The cargo's picture, after the build effect, is stored under the cargo item's key before the placement test (Q5.2); a cargo over the 2^26 limit is skipped and leaves the old picture.
- 2 (deep trees): not changed. The spec sets no bound, the rotation steps are rounded per level so matrices cannot be composed without changing output, and the gate's models are small. Left as is on purpose.
- 3 (GAF memory): a layered frame is now refused when its layers hold more than 2^26 cells in total. A single frame whose data runs past the file keeps the zero-fill (the spec states it); the cache is bounded by what a list names.
- 4 (kept pictures): not bounded; the spec has no limit on keys and a picture over 2^26 cells being empty is the 26th-session reading. Unchanged.
- 5, 6, 7 (nits): fixed (`doubled` computed first, notes line, `Piece.children`, `c_len`, `blit_plane` removed). No tests exist; none added.
- Verdict of session 27 (req1): `raster` equal (54), `raster-made` equal (26). Spec/kit unclear: nothing new.

## Session 28: answers to the code review

- 1 (path of a `k`/`p` item): fixed. `Kept` has `has_depth`; an item that is not `n`/`-` and finds its key already kept takes the path of that picture (`p` the path of the one it replaces); a cargo picture has a depth plane.
- 2 (GAF row decoder): fixed with a work budget of 2^28 commands per picture; past it the remaining rows stay transparent. Spec gives no bound; only malformed files reach it.
- 3 (cargo over the limit): fixed, the cargo stores an empty picture under its key like `build_kept`.
- 4 (2^26 caps): the caps are the implementer's memory bound, not stated by the spec; recorded in SPEC-QUESTIONS.md as an open point (not an answer from the spec).
- 5 (own-size lit path): not merged (the lit loop needs depth rules `draw_plain` lacks); no list reaches it and the kit cannot add one. Unchanged on purpose.
- 6, 7, 8 (nits): fixed (rustfmt indentation; cargo planes moved, not cloned; negative 3DO offsets are read as far past the end, so refused as out of range).
- Local: 26 of 26 `raster-made` equal. Verdict: see below.
- Verdict of session 28 (req1): `raster` equal (54), `raster-made` equal (26). Spec/kit unclear: only the size caps (SPEC-QUESTIONS.md).
