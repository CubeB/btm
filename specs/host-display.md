# host-display

This is the contract of the part of the native host that sits below the display interface: the rasteriser that
turns display lists into pixels, the audio output and the raw input. What presentation asks to be drawn is not
here, and neither are windowing, the browser host and other platforms, and video playback.

A reference to "section Palette and tables" (or any other title) in a part of this spec means the subsection of
section 4 with that title; a title is matched without its leading "The" and without its quoted code words. "(Unreached)" marks a rule that no stored list or frame reaches
(section 7.8 lists them); "(Unjudged)" marks what no gate judges (section 2.5).

A path of a game file is written in this spec, as in the display lists, with `/` between directories (`palettes/PALETTE.PAL`, `objects3d/<model>.3do`). The host looks a file up as the files service of `kit:docs/files-gate.md` finds a name: the separator of a name is the backslash (`palettes\PALETTE.PAL`), a `/` is an ordinary character of a name there, and the `/` of a path written here stands for the backslash.

## 1. Role

In the clean-room engine, presentation draws through the display interface: it hands the host, for each frame, a
display list (`kit:docs/display-log.md`), and the host owns what the list means in pixels. The host also owns the sound
output, which it drives from the requests of the sound log (`kit:docs/sound-log.md`), and the raw input (keys,
characters, the mouse and the modifier keys) that it gives presentation as events and as polled key state
(`kit:docs/ui-log.md`, "Scripted input", and `kit:interfaces/host.h`).

The rasteriser is judged exactly: for the stored scenarios, a host that draws a stored display list on blank targets
from the game's data files makes the stored frame (`kit:docs/frame-dump.md`) byte for byte. The audio has no stored
oracle: nothing judges the mixed output. The input is judged only through what presentation does with it (the UI
log), not by a gate of its own.

## 2. Interface

### 2.1 Inputs of the rasteriser

| Input | Where the kit states it |
| --- | --- |
| A display list: the frames of a scenario up to the last frame whose pixels are stored, with a `picture` line for each picture the game made | `kit:docs/display-log.md`, "The display list" and "Kinds"; the lists of `kit:reference/displaylists/` |
| The game data: the pictures, fonts, maps, models and palette files the list names, read from the game directory | `kit:interfaces/files.h`, version 3.0, whose behaviour `kit:docs/files-gate.md` judges; the install of `kit:docs/reference-traces.md` |

The rasteriser reads nothing else: no clock and no random source. A frame is a function of the list and the game
data. (The audio part reads the host's millisecond clock for the 100 ms notice of finished sounds: section Audio, "The count of sounds".)

**The presenting path.** The host provides every slot of `kit:interfaces/host.h` (the engine calls them, the sound and music slots too). The display slots (the `host_display_*`, `host_frame_*` and `host_palette_*` slots) carry the frame to the player. For a 640 by 480, 8-bit frame they do this. `host_display_mode_set(640, 480, flags, palette)` sets up an 8-bit mode with a back frame of 640 by 480 and a palette of 256 four-byte entries (red, green, blue, 0; `NULL` for none), and with `HOST_DISPLAY_WINDOWED` makes the back frame an 8-bit bitmap of the window's size instead. `host_frame_lock(HOST_FRAME_BACK, &frame)` gives the first pixel, the pitch (the distance in bytes from a row to the next, at least 640), the width 640 and the height 480 of the frame, for drawing into until `host_frame_unlock`. `host_frame_present(flip)` shows the back frame, by swapping it with the frame on the screen or by copying it to the window, and `host_frame_present_rect` (a rectangle: its left, top, width and height) copies a rectangle of the windowed bitmap to the same place in the window (the frame's present asks for the whole 640 by 480 rectangle; the cursor's overlay of a windowed display asks for small rectangles). The palette slots set the display palette: `host_palette_create` all 256 entries, `host_palette_set(start, count, entries)` a run of them, `host_palette_get` reads them back and `host_palette_apply` attaches the palette to the frame on the screen again. `host_frame_fill` fills a frame with one palette index, `host_frame_text` writes a string in the host's own font, and `host_frame_is_lost` and `host_frame_restore` report and mend lost frames. The `raster` calls judge the frame the rasteriser makes (its pixels and its palette, section 2.2), not this presenting path: how the frame reaches a window (flip or copy, scale, palette handling) is not judged.

**How the other requests reach the host.** The display list, the sound requests and the stream request are not calls of a slot of `kit:interfaces/host.h` (the host provides every slot of it, "The presenting path"). How a display list, a sound request and the stream request reach the host is the interface between the presentation and the host, which this spec does not define (the kit holds no header for it) and which is out of this spec's scope. This spec defines what each request means; the `raster` calls of section 2.2 are the only judged entry. The host must receive: for the display list, the lines of `kit:docs/display-log.md`; for a sound request, the fields of a line of `kit:docs/sound-log.md` (kind, name, volume and, for a placed sound, a position); for the stream request, the file path exactly as the request gives it (read through the files layer as written, with no directory or extension added by the host; since interface 1.18 it is the path of `StartNarration`, which the module builds from the mission data, `camps\briefs\` and the key's value with `.WAV`, `specs/presentation-music.md`, 4.10), the volume 0 (attenuation in hundredths of a decibel as in the sound requests: 0 is full volume, unattenuated) and no delay of its own: the request is made when the narration's delay has run out, and the host starts the file when it is asked (the stream request is not logged and not judged; a `stop_stream` reaches the host whether or not a stream plays). Since interface 1.18 the delay is the host's: the narration reaches the host as the request `StartNarration`, and the host's music player times the delay and makes the stream request when it has run out, unless a `stop_stream` comes first (section Audio, "Music", "The narration"). The music requests are, since interface 1.18, the five calls of `MusicCalls`, which reach the host as the sound requests do; the host's music player plays them on the `host_music_*` and `host_mixer_*` slots of `kit:interfaces/host.h` (section Audio, "Music").

### 2.2 What the core gate asks (the `raster` group)

The core gate (`kit:docs/core-gate.md`, "raster") runs the host as `CORE raster --game DIR CALLS OUT`, with the game directory
mounted read-only. It makes two calls:

| Call | Arguments | Value |
| --- | --- | --- |
| `draw` | list, tick | `[palette_sha256, pixels_sha256]` of the frame the list makes at that tick |
| `frame-dump` | list, tick | that frame as the frame dump's file image, one lowercase hex string |

A host answers `draw` and `frame-dump` as `kit:docs/core-gate.md` states. A run starts from blank targets. The first `draw` of a run
draws every frame line of the list up to and including the frame of its tick, the frames of tick 0 and the redraws included. A later `draw` of the same run (its tick is not below the
tick of the previous call: ticks ascend within a run) does not start again: it continues from the frame line the previous call stopped at, with the
targets as that call left them (no clear between the calls), and draws the frame lines after it up to and including the frame of its tick; so the redraw frames
of the earlier tick that follow its first frame line are drawn by the next call, before the frames after them. `frame-dump` starts from blank targets
again and draws the list from its first frame line through the frame of its tick. The clock of the animated textures of the 3D items (section The 3D items, "The clock of an animated texture") is the sum of the `steps` of the frame lines drawn so far in the run by its `draw` calls, so it keeps running across them; a `frame-dump` has a clock of its own, the sum of the `steps` of the frame lines it has drawn since it started from blank targets, and does not change the clock of the run. The frame of a tick is the first frame line of the list with that tick (a tick that no frame line has is not asked, and the answer is not judged); a later frame line of
the same tick is a redraw that no stored frame holds (an open dialog draws several frames at one tick). A redraw has `steps` 0
(`kit:docs/display-log.md`, "Frames"): in the stored lists the first frame of each stored tick is the only frame of that tick with `steps` above 0
(the stored ticks are the `frames` line of `kit:reference/scenarios/<scenario>.txt`), and the frames after it at the same tick (for example, the first included, 6, 24 and 33 frames at ticks 11, 21 and 61
of `ui-dialogs`, 12 at tick 30 of `view-defeat` and of `view-victory`, 6 at tick 210 of `view-overlays` and at tick 166
of `view-pause-pieces`) all have `steps` 0.

The program that runs these calls (the core gate) is not part of the kit; a host is judged by the gate's verdict.

The gate runs the same two calls in a second group, `raster-made` (`kit:docs/core-gate.md`, "raster-made"), as `CORE raster-made --game DIR CALLS OUT`. There `DIR` is a game directory that `kit:tools/rastermade.py` of the kit builds (a palette and its tables, models, texture archives and an archive of its own), and the lists are the made lists of the group, each one frame at tick 20 whose `steps` is 20. Everything in this spec holds for them as for the stored lists, and the cases that no stored list reaches are judged there.

The two calls carry nothing but the list and the tick: no view, no sea level and no option settings. A host takes the sea level from the map file that the list's
`terrain` items name (section The 3D items, "What the host needs besides the item", item 4), and reads the options of the 3D items from the items: the picture options (the lit faces and the anti-aliasing of a structure) and the shadow
options, as below. A target other than `screen` is held as the rule of section The frame model and the targets ("Targets") says, from the list alone.

The shadow options need no input of their own: every `model` item that 3.1c draws without a shadow because a shadow option is off has `n` in its `draw`
(section The 3D items, "The `draw` letters"), so a host that draws no shadow for an `n` item draws what 3.1c drew. `view-shadows-off` turns the shadows off
with the options menu, and its frame of tick 28 (held out: the kit has no frame of it, and the gate judges it) is drawn with them off; the frames 36 to 41 of `view-shadow-again` and of `view-picture-again`, redraws of
tick 21 that no stored frame holds, are drawn with them off too (a call for tick 25 draws them on its way, and the kept pictures, shadow pictures and targets they leave carry into the later frames).

The picture options need no input of their own either: every `model` item with `s` in its `draw` has the letter `l` when 3.1c drew its picture with the shading option off, and
the letter `a` when it drew it with the anti-alias option off (section The 3D items, "The `draw` letters"), so a host that makes the picture an item makes (a `cache` `n` item, or an item with `p`)
as those letters say draws what 3.1c drew. `view-anti-alias-off` and `view-shading-off` turn one option off with the options menu and close it: in frames 36 to 58 of each list (frames 36 to 51 are redraws at tick 21, `steps` 0; frames 52 to 58 are ticks 22 to 28) every
structure item (the `armrad` and the `armsolar`, 46 items in each list) has `a` (`smtzua`) or `l` (`smtzul`), and the frames of tick 28 (the scenario `view-shading-off` is held out: its list is in the kit but none of its frames, and the gate
judges its frame of tick 28; the one of `view-anti-alias-off` is in the kit) are drawn with the option off. The frames before frame 36 of both lists, and every other stored list, have neither letter and are drawn with both on.

### 2.3 What is judged and what is free

The 640 x 480, 8-bit frame of the stored scenarios is judged exactly: every pixel and the palette. The cursor is not in the
frame (`kit:docs/frame-dump.md`). A host that draws at another size or depth is free outside that frame; the rules each part states
under "Outside the judged frame" (section 2.4) say which still hold there. The sounds and the input are not judged by a stored
output (section 2.5).

### Events

None.

### 2.4 Outside the judged frame

#### Palette, frame model and the 2D items

The frame the lists judge is the 640 by 480 8-bit `screen`. A host that draws at another size or with more than 256 colours is judged on the display list and not on pixels (`kit:docs/display-log.md`); for such a host these rules still hold as:

- Positions, areas, the order of items, the dependence of items, which target an item draws on, the persistence of a target from frame to frame, which pictures are written by `pixels`, and which pixels of the area each kind changes in the target's own pixels (a `blit` copies the area from the source, a `clear` the whole target) are in the target's pixels and are the same whatever the size of the display, except the pixels of lines, circles, polygons and the dither (below).
- The palette index of every pixel is a colour of the retail palette; the tables are tables of palette indices and are only meaningful for an 8-bit target. A truecolour host that keeps indices in its targets can use them unchanged; one that keeps colours can apply the tables to the colours of the palette entries, and then the results of `fade`, `gray` and the lit and blended items are those colours of the entries the tables give.
- The pixels of lines, circles, polygons and the dither are those of 8-bit device pixels; a host at another resolution is free to draw them at its own resolution as long as the same area is covered.
- The quirks of the 640 by 480 frame (Q1.1 to Q1.6) are behaviour that a conforming host reproduces in the judged 640 by 480 frame, whether or not a stored frame reaches the case; at another size or depth they hold as the bullets above allow.

#### Pictures and sprites

A host that draws at another size, at another depth or in a window is free outside the judged 640 x 480 8-bit frame. What still
holds at any size and depth (it is a rule of the list, not of the pixels):

- Which quirks hold: the rules of which items draw and of the area (Q2.1, Q2.7, Q3.2, Q3.3 and the box of Q3.1) hold at any size, and the rules of the value of a pixel (Q2.2 to Q2.6, Q2.8, Q2.9 and the cell rows of Q3.1) hold on the target's pixels only; the quirks not named here (Q5.x) hold on the target's pixels.
- The naming, lookup and offset rules of a picture; the rectangle of a picture and the area of an item; which pixels an item
  touches (the present cells, `sprite_erase`'s parity, `sprite_opaque`'s whole rectangle); the order of layers and of items.
- The kinds that change the colour of what is under the picture (`sprite_blend`, `sprite_gray`, `sprite_shadow`, `sprite_lit`) are
  functions from palette indices to palette indices (the three tables); a host with true colour may replace them by a colour
  operation of its own, and then draws the colours the tables would give (such a host is judged on its list, not on its pixels).
- A `quad`'s texel for a destination pixel is the one the arithmetic above gives at the 640 x 480 scale; a host that scales the
  whole picture may scale the quad's destination corners with it and sample a texture position of its choice.
- The cursor is the host's own (its frame and its look are free).

#### Text and fonts

At another size or depth the rules hold on the target's pixels: the glyph tables, widths, `rise`, the `key` test and the
box test are in pixels of the target the list names, and a host may scale the result afterwards. A host that draws smoother
text than the stored one is free to do so, but the area and the pen advances, which order the items and place the
characters, stay as above. A host that draws at another palette maps `fore`, `back` and `key` through its palette, and tests `key`
on the index before mapping.

#### Terrain

At another size or depth the rule still holds in map pixels: the item's area is the camera's view (cut to the clip rectangle, section 4.6), the position `sx sy` is the map pixel
at the view's top left corner (the area's, when the area is the whole view), the tiles are 32 by 32 map pixels on the lattice, and the byte of a tile is a palette index. A host that
draws at another scale or in true colour maps every tile byte through the palette of the frame (`palette` of the `frame` line) and scales the
map pixel rectangle the same way as the area; a host that scrolls smoothly may use fractions of a map pixel (only whole pixels are judged).

#### The 3D items

A host that draws at another size or with another palette can keep every rule of the pose, the faces, the textures,
the kept picture, the cache, the shadow shape and the build effect as they are in the model's own picture space: they
are pictures with palette indices and tables. What it changes is the tables (the blend, shade and tint tables become
whatever its palette gives), the final blit (any scaling or filtering of the composite) and the clip. The placement
`(x, y)`, the shadow's `(X, Y)` and the cargo's offsets are in the target's pixels. A host that does not keep an
indexed depth plane may draw the same polygons with its own depth buffer, with the same test (a later polygon wins a
tie).

#### Audio

A host that mixes at another rate or format, or through another API, may play the same requests with the same meaning. A
host that cannot place a sound plays every placed request unplaced at -585. A host that has no music device answers
`TrackCount` 0 and plays no music; the presentation then asks for no track and makes no draw for the music (section Audio,
"Music", the `TrackCount` row; a host that is judged on the stored logs gives the answers of "The gate's host" instead).

#### Input

A host that has another window size, a scaled window or a touch screen maps its pointer to the game's screen space (640 by 480 unless the scenario has a `screen` line: `kit:docs/scenario-format.md`, section 3.7) before it
makes an event, rounding down; the rules above hold in that space. A host without a right button, an Alt key or a Ctrl key gives the game the
same events by whatever input it has instead: the rules above are about the events and the key state the game sees. A host that has no key
auto-repeat of its own sends no repeats, and the game does not notice.

### 2.5 What is not judged

#### Audio

Nothing in the kit judges any of the following, so a host is free in them and no stored file shows them: the mixed output
and every sample of it; the resampling; the placement curves and the pan; the exact moment a voice starts or ends; which
sounds are cut when the count is full (the audible rule of "What is heard" is what must hold: the sound that is cut is the one it names; the voice mechanism that gives it is informative, and the sound log does not record
the cuts); the moments at which finished sounds stop
counting; the narration stream (`kit:docs/sound-log.md` calls it the music stream; its start, its content and its end); what the
music player does with every music request (the requests themselves are the presentation's, in its sound log), and every mixer value; the plain path; the order of voices within one tick; and the loudness.

#### Input

No stored scenario reaches, and nothing in the kit judges, the following, so a host is free in them: how a double click is
recognised and what its timing and distance are (a host that sends none is covered by "Double click"); the wheel and the middle
button's events (ignored by the game; the `MIDDLE` bit of `buttons` is part of every event); the key repeat rate and delay; and the scroll of the camera by the arrow keys and the screen edge
(the number of clock ticks since the previous frame is 0 in a stored run). The rule of the edge is in section 9, "Edge and key scroll".

## 3. State

The host keeps no state in the shared state block. Between the calls of one run a host keeps the following (informative: the state a conforming implementation keeps):

- **Targets.** Each named target of a display list is one plane of 8-bit pixels that starts all 0 when the run starts and
  persists from frame to frame; the target `screen` is the frame (section The frame model and the targets).
- **The palette.** The 256-entry palette of the frame and the tables derived from it (section Palette and tables).
- **Picture caches.** What a part says a kept picture, a loaded file or a decoded font is. Apart from what the key and
  cache rules say, nothing a cache holds may change a pixel.
- **Audio.** The sounds that are playing and counted, and the music state, of section Audio.
- **Input.** The mouse queue, the pressed keys and the modifier state of section Input.

## 4. Behaviour

### 4.1 Palette and tables

Every pixel of every target is a palette index, 0 to 255. Four fixed tables, all derived from one palette, are what the items `fade`, `gray`, `outline_lit`, the sprites that blend, gray, shade or light, and the models read. This section states the palette and the tables completely; the other parts of this spec cite it as "section Palette and tables".

#### The palette

The palette is the game file `palettes\PALETTE.PAL` (resolved by the files layer of `kit:docs/files-gate.md`, "The mount sequence", like any other game file). It is 1024 bytes: entry `i` (0 to 255) is the four bytes at offset `4*i`: red, green, blue, then 0. Components are 0 to 255; there is no scaling.

- The palette of the frame dump (`kit:docs/frame-dump.md`, offset 16, 1024 bytes) is these 1024 bytes unchanged.
- The `palette` field of every `frame` line (`kit:docs/display-log.md`) is `HB` (`kit:docs/trace-format.md`, section 3) of these 1024 bytes: `28d82e7e3b99a38e`. Every one of the 12617 frame lines of the 37 stored lists has that value, and the palette of each of the 102 stored frames that the kit holds (the frames of 20 of the 37 scenarios) is these bytes: their SHA-256 is `cda95c32d22297103ac0e375602a2480a9530fe7f7315c9d270aab3abd7367fa`, the first string of each of the 102 `draw` answers of `kit:reference/core/raster.json` (`kit:docs/core-gate.md`, "raster").
- The palette does not change during any stored scenario. A frame line with another hash, and a palette other than this one, are outside what any stored list or frame shows (Unreached).
- The tables below are built from this palette once and are never rebuilt.
- A host's own gamma or brightness is free: the stored frames hold the unscaled palette.

Indices used as examples: entry 0 is (0,0,0), entry 159 is (7,0,19), entry 198 is (235,143,19), entry 233 is (83,223,79), entry 255 is (255,255,255).

#### The tables

| Table | Size | Index | Retail file |
| --- | --- | --- | --- |
| blend | 65536 | `a*256 + b`, two colours | `palettes\PALETTE.ALP` |
| shade | 32 rows of 256 | `row*256 + c` | `palettes\PALETTE.SHD` |
| light | 32 rows of 256 | `row*256 + c` | `palettes\PALETTE.LHT` |
| gray | 256 | `c` | none |
| tint | 256 | `c` | none |

In this spec `shade` always names the table built from `palettes\PALETTE.SHD` and `light` the table built from `palettes\PALETTE.LHT`; the row that a vertex of a model takes in `shade` is its shade row. A file is the raw bytes of its table, row after row, nothing else (65536, 8192 and 8192 bytes). Every stored list is drawn with all five tables; a display without them is not defined. A host may read the three files or compute the tables as below, and the two give the same bytes for the retail palette. The kit holds no game file, so what a host can check from the kit is that the tables built as below from the palette bytes of a stored frame have the values and the hashes of "Example values". The gray table and the tint table have no file and are always computed.

`blend[a*256+b]` is the colour that mixes `a` and `b`; it equals `blend[b*256+a]`, so it does not matter which of the two a sprite passes first. Row `r` of the shade table darkens or brightens by the factor below, row 0 of the shade table is all 0, and row 0 of the light table maps a colour to the palette entry nearest to itself (not always itself: the palette has duplicate colours).

#### Constructing the tables

All of it is integer arithmetic except the two row factors, which are IEEE 754 binary64.

**Brightness order.** Let `sum(i) = R_i + G_i + B_i` of palette entry `i`. The brightness order is a list of 256 positions, each holding a palette index and its sum. It is the list the following exchange sort gives: start with position `p` holding index `p`; then for `k` from 0 to 255, and for each `j` from `k+1` to 255 in turn, if the sum at position `k` is greater than the sum at position `j`, exchange the two positions (index and sum together). The sums end non-decreasing along the positions, and entries of equal sum end in the order this exchange sort leaves them, which is not their order of index in general; that order must be reproduced exactly.

**Nearest(r, g, b)** for a target colour of three integers 0 to 255. Let `s = r+g+b`. Among the positions of the brightness order whose sum lies in `s-40 .. s+40`, compute `d = (R-r)^2 + (G-g)^2 + (B-b)^2` for the palette entry there; the answer is the palette index at the first of those positions (the lowest position) that has the least `d` (a later position with an equal `d` does not replace it). When no position has a sum in that range, the answer is the palette index at the first position whose sum is greater than `s+40` (not defined when there is none); no entry of any of the five tables comes to that.

**blend.** `blend[a*256+a] = a`. For `a` different from `b` the target colour is `((R_a+R_b) div 2, (G_a+G_b) div 2, (B_a+B_b) div 2)` (each sum divided by 2, rounded down) and the entry is Nearest of it.

**light.** Row `r` (0 to 31) has the factor `F_r = 1.0 + r * 0.03333333333333333` (binary64: the product, then the sum). For every colour `i` the target colour is, for each of red, green and blue, `min(255, trunc(component * F_r))` (the product in binary64, truncated toward zero); the entry `light[r*256+i]` is Nearest of it.

**shade.** Row `r` (0 to 31) has the factor `G_r`: `G_0 = 0.0` and `G_(r+1) = G_r + 0.06875` (binary64, each sum rounded to binary64). It is not `r * 0.06875`: that gives another table. The target colour of colour `i` is, for each component, `min(255, trunc(component * G_r))`; the entry `shade[r*256+i]` is Nearest of it.

**gray.** `g = (R_i + G_i + B_i) div 3` (rounded down); `gray[i]` is Nearest of `(g, g, g)`. For the retail palette the table takes 22 distinct values (0, 62, 63, 80 to 95, 247, 248, 255) and `gray[gray[i]] = gray[i]`.

**tint.** `tint[i]` is Nearest of `(R_i div 2, G_i div 2, b)` with `b = 255` when `(B_i div 2) + 60 > 255` and `b = (B_i div 2) + 50` otherwise. No 2D item uses it (the 3D items do); it is built from the same palette.

#### Example values

The values below come from the retail palette. `blend[1*256+255]` is 20, `blend[0*256+255]` is 248, `blend[159*256+198]` is 182, `blend[5*256+5]` is 5. `shade[8*256+159]` is 159 and `shade[7*256+159]` is 0; `shade[31*256+233]` is 160. `light[6*256+233]` is 162, `light[30*256+233]` is 8, `light[31*256+159]` is 157. `gray[198]` is 248, `gray[233]` is 248, `gray[159]` is 63, `gray[1]` is 93, `gray[255]` is 255. The first positions of the brightness order are the indices 0, 10 to 15 and 240 (all with sum 0).

These values are fixed by the palette bytes of any stored frame (offset 16, 1024 bytes of `kit:reference/frames/<scenario>/<tick>.bin`; all 102 are equal): the tables built as above from the palette of `kit:reference/frames/display-tab-menu/20.bin` give every value of this section, and the SHA-256 of the 65536 bytes of the blend table is `93ec860f8a5cc85789c3d4b349f1c8f653eca7528a861594da073f9caa17f874`, of the 8192 bytes of the shade table `0fb5eca91b7d339b39760f901ac8f071253fbfebefe84e6653647f8ab379db1c`, of the 8192 bytes of the light table `54ab5e151e3f44d73316c05b3155b2d8bdd16e74f3e00c9fd5abbb0242804cb7`, and of the 256 bytes of the gray table `1e0b7ad7dfe21ad57b92a03dedeadcf9b8a0f65a91dcd249ff376b559764ce6b` and of the 256 bytes of the tint table `f64e0f7f424beffd08f7f254ad5a36c87c1939a0d713681c5b832fe913e906aa`. The tint table built as above has the values `tint[0]` 231, `tint[1]` 222, `tint[198]` 23 and `tint[255]` 116 (62 distinct values).

### 4.2 The frame model and the targets

A display list (`kit:docs/display-log.md`) is read from the first line to the last. Everything the 2D items of this part do is on **targets**.

#### Targets

- A target is a plane of palette indices with its top left corner at 0,0 and `x` growing right, `y` growing down. The positions in an item line are in the pixels of its target.
- `screen` is 640 by 480. Every other target is named in the list (`RADAR%20FINAL`, `SAVE%20UNDER`, `ARMMAIN2.GUI`, `FLIPSURFACE` ...). A host may keep every target other than `screen` as a plane of 640 by 480 pixels from 0,0, all 0 when the list starts, in which a pixel that no item has written reads 0: every item area on a target other than `screen` in the 37 stored lists, and every rectangle that a `blit` reads from such a target, lies inside `0 0 640 480`, so that plane holds all of them and no target needs a size from the list. A host may hold a plane in any other way that gives the same reads, for example one that grows to any area or source rectangle an item names.
- A `blit` reads the rectangle of `source` that its own area names, moved back by the position `x y` (the area is that copy cut to the target's clip), whatever has been written to `source`; a pixel of that rectangle that no item has written is 0 (in `ui-debug-keys`, `RADAR%20MAPPED` is written 30 by 16 and read 126 by 53, and the rest reads 0). Every `blit` of the stored lists that reads a target other than `screen` reads a rectangle that starts at 0,0 (its sizes are in the list below); the rectangles that read `screen` (for example `0 0 300 480` and `0 126 128 480`) lie inside it.
- **The size of a `target:<name>` picture.** It is the extent of the whole write that filled the plane: the area of the one `pixels` item that wrote the target from 0,0, and nothing else drew on it. In the stored lists the only such picture is `target:FLIPSURFACE` (the `quad` items of `ui-dialogs`, `ui-message-keys`, `ui-score-panel`, `view-picture-again`, `view-shadow-again` and `view-shadows-off`): the only item on `FLIPSURFACE` in each is one `pixels` item of the area `0 0 128 352`, so the picture's `W` is 128 and its height 352. A target read as a picture that no single `pixels` item wrote whole from 0,0 has no size in the list: no stored list has it, the result is not judged, and a host may draw whatever it likes for the item, or nothing, as long as it goes on with the next item.
- The `pixels` items on the targets other than `screen` in the 37 stored lists are exactly these (target, area); every other item on such a target is a drawing item or a `blit`, and a `clear` is on `screen` only:

  | Target | Areas of its `pixels` items |
  | --- | --- |
  | `bitmaps\loadgame2bg.PCX` | `0 0 640 480` |
  | `RADAR%20PICTURE` | `0 0 126 53`, `0 0 126 98`, `0 0 125 126`, `0 0 74 126`, `0 0 59 126`, `0 0 126 22` |
  | `ARMMAIN2.GUI`, `CORMAIN2.GUI`, `FLIPSURFACE` | `0 0 128 352` |
  | `RADAR%20FINAL` | `11 0 30 16`, `18 7 22 11`, `110 37 126 53`, `53 17 67 31`, `12 40 23 50`, `18 2 30 13`, `25 2 33 10`, `59 1 70 10` |
  | `RADAR%20MAPPED` | 84 distinct rectangles, every one inside `0 0 126 126`, none wider than 74 or higher than 126, among them `11 0 30 16`, `11 0 31 16` and `110 37 126 53` |

  The other targets (the `.GUI` menu and dialog planes but `ARMMAIN2.GUI` and `CORMAIN2.GUI`, `SAVE%20UNDER` and its `#n`, `BKUPSURFACE`) have no `pixels` item. The rectangles that a `blit` reads from a target other than `screen` are, from 0,0: from `RADAR%20MAPPED` and `RADAR%20FINAL` the whole minimap, whose size depends on the map (126 by 53 on `The Pass`, and 126 by 98, 125 by 126, 74 by 126, 59 by 126 and 126 by 22 (`Lava Run`) on the other stored maps; `RADAR%20FINAL` is put on the screen centred in the square `0 0 126 126`, at `0 36`, `0 14`, `0 0`, `26 0`, `33 0` and `0 52`), and, for each menu or dialog plane, the whole of it: 128 by 352, 128 by 354, 512 by 33, 510 by 33, 150 by 155, 400 by 100, 233 by 396, 278 by 354 and 300 by 480. A list may use one name for a new plane of another size after a plane of that name is gone (`SAVE%20UNDER` is 128 by 352 and later 512 by 33 in `ui-share-chat`; `SAVE%20UNDER#3` is 128 by 354 and later 150 by 155, and `SAVE%20UNDER#4` 128 by 354 and later 400 by 100, in `ui-dialogs`), and the list does not mark it: a host that keeps the older pixels outside the new rectangle reads none of them, because every rectangle that a `blit` of the stored lists reads from such a plane has been written by items, except those from `RADAR%20MAPPED`, whose unwritten pixels are 0.
- Every target is all 0 when the list starts. A target keeps its pixels from frame to frame until an item changes them: a frame draws on what the frames before it left (the stored frames are not redrawn from blank each time; the first frames of a list start with `clear` items for `screen`).
- The name of a target (after the escaping of `kit:docs/display-log.md`, "Names") denotes one plane for the whole list, `SAVE%20UNDER#2` and `SAVE%20UNDER#3` being planes of their own. A plane that a later `blit` or `pixels` item fills completely before anything reads it has no earlier content that matters.
- A surface that the game makes while another surface has its name, or that it makes later in a frame in which an item drew on or read a surface of that name and the game then freed that surface, is named `<name>#<n>` with the smallest `n` from 2 whose name is free (`kit:docs/display-log.md`, "Names"), and so is a target of its own. In `view-shadow-again` and `view-picture-again` the options dialog is freed and made again in frame 42, after the frame's items drew on `VISUALRT.GUI`: from there on its items are on `VISUALRT.GUI#2`, whose first item is a `blit` from `screen` that writes the whole dialog (`0 0 278 354`). A target keeps its name until the game frees it, so the items of one frame never use one name for two surfaces.
- A picture whose name is `target:<name>` is the plane of that target taken whole (its size is given above), read when the item draws.

#### The area and the clip

The `x0 y0 x1 y1` of an item line is its **area**: the rectangle `x0..x1-1`, `y0..y1-1` of the target. In this part every item but `blit` is drawn with the clip rectangle equal to its area (the rectangle `x0..x1-1` by `y0..y1-1`, both ends included), and the rules below say what that does. Using the area as the clip gives the stored pixels; a host needs no other clip rectangle. An item draws no pixel outside its area except in two cases: `dither` (Q1.4: up to two pixels just past the right edge of the area) and `text` (Q3.1: the cell's first rows, one for `console`, `comix` and `smlfont`, lie above the box and so outside the area, and are blank in every font of the stored lists). In those two the logged area is smaller than the pixels written. No stored list reaches either, and a host must reproduce both for conformity.

A `blit` is cut by the size of its target and not by a clip rectangle: it writes its whole copied rectangle (section blit) cut to the target's width and height (for a target other than `screen`, the plane of section "Targets"). Its logged area is that rectangle cut to the target's clip rectangle. In every stored `blit` the area is exactly the copied rectangle cut to the target's size, so the clip rectangle of the target is the target and the item writes exactly its area. A `blit` whose copied rectangle cut to the target is larger than its area (a clip smaller than the target) writes its whole copied rectangle cut to the target's size, also outside its logged area; the list does not give those pixels and no stored list has one, so the pixels outside the area are not judged.

An item whose area is empty is not in the list.

#### Order and dependence

Items are applied in the order of the list, each seeing the targets as the items before it left them. `kit:docs/display-log.md`, "Which orders count", lists which items may be applied in another order; applying them in list order is always right.

#### Which pixels the frame dump holds

The frame dump of tick `T` is the 640 by 480 plane `screen`, read at the `cursor` line that closes the first `frame` line of the list whose tick is `T`, after every item before that line has been applied (including the items of the frames before it that were drawn at an earlier or the same tick). A later frame of the same tick is not the dumped one: in the scenario `ui-dialogs` several frames share a tick (6 at tick 11, 24 at tick 21, 33 at tick 61), the first is the dumped frame, and the others have `steps` 0 and are redraws that no stored frame holds.

### 4.3 Item kinds

Notation: an item has area `x0 y0 x1 y1`; `L = x0`, `T = y0`, `R = x1-1`, `B = y1-1` are the clip rectangle, inclusive. Colours are 0 to 255; a colour field is used as its low 8 bits. All integers are 32-bit two's complement; `/` between integers truncates toward zero and `>>` is an arithmetic shift that rounds down.

#### clear

`clear <colour>`: every pixel of the target, not only the area, is set to the colour. The area is the whole plane `0 0 width height`; for a target other than `screen` the width and height are those of the host's plane (4.2 "Targets": the list gives none), and no stored list has a `clear` of such a target, so that case is not judged. In the stored lists `clear` is on `screen` only (`clear screen 0 0 640 480 0`).

#### fill

`fill <colour>`: every pixel of the area is set to the colour.

#### pixel

`pixel <x> <y> <colour>`: the pixel at `x y` is set to the colour when it is inside the area, which it is for every item in the list.

#### gray

`gray`: every pixel `p` of the area becomes `gray[p]` (section Palette and tables).

#### fade

`fade <level>`: every pixel of the area is replaced through one row of a table.

- A `level` below 0: let `l = max(level, -32)`. The table is the shade table and the row is `l + 32`.
- A `level` of 0 or more: the table is the light table and the row is `min(level, 31)`.

A pixel of value `c` below 128 becomes the table entry at `row*256 + c`. A pixel of value `c` of 128 or more becomes the table entry at `row*256 + c - 256`: the entry of the same colour in the row before (see Q1.1). For a row 0 and a `c` of 128 or more the entry would be before the table: no stored list has it; the result is not judged, and a host may draw whatever it likes for the item, or nothing, as long as it goes on with the next item.

#### dither

`dither <phase>`: pixels of the area are set to colour 0. In row `y` of the area the pixels set are those `x` with `x + y` of the same parity as `phase` (that is `x + y + phase` even, whatever the sign of `phase`). The area is the rectangle `L..R` by `T..B`. In addition the rule of Q1.4 sets pixels to the right of the area. An area may reach past the right edge of a 640-wide `screen` (`x1` above 640): the frame holds only the columns 0 to 639, so on such an item it shows, in each row `y0..y1-1`, the pixels of the columns `L..639` with `x + y + phase` even, and nothing of the item lands on any other row of the frame (`dither-wide`, `raster-made`: `dither screen 0 20 641 32 0` to `dither screen 0 370 1000 382 1`, areas 1 to 360 columns wider than the target). What lies past column 639 is not in the frame and is not judged.

#### outline

`outline <rx0> <ry0> <rx1> <ry1> <colour>`: the edges of the rectangle with corners `rx0 ry0` and `rx1 ry1`, both included, as four lines of `colour`, drawn in this order, each by the line rule below with the clip rectangle of the item:

1. `rx0,ry0` to `rx1,ry0` (top)
2. `rx1,ry0` to `rx1,ry1` (right)
3. `rx0,ry1` to `rx1,ry1` (bottom)
4. `rx0,ry0` to `rx0,ry1` (left)

The area of the item is this rectangle cut to the clip.

#### outline_lit

`outline_lit <rx0> <ry0> <rx1> <ry1> <row>`: the same four lines in the same order, but a pixel the line reaches is not set to a colour: pixel `p` becomes `light[row*256 + p]` (zero-extended: `p` from 0 to 255 indexes row `row`, never another row). A pixel reached by two of the four lines (each of the four corners is on two) is passed through the table twice. `row` is 0 to 31 in every stored list (6, 13, 19, 24, 28, 31).

#### line

`line <ax> <ay> <bx> <by> <colour>`: a line from `a` to `b`, both ends included, as follows.

**Clipping of the ends.** Let `toRight = (ax <= bx)`, `down = (ay <= by)`, `dx = bx - ax`, `dy = by - ay` (taken once, from the item's ends; they do not change below). Work on the current ends `(x0,y0)` = `a` and `(x1,y1)` = `b` and apply these eight steps in this order, each on the values the steps before left:

1. If `x0 < L`: draw nothing when `toRight` is false or `dx = 0`; else `y0 = y0 + (L - x0)*dy/dx`, `x0 = L`.
2. If `y0 < T`: draw nothing when `down` is false or `dy = 0`; else `x0 = x0 + (T - y0)*dx/dy`, `y0 = T`.
3. If `x0 > R`: draw nothing when `toRight` is true or `dx = 0`; else `y0 = y0 + (R - x0)*dy/dx`, `x0 = R`.
4. If `y0 > B`: draw nothing when `down` is true or `dy = 0`; else `x0 = x0 + (B - y0)*dx/dy`, `y0 = B`.
5. If `x1 < L`: draw nothing when `toRight` is true or `dx = 0`; else `y1 = y1 + (L - x1)*dy/dx`, `x1 = L`.
6. If `y1 < T`: draw nothing when `down` is true or `dy = 0`; else `x1 = x1 + (T - y1)*dx/dy`, `y1 = T`.
7. If `x1 > R`: draw nothing when `toRight` is false or `dx = 0`; else `y1 = y1 + (R - x1)*dy/dx`, `x1 = R`.
8. If `y1 > B`: draw nothing when `down` is false or `dy = 0`; else `x1 = x1 + (B - y1)*dx/dy`, `y1 = B`.

Each product is a 32-bit product and each `/` truncates toward zero. The line drawn is the one between the ends as they stand after step 8. An end still outside the clip rectangle after step 8: no stored list has it; the result is not judged, and a host may draw whatever it likes for the item, or nothing, as long as it goes on with the next item.

**Which pixels.** Let the ends be `(ax,ay)` and `(bx,by)` after the clipping. If `ax > bx` exchange them (so `ax <= bx`). Let `dx = bx - ax` and `dy = by - ay`.

- `dx = 0`: the pixels `(ax, y)` for every `y` from `min(ay,by)` to `max(ay,by)`.
- else `dy = 0`: the pixels `(x, ay)` for every `x` from `ax` to `bx`.
- else let `sy` be 1 when `dy > 0` and -1 when `dy < 0`, and `m = |dy|`.
  - `m <= dx` (x steps every pixel): start at `x = ax`, `y = ay`, `e = 2*m - dx`. Repeat `dx + 1` times: set pixel `(x, y)`; `x = x + 1`; if `e < 0` then `e = e + 2*m` else `e = e + 2*m - 2*dx` and `y = y + sy`.
  - `m > dx` (y steps every pixel): start at `x = ax`, `y = ay`, `e = 2*dx - m`. Repeat `m + 1` times: set pixel `(x, y)`; `y = y + sy`; if `e < 0` then `e = e + 2*dx` else `e = e + 2*dx - 2*m` and `x = x + 1`.

The pixels are set in the order they are generated; for a line of one colour the order does not matter.

#### circle

`circle <x> <y> <radius> <colour>`: 32 straight lines of `colour`, each by the line rule (clip and pixels) with the item's clip rectangle. Let `sinT` be the table of 512 integers `round(8192 * sin(2*pi*k/512))` for `k = 0..511` (round to nearest; no value of the table lies at a half) and, for an integer `angle` and an integer `scale`:

- `sin(angle, scale) = (sinT[((angle + 32) >> 7) & 511] * scale + 4096) >> 13`
- `cos(angle, scale) = (sinT[((angle + 16416) >> 7) & 511] * scale + 4096) >> 13`

(the product is taken in 64 bits and the shift rounds down; only the low 16 bits of `angle` matter). The first line starts at `(x + radius, y)`. For `k` from 1 to 32 let `angle = k * 2048` and let the point `k` be `(cos(angle, radius) + x, sin(angle, radius) + y)`; line `k` runs from point `k-1` to point `k` (point 0 is the start). A radius of any sign works the same way.

**The area of a `circle`.** Let `r = |radius|` (the absolute value; the area of `-14` is that of `14`). The box of the circle is `x - r .. x + r + 1` by `y - r .. y + r + 1`, the right and bottom edges not included, which is `2r + 1` pixels each way about the centre. The area is the box cut to the target's clip rectangle: `x0 = max(x - r, cl)`, `y0 = max(y - r, ct)`, `x1 = min(x + r + 1, cr + 1)` and `y1 = min(y + r + 1, cb + 1)` for the clip rectangle `cl ct cr cb` (right and bottom edges included); an item whose cut box is empty is not in the list. Every point of the 32 lines lies inside the box before it is cut (`|sinT| <= 8192` makes `cos(angle, radius)` and `sin(angle, radius)` lie between `-r` and `r`), so the area is the box of the points. Each of the 32 lines is clipped by the line rule to the rectangle `L,T,R,B` of this area, which is the clip rectangle of the item: a line, or the part of a line, that lies outside the area is not drawn, and it is the line rule's steps that move its ends (a line wholly outside draws nothing). When the clip rectangle cuts the box, the area is the cut box and nothing outside it is drawn: of the 1744 stored `circle` items, all on `RADAR%20FINAL`, 170 have the whole box as the area and 1574 are cut, 1554 of them at row 0 only and the other 20 (in `view-overlays`) at the left and the top (for example `circle RADAR%20FINAL 5 0 34 23 19 8 14 233`: the box is `5 -6 34 23`, the area `5 0 34 23`, and the lines above row 0 are clipped at row 0).

#### circle_dashed

`circle_dashed <x> <y> <radius> <colour> <dashes> <start>`: the same points but spaced by `step = 65536 / dashes` (integer division). The first point is `(x + radius, y)`. Let `angle = step`, `i = start`; while `angle <= 65536`: let the next point be `(cos(angle, radius) + x, sin(angle, radius) + y)` (the `sin` and `cos` above); if `i` is odd (its lowest bit is 1) draw the line of `colour` from the point before to this point by the line rule; then this point becomes the point before, `i = i + 1`, `angle = angle + step`. When `65536` is not a multiple of `dashes` the last point is short of the start. `dashes` below 1 is not in any list.

The area of a `circle_dashed` is the box of the `circle` above (`r = |radius|`, `x - r .. x + r + 1` by `y - r .. y + r + 1`, cut to the target's clip rectangle), whether the dashes drawn cover the whole circle or not, and each dash is clipped by the line rule to that area. (`circle_dashed RADAR%20FINAL 0 0 74 53 21 10 52 255 32 1`: the box is `-31 -42 74 63`, the area `0 0 74 53`, with the left, top and bottom cut by the clip.)

#### polygon

`polygon <colour> <p1> ... <pn>`: a filled polygon. The corners are `p1..pn` in the order given, indexed 0 to n-1. Only the clip rectangle `L,T,R,B` of the area is used.

1. `ys` and `ye` are the least and greatest `y` of the corners; `iMin` is the index of the first corner with `y = ys`, `iMax` the index of the first corner with `y = ye`.
2. **The extent test.** First, from the corners as given: if the greatest `x` of the corners is below `L`, or the least `x` is above `R`, or `ye < T`, or `ys > B` (with `ys` and `ye` as in step 1, before the cut below), nothing is drawn. This is decided before any edge is walked. Then, if `ys < T`, `ys = T`; if `ye > B`, `ye = B`. If `ys >= ye`, nothing is drawn.
3. Two sides of the polygon give, for each row `y` from `ys` to `ye - 1`, the column at which the row starts on the left and the column at which it ends on the right:
   - The left side is the edges from corner `i` to corner `i-1` for `i` from `iMin` stepping down by one (index `n-1` after index 0) until `i` reaches `iMax`.
   - The right side is the edges from corner `i` to corner `i+1` for `i` from `iMin` stepping up by one (index 0 after `n-1`) until `i` reaches `iMax`.
4. An edge from corner `a = (xa, ya)` to corner `b = (xb, yb)` with `ya < yb` has `slope = ((xb - xa) << 16) / (yb - ya)` and gives, for every row `y` with `ya <= y < yb`, the column `(((xa << 16) + 65535) + (y - ya)*slope) >> 16` (32-bit arithmetic, `>>` rounding down). An edge with `ya >= yb` gives no row. The column of a side at row `y` is the one given by the edge of that side that has the row `y`.
5. For the row `y` take `l = max(left column, L)` and `r = min(right column, R)`. If `r - l > 0`, the pixels `l..r-1` of the row are set to `colour`.

The wrap of step 4 is seen only by a polygon that passes the extent test. In `wrap-polygon-outside` (`raster-made`), in the area `0 100 640 301`, `polygon screen 0 100 640 301 90 -61729,130 -54545,253 -11085,241` and the same polygon mirrored to the right of the area (`61729,130 54545,253 11085,241`, colour 120) draw nothing, and `polygon screen 0 100 640 301 150 -61729,130 -54545,253 400,241`, whose greatest `x` is 400, passes the test and draws colour 150 in the columns 400 to 638 of the frame only.

So a polygon fills the columns from the left boundary up to but not including the right boundary (and never the column `R` itself), and the rows from `ys` up to but not including `ye` (never the row `B`). A polygon whose corners run in the other direction (the side called left is the right boundary) draws nothing (Q1.2). A side that turns back in `y` gives its columns to the rows as "A side that turns back" (section `quad`) says, whose `ymin` and `ymax` are `ys` and `ye` here.

#### blit

`blit <source> <x> <y>`: all of target `source` is copied with its top left corner at `x y`; the item's area is that copy cut to the target's clip rectangle, and the pixels it writes are that copy cut to the target's size ("The area and the clip"). Every pixel `(px, py)` of the area is set to the pixel `(px - x, py - y)` of `source`, read as `source` is when the item is applied (a pixel that no item has written to `source` reads 0). Colour 0 is copied like any other. `x` and `y` may be negative: the area then shows the part of `source` that starts at `-x`, `-y` (`blit EXITMENU.GUI 0 0 150 155 screen -309 -162` copies the 150 by 155 pixels of `screen` that start at 309,162). No stored item has the same target as its `source`.

#### copy

`copy <source> <sx0> <sy0> <sx1> <sy1> <x> <y>`: the rectangle `sx0,sy0` to `sx1,sy1` (both included) of `source` is copied to `x y`: pixel `(sx0 + i, sy0 + j)` of `source` becomes pixel `(x + i, y + j)` of the target, for `i` from 0 to `sx1 - sx0` and `j` from 0 to `sy1 - sy0`, limited to the area. No stored list holds a `copy`.

#### pixels, and the picture lines it names

`pixels <picture>`: the pixels of the area are set to those of the picture, the picture's top left corner at `x0 y0`: pixel `(x0 + i, y0 + j)` becomes the picture's pixel `i, j`. The picture's width and height are `x1 - x0` and `y1 - y0` (they are also the `<width>x<height>` of the picture's name). A picture of the item comes from a `picture` line:

    picture <name> <xoffset> <yoffset> <transparent> <pixels>

`<pixels>` is two lowercase hexadecimal digits for each pixel, row by row, top row first, no padding: `width * height * 2` digits. For `pixels`, the offsets and the transparent index are not used and every pixel is copied. A `picture` line comes before the first item that names the picture; a later `picture` line with a name already given replaces that picture.

### 4.4 Pictures and the picture-drawing items

This part defines the pictures that the display list names, and the items that draw a picture onto a target:
`sprite`, `sprite_opaque`, `sprite_blend`, `sprite_gray`, `sprite_shadow`, `sprite_lit`, `sprite_erase`, `lens` and `quad`,
and the `cursor` line. The item lines and their fields are those of `kit:docs/display-log.md` ("Kinds", "The area"); the
three tables the table-driven kinds read (the blend table, the gray table and the light table) are built and described
in section "Palette and tables" and are used here by the names and indices given there:

- `Blend(s, d)` is the byte of the blend table at index `256*s + d` (a picture pixel `s` over a target pixel `d`).
- `Gray(d)` is the byte of the gray table at index `d`.
- `Light(r, i)` is the byte of the light table at index `256*r + i`, row `r` from 0 to 31, column `i` from 0 to 255.

A colour is always a palette index, 0 to 255; no kind in this part reads or writes a colour value. A stored frame
(`kit:docs/frame-dump.md`) holds the palette the indices refer to.

In this part `x`, `y` are positions in the target's pixels from its top left corner (`x` to the right, `y` down), a
rectangle written `x0 y0 x1 y1` has `x0`, `y0` included and `x1`, `y1` not, and `div` is integer division that truncates
toward zero.

#### The forms of picture and how to find one

A picture named by an item (or by the `cursor` line) is one of four forms, by the name rules of
`kit:docs/display-log.md` ("Names"; decode `%XX` back to the byte, and compare names after decoding):

1. **A GAF picture**, `<file>:<entry>:<frame>` or `<file>:<entry>:<frame>:<xo>,<yo>`. `<file>` is a path in the game's
   archives, written in the list with `/` between directories (`anims/trees.gaf`, `textures/logos.gaf`); the host looks it up with the backslash as the separator (`anims\trees.gaf`), as the files service finds a name (a `/` is an ordinary character of a name there, and a list's `/` stands for the backslash). The file is read through the loader of `kit:docs/files-gate.md` ("COB, GAF and 3DO"
   gives the layout of the GAF file: its entries, the 24-byte frame record, subframes, the `compressed` byte and the row
   commands). `<entry>` is the entry whose 32-byte name equals `<entry>` when both are compared without regard to the case of
   ASCII letters; when a file holds several entries of that name the first of them in the file is the one. `<frame>` is the
   index of the frame in the entry from 0. The two fields after it, when present, are the offsets the picture is drawn
   with (see "Offsets" below). A name is split from the right: a field that holds a `,` can only be the offsets (a
   `,` inside a name is written `%2C`); the last `:` before the frame number separates the entry.
   A GAF picture whose file, entry or frame does not exist is in no stored list: the item draws nothing and the host goes on with the next item.
2. **A made picture**, `@<name>:<W>x<H>:<hash>`. When `<hash>` is a hash (hexadecimal digits), the list has a `picture` line for the name (below), which gives its pixels, offsets and transparent index; every made picture of the 37 stored lists is of this form and has its `picture` line. When `<hash>` is `-` (a picture stored compressed) no `picture` line gives the picture and no stored list names one: a host draws nothing of it, and goes on with the next item.
3. **An unknown picture**, `?<W>x<H>:<hash>`: as a made picture with a hash, it has a `picture` line that gives its pixels, offsets and transparent index (no stored list names an unknown picture). A `?<W>x<H>:-` picture has no `picture` line and no stored list names one: a host draws nothing of it, and goes on with the next item.
4. **A target picture**, `target:<name>`: the pixels of the target of that name, at the time of the item, as a picture
   `W` pixels wide and `H` pixels high (the target's width and height), uncompressed, with its first pixel the target's
   top left pixel, its transparent index 255 and its offsets 0 0.

The `picture` line, `picture <picture> <xoffset> <yoffset> <transparent> <pixels>`, gives a made or unknown picture:
`<pixels>` is `W*H` bytes, row by row from the top with no padding, each as two lowercase hexadecimal digits. `W` and
`H` are the two numbers of the name. The picture is uncompressed and has no layers. The line comes before the first item
that names the picture and holds for every later use of that name; a later `picture` line with the same name replaces
it (no stored list repeats a name).

**Offsets.** Every picture has an x offset and a y offset: its origin, measured from its top left corner. For a GAF
picture they are the `x` and `y` fields of its frame record (16-bit signed), unless the name carries `<xo>,<yo>`, which are
then the offsets used in place of the record's (a font's glyphs are drawn this way). For a made or unknown picture they
are the line's `xoffset` and `yoffset` (decimal integers, signed 32 bit; 0 to 100 in the stored lists). A picture with layers (below) has no offsets of its own that matter: each of
its layers carries its own.

**Placement.** An item that draws picture `P` at `x y` puts the picture's pixel `(px, py)` (from 0, the top left) at the
target pixel `(x - xoff + px, y - yoff + py)`, where `(xoff, yoff)` are the picture's offsets. The picture's rectangle is
`x - xoff`, `y - yoff` to `x - xoff + width`, `y - yoff + height`.

#### The pixels of a picture

A picture of one piece (no layers) is a grid of `width` x `height` cells, each cell either a palette index or *absent*.
`transparent` is the frame record's byte (the line's field for a made picture).

- **Uncompressed** (`compressed` is 0): the `width * height` bytes of the frame's data, row by row, are the cells. The
  keyed kinds below treat a cell whose byte equals `transparent` as absent. The kinds that read every byte (`quad`,
  `sprite_opaque`, and `sprite_lit` on an uncompressed picture) read the byte whatever its value, and say so.
- **Compressed** (`compressed` is not 0, any value): the rows are decoded as `kit:docs/files-gate.md` ("GAF") defines for a
  compressed frame: a pixel a row's commands leave transparent is absent, every other pixel is present, and a pixel the
  commands copy or repeat is present **even when its value equals `transparent`**. Nothing is compared with `transparent`
  for a compressed picture.
- **With layers** (the frame record's subframe count is not 0): the frame is a list of its subframes, in the file's
  order, each a frame record of its own with its own width, height, offsets, `transparent`, `compressed` and `blend`
  (the layers). The parent record's own width, height, offsets and data are not used by any kind. A layer with layers of
  its own is not defined and no stored picture has one.

The `blend` byte of a frame record matters only for a layer, and only for the kinds `sprite` and `sprite_opaque` (below).

**Palette.** The cells are indices into the palette of the frame the item is drawn in; a GAF file holds no palette,
and no kind converts a picture's index to a colour. A host that draws in true colour looks the index up in the frame's
palette (`kit:docs/frame-dump.md`: 256 entries, red, green, blue) only when it presents the picture.

#### What every picture item does

Every item of this part has the line `<kind> <target> x0 y0 x1 y1 <fields>`. The item draws only target pixels inside its
`x0 y0 x1 y1` area (the area is the clip rectangle of the target cut to the picture's rectangle; the one place the clip rectangle itself matters is the `quad`). Inside the area, each kind below defines, for each target pixel `(X, Y)`
of the picture's rectangle, whether the item changes the pixel and to what. A picture pixel is *drawn* when its cell is
present (for `sprite_opaque` and `quad`, always). The pixels of one item do not read each other: the result of a pixel
does not depend on the order within one picture. Layers (below) are drawn one after the other, the first layer first,
and a later layer reads what the earlier ones wrote.

The area of an item whose picture has layers is the union of the layers' rectangles (each placed with its own offsets at
`x y`), cut to the clip rectangle; the parent record's rectangle does not enter. For one piece it is the picture's
rectangle cut to the clip rectangle.

##### `sprite`

`sprite <picture> <x> <y>`: each drawn pixel is written: the target pixel becomes the picture pixel's index.

A picture with layers is drawn layer by layer, first to last, each layer placed at `x y` with the layer's own offsets;
the `blend` byte of a layer is a flag, not an index: a layer whose `blend` byte is not 0 is drawn as `sprite_blend` draws that
layer (each drawn pixel `s` over the target pixel `d` writes `Blend(s, d)`, with the one blend table), and a layer whose
`blend` byte is 0 is drawn as `sprite` draws a picture of one piece. Every value of the byte from 1 to 255 acts alike.

##### `sprite_opaque`

`sprite_opaque <picture> <x> <y>`: a picture of one piece that is **uncompressed**: every pixel of its rectangle is
written, the cell's byte whatever its value (the transparent index included). A **compressed** picture, and each layer of a
picture with layers, is drawn exactly as `sprite` draws it (absent cells are left). No stored list has this kind
("Unreached").

##### `sprite_blend`

`sprite_blend <picture> <x> <y>`: each drawn pixel with index `s` over the target pixel `d` writes `Blend(s, d)`. A picture
with layers is drawn layer by layer, each layer as a `sprite_blend` of that layer (whatever its `blend` byte). The `blend`
byte of a picture of one piece is not read.

##### `sprite_gray`

`sprite_gray <picture> <x> <y>`: each drawn pixel changes the target pixel `d` to `Gray(d)`; the picture's own index is
only the mask. **A picture whose `compressed` byte is not 0 draws nothing** (Q2.1); for a picture with layers, nothing is
drawn when the parent's `compressed` byte is not 0, and otherwise each layer is drawn as a `sprite_gray` of that layer.

##### `sprite_shadow`

`sprite_shadow <picture> <x> <y>`: each drawn pixel with index `s` over the target pixel `d` writes `Light(s - 79, d)`.
The row of the light table the pixel selects is its index minus 79 (Q2.6). A picture with layers is drawn layer by layer, each
as a `sprite_shadow`.

##### `sprite_lit`

`sprite_lit <picture> <x> <y> <row>`: for a picture of one piece that is **compressed**, each drawn pixel with index `s`
writes `Light(row, s)`: the target pixel is replaced by what row `row` of the light table makes of the picture's index, and
the target's old value is not read. `row` is 0 to 31.

A picture of one piece that is **uncompressed** is drawn by the rule of `sprite_blend`, with the light table in place of
the blend table, and with the cells to skip being those whose byte equals `row` (not `transparent`): every pixel of the
rectangle whose byte `s` differs from `row` writes the byte of the light table at index `256*s + d` (Q2.2; for `s` of 32
or more that index lies beyond the 8192-byte table and the result is not defined). No stored list has this form
("Unreached").

A made picture with a hash (`@name:WxH:hash` or `?WxH:hash`) is uncompressed, so `sprite_lit` of one is drawn by this uncompressed rule
(the key is `row`, and the light table index is `256*s + d`). No stored item shows it: every stored `sprite_lit` item is a compressed glyph of a GAF font.

A picture with layers is drawn layer by layer, each layer as a `sprite_blend` (Q2.2): `row` is not used.

##### `sprite_erase`

`sprite_erase <picture> <x> <y> <parity>`: for a picture of one piece that is **uncompressed**, each drawn pixel
`(X, Y)` of the target for which `(X + Y) mod 2` equals `parity` (0 or 1) is set to index 0; the other drawn pixels are
left. A picture whose `compressed` byte is not 0 draws nothing (Q2.1). A picture with layers is drawn layer by layer, each
layer as a `sprite_erase` (when the parent's `compressed` byte is not 0, nothing). The parity is of the target position
`X + Y` (both from 0), not of the position in the picture.

##### `lens`

`lens <picture> <x> <y>`: the picture holds, for each pixel of its rectangle, a signed 16-bit displacement `c` (little endian,
`2 * width * height` bytes, row by row), the value 32000 meaning "none". Number the pixels of the picture's rectangle
`i = 0 .. width*height - 1`, row by row from the top left. The item replaces the rectangle by a picture of the same size,
offsets and `transparent` whose pixel `i` is: the `transparent` index when the displacement `c` at pixel `i` is 32000;
otherwise the pixel `i + c` of the rectangle the picture covers, as the target was before the item, numbered the same way (so `c` counts pixels along the
rows, and a displacement past the end of a row goes on to the next row without wrapping; an index outside `0 .. width*height - 1`
is not defined). That picture is drawn as an uncompressed keyed picture at `x y`, as a `sprite` draws it: pixels equal to
`transparent` leave the target as it is. The list does not hold the displacement words: the `picture` line of a lens
picture gives only `width*height` of the `2*width*height` bytes. A lens item therefore cannot be drawn from the
list alone; no stored list has the kind ("Unreached").

##### `quad`

`quad <picture> <a> <b> <c> <d> <source>`: the picture mapped onto a quadrilateral, one row of the target at a time, by
sampling the picture at the position that a linear walk along the quadrilateral's edges gives. Every number below is
a 32-bit signed integer in two's complement arithmetic: sums, differences, products and `<<` wrap on overflow, `/` is
`div` (truncating toward zero), and `>>` shifts right keeping the sign.

*Inputs.* The destination corners `D0 = a`, `D1 = b`, `D2 = c`, `D3 = d` are the four `x,y` pairs of the item, in the
order the item gives them (clockwise on the screen when `a` is the top left corner; Q2.4). The source corners `S0 .. S3` are
the four pairs of `<source>`; for `-` they are `S0 = (0, 0)`, `S1 = (W-1, 0)`, `S2 = (W-1, H-1)`, `S3 = (0, H-1)` with
`W`, `H` the picture's width and height. `<source>` holds eight numbers joined by commas: `S0.x,S0.y,S1.x,S1.y,...`. The
picture is read through its raw bytes (no cell is absent): the byte at offset `i` from the picture's first pixel, in the
row-major order of an uncompressed picture of row length `W` (for a target picture `W` is the target's width). The clip rectangle
`cl ct cr cb` is the target's clip rectangle with its right and bottom edges included (the whole target in every
stored quad).

*Rows.* Let `ymin` be the least `y` of the four `Dk`, and `imin` the first `k` (0 to 3) with that `y`; `ymax` the greatest
`y` and `imax` the first `k` with that `y`; `xmin`, `xmax` the least and greatest `x`. The item draws nothing when
`xmax < cl`, `xmin > cr`, `ymax < ct` or `ymin > cb`. Then `ymin` becomes `max(ymin, ct)`, `ymax` becomes `min(ymax, cb)`, and
the item draws nothing when they are then equal. Rows `ymin` up to `ymax - 1` are drawn (so the clip's bottom row `cb`
is never drawn, and the bottom corner's row is never drawn: Q2.3).

*Edges.* Two sides of edges give, for each row, a left end and a right end, with a source position at each.

- The left side is the edges from `Di` to `Dk` with `k = (i - 1) mod 4`, for `i = imin`, then `i - 1` (taken mod 4), and so on,
  until `i = imax`.
- The right side is the edges from `Di` to `Dk` with `k = (i + 1) mod 4`, for `i = imin`, then `i + 1` (mod 4), and so on,
  until `i = imax`.

Take an edge with `y0 = Di.y` and `y1 = Dk.y`. An edge with `y0 >= y1` gives no row. Otherwise, with `dy = y1 - y0`:

    x0 = (Di.x << 16) + 0xffff        dx = ((Dk.x - Di.x) << 16) / dy
    u0 = Si.x << 16                    du = ((Sk.x << 16) - u0) / dy
    v0 = Si.y << 16                    dv = ((Sk.y << 16) - v0) / dy

and for every row `y` of the quadrilateral (`ymin <= y < ymax`) with `y0 <= y < y1` the edge gives the record
`((x0 + (y - y0)*dx) >> 16, u0 + (y - y0)*du, v0 + (y - y0)*dv)`, in 32-bit arithmetic. The record of a side at a row is the
one of the edge of that side that has the row. The left side's record is `(left, ul, vl)`, the right side's `(right, ur, vr)`.

*A side that turns back.* A side's walk can go up (to a smaller `y`) before it reaches `imax`, for example after passing a
vertex of the greatest `y`, and then go down again. More than one edge of the side then has some row, and the sentence above
about the edge that has the row does not hold. In every fill with two sides (this one, the `polygon` item and the fills of the 3D items), the
records of a side are matched to rows in the order the walk gives them: edge by edge, and within an edge from its least row
up to its greatest (after the cut to the rows that are drawn). The side's record number `k`, counted from 0, is used at
row `ymin + k` (`ymin` after the cut), whatever row it was computed for, and the records numbered `ymax - ymin`
(both after the cut) and above are not used. A side always has at least `ymax - ymin` records, so every row from `ymin` to
`ymax - 1` has one on each side. For a side with no edge that goes up before `imax`, as with every side of a convex face, this
puts each record at its own row.

*A row.* A row whose `right - left` is not above 0 draws nothing. Otherwise, with `n0 = right - left`:

    du_row = (ur - ul) / n0         dv_row = (vr - vl) / n0

(both taken before the clipping below). When `left < cl`: `ul += du_row * (cl - left)`, `vl += dv_row * (cl - left)`, and `left = cl`.
When `right > cr`: `right = cr` (so the clip's right column `cr` is never drawn: Q2.3). With `w = right - left`, the row draws
`w` pixels when `w > 0`, at `x = left, left+1, ..., right-1`; the `j`-th of them (`j` from 0) uses

    u_j = ul + j*du_row        v_j = vl + j*dv_row

(each wrapped to 32 bits; the same as adding `du_row` and `dv_row` `j` times), and writes the picture byte at the offset `T(u_j, v_j)`. Write `U` and `V` for `u` and `v` taken as unsigned 32-bit numbers and `div` for the whole-number quotient:

| `W` | offset `T(u, v)` |
| --- | --- |
| 128, 64, 32 or 16 | `(W * ((V div 65536) mod (65536 div W)) + (U div 65536)) mod 65536`: the row index `V div 65536` is taken modulo 512, 1024, 2048 or 4096 for `W` of 128, 64, 32 or 16, and the column `U div 65536` is not reduced (it can pass `W` and run into the next rows) |
| 8 | `u` shifted right by 16, plus `v` shifted right by 13 with the low 3 bits of that cleared, both shifts keeping the sign |
| any other | `u` shifted right by 16, plus `v` shifted right by 16 and multiplied by `W`, both shifts keeping the sign |

So for `W` of 128, 64, 32 or 16 the row index `v >> 16` is taken modulo 512, 1024, 2048 or 4096 (its high bits fall off), and the
column `u >> 16` is added to `W` times the row index without wrapping into the row: a column past `W - 1` reads the next
row. The byte is written to the target as it is: **the picture's `transparent` index is not honoured** (Q2.5). An offset that
lies outside the picture's `W*H` bytes is not defined (no stored quad reads outside; "Unreached").

##### `cursor`

`cursor <picture> <x> <y>` closes every frame (`kit:docs/display-log.md`). It names the cursor's picture and the mouse position. The
picture is a GAF entry, `<file>:<entry>`, with no frame number (for a cursor picture that is not a GAF picture, any of the
picture forms above). The host draws, after the frame is complete and in the picture shown to the player only, one frame
of that entry as a `sprite` would, with its origin at `x y`, and leaves the frame dump (and every stored frame) without it. The `cursor` line is the presentation's output and is not derived from `host_cursor_get`, which is how the game reads the pointer (section Input).
Which frame of the entry the host draws is the host's decision: the list does not say. The entry's frames are in the file's order, and the duration of each is in the entry's frame table
(`kit:docs/files-gate.md`). `cursor - - -` is no cursor. Nothing about this line is judged by a stored frame.

### 4.5 Text and fonts

This part covers the `text` item (`kit:docs/display-log.md`, "Kinds"), the font files it reads, and the text that
the game draws from pictures (GAF fonts), which the list shows as `sprite` items.

#### The `text` item

A `text` line is `text <target> <x0> <y0> <x1> <y1> <font> <fore> <back> <key> <x> <y> <text>`. `font` is a font's name
(below), `fore`, `back` and `key` are palette indices, `x y` is the pen position, `text` is a name
(`kit:docs/display-log.md`, "Names") whose bytes, with every `%XX` decoded, are the string. The string ends at the first
byte 0 or the first byte 10 (a line feed); nothing after it is measured or drawn. An empty name `-` is the empty string.
Every string of the stored lists is on the target `screen`; the rules hold on every target.

##### Fonts: which file

- A font name is the file's name without directory and extension, in lower case (`comix`, `console`).
  The file is `fonts\<name>.fnt` in the game's files, found as `kit:docs/files-gate.md` finds a file (case-insensitive,
  the backslash as the separator, the disk before the archives, an earlier archive of the mount sequence before a later
  one). `console` is in `rev31.gp3` (2700 bytes) and in `totala1.hpi` (2704 bytes, a different file): the earlier archive
  wins, so the stored frames use the 2700-byte file. `comix` is only in `totala1.hpi` (1640 bytes).
- The names in the stored lists are `console` (the font that `gamedata/sidedata.tdf` gives both sides with `font=console;`
  in each side's record, 74596 items), `comix` (the game's own small font, 834 items, the debug overlay's text) and
  `smlfont` (8320 items, all in `view-overlays`; `H` 11, `rise` 1, first character 0, glyphs for 32 to 254; 2713 bytes in
  `rev31.gp3` and 2704 in `totala1.hpi`, and the earlier archive wins, as for `console`). The data names a side's font in the field `font` of the side's record, as a name
  without extension. Another name is the same lookup.
- Unreached: when the game is run with a preferred language `L` set, the file `fonts-L/<name>.fnt` is tried first, and
  `fonts/<name>.fnt` only when it does not exist. No retail archive holds a `fonts-*` directory and no stored scenario
  sets a language.

##### The font file

All numbers are unsigned unless said; 16-bit numbers are little-endian. A file shorter than its tables is not defined.

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 1 | `height` H: the rows of every glyph (the 25 retail fonts have 9 to 17) |
| 1 | 1 | not read (0 in every retail font) |
| 2 | 1 | `rise`, signed: how many rows above the pen's row the glyph cells are drawn (1, 2 or 3 in the retail fonts) |
| 3 | 1 | `first` F: the first character code that has a table entry (0 in every retail font) |
| 4 | 2 x (256 - F) | the table: entry `c - F` is the offset from the start of the file of the glyph of the character code `c`, or 0 for no glyph |

A glyph at offset `o` is a byte `W` (its width in pixels, 1 to 255; a glyph of width 0 is not defined) followed by `ceil(W x H / 8)` bytes of bits, and
nothing else: the next glyph, or the end of the file, follows at `o + 1 + ceil(W x H / 8)`. The bits are taken from the
first byte to the last, the most significant bit of each byte first, in one stream for the whole glyph with no padding at
the end of a row: bit number `n` (from 0) is the pixel of row `n div W` and column `n mod W`. A 1 is a `fore` pixel,
a 0 is a `back` pixel. (In the retail fonts the table ends at byte `4 + 2 x (256 - F)` and a glyph starts there that no entry names; the
glyphs are stored in the order of their offsets without gaps. 2543 glyphs of the 25 fonts follow the sizes above exactly.)

A character code `c` has a glyph when `c >= F` and its table entry is not 0. A code without a glyph is skipped:
no width, no pixels. Codes above 127 are ordinary codes (`console` has a glyph for every code 32 to 254 but 160; `comix`
for 32 to 125 only; neither for the codes below 32).

##### Width, box and area

The **width** of a string is the sum of `W` of the glyphs of its characters up to the end of the string, a character
without a glyph adding 0. The string's **box** is `x y` to `x + width, y + H` (right and bottom not included). The area
of the item is the box, cut to the target's clip rectangle; a string whose box is not inside the clip rectangle is not
drawn and is not an item. The box is inside when all of these hold, with the clip rectangle `cl ct cr cb` whose `cr` and `cb`
are the last included column and row (a 640x480 target has `0 0 639 479`): `x >= cl`, `x <= cr`, `x + width >= cl`,
`x + width <= cr`, `y >= ct`, `y <= cb`, `y + H >= ct`, `y + H <= cb`. A box inside the clip rectangle is not cut, so
the area of every item is its box. (On the 640x480 screen a box whose right edge is at column 640 or whose bottom edge is at row 480 is therefore not
drawn; in the stored lists the largest right edge is column 633 and the largest bottom edge is row 479, both not included, so the last column drawn is 632 and the last row 478. The right edge may equal `cr`: `x + width = 639` passes and `x + width = 640` does not; the bottom edge may equal `cb`: `y + H = 479` passes and `y + H = 480` does not. The stored item with the largest bottom edge has `y = 468` and `H = 11`, so `y + H = 479`.) A string of width 0 has an empty area, draws
nothing and is not an item, with one exception (Q3.3): a string that was cut to a width and whose first character alone does not fit is an item whose text is empty (`-`) and whose area is the box of that first character.

The string the game draws is the string the item names: where the game cut a string to fit a width, the item has the
cut string and its box is the cut string's box, so a rasteriser does no cutting. The exception is the one of Q3.3, the only item whose area is not the box of its text.

##### The pixels

The pen starts at `x`. For each character of the string, in order, that has a glyph of width `W`: the glyph's `W x H` cell
has its top left pixel at column `pen`, row `y - rise`; each of its pixels is written as the colour `fore` (bit 1) or `back`
(bit 0), except that a pixel whose colour equals `key` is left as it is (not written); then the pen moves right by `W`.
Cells do not overlap. The pixel's colour is compared and written as a byte (the low 8 bits of the field). No pixel is
clipped one by one: the whole cell is written when the box passed the test above, rows included that lie outside the
box. The one exception is the target's own edge: a cell row whose row on the target is above row 0 (negative, which happens
only when `y < rise`) is not written, and every other row of the cell is written, including rows above the clip rectangle's top
`ct` when `ct > 0` and `y - rise >= 0`. The columns of a cell lie from `x` to `x + width - 1`, inside the box.

So `back` fills the whole cell around the glyph's strokes, and the strokes are `fore`. A text with a transparent
background is a text whose `back` equals its `key` (every stored item: `back` and `key` are both 254, so only
the `fore` pixels are written, `fore` being 255, 233, 211 or 83). There is no other outline in the item: a string with an
outline is drawn as several items (below).

##### Centred and outlined strings

A centred string is an item whose `x` is `(target width - string width) >> 1` (arithmetic shift), the string's width being
its width above; the log shows only `x`. An outlined string is five consecutive `text` items of one string at the pens
`(X-1, Y)`, `(X+1, Y)`, `(X, Y-1)`, `(X, Y+1)`, `(X, Y)` in that order, the first four in the outline colour as
`fore` and the last in the text colour as `fore`, all five with `back` equal to `key`. Nothing else joins them; the rules
above draw each. (Unreached: no stored list holds such a run.)

#### Text drawn from pictures (GAF fonts)

The game's dialogs and menus (the `Haettenschweiler (120)` font of `anims/hattfont11.gaf` and `anims/hattfont12.gaf`) draw
a string as one `sprite` item for each character, not as a `text` item. 204379 such items are in the stored lists (194392 and 9738
`sprite` items of `hattfont12` and `hattfont11`, and 249 `sprite_lit` items of `hattfont12`); they follow the sprite rules of the sprite
part. This section is what the list shows of the layout, for a host that has to judge or reproduce the glyph positions.

- The entry of the file is its only entry (named `Haettenschweiler (120)`), with 256 frames. The frame of a character is the frame
  whose index is the character's code (the byte, 0 to 255). The picture is named
  `<file>:<entry>:<code>:<xoffset>,<yoffset>` (`anims/hattfont12.gaf:Haettenschweiler%20(120):83:0,-1`), with the
  offsets the glyph is drawn with.
- The offsets are the frame's own `x` offset of the file, and its `y` offset minus the height of the frame of the character
  `I` (code 73), the same for every frame of the file. 204379 of 204379 picture names have the form `<code>:<xoffset>,<yoffset>` of this rule (the offsets themselves are checked against the files by the gate).
  In `hattfont12.gaf` the frame `I` is 5 wide and 12 high, so every `y` offset is the file's minus 12.
  For `hattfont12.gaf` frame 83 (`S`) the file's `y` offset is 11 and the item says `0,-1`.
- The string's pen starts at the item's `x`; a character's sprite item has the pen as its `x` and the string's `y` as its `y`, so the
  picture's top left corner is at `x` minus the name's x offset, `y` minus the name's y offset. The pen then moves right by the frame's width.
- A character below code 32 has no item and no advance. The space (code 32) has no item and advances by the width of the frame
  32 (7 in both files). Every other code draws its frame and advances by its width, whether or not the frame has opaque pixels.
- A string that is given a width limit (a limit of -1 is none) stops at the first character whose frame is wider than the
  width left: nothing more is drawn. A character is drawn only when its frame is no wider than the width left, and the frame's
  width is then taken off the width left; the test applies to the space too, which draws nothing but takes its width off the
  width left like the other characters. A code without a frame is skipped, with no test and no advance. This is not seen in a
  list apart from the missing items.
- With a style other than 0 the items are `sprite_lit` with the style as the row, otherwise `sprite`.
- In the stored lists, in all but 3132 of the 185348 pairs of consecutive items (next to each other in the list, with no other item between them) of one file, one `y` and one kind, the second one's
  `x` minus the first's is the first's frame width plus a whole number (20633 of the pairs: 1 or more) of space widths. The other
  3132, in `ui-held-timers` (2696), `view-speed` (232), `ui-score-panel` (164) and `view-overlays` (40), have gaps of 40, 41, 50, 92 or 94 pixels: two strings one after the other on one row.
- Unreached: the frame of a code the file lacks (every code has a frame), and the limit rule.

### 4.6 Terrain

`terrain <map> <sx> <sy>` fills its whole area with the map's ground tiles. It draws nothing else: features (trees, rocks),
units, the sea's surface effects, the fog of war, the debug overlay and the minimap are separate items that come later in the
list (the item before the first of them is the terrain; in a battle frame it is followed by the panel's `sprite` of the top
bar). Under the item's target the pixels of the area are overwritten whatever they held before.

The kit holds no evidence for the map file's layout beyond the retail run of the gate: `kit:docs/files-gate.md` does not read a map, and the rules of this
part (the header words, the grid, the tile set and its offsets) are judged only by the `raster` group on the game directory.

#### The map file

The host reads the map by the item's `map` field: the name with its `%XX` escapes undone (`The%20Pass` is `The Pass`; the
name rules of `kit:docs/display-log.md`, "Names"). The file is the game's path `Maps\<name>.TNT` (the file layer of
`kit:docs/files-gate.md` looks names up without regard to case and holds the archive files, `maps/the pass.tnt` is in
`totala2.hpi` for `The Pass`; the separator of a name is the backslash). The file is a whole file read through the files
interface (`kit:interfaces/files.h`), and not compressed. Its fields are little-endian signed 32-bit integers (a "word") and
unsigned 16-bit integers; every offset below is a byte offset from the start of the file.

Header words (word `i` is at byte `4 * i`); only these are read, the terrain item reading all but words 4 and 9:

| Word | Meaning |
| --- | --- |
| 0 | version: `0x1020` or `0x2000` (anything else is an error: not defined, and in no stored list; the stock `The Pass` is `0x2000`) |
| 1 | `width`: the map's width in cells of 16 world units (map pixels) |
| 2 | `height`: the map's height in cells of 16 world units (map pixels) |
| 3 | `tilemap`: the byte offset of the tile index grid |
| 4 | `attributes`: the byte offset of the attribute table (not read by the tiles of this item; the ground height of the 3D items reads it, section The 3D items) |
| 5 | `tileset`: the byte offset of the tile pixels |
| 6 | `tilecount`: the number of tiles |
| 9 | the sea level of the map, in the low byte (not read by the tiles of this item; section The 3D items) |

These eight positions are the same in both versions (the other words differ by version and belong to the sim's map loading, not to
drawing).

- The **tile index grid** is `gw` columns by `gh` rows of unsigned 16-bit values, row after row, row 0 the top, no padding,
  starting at `tilemap`, where `gw = width / 2` and `gh = height / 2` (integer division, truncating). One value per
  tile of 32 by 32 pixels, so the map is `gw * 32` by `gh * 32` pixels, which is `width * 16` by `height * 16` when both are even.
- The **tile set** is `tilecount` tiles of 1024 bytes each, back to back from `tileset`. A tile is 32 rows of 32 bytes, top row first, no
  padding. A byte is a palette index, used as it is: the host draws it with no mapping and no transparent colour (index 0 is an
  ordinary colour).
- A value of the grid is the number of a tile of the tile set (0 to `tilecount - 1`). The stock map's values are all in range; a value
  outside the range is Unreached (no stored list holds one).

`The Pass`: version `0x2000`, `width` 224, `height` 102, so the grid is 112 by 51 values from byte 64, 2373 tiles from byte 102880,
largest grid value 2372, and no tile has a byte 0.

#### Which pixels

Let the item's area be `x0 y0 x1 y1`, and `vx vy` the top left corner of the view of the map on the target (`vx vy` is `x0 y0` when the area is the whole view, which is the case of every stored list; for a cut area see section 7.8, "Terrain"). For every pixel `x y` of the area (`x0 <= x < x1`, `y0 <= y < y1`):

    mx = sx + x - vx
    my = sy + y - vy
    pixel(x, y) = tile[ grid[my div 32][mx div 32] ][my mod 32][mx mod 32]

with `div` and `mod` the floor division and remainder on non-negative numbers (`sx`, `sy` are never negative in a stored list and
a map position is never outside the map: see Unreached). `tile[t][r][c]` is byte `c` of row `r` of tile `t`, and
`grid[row][column]` the value at that place of the grid. That is the whole rule for an area that is the whole of the camera's view, which is the case of every stored list (for a cut area `vx vy` is the view's top left corner and not `x0 y0`: section 7.8, "Terrain"): the area is the camera's view of the map, its
top left corner at the map pixel `sx sy`, and the tiles lie on a 32-pixel lattice of the map, so a partial tile shows at the top and
at the left when `sx mod 32` or `sy mod 32` is not 0, and at the right and the bottom when the area's size is not a multiple of 32
past that.

The area is the whole of what the item changes. Nothing is drawn outside it, whatever the target's clip rectangle is: the tile
at a border of the view is cut to the area (the area is the view rectangle cut to the clip rectangle at the time of the item). All 640x480 stored lists
show one area, `128 32 640 448` (512 by 416 pixels), and the item is always the whole of the area (never a part of it).

### 4.7 The 3D items: `model`, `cargo`, `projectile`, `debris`, `shard`

These five kinds draw 3D models. Their area is the target's clip rectangle (`kit:docs/display-log.md`, "The area"), and that
rectangle is also their clip: whatever they draw outside it is discarded. Everything they draw is found from the item's
fields, the 3DO files and texture files of the game, the palette's tables, the map's ground heights, the sea level of the
map and the clock of the frames; no `picture` line holds a pixel of them. This section says what they draw, pixel for pixel, at 640x480 with 256
colours.

The kept picture, the depth plane, the shadow picture and the animated texture clock describe how the pixels of a model arise; a host may use any method that gives the same pixels. The names "kept picture" and "depth plane" name a mechanism that a host may replace by another that gives the same pixels. The rules that fix pixels are exact and not optional: the key and cache rules (an item whose `cache` is `k` uses the picture kept for its key field, whatever its own pose is), the build at twice the size and the shrink arithmetic of a doubled picture, the choice of the lit or the plain fills by the letter `l`, the choice of the doubled or the own size by the letter `a`, and the depth test. Apart from what the key and cache rules say, nothing a cache holds may change a pixel (section 3).

#### Words and conventions

- A **colour** or **index** is a palette index, 0 to 255. A **plane** is a rectangle of bytes, row by row, top row first, with
  no padding. A **two-plane picture** has a width, a height, an origin (`xo`, `yo`: the position of its origin from its
  top left corner, as a picture's offsets in `kit:docs/display-log.md`, "Kinds", `sprite`), a **key** (the transparent index; "the key" below is this index, and the `key` field of a `model` item is always called "the item's key field")
  and two planes of `width * height` bytes: the **colour plane** and the **depth plane**. The depth plane holds, for each
  pixel, the height byte (below) of what was last drawn there.
- All integers are signed 32 bit and wrap at 32 bits unless a width is given: a sum, a difference, a product or a shift that overflows keeps its low 32 bits, in every build of a host, and never traps, saturates or is computed in a wider type. The `raster-made` lists reach this (`polygon`, `line`, `circle` and `circle_dashed` items whose coordinates span 30000 pixels or more). `>>` is the arithmetic shift (a negative
  number stays negative). `a / b` is the integer division that truncates toward zero. `whole(v)` is `v >> 16` as a signed
  16-bit number (the top 16 bits of the fixed-point number `v`, the low 16 bits of the shifted result taken as signed).
  `byte(v)` is the low 8 bits of `v`, 0 to 255.
- **The world to picture mapping.** For a vertex `(vx, vy, vz)` (fixed point, 16 bits of fraction, `vy` the height) the
  **picture position** is `px = whole(vx)`, `py = whole(vy)`, `pz = whole(-vz)` and the **picture point** is
  `(px, pz - (py >> 1))`. The screen shows the world from above and in front: east is right, north (greater `vz` before
  the sign change) is up, and height lifts a point by half its height in pixels. The **height byte** of a vertex is
  `py + bias`, with `bias = 50` (125 for a model whose `draw` has `h`).
- **Units.** A vertex word and an offset word of the 3DO file are 16.16 fixed point numbers, as the file holds them and as the pose and the world position of the item hold them: the value `v / 65536` in the units of the world, with `whole(v) = v >> 16` its integer part. The file's words are used as read (the mirror below only negates `x` and `z`), with no other scale, offset or conversion, so a vertex word `65536` is 1 unit, and the offset of the stored piece `rloarm` of `ui-click-select` (265420, -227082, -58327 after the mirror) is about 4.05, -3.47 and -0.89 units. The `mx my mz` of a piece and `wx wy wz` are the same fixed point; `tx ty tz` and `ax ay az` are angles of 65536 to the full turn.
- **Number types.** Every number of this part is a 32-bit integer (the rules above) except in these places, where the type is part of the rule. (1) `rot` ("The pose of a model"): the angle times `k`, the cosine and sine, the products and sums, all in binary64 (double) or wider, with the sine and cosine within one unit in the last place; the round to the nearest integer, ties to even, is the only step that returns to an integer. A host needs binary64 at least; a wider type gives the same result for every turn of every stored list. (2) The face normal ("Lit"): the difference of two vertex words is a 32-bit integer, converted to single precision (binary32, round to nearest even); each product of two of those singles, and the difference of two products, is computed in binary64 and rounded to single precision once; the length is the binary64 square root of the binary64 sum of the three binary64 squares of the single components; each component is divided by that double in binary64 and rounded to single precision. (3) The vertex normal: the sum of the face normals is in single precision, one addition at a time, in the order of the faces, each component on its own; the division by the count is single precision (the count is an integer below 2^24, exact as a single). (4) The shade row: the vertex normal and the light's three singles are widened to binary64, the three products and the two sums are in binary64 in the order written, the product with `5.0` is in binary64, and `trunc` takes it to a 32-bit integer. (5) The build effect: `build * 255` is a single-precision product, truncated. No other number of this part is a float: textures, edges, shade rows of the fills and every pixel rule are integers. Where the rules say "at least double" (the turn), a host needs binary64 or wider; where they say single or double (the normals, the shade row, the build), a host uses exactly that type, in IEEE 754 round to nearest even, with no wider type in the steps named single.
- A model's **pieces** are the `pieces` fields of the item: one field for each piece of the model, and a field is matched to its piece by its name, compared without regard to case. For a model with a script, the fields are in the order that the script's `pieces` list gives, then the pieces the script does not name (in an order the item gives; the stored `armcom` has `torso`, `ruparm`, `luparm` and so on first and `ground`, the root of the model's tree, last). The order is made like this. Start from the order of the 3DO tree (a piece, its children and theirs, then its next sibling). Then, for each name of the `pieces` list of the model's COB script (`kit:docs/files-gate.md`, "COB, GAF and 3DO": the piece name table, in the order of the file) in turn, as the `i`th name counting from 0: find the first position `j` at or after `i` whose piece has that name (compared without regard to case) and, when there is one, swap the pieces at `i` and `j`; when there is none, leave position `i` as it is. So the named pieces come first in the script's order, and the unnamed pieces follow in the order that the swaps leave them, which is not the tree order in general; the host takes that order from the item; a model without a script is in the order of its 3DO tree (a piece, its children and theirs, then its next sibling). Features are drawn as models too; the stored `2x2c`, `corak_dead`, `corsolar_dead` and `cortoast_dead` have no script, and their fields are in tree order. The host takes the order as given. A list with another count of fields, or a field whose name the model lacks, is not defined. The item draws the **last field first** and the first field last (in the stored `armcom`, `ground` is drawn first and `torso` last). Every rule below that walks "the pieces" walks them from the last field to the first; "last first" below means this same order, and the order of the fields is not reversed again.

#### What the host needs besides the item

1. **The 3DO file** `objects3d/<model>.3do` (the `model` field is its name in lower case) read as `kit:docs/files-gate.md`
   ("COB, GAF and 3DO") reads it, with its primitives reordered as that section says. The first piece is the root; a piece
   is found by its name, compared without regard to case. This section adds the three things that reading leaves out:
   - **The mirror.** After the file is read, every vertex of every piece and every piece's `offset` have their `x` and
     `z` negated (`y` unchanged). Everything below uses the mirrored values. The kit holds no evidence for this mirroring beyond the retail run
     of the gate (`kit:docs/files-gate.md` reads the file without it): it is judged only by the `raster` group on the game directory.
   - **The faces of a piece.** A piece's faces are its primitives after the reordering. If the piece's selection primitive
     (after the reordering) is not -1 it is the first primitive and is **not drawn**; the faces drawn are the primitives
     after it. Otherwise every primitive is a face. A face has a vertex count `n`, vertex indices (16 bits each, into the
     piece's vertex list), a colour word, and a texture name or none.
   - **The face kinds.** A face with no texture name is **flat**: it is filled with `byte(colour word)`. A face with a
     name is **textured** (below) when its texture is found, and **flat** with the colour 209 when it is not. (Whether a face
     is flat or textured is decided by its texture name; this holds for every stock file.) A face that is not flat and has `n`
     other than 4 draws nothing.
2. **The textures.** A texture name is looked up, without regard to case, among the entries of the GAF files of
   `textures/` other than `logos.gaf`, and if it is in none, among the entries of `textures/logos.gaf`. The files are taken in the order of the files service's listing of the directory `textures` (`kit:docs/files-gate.md`, "The order of a disk listing": the disk's entries first, sorted by name, then each mounted archive's entries in search order, each archive's in **the order it stores them**, with an entry that the disk or an earlier archive hides left out), and the first file in that order that holds the name gives the entry. In the stock files a name is in one file only, so the order matters only for a name that two files hold: if an archive stores `zord.gaf` before `aord.gaf` and both hold the name, the entry of `zord.gaf` is the one used, though `aord.gaf` sorts first by name (`model-archive-order`, `raster-made`). A GAF file is read as `kit:docs/files-gate.md` reads it. The entry found gives the face's kind:
   - an entry of one frame: a **still texture**, frame 0 of the entry;
   - an entry of exactly 10 frames found in `logos.gaf` (and in no other file): a **player texture**, drawn with the
     frame whose index is the item's `colour` (nothing is drawn if `colour` is 10 or more);
   - any other entry of two or more frames, from any file: an **animated texture**.
   - A texture's width and height are those of the frame, and its pixels the frame's `pixels` read without any key: the
     texture's pixels are copied as they are, the key index included. (Every texture frame of the stock files is stored
     uncompressed.)
   - **The clock of an animated texture.** The animated textures of all the faces of all the models start at frame 0,
     with the frame's `duration` as the time left, at tick 0, and advance once for each game tick (the sum of the
     `steps` of the frame lines up to and including the frame being drawn equals its `tick`). One tick: if the time left
     is less than 2 (as an unsigned 16-bit number) the texture goes to the next frame and takes that frame's `duration` as
     its time left; at the last frame it goes back to frame 0 if the entry's `loop` byte is not 0, else it has ended and
     never draws again; otherwise the time left falls by 1. The clock therefore depends on every earlier frame line of the list, the frames of tick 0 included: the clock at a frame is the sum of the `steps` of all the frame lines of the run up to and including it, as the calls of a run draw them (section 2.2); the clock of a frame drawn in isolation is the sum of the `steps` of the frame lines of its list up to and including the frame. In every stored list but `load-camera` that sum equals the frame's tick (the frames of tick 0 and the redraws have `steps` 0). `load-camera` starts from a saved game (two frames of tick 100 with `steps` 0, the first step at tick 101), so its sum is the tick less 100. A host uses the sum, not the tick, for this clock. (The stored frames draw an animated texture live only in `view-fleet`, held out: the piece `light` with the texture `flashing02`, on `armsy` at frame 0 at ticks 120 and 305 and at frame 3 at ticks 210 and 339, and on `armsonar` at frame 0 at tick 120. The commanders' glow textures are drawn from the kept picture, frame 0.)
3. **The ground height at the unit's place** (for the shadow), `ground(wx, wz)`: 0 when the frame has no `terrain` item (every `raster-made` list is such a frame, and under each of its models the ground has height 0); otherwise the map the `terrain` items name
   (`maps/<name>.tnt`, the file of section Terrain; its header words 1 and 2 are the map's width and
   height `W` and `H` in cells of 16 world units, and the attribute table, at the byte offset that header word 4 gives, holds
   `W * H` records, one for each cell, row by row, of 4 bytes (version 0x2000) or 8 bytes (version 0x1020), whose first byte
   is the cell's height `h(cx, cz)`, 0 to 255). With `x = whole(wx)`, `z = whole(wz)`, `cx = x >> 4`, `cz = z >> 4`, `fx = x & 15`,
   `fz = z & 15`: it is -1 when `cx < 0`, `cx + 1 >= W`, `cz < 0` or `cz + 1 >= H`; otherwise, with `a = h(cx, cz)`,
   `b = h(cx+1, cz)`, `e = h(cx, cz+1)`, `f = h(cx+1, cz+1)`, `r = a + (b - a) * fx / 16` and the result is
   `r + (((e + (f - e) * fx / 16) - r) * fz) / 16` (each division truncating toward zero).
4. **The sea level** (`seaLevel`), a number 0 to 255: the low byte of header word 9 (byte offset 36) of the map file the `terrain`
   items name (`The Pass` 0, `Lava Run` 21, `Gasplant Plain` 75, `Hundred Isles` 80, `Slated Fate` 45, `Mounds of Mars` 75; read from the retail
   map files, which the kit does not hold and the `raster` group gives the program). A frame with no `terrain` item (every
   `raster-made` list) has the sea level 0. A sea level changed in play (by the console command `sealevel`)
   is not in the list; no scenario with a stored list uses the command.
5. **Tables of the palette**: the blend table `palettes/PALETTE.ALP` (65536 bytes, `blend[(s << 8) + d]` is the colour
   that source colour `s` makes of destination colour `d`) and the shade table `shade` of section Palette and tables (32
   rows of 256, `shade[(r << 8) + c]` is the colour `c` shaded to row `r`, row 0 the darkest), and the **tint table**
   `tint[0..255]`, which has no file and is made from the 256 colours of `palettes/PALETTE.PAL` as section Palette and
   tables gives it (`tint[i]` is the nearest colour of `(red div 2, green div 2, b)` of colour `i`, with `b = 255` when
   `(blue div 2) + 60 > 255` and `(blue div 2) + 50` otherwise).
6. **The light**: the `light` field's three single-precision numbers `(lx, ly, lz)`.

#### The pose of a model

The item's pieces carry `flags`, `tx ty tz` and `mx my mz` (`kit:docs/display-log.md`, `model`), and the item has the turn
`ax ay az`. The pose of a piece is the position of each of its vertices in the model's frame after its own turn and move,
its parent's, and so on to the root:

- **The rotation** `rot(v, a0, a1, a2)` of a vertex `v = (x, y, z)` by three angles, each a signed 16-bit number (the low 16 bits of the field's integer, as signed) of units
  of 1/65536 of a turn. The turn about one plane by angle `a` takes a pair `(u, w)` to
  `(round(u cos t - w sin t), round(u sin t + w cos t))`, with `t = a * k` (the angle `a` taken as signed, `k` the 64-bit IEEE double nearest to `9.587379924285e-05`: bits `0x3F1921FB54442C5A`, exactly `0.00009587379924284999813989538441916238298290409147739410400390625`, which is `0x1.921fb54442c5ap-14` and prints as `9.5873799242849998e-05` to 17 significant digits; it is not `2 * pi / 65536`, which is `9.587379924285257e-05`; the product `a * k` is taken in double or extended precision) and `round` the nearest integer, ties to the even one; an angle of 0 leaves the pair
  as it is. `cos t` and `sin t` are evaluated to within 1 unit in the last place of the double nearest to the true value (at least double precision), and the products and sums to at least double precision too. In the stored lists a difference of one unit in the last place in `cos t` or in `sin t` (up, down, or both), or of one unit in `t`, changes the rounded result of none of the turns of their vertices, and double and wider precision round all of them alike (the exact value `u cos t - w sin t` or `u sin t + w cos t` is at least 1.6e-8 from a tie in every one). Test vectors (`t` is the double `a * k`; the digits are 17 significant digits of the double):

  | `a` | `t` | `cos t` | `sin t` |
  | --- | --- | --- | --- |
  | 16384 | `1.5707963267948544` (`0x1.921fb54442c5ap+0`) | `4.2249707275713316e-14` | `1` |
  | 32760 | `3.1408256631957658` (`0x1.92069348ee817p+1`) | `-0.99999970586288212` | `0.00076699031882728451` |
  | -32610 | `-3.1264445933093383` (`-0x1.902f562082833p+1`) | `-0.99988527032875318` | `-0.015147480965365182` |

`rot` is the three turns in this order: the pair `(x, y)`
  by `a0`, giving `(x1, y1)`; then the pair `(y1, z)` by `a2`, giving `(y2, z2)`; then the pair `(x1, z2)` by `a1`,
  giving `(x3, z3)`. The result is `(x3, y2, z3)`.
- Each piece starts with its vertices as the file gives them (mirrored). The **step** of a piece `P` replaces every
  vertex `v` of `P` and of every piece below `P` in the tree (its children, their children, and so on, and all their
  siblings) by `rot(v, a0, a1, a2) + (dx, dy, dz)`, where `(dx, dy, dz) = (mx, my, mz)` of `P`'s field plus `P`'s
  (mirrored) offset (the offset the 3DO file gives `P`: from its parent, and for the root piece from the model's origin: the root's step adds its own offset like any other), and `(a0, a1, a2) = (tz, ty, tx)` of `P`'s field; for the root piece
  `(a0, a1, a2) = (tz + ax, ty + ay, tx + az)` (each sum a signed 16-bit number). Steps are applied **deepest first**: all
  the steps of the pieces below `P` come before `P`'s step, and a piece's step never touches its siblings or its parent.
  So a vertex of a piece at depth `d` is stepped by its own piece, then its parent, then the parent's parent, up to the
  root, each step rotating the vertex as it stands and adding that piece's `(dx, dy, dz)`. The root's siblings, if a
  model has any, are not stepped (no stock model has any).
- The result, the **posed vertices** of every piece, is what every rule below reads. A piece whose `flags` bit 0 is clear
  is **hidden**: it draws and bounds nothing, anywhere below ("visible" below is bit 0). Flag value 2 (bit 1) marks a piece **kept**: it
  is part of the model's kept picture (below) and is not drawn live, unless the item's `build` is not `00000000`, when every
  visible piece is in the kept picture, and in the live drawing too unless `s` is in `draw` (composite, step 4). A visible piece with the flag bit 1 clear (the values 1 and 5) is live; the values 3 and 7 are
  visible and kept; the values 0, 2, 4 and 6 are hidden. The stored lists have the values 0 to 7. Bit 2 marks a piece **lit** (shaded by the light, below).

#### The picture rasterisers

The pictures of models are built by four polygon fills into a two-plane picture `W` wide and `H` high. Each
takes the polygon's vertices in order, each `(x, y, z)` (and `s`, the shade row, for the shaded ones; the texture ones add
the texture), with `x y` integers in the picture and `z` the height byte of the vertex. They are the **flat fill** (a
colour `c`), the **shaded fill** (a colour and a shade row `s` for each vertex), the **textured fill** and the **lit textured
fill** (a texture of width `tw` and height `th`; the corner `i` of the quadrilateral takes the texel `(0,0)`,
`(tw-1,0)`, `(tw-1,th-1)`, `(0,th-1)`, for `i` = 0 to 3).

*The edges.* Let `ymin` and `ymax` be the least and the greatest `y` of the vertices, `imin` the first index whose `y` is
`ymin` and `imax` the first whose `y` is `ymax`, and `xmin`, `xmax` the extreme `x`. Nothing is drawn when
`xmin > W - 1`, `xmax < 0`, `ymax < 0` or `ymin > H - 1`. Then `ymin` is raised to 0 if it is below it, and `ymax`
lowered to `H - 1` if it is above (so the last row, `H - 1`, is never drawn), and nothing is drawn when they are then equal.
The **left side** is the edges from vertex `i` to vertex `i - 1` for `i` from `imin` through decreasing indices (index `n - 1`
after 0) until `imax`; the **right side** is the edges from vertex `i` to vertex `i + 1` for `i` from `imin` through increasing
indices (index 0 after `n - 1`) until `imax`. An edge from vertex `i` to vertex `j` with `y_i >= y_j` gives nothing. An edge
with `y_i < y_j`, `dy = y_j - y_i`, gives for every row `r` with `y_i <= r < y_j` (rows of the picture, 0 to `H - 1`) these
values; the left (right) values of a row are those of the edge of the left (right) side that has the row:
- `x` is `((x_i << 16) + 0xFFFF + (r - y_i) * dx) >> 16` with `dx = ((x_j - x_i) << 16) / dy`;
- `z` is `(z_i << 16) + (r - y_i) * dz` with `dz = ((z_j << 16) - (z_i << 16)) / dy` (the same for `s`; for a texture fill
  the texel coordinates `u` and `v` are `(tu_i << 16) + (r - y_i) * du` with `du = ((tu_j << 16) - (tu_i << 16)) / dy`, and
  likewise `v` from `tv`, with the texels `(tu, tv)` of the corners `i` and `j`).
All of this is 32-bit arithmetic. A side that turns back in `y` gives its values to the rows as "A side that turns back" (section `quad`) says. A shard
seen almost edge on reaches it: in `kit:reference/displaylists/view-bars-builds.txt.xz` line 62514 (tick 260) the sixth face,
`(5,6,7,8)`, of the textured shard (drawn straight on the target by the quad rule of the three items below, whose sides follow
these) rounds to the corners `(325,263) (327,264) (321,263) (320,264)`; `imin` is 0 and `imax` 1,
and the left side passes the corner 3, whose `y` is the greatest, and goes on to the edge from corner 2 to corner 1. That
edge's record is number 1 of the side and is not used, so row 263 has the left and right `x` 325 and draws nothing. Matching
that record to the row it was computed for would draw the pixels 321 to 324 of the row. The stored frame of the tick has 62
at (321,263), as an earlier face of the shard draws it, where this face would draw over it if matched by row.

*The spans.* For each row `r` from `ymin` to `ymax - 1` with left values `lv` and right values `rv`, when `rv.x - lv.x > 0`:
the **width** is `n = rv.x - lv.x`; the step of each quantity is `(rv.q - lv.q) / n`; the starting values are `lv`'s, moved on
by `-lv.x` steps when `lv.x < 0` (and the start `x` becomes 0); and the right end is `min(rv.x, W - 1)` (so the column
`W - 1` is never drawn). Then for each column from the start to the right end exclusive, with the current `z`, `s`, `u`,
`v`, the pixel is written when the **depth test** passes: `byte(z >> 16)` is not less than the depth plane's byte at that
pixel; it writes the depth plane's byte with `byte(z >> 16)` too. The value written to the colour plane is
- flat fill: `c`;
- shaded fill: `shade[((s >> 16) << 8) + c]`;
- textured fill: the texel at index `(u >> 16) + t(v)` of the texture's pixels, where, for a texture whose width `tw` is
  8, 16, 32, 64 or 128, `t(v) = (v >> (16 - log2 tw)) & ~(tw - 1)` (the row `v >> 16`, times `tw`), and for any other
  width `t(v) = (v >> 16) * tw`;
- lit textured fill: `shade[(texel + ((s >> 16) * 256))]` for the texel of the textured fill, `s` the interpolated shade row.
After each column `z`, `s`, `u` and `v` have moved by their steps.

#### The picture of a model (the kept picture)

The **picture of a model** is a two-plane picture made from the model at a pose, with the key 1. It is made for a `model` item
whose `cache` is `n` and, for the first time, for one whose key has no kept picture, and by a `cargo` item behind a model drawn with a
composite, from all its visible pieces ("Drawing a `model` item", step 5).

*Size.* Over the posed vertices of every visible piece, with `px`, `py`, `pz` as above, `qx = px` and `qy = pz - (py >> 1)`
(the picture point), let `x0` and `x1` be the least and greatest `qx`, and `y0` and `y1` the least and greatest `qy`, starting from 0 (so the
origin is always inside). Then `x0 -= 2`, `y0 -= 2`; the picture is `x1 - x0 + 2` wide and `y1 - y0 + 2` high,
with `xo = -x0` and `yo = -y0`. Both planes are made with the colour plane all the key and the depth plane all 0.

*Faces.* Each vertex of a piece is placed at the picture point plus the origin, with the height byte as `z`:
`x = qx + xo`, `y = qy + yo`, `z = py + bias` (`py` here is the posed vertex's own, not changed by the origin). The faces
are drawn in the order of the pieces (the last field first, as in "Words and conventions"); the faces of a piece in the order of its primitives; a face is drawn
by the fill of its kind (below). **Which pieces:** those that are visible and, for the kept picture of a `model` item, kept (flags bit 1
set); when the item's `build` is not `00000000`, every visible piece. (The live pieces of the composite, below, are the
visible pieces that are not kept, or, with `build`, all of them, except that a model with `s` in `draw` and `build` not `00000000` has no live pieces: composite, step 4.)

*Face fills.* A flat face: the flat fill with its colour (the shaded fill with its colour for a lit picture, below). A still
texture or a player texture: the textured fill with that frame. An animated texture: the textured fill with frame 0
(for the kept picture, for the picture a cargo is built into, and for any face drawn into a picture that is kept) or with the frame of the clock (for live
pieces). A face whose texture or frame is missing draws nothing.

*The fills and the size of a kept picture.* A picture is made with two choices, which are independent of each other. Both are read from the letters of the item that makes the picture
(a `cache` `n` item, or an item with `p`; "The `draw` letters"), and a model without `s` in `draw` always takes the first alternative of each.
- **The fills: plain or lit.** The picture is **lit** when the item has `s` and no `l`: a flat face is drawn with the shaded fill and a textured face with the lit textured fill, with the shade rows below. Otherwise it is **plain**: the flat fill and the textured fill, as above, with no normal and no shade row, whatever the flag bit 2 of the pieces says (a flat face is its
  colour as it is, a textured face its texels as they are).
- **The size: own or doubled.** The picture is **doubled** when the item has `s` and no `a`: the picture is built at **twice the size** and shrunk, as "The doubled picture" below says. Otherwise it is built at its
  **own size**: the fills draw straight on the picture, with the vertices of "Faces" above, and nothing is shrunk; the picture's colour plane starts as the key 1, its depth plane (it has one when the item
  has `z` or a `build` other than `00000000`, "A model without `z`") as all 0, and what the fills wrote is the picture. A picture without a depth plane is drawn with no depth test: every pixel a fill covers is
  written (a shaded flat fill still takes its shade row from the table), a textured fill of a texture 128 wide draws each span twice (Q5.6) and a lit textured fill writes each texel as it is (Q5.7).
- **The four ways of a structure.** A structure (`s`) with neither `l` nor `a` is lit and doubled (every stored structure, but the items of the two lists named in section 2.2 in their frames 36 to 58); with `l` it is plain and doubled; with `a` it is lit and
  at its own size; with both it is plain and at its own size, the same pixels as the picture of a model without `s` in the same pose. The live pieces of a structure and the pictures of its cargo are plain and at their own
  size whatever the letters say (Q5.3). The size of the picture (the rule "Size" above), the shadow picture, the composite, the build effect and the water read the kept picture as it is: their rules are the same in the four ways, and their results follow its pixels (the footprint of the picture,
  which the shadow, the silhouette and the composite follow, differs between a doubled and an own-size picture).
- **The doubled picture.** The big picture is `2 * width` by `2 * height` with its origin `(2 * xo, 2 * yo)`, key 1, colour plane all 1, depth plane all 0.
  Its vertices are `x = 2 * px + 2 * xo`, `y = 2 * pz - (2 * py >> 1) + 2 * yo`, `z = py + bias`. Each face is drawn with the fills of the picture's choice above (plain or lit), and the big picture is then shrunk (the last bullet).
- **The shade rows of a lit picture** (at either size). A piece whose flag bit 2 is
  clear has the shade row 15 at every vertex. A piece whose flag bit 2 (value 4) is set has the rows of its vertices as found below, and its textured faces are drawn with them: the lit textured fill writes `shade[texel + 256 * (s >> 16)]` with `s` the row interpolated across the face, for a texture of any width, 64 and 128 included (`model-noz-lit-rows`, `raster-made`: twelve structures, three turns and four lights). For each face of the piece (of the faces above), a **face normal**:
  with the face's first three vertex indices `i0, i1, i2` of the piece's posed vertices `P`, if no two of them are equal,
  the vector `a = float(P[i0] - P[i1])` and `b = float(P[i2] - P[i1])` (each component a 32-bit subtraction, then
  converted to single precision), their cross product (with each component computed in double precision as the difference
  of two double products of the single-precision components, then rounded to single precision) `c = (a.y*b.z - a.z*b.y,
  a.z*b.x - a.x*b.z, a.x*b.y - a.y*b.x)`, divided by its length (computed in double precision as the square root of the
  sum of the squares of the single-precision components, each component divided by that double, then rounded to single
  precision); otherwise the face's normal is `(0, 1, 0)`. A face whose `n` is less than 3 has a face normal all the same:
  the indices it lacks are the 16-bit words (unsigned) that follow its own index list in the 3DO file, `i_k` for `k` from
  `n` to 2 being the word at byte `d + 2k` of the file, where `d` is the face's offset of its vertex indices
  (`kit:docs/files-gate.md`, "COB, GAF and 3DO"). A word is taken as it stands after "The mirror": a word in a primitive's
  index list, or in the `y` of a vertex, is the file's word; a word in the `x` or `z` of a vertex is the matching half of the
  negated 32-bit value (the low half at the lower byte). For example, a face of 2 vertices of the piece `wake4` of
  `objects3d/cormh.3do` takes the low half of a vertex `x` of 1, so its third index is 65535. Such a face is not defined (a
  host may draw the item as it likes, or not at all, and go on with the next item) when a word it takes lies anywhere else
  (in a piece's or a primitive's record of words, in a name, or past the end of the file). Otherwise, when two of the three
  indices are equal its normal is `(0, 1, 0)` whatever they are; when they are all different and one of them is not below
  the piece's vertex count, the face is not defined. The normal counts toward the vertex normals of the face's own `n` vertices only, and how the face itself
  is drawn is as its kind says. For example, the piece `base` of `objects3d/corsy.3do` (the file of `ccdata.ccx`) has a
  face of the two vertices 10 and 9, whose next word is 16 (the first index of the next primitive in the file), so its
  normal is that of `(10, 9, 16)`; every `corsy` of `view-picture-again` shows it (the frames of ticks 20 and 25, rows 32
  to 35 at `x` 242 to 247 among others), where `(0, 1, 0)` gives other shade rows. The **vertex normal** of a vertex is the sum of the normals of
  all the faces of the piece that list it (a running single-precision sum, face by face in order; a face that lists the
  vertex twice counts twice), divided (in single precision) by the number of those faces (counted the same way); a vertex of no face has the sum 0. The **shade row** of a vertex of a face is
  `byte5(trunc(5.0 * ((nx * lx + ny * ly) + nz * lz)))`, where the vertex normal is `(nx, ny, nz)` and the products and
  sums are in double precision, `trunc` truncates toward zero and `byte5` is the low 5 bits, 0 to 31 (a negative number
  wraps: -1 is 31).
- **The shrink of a doubled picture.** The big picture is shrunk to the picture's size: each pixel `(x, y)` is
  `blend[256*p1 + p2]` where `p1 = blend[256*a + b]`, `p2 = blend[256*c + d]` and `a b` are the big picture's
  pixels `(2x, 2y)`, `(2x+1, 2y)` and `c d` those of `(2x, 2y+1)`, `(2x+1, 2y+1)`, keys included (a pixel of the edge,
  half the key, takes a mixed colour), and, when the picture has a depth plane (it has one when the item has `z` or a `build` other than `00000000`), each pixel of it is the big picture's depth at `(2x, 2y)`.

*What is kept.* The item's key field names the kept picture (two keys are the same when their field texts are equal; the item's `id` is the decimal number that the digits at the start of the text make (its low 16 bits), and 0 when the text does not start with a digit: a feature's `f<spot>` and the keys of the made lists that start with a letter (`b0`, `c0`, `d0a`, `k00`) are 0; no stored or made key is a number above 65535 or has text after its digits, so those two are not judged): the two planes, `xo`, `yo`, and the shadow (below) if one has
been made. A `model` item whose `cache` is `n` makes a new picture from its own pose and drops the shadow, and so does a `cargo` item with `cache` `n` that replaces the key's picture (the key holds no shadow after it, and a later `k` item with `s` makes one from its own pose and the cargo's picture (step 1 of "Drawing a `model` item"), as `model-k-over-cargo`, `raster-made`, has it; the drop is judged by `model-cargo-drops-shadow`, `raster-made`, where a structure's key has a shadow picture before the `cargo` item with `cache` `n` that replaces its picture, and the `k` item with `s` after it draws the shadow made from its own pose, while the list's last key, which has no `cargo` item, keeps the shadow it had and its `k` item draws that. What a `cargo` item with another `cache` leaves of the shadow is not judged; the one stored `cargo` item with `k` is in a list whose frames do not show its pixels). **A key field's picture is replaced only by a `cache` `n` item with that key field, by an item with that key field whose `draw` has `p`, or by a `cargo` item with that key field behind a model drawn as section "Drawing a `model` item" says (its step 5); nothing else ends it (no other item with that key replaces the picture; the shadow of a structure, made by the first item that needs it or made again by an item with `r`, is kept with the picture, below):** no frame, tick, target or end of a list does, and an item of another model or a reused unit number under the key does not, unless its `cache` is `n`, its `draw` has `p`, or it is a `cargo` item as above. In every stored list every `k` item has an earlier `n` item with its key and the same model; in the made lists `model-k-over-cargo` and `model-k-cargo-path` (and in two of the three keys of `model-cargo-drops-shadow`) it is an earlier `cargo` item with its key and the same model, which made the picture. No `k` item stands where its key has no picture or one of another model; the result of such an item, one with `r` or `p` included, is not judged. An item whose `cache`
is `k` uses the picture kept for its key field, whatever its own pose is, and whatever its own letters `l` and `a` are (the picture keeps the fills and the size it was made with) (the pieces that are kept in its fields are not
drawn again). The kept picture is not changed by being drawn. An item whose `cache` is `-` has no kept picture, and its key holds none after it: 3.1c writes `-` only on an item whose `draw` has neither `s` nor `z` (an item with either has a picture, made at it with `n` when the key had none), and a `-` item with `s` or `z` is not defined (no list has one); it has no picture and no shadow, and every visible piece, kept or not, is drawn live on the target as "A model without `z`" describes, in its order. (Every stored model has `z` in its `draw`, which is the path described here, except the 131 `corfav` items of `ui-held-timers`, which are in no stored frame and take the path of "A model without `z`"; a `-` item is reached only by the `raster-made` lists.)

#### The `draw` letters

The `draw` field of a `model` or `cargo` item is a string of letters from `s m t z u n h v r p l a` in this order (`-` when there is none). The letters are separate facts the item gives: each is present or absent on its own, and the host reads each as follows. In particular `m` is not a kind of `s`: `s` says the item is a structure, `m` only says that a unit is moving or that a structure is active, and any combination occurs (a structure with `s` and no `m` is the usual one).

- `s`: a structure. The picture is built lit and doubled (twice the size, shrunk) unless `l` or `a` says otherwise ("The fills and the size of a kept picture"), its shadow is the shadow picture (step 1 of "Drawing a `model` item"), and with `build` not `00000000` it has no live pieces (step 4).
- `m`: moving, or a structure that is active. It changes no pixel of a model with `z`. In a model without `z` and with `build` `00000000` it chooses the picture of an animated texture on the live pieces: with `m` the frame of the clock, without `m` frame 0 ("A model without `z`").
- `t`: drawn as the viewing player's own. It changes only the water step (step 6): with `t` the pixels at or below the water level become `tint[pixel]`, without it they become the key.
- `z`: the picture of the model has a depth plane (a model with a nonzero `build` has one whether or not `z` is present). This is the path described in the rest of this section, and every stored model has it except the 131 `corfav` items of `ui-held-timers`. A model without `z` and with `build` `00000000` takes the path of "A model without `z`", and an item whose `cache` is `-` with neither `s` nor `z` has no picture at all, whatever its `build` (the last bullet there). For a `k` item the path follows the picture the key holds before the item: the depth-plane path when the item that made it had `z` or a `build` other than `00000000`, the other path otherwise; an item with `p` takes the path of the picture it replaces and draws the new picture on it; a picture a `cargo` item made has a depth plane, so a `k` item that draws it takes the depth-plane path, whatever its own letters are (`model-k-over-cargo`, `raster-made`, has a `k` item with `z`, with `-`, with `sz` and with `s` over a picture a `cargo` item made, and `model-k-cargo-path`, `raster-made`, the same letters in pairs with a live piece placed inside the picture by its offsets, or with the item below the sea level (a `Wy` below 0: the sea level of a `raster-made` list is 0); the frame of every one of these items is the depth-plane path's). The path follows the picture even when the item's own letters give the other path: a `k` item with `s` over a picture made by an item with `sz`, `sz` over `s`, `-` over `z` and `z` over `-` (the four directions). `model-k-path-live`, `raster-made`, has the four directions with a live piece placed by its offsets inside the kept picture or behind it: the depth-plane path hides the part of the piece that the picture covers, and the other path draws the whole piece over it. `model-k-path-sea`, `raster-made`, has them below the sea level (a `Wy` of -6, and of -10 in the four directions with `t`, drawn as the viewing player's own): the depth-plane path cuts the picture's low pixels (or tints them, with `t`), and the other path draws the picture whole. In both lists the frames of the two paths differ in each of the four directions. `model-k-other-path`, `raster-made`, has the same four directions at the sea level 0, with a live piece at its own place in its items of two pieces and kept pieces only in its items of one piece: the frames of the two paths differ by 2 pixels in each of its four `k` items that draw a model of two pieces (`kit:docs/core-gate.md` says against what plane for the two over a picture with no depth plane), and are the same in its four `k` items that draw a model of one piece and in `model-k-over-cargo`; the directions of a model of two pieces are judged by the two lists above, and the case of a picture a `cargo` item made by `model-k-cargo-path`. A `p` item whose new picture would have a depth plane and the old one not, or the other way round, is not defined, and no list has one.
- `u`: the shadow picture of a structure is drawn even when `Wy` is below `seaLevel` (step 1).
- `n`: no shadow at all (step 1). 3.1c sets it on a `model` item exactly when it draws the item with no shadow for one of these reasons (`kit:docs/display-log.md`, `draw`): the model's type has no shadow; the shadow detail setting is off; or the setting for the shadows of units is off and the item draws its shadow by that setting, which it does when it has neither `s` nor `h`, or when it has `h` and its picture has no depth plane (an item with `h` whose picture has a depth plane draws its shadow whatever that setting is, and has no `n` for it). The picture has a depth plane when it was made with `z` or with a `build` other than `00000000`: the picture this item makes when its `cache` is `n`, else the one the key's last item that made the picture made, an item whose `cache` is `n` or that has `p`, or a `cargo` item (the picture a `cargo` item makes has a depth plane) (an item with `p` reads the picture it had before it made it again; the items after it read the new one). The options menu's shadow switch sets both settings at once. A host needs none of these conditions: it draws no shadow for an item with `n`, and for an item without `n` the shadow that step 1 states. On a `cargo` item `n` (set when its type has no shadow) changes no pixel, since a cargo has no shadow of its own.
- `h` (on a model with `z`): the shadow is the silhouette with every pixel of depth byte 125 or less made the key (a cut by the depth byte, not by the sea level), for a structure in place of its shadow picture, and a unit's or a feature's shadow likewise in place of its silhouette cut by the sea; the bias is 125 instead of 50 ("Words and conventions"), and the water step also makes every pixel with a depth byte of 125 or less the key (steps 1 and 6).
- `v`: a unit's or a feature's silhouette shadow is not drawn (step 1); a structure's shadow is not affected, except that a structure whose `draw` has `h` on a model without `z` and with `build` `00000000` has as its shadow the silhouette, and `v` stops it: `sh` draws the silhouette, `shv` draws no shadow, and `sv` (no `h`) still draws the shadow picture (`model-noz-structure-hv`, `raster-made`).
- `r`: the shadow picture of the item's key is made again from this item (step 1 of "Drawing a `model` item"). The letter is only on a `model` item (never `cargo`) with `cache` `k` and `s`, and without `n` and `h`, whose shadow picture step 1 draws (it has `u`, or `Wy` is at least the sea level; `kit:docs/display-log.md`, `draw`). `p` may follow it.
- `p`: the kept picture of the item's key is made again from this item, after its new shadow picture (step 1 of "Drawing a `model` item"). The letter is only on an item with `r`, right after it.
- `l`: the shading option is off. The letter is only on an item with `s`, and on every item with `s` of a frame drawn while the option is off, not only on the items that make a picture. It states the option at the item's frame, and it
  acts when a picture is made: a `cache` `n` item, or an item with `p`, makes its picture **plain** (no light, no shade row), and an item that makes none (a `k` item) draws the picture its key holds, which keeps the state it was made under, so a host
  keeps the picture it made and does not make it again because the letters changed. An item with `s` and without `l` makes its picture lit. A `k` item can carry letters of the other state than its picture's, so a host reads only the letters of the item
  that makes a picture.
- `a`: the anti-alias option is off. The letter follows `l` and is on the items with `s` in the same way: a picture an item with `a` makes is built at its **own size**, with no doubling and no shrink; one made by an item without `a` is doubled. The
  letters are independent: `l` and `a` may both be there, and `a` is there without `l` and the other way round (`view-anti-alias-off` has `a` alone, `view-shading-off` `l` alone). An item without `s` has neither letter and its picture is the same whatever
  either option is.

*A model without `z` and with `build` `00000000`* (the picture has no depth plane: a unit's picture is drawn with no depth test, and a textured fill of a 128-wide texture into it draws each span twice, the second time with the width taken as 64, Q5.6; a structure's doubled picture is drawn on the big picture, which has a depth plane, so its fills are those of a model with `z`; a structure with `a` and no `z` draws its fills on the picture itself, which has none, so they are drawn as a unit's picture is (no depth test, a shaded flat fill still taking its shade row) and Q5.6 and Q5.7 are reached (`model-letters-a`, `model-again-p-noz-1` to `-3` and `model-again-r-noz-1`, `raster-made`, among others); the rest is reached by the `raster-made` lists and, for a unit's picture drawn without a depth test, by the 131 `corfav` items of `ui-held-timers`, which no stored frame holds). It is drawn like a model with `z`, with these differences:
- The kept picture is built with the same size and faces, lit for a structure without `l` and plain otherwise (and doubled for a structure without `a`, at its own size otherwise), and the shadow rules of step 1 are the same, except that a structure with `h` has as its shadow the silhouette of the kept picture, drawn as a unit's is, with no cut by the sea level or by `h` (there is no depth byte to cut by), and `v` in its `draw` stops that shadow, as it does a unit's; the silhouette of a unit or a feature is not cut below the sea level.
- There is no composite, build effect or water step: the kept picture is drawn at `(ox, oy)` as a `sprite` item draws a picture of that origin (a `sprite_blend` when `cloak` is 1), and then every visible live piece of the model (visible and not kept, flags bit 1 clear) and every visible piece of each cargo (kept or not) is drawn straight on the target, clipped to the area, with the faces rule of `debris`: each vertex `(vx, vy, vz)` of a unit at the world position `(wx, wy, wz)` is placed at `(128 + whole(vx + wx - (sx << 16)), 32 + whole(wz - vz - (sy << 16)) - (whole(vy + wy) >> 1))` for the scroll `(sx, sy)` of the frame's `terrain` item (`(0, 0)` when the frame has none). The pieces are drawn last field first, the faces of a piece in the order of its primitives; a flat face is the polygon rule with colour `byte(colour word)`, a textured face the quad rule of `debris`, with the face's texture frame as the whole picture. An animated texture is at frame 0 when `m` is not in `draw` and at the frame of the clock when it is; a still or a player texture is as in a model with `z`.
- An item whose `cache` is `-` and whose `draw` has neither `s` nor `z` has no picture ("What is kept"). Of this description of a model without `z` only the drawing of live pieces applies to it, and only to its own: every visible piece of the item, kept or not, is drawn on the target as above, whatever its `build` is (there is no picture for a build effect to change), and the `cargo` items that follow it draw nothing.

#### Drawing a `model` item

Let `ox, oy` be the item's `x y`, `wx wy wz` its world position, and `Wy = whole(wy)`. In this order:

1. **The shadow**, unless `draw` has `n` (in the stored frames of `view-fleet` and the stored frame of tick 28 of `view-shadows-off` (its frame of tick 20 has none), both held out: the kit has none of their frames, and the gate judges them; in the stored frames of `view-picture-again`; and in frames no stored frame holds of `view-shadow-again`, `view-picture-again` and `view-shadows-off`). An item with `n` neither draws nor makes a shadow picture: a `k` item with `n` leaves its key's shadow picture as it is, and an item whose `cache` is `n` drops it whether or not it has `n` ("What is kept"). The shadow's origin is `X = ox + 5` and `Y = oy + (Wy >> 1) - (G >> 1)` with
   `G = ground(wx, wz)` (when `ground` is -1 (its rule above), `G = -1` and `G >> 1 = -1` with an arithmetic shift, so `Y = oy + (Wy >> 1) + 1`; no case is special). 3.1c draws a shadow only when its shadow options let it, and an item it draws
   without a shadow for that reason has `n` ("The `draw` letters"), so a host reads the shadow options from `n` alone. The options of the pictures of structures are the letters `l` and `a` of the item that makes the picture
   ("The `draw` letters"). They change how the kept picture is made ("The picture of a model") and nothing in the steps below: the shadow picture, the silhouette, the composite, the live pieces, the cargo, the build effect and the water
   read the kept picture and the item's other fields as they are.
   - If `draw` has `h` (on a model with `z`; this rule comes before the structure rule): the **silhouette** of the kept picture (a copy
     of both planes with every pixel that is not the key set to colour 0), with every pixel whose depth byte is 125 or less made
     the key, is drawn at `(X, Y)` as a `sprite_blend` item draws it.
   - Otherwise, if the model is a structure (`s` in `draw`): when `draw` has `u` or `Wy >= seaLevel`, the **shadow picture** is drawn
     at `(X, Y)` as a `sprite_blend` item draws a picture, clipped to the item's area (`blend[256*c + d]` for each pixel
     `c` that is not the key over the target's pixel `d`). The shadow picture belongs to the kept picture: it is made
     the first time a structure item with that kept picture needs it, from that item's own pose, and kept with it. An item
     with `r` in `draw` makes it again, from its own pose, whether or not the key already has one: the new one replaces
     it, is drawn for this item and is kept for the later items of the key. The new shadow picture is cut out by
     the kept picture the key holds before this item, as below. An item without `r` keeps the shadow picture the key has, and
     makes one only when it has none. An item with `r` and without `p` leaves the kept picture as it is. An item with `p`
     (always after `r`), once its new shadow picture is made and cut, makes the key's **kept picture** again from its own
     pose, exactly as an item whose `cache` is `n` makes it ("The picture of a model": its size, fills, faces, pieces and
     `build`), and keeps the new picture and the new shadow picture for the later items of the key: unlike a `cache` `n`
     item, it does not drop the shadow. The shadow drawn at `(X, Y)` is the new shadow picture, and the rest of the item (steps 2 to 7, or the
     drawing of "A model without `z`") uses the new kept picture. The shadow picture is a
     picture with the key 1 and the colour plane all the key, of the size and origin `(w_s, h_s, xo_s, yo_s)` of the
     **shadow measure** (the *size* rule above with the picture point replaced by `(px + (py >> 2), pz - (py >> 2))` and
     every visible piece). Each face of every piece that is visible and kept (flags bits 0 and 1) is drawn with the flat
     fill, colour 0, vertices `(px + (py >> 2) + xo_s, pz - (py >> 2) + yo_s, py + 25)`, into a picture with a depth plane
     (all 0). Then the kept picture cuts the shadow out: with `dx = 5 + xo_k - xo_s` and `dy = yo_s - yo_k` (the origins
     of the kept picture and of the shadow), the cut starts at source row `sr` and destination row `dr`, with `sr = -dy` and `dr = 0` when `dy < 0`, and `sr = 0` and
     `dr = dy` when `dy >= 0`; and at source column `sc` and destination column `dc`, with `sc = dx` and `dc = 0` when
     `dx > 0`, and `sc = 0` and `dc = -dx` when `dx <= 0`; the run length is `n = min(width_k - sc, w_s)`; for each source row `r` from `sr` to the last row of the
     kept picture while the destination row (`dr` for `r = sr`, then one more for each next row) is below `h_s` (less than `h_s`), and for `i` from 0 to `n - 1`: when the kept picture's colour
     plane at (`sc + i`, `r`) is not its key, the shadow picture's colour plane at the **linear** index
     `destination row * w_s + dc + i` becomes the key (a run that passes the right end continues in the
     next row; an index outside the plane is skipped).
   - Otherwise (a unit or a feature): when `draw` has no `v` (with `v` nothing is drawn), the
     silhouette of the kept picture is drawn at `(X, Y)` as a `sprite_blend` item draws it, after removing, when
     `d = seaLevel - Wy` is above 0, every pixel whose depth byte is `byte(d + bias)` or less (the pixel becomes the key).
2. **The composite.** A new two-plane picture with the key 1 whose rectangle is the union of the kept picture's rectangle
   and, for the model, then each of its **cargo** items below, the rectangle `[x0, x1) x [y0, y1)` of the
   model's bounds: the bounds of a model are over the posed vertices of its visible pieces with the picture position
   `(px, pz - (py >> 1))` as above, starting from 0, then `-2` and `+2` on each side (min `-2`, max `+2`); a cargo's
   bounds are moved by `(whole(dx), whole(dz) - (whole(dy) >> 1))` where `(dx, dy, dz)` is the cargo's `wx wy wz` minus
   the model's. The composite's origin is the new rectangle's top left corner negated. The kept picture is copied into it
   at its place: both planes as they are when the composite is the kept picture's size; otherwise the colour plane is
   drawn on the composite filled with the key (the pixels that are not the key) and the depth plane **the same way, with
   the key still 1**: a depth byte equal to 1 is not copied and stays 0 (Q5.1).
3. **The build effect** on the composite, if `build` is not `00000000` (below).
4. **The live pieces**: when `s` is not in `draw` or `build` is `00000000`, the plain fills (the flat fill and textured fill)
   at the picture's own size, whatever the letters `l` and `a` are, of the pieces that are visible and not kept (all visible pieces when `build` is not 0), into the
   composite, with the depth test against what the composite holds.
5. **The cargo**: for each `cargo` item that follows this model item in the list (before the next `model` item), in order:
   build its own picture (size and faces as a plain picture at its own size, from all visible
   pieces of the cargo item, kept or not), apply the build effect to it with the
   cargo's own `build`, key field and pose, keep it (below) and copy it into the composite:
   with `(ddx, ddy, ddz) = (whole(dx), whole(dy), whole(dz))` and, writing `(xo_c, yo_c)` for the origin of the composite and
   `(xo_cargo, yo_cargo)` for the origin of the cargo picture (each the picture's `x` and `y` offset: the number of columns and rows
   from the picture's top left pixel to its point of reference), the
   cargo picture's pixel `(i, j)` that is not the key goes to the composite pixel `(i + ex, j + ey)` with
   `ex = xo_c - xo_cargo + ddx`, `ey = yo_c - yo_cargo + (ddz - (ddy >> 1))`, when the composite's depth byte there is not
   above `(cargo depth byte) + ddy` (that sum, not wrapped, so a negative sum never passes), and then the composite's
   depth byte there is that sum's low 8 bits. If `ex < 0` or `ey < 0` the cargo draws nothing (Q5.2). The cargo's
   player textures take the cargo item's own `colour` field.
   The cargo's picture, both planes and its origin as the build effect leaves them, becomes the kept picture of the cargo
   item's key field, in place of any the key had, whether or not it was drawn into the composite (Q5.2). A later `k` item
   of that key draws it (`model-k-over-cargo` and `model-k-cargo-path`, `raster-made`). A model drawn without a composite ("A model without `z`") keeps nothing of its
   cargo. (3.1c never carries a structure, so no `cargo` item has `s` in its `draw`; how one would be drawn is not
   specified. The model item that a `cargo` item follows may be a structure: the rule of this step is the same whether or not it has `s`, and `model-k-cargo-path` and `model-cargo-drops-shadow` have `cargo` items after a model item with `z` and after one with `sz`.)
6. **The water**: when `d = seaLevel - Wy` is above 0: with `level = byte(d + bias)`, every composite pixel whose depth byte
   is not above `level` is made the key if `draw` has no `t`, and, if it has `t`, every such pixel that is not the key
   becomes `tint[pixel]` (reached by `view-fleet`, whose sea level is 80; every stored model below its sea level has `t`; the removal without `t` and the tint are
   judged by `model-k-path-sea` and the removal also by `model-k-cargo-path`, `raster-made`). Whether or not `d` is above 0, when `draw` has `h`, every composite pixel whose depth
   byte is not above 125 is then made the key (reached by `view-fleet`'s `cortoast`, whose `draw` is `szuh`).
7. **The picture is drawn**: the composite is drawn at `(ox, oy)` as a `sprite` item draws a picture of that origin,
   clipped to the area, or, when `cloak` is 1, as a `sprite_blend` item.

#### The build effect

For an item with `build` not 0 (the single-precision number of the field; a `build` outside 0 to 1 is not defined, and every stored one is 0 or in that range), the picture it applies to (the composite;
a cargo's picture) is recoloured from its depth plane, then outlined. With `ticks` the tick field of the frame line (not the sum of `steps`) and `id`
the item's key field as a number (0 when it does not start with a digit, "What is kept"): `a = (id ^ 5) + (ticks * 33) / 30`,
`b = (id ^ 9) + (ticks * 57) / 30` (the products and divisions unsigned 32 bit); `c1 = 0xAF - (a & 15)` when `a & 16`
else `0xA0 + (a & 15)`; `c2` likewise from `b`. `alpha = trunc(build * 255)` (the product in single precision). With a
`level` and three actions (`above`, `below`, `between`) each a colour or `-2` (the key) or `-1` (unchanged), and
`low = 0` when `level < 4` else `level - 4`, every pixel of the picture that is not the key takes the action `below` if its
depth byte is less than `low`, `above` if it is `level` or more, else `between`:
- `alpha > 235`: level `byte((alpha - 235) * 255 / 20)`, actions `-2, -2, c1`;
- `alpha > 200`: level `byte((alpha - 200) * 255 / 35)`, actions `-2, -2, c1`;
- `alpha > 115`: level `byte((115 - alpha) * 255 / 85 - 1)`, actions `above = -2`, `below = c1`, `between = c2`;
- `alpha > 30`: level `byte((30 - alpha) * 255 / 85 - 1)`, actions `above = c1`, `below = -1`, `between = c2`;
- otherwise: level `byte(alpha * 255 / 30)`, actions `-1, -1, c1`.
(`/` truncating toward zero, so a negative quotient is wrapped by `byte`.) Then the model's **outline** in colour `c2`:
for every visible piece (the last field first) and every face of it, the polygon `v0 ... v(n-1), v0` of `n + 1` points, each
`(qx + xo, qy + yo, py + bias)` of the picture being drawn (not doubled), has its **edge walk** done as the fills' left and
right sides give it, "A side that turns back" (section `quad`) included (no clipping to the picture, all rows from the least `y`
to the greatest `y` exclusive), and for each
row where the left `x` is less than the right `x`: the pixel at the left `x` and the pixel at the right `x`
(the right one, not one less) are written with `c2` when their depth byte is not above `byte(z >> 16)` of their own
side's `z`, and their depth byte is set to it.

#### `cargo`

A `cargo` item is drawn by the `model` item it follows, as step 5 says; it draws nothing of its own. Its `x y` are not
used; its `wx wy wz`, its pose and its pieces are. A cargo's picture is built from its own item whatever its `cache` letter
(one stored cargo has `k`: `view-fleet` line 34245, whose pixels no stored frame shows).

#### `projectile`, `debris` and `shard`

All three draw faces straight on the target, with the polygon and quad rules below, clipped to the item's area.

*The projection.* Each vertex `v` of the model piece is rotated, `(rx, ry, rz) = rot(v, a0, a1, a2)`, with the item's
`ax ay az` as `a0 a1 a2`; with the item's offset `(ox, oy, oz)` the **point** is
`(whole(rx + ox) + 128, whole(oz - rz) - (whole(ry + oy) >> 1) + 32)`. The origin `(128, 32)` is a constant: the top left corner of the game's main view on a screen of any size (`kit:docs/scenario-format.md`, section 3.7, "The battle view"; 512 by 416 pixels at 640 by 480), to which the offset `ox oy oz` is relative. It is not derived from the item's area, which is the clip rectangle; in every stored item of these five kinds (and of `model` and `cargo`) at 640 by 480 the area happens to be `128 32 640 448`, and its `x0 y0` equals the constant (`debris screen 128 32 640 448 armsolar:dish1 0 22370587 533499 16236923 2896 1434 371` is a stored debris), and a host uses the constant.

- **`projectile <piece> ox oy oz ax ay az`**: `piece` is `<model>:<piece>` of a 3DO model (the piece is found by its name compared without regard to case, the first of that name in the tree order; a name the model lacks is not defined, and no stored list has one; the search is a piece, then its children recursively, then its siblings); its vertices are its mirrored vertices. A projectile whose turn is `- - -` is not drawn (its
  turn is not defined by the item; no stored list holds one). A D-gun's projectile reads the turn `0 0 0` and is drawn with it.
- **`debris <piece> colour ox oy oz ax ay az`**: the same, with the textures of the piece's faces; a player texture takes
  the frame `colour`.
- **`shard <face> ox oy oz ax ay az v1 ... v8`**: the eight vertices `v1`..`v8` as given (not mirrored again) form a box
  whose six faces, in this order, take the vertex numbers `(1,2,3,4)`, `(3,2,7,6)`, `(1,4,5,8)`, `(2,1,8,7)`, `(4,3,6,5)`,
  `(5,6,7,8)`. If `face` starts with `#` (the character itself: the `#<number>` form is not a name, in which `#` would be written `%23`), the faces are flat with the colour `byte(number)` (`number` is a decimal integer of 32 bits); else `face` is
  `<file>:<entry>:<frame>` of a texture picture, drawn as a quad.

*The faces* of a piece are drawn in the order of its primitives (after the selection primitive when there is one). A flat
face (no name, or name not found: colour 209) is filled with the **polygon rule**. A textured face with 4 vertices is
drawn with the **quad rule** with the whole texture; with another count, nothing. A face of a `projectile` or `debris`
piece takes its texture as a model face does (a still texture: frame 0; an animated texture: the frame of the clock; a
player texture: frame `colour` for debris, frame 0 for a projectile).

*The polygon rule* is the `polygon` item of the target with colour `byte(colour word)`: the rows from the least `y` to
the greatest `y` exclusive, cut to the clip rectangle (so the last row of the clip, and its last column, are not
drawn), the two sides and the values of a row as in "The edges" above but with the clip rectangle's rows and
columns in place of `0` and `H - 1`, `W - 1`, and the pixels from the left `x` to the right `x`
exclusive (cut to the clip's left column and its last column exclusive) set to the colour.

*The quad rule* is the `quad` item with the whole picture as the source: the four corners of the quadrilateral take
the texels `(0,0)`, `(tw-1,0)`, `(tw-1,th-1)`, `(0,th-1)` in order; the sides, rows and clip are those of the polygon
rule; the values of a row carry `u` and `v` as in "The edges" (`u` the column of the texture, `v` its row); for a row with left
values `lv` and right values `rv` and `rv.x - lv.x > 0`, the steps are `(rv.u - lv.u) / n` and `(rv.v - lv.v) / n` with
`n = rv.x - lv.x` taken **before** the clip, the start is advanced by the steps for each column the clip removes on the
left, and the pixels from the start to the clip's right column exclusive take the texel at index
`(u >> 16) + t(v)` (the texel rule of the textured fill, which is `T(u, v)` of the quad of 4.4 for every texel inside the texture; the key is copied like any other index).

### 4.8 Audio

This section says what the host does for each sound and music request of the presentation, and how it reads the sound
files of the game. The requests are the ones `kit:docs/sound-log.md` records (its kinds `play`, `loop`, `play_file`,
`stop_all`, `stop_stream`, and the plain-path kinds `wav`, `wav_loop`, `wav_file`), plus the stream request that log does not
record and, since interface 1.18, the music requests it records as `music_category`, `music_track` and `narration` ("Music").

**There is no stored oracle for the mix.** Nothing in the kit judges the audio that comes out: the sound logs
(`kit:reference/sounds/*.txt`) hold what the game asked for, never what a device did with it, and no stored file holds a mixed
buffer. What the host does with a request is therefore specified here and judged only by listening. The list of what stays
unjudged is in section 2.5, "Audio".

**What is heard.** A requested sound is heard at the stated gain and pan ("Volume" and "Placement" below). At most `N` sounds are heard at once (`N` is the mixing-voices setting, 8 when it is not set), and a request beyond that cuts the sound that started earliest among those that do not loop; a second looping sound is not heard. A table entry is heard at most four times at once: a fifth request of it cuts the one that has played the furthest and starts it again from its beginning. At most eight sounds read from files are heard at once, and a request for a ninth is not heard. Two facts of the count are audible; they are informative: a sound that has finished still counts against `N` until finished sounds are next noticed (at a `play_file` request, or in the first frame drawn after 100 ms of the clock), so a request can cut a sound that is still playing while finished sounds are still counted; and a sound that restarts a voice that is still counted for an earlier start counts twice, so the cut for room (the oldest start) can stop the voice that has just been restarted. Q6.1 and Q6.2 state both exactly; they are not judged by any gate. The voice statements (Q6.1, Q6.2 and the subsections marked informative below) are informative; the audible result is what a host must give. The statements below that give voice numbers, copies, counted starts and the 100 ms notice are the exact form of these rules; they are non-normative, and a host may use any mechanism that gives the same audible result. Nothing judges them; a host may differ wherever the audible result is the same.

#### The requests

A request reaches the host (by the interface of section 2.1, "How the other requests reach the host") with these fields, which are the fields of a log line (`kit:docs/sound-log.md`, "Format"):

| Field | Meaning to the host |
| --- | --- |
| kind | `play`: start the named sound once. `loop`: start it looping until it is stopped. `play_file`: read the named sound file from the game files and play it once. `stop_all`: stop every sound the host is playing (not the music, not the stream). `stop_stream`: stop the narration stream if one plays. `wav`, `wav_loop`, `wav_file`: the plain path ("The plain path"). |
| name | For `play` and `loop`: the logical name of an entry of the sound table, or the file name of an entry that has none. For `play_file`: a file name with its extension, `.WAV` in capitals, in the `sounds` directory; the one exception is the sound-options Test button, which plays the raw path `sounds\explode.wav` (read as that path, with no language directory and no extension replacement), so its logged name is `explode.wav` in lower case. |
| volume | Attenuation in hundredths of a decibel, 0 or below. The game asks only for -585 (the usual level) and -1585 (a sound off the visible part of the map). |
| x y z | The position of the sound, three signed integers, or none. The game asks for a position only in the 3D sound mode; every stored log is in the normal mode, so no stored line has one. |

Three things make a request reach the host at all (`kit:docs/sound-log.md` records a line only after them): the effects volume
setting is not 0, the sound mode setting is not "off", and the sound device is open. A request that fails any of them
is not logged and not played. The name of a `play` or `loop` request is always the name of an entry of the sound table ("The sound table" below): the presentation looks the name up in the table when it makes the request, and a name the table does not hold makes no request. When the table is full, the name of the request is entry 0's name ("The sound table", the cap).

**Who holds what.** A request is the log-level request of the table above: its kind, its name (an entry of the sound table, as above), its volume in hundredths of a decibel and, for a placed one, a position, as `kit:docs/sound-log.md` records it; the presentation passes nothing else. The sound table below is part of the game's data: it is built, once per game, from the game's data files through the files layer (`gamedata/allsound.tdf` and the sound names of the weapon definitions), with its cap of 255 entries and its entry 0 rule; the host holds that same table, the one the presentation looks names up in. The host owns the mapping of each entry to the file that it plays ("The sound files"), the count `N` and the cuts ("The count of sounds"), the mixing and the master volumes. It maps the requests onto the platform's own sound buffers, in any way that gives the audible result this section states.

**The sound table.** The sound table is read once, when a game is loaded. Its entries come from two sources, read in this order:

- Each record of the data file `gamedata/allsound.tdf` that has a `sound` field is one entry, in the file's order. The record's
  name is the logical name, and its `sound` field is the file name. A record whose logical name equals that of an entry already
  in the table (first 32 characters, ignoring case) adds no entry and does not count toward the cap below: the earlier entry
  stands. Lookup by logical name ignores case and takes the first entry that has that name (an entry without a logical name is never found by name). The log's `name`
  field holds the logical name (`BGM`, `BIGBUTTON`, and `Victory Condition`, which holds a space).
- Then each weapon definition (a record of the `.tdf` files of the game's `weapons` directory, the files in the order of the files layer's listing of that directory (the disk's entries first, sorted by name, then each mounted archive's in search order, an entry hidden by the disk or an earlier archive left out; `kit:docs/files-gate.md`, "The order of a disk listing"), a loose file of the disk being read only when no archive is in use, and the records of each in the file's order) names up to three sounds by file name, in its fields `soundstart` (the firing sound), `soundhit` (the hit sound) and `soundwater` (the water-hit sound); a weapon with no
  sound name for one of them gets no sound for it. Such an entry has no logical name, and the log's `name` holds its file name
  as the definition spells it (`lasrfir3`, `armsml2`). An entry is shared by every definition that names the same file, and a
  weapon sound whose file name equals the file name of an entry already in the table (an `allsound.tdf` entry first of all) is
  that entry (its log name is then the logical name). A name is compared as spelled, extension included, on its first 32 characters, ignoring case.

The table holds at most 255 entries; a weapon sound name that would be the 256th or later is entry 0 (the first entry of the table) instead: the weapon's sound is entry 0, so its request plays the sound of entry 0 and carries (and the log holds) entry 0's name (its logical name, or its file name if it has none), not the name asked for; a record of `allsound.tdf` that would be the 256th or later is not in the table, and a request for its logical name is not made. An entry whose file cannot
be read or decoded stays in the table and plays nothing; its requests are still logged.

#### The sound files

**Which file.** The file of a table entry, or of a `play_file` request (except the Test button's, which names its path itself, above), is found in the game files (the archives and loose
files of the game directory, read through the files service of `kit:docs/files-gate.md`, so names are case-insensitive) as:

1. `sounds/<name>.WAV`, where `<name>` is the entry's file name with everything from its last `.` removed (the whole
   name when it has no `.`), so `explode.wav`, `explode` and `explode.xyz` are all `sounds/explode.WAV`.
2. When the game's language setting is not empty, `sounds-<language>/<name>.WAV` is tried first and used when it exists.
   The retail game files hold no such directory.

A file that cannot be opened is a request that plays nothing (and is logged). The stored logs hold one: `play_file
hovsmof1.WAV` at tick 53952 of `long-greenhaven-8p`, whose file the retail game files do not hold.

**What is in the file.** The host reads three layouts, recognised in this order from the first 12 bytes of the file:

| Layout | Recognised by | Rate | Samples |
| --- | --- | --- | --- |
| Headered raw | bytes 0 to 3 are `DIGI`, bytes 8 to 11 are `HSHD`, and bytes 32 to 35 (0x20) are `SDAT` | the little-endian 32-bit value at offset 22 (0x16), except that the value 11000 is read as 11025 | 8-bit unsigned, 1 channel, from offset 40 (0x28) to the end of the file |
| RIFF WAVE | bytes 0 to 3 are `RIFF` and bytes 8 to 11 are `WAVE` | the samples-per-second field of the `fmt ` chunk | as the `fmt ` chunk says, from the start of the `data` chunk, `data` size bytes |
| Anything else | none of the above | 11025 | 8-bit unsigned, 1 channel, the whole file |

The RIFF reading is exact:

- The chunk list starts at offset 12. A chunk is a 4-byte tag, a little-endian 32-bit size, and that many bytes of data; the
  next chunk follows at once: **chunk data is not padded to an even size** (Q6.7). The limit of the list is the 32-bit
  value at offset 4 plus 8, not the length of the file; a search that has skipped a chunk and reached or passed the limit finds nothing.
- The `fmt ` chunk is searched from the first chunk. It must be at least 16 bytes long (otherwise the file plays nothing).
  The host reads its first 16 bytes as the format tag (16 bits, offset 0), the channel count (16 bits, offset 2), the
  samples per second (32 bits, offset 4), the bytes per second (32 bits, offset 8), the block alignment (16 bits, offset 12) and the bits per
  sample (16 bits, offset 14). The format tag, the bytes per second and the block alignment are not used: the samples are
  taken as PCM whatever the tag says.
- The `data` chunk is searched again from the first chunk. Its size must be greater than 0 (as a signed 32-bit value),
  and the file must hold that many bytes after the chunk header: a file that ends inside the `data` chunk plays nothing,
  not a shortened sound.
- 8-bit samples are unsigned (0x80 is silence), 16-bit samples are signed little-endian. The game's files hold
  mono only, but a channel count of 2 is read as interleaved left and right.

**What the retail files hold.** Of the 461 files under `sounds/` of the retail game files, 459 are RIFF WAVE files, all with
a 16-byte `fmt ` chunk immediately followed by the `data` chunk, 458 of them 8-bit mono PCM at 11025 samples a second and one
(`sounds/cdoggy.wav`) at 22254; one (`sounds/sing.wav`) is the headered raw layout, whose rate field reads 11025; one
(`sounds/honk.wav`) has no header (8145 bytes, 0.739 s). Every name the stored logs request and the files hold is 11025 Hz
8-bit mono. 123 of the RIFF files carry a size field at offset 4 that does not equal the file length minus 8, so the
limit rule above must be taken from the field.

#### What each request does

**The device.** The game asks for an output of 11025 samples a second, 16 bits, 2 channels. A host with another
mixing format resamples; nothing depends on the choice. The host sums the voices that play and saturates the sum
to the output range.

**Volume.** A request's volume `v` (hundredths of a decibel of attenuation) is the amplitude factor
`10 ^ (v / 2000)`: 1 at 0, 0.5099 at -585 and 0.1613 at -1585. A `v` of -10000 or below is silent. The factor
multiplies both channels. The settings add a master factor ("Master volumes").

**Placement.** A request with no position is played unplaced: the mono sound goes to both channels at equal gain,
whatever its distance. A request with a position is placed, and the placement is the host's own definition, and nothing here is judged:

- The listener is at the origin, facing +z, with +x to its right. A position is `(x, 0, z)` in world units (the 16th of a map cell, the unit of `dmin` and `dmax`) relative to the centre of the main view, `x` to the right and `z` up the screen.
- The distance is `d = sqrt(x*x + z*z)`. The distance gain is 1 for `d <= dmin`, `dmin / d` for `dmin < d <= dmax`
  and `dmin / dmax` beyond.
- The pan is `p = x / d` (0 when `d` is 0), and the gains are `left = sqrt((1 - p) / 2)` and `right = sqrt((1 + p) / 2)`.
- A placed request has the position `x y z` of the log (three numbers, `y` 0) and two distance limits that the sound log does not record: `dmin = ((cx + cy) / 2) * 16` (integer division) and `dmax = (mw + mh) * 16`, with `cx` and `cy` the width and height of the main view in cells of 16 world units and `mw` and `mh` the map's width and height in the same cells. The view is the battle view of the scenario's screen, the area `128 32 <width> <height - 32>` (`kit:docs/scenario-format.md`, section 3.7, "The battle view"), and `cx` and `cy` are its width and height in whole cells, `(width - 128) / 16` and `(height - 64) / 16` (integer division, this spec's definition, as the placement is): on the 640 by 480 screen the view is 512 by 416 pixels, so `cx` is 32, `cy` is 26 and `dmin` is 464. The map's width and height are the words 1 and 2 of the header of the map file of the game in progress ("The map file", section Terrain), which the host reads through the files layer, so `dmax` is 5216 for `The Pass` (224 by 102). The position comes with the placed request; neither limit does, and the log carries none of the three inputs beyond the position, so the placement is not judged. (The platform's placing call takes the limits as `min_distance` and `max_distance` with each placed play.)

The position itself is computed by the presentation (`x = wx - sx - (cx / 2) * 16` and
`z = sy + (cy / 2) * 16 + (wy >> 1) - wz`, with `(wx, wy, wz)` the sound's world position, `wy` its height and `(sx, sy)` the
camera's scroll, all in whole units), so the host takes it as given. A placed request is played at volume -585 whatever
its place on the screen. Unplaced requests are the normal mode: the presentation picks -585 for a sound inside the main
view and -1585 for one outside it, a choice the sound logs judge.

**Starting a table sound (informative).** A table entry has four voices, numbered 0 to 3, of which only some may exist yet (the first `play` of an entry has voice 0 alone). The voices that exist are examined in order, from voice 0 to voice 3. The first one that has finished or been stopped is the one restarted, from its beginning, and the examination ends there. Where the platform reports an error for a voice examined before such a one is reached (when none has finished, every voice that exists is examined), the request ends: nothing starts (the cuts made for room, below, stay made). If none has finished or been stopped, the request has two cases. When a voice does not yet exist at an index above 0 (fewer than four exist), a new voice is made as a copy of voice 0 at the highest such index and started; where the platform cannot make the copy, the request ends and nothing starts. When all four sound, the one that has played the furthest is cut and restarted from its beginning (the lowest numbered of equal positions, which is voice 0 when every position is 0). The sound is placed or unplaced as above and starts from the beginning at the request's volume.

**The count of sounds (informative).** At most `N` sounds are counted at once, `N` being the mixing-voices setting, 8 when it is not set; a
setting from 1 to 32 is meaningful (a setting below 1 is read as 1 and one above 32 as 32). Each *start* of a sound counts once, even when it restarts a voice that is still counted for an
earlier start (that voice then counts twice, and either count can be the one cut later, which stops the voice). A `play` or `loop`
request does this before it chooses its voice:

- A `loop` request is dropped, silently, when a looping sound is already counted.
- While `N` or more starts are counted, the oldest start among the non-looping ones is cut: its voice is stopped and the start
  stops counting. It does not matter whether that voice has finished, and it happens before the request is found to have a sound to
  play: a request of an entry whose file could not be loaded still cuts a start for room (Q6.5).
- Then the voice is chosen and started, and the start counts.

A start stops counting in four ways only: it is cut for room, `stop_all` stops every counted sound, the host notices that its
sound has finished or been stopped, or its file sound is released ("File sounds"). The host notices finished sounds at each
`play_file` request and, in addition, after the first frame drawn once at least 100 ms of the host's millisecond clock have
passed since it last noticed. Between those moments a finished sound still counts against `N` (Q6.1, Q6.2).

A looping sound is never cut for room. When every start of a full count is a looping one the behaviour is not defined; a host
drops the request.

**File sounds (informative).** A `play_file` request first notices finished sounds as above. At most 8 file sounds are held at once (the sounds
read from files and not yet released); when 8 are held, the request is dropped, silently. Otherwise the file is read and decoded
("The sound files"), its sound is counted as a sound of its own (by the rules above, which can cut an older start for room), and
it plays once, unplaced, at the volume requested (-585). A file sound that has finished is released when finished sounds are next
noticed; when the request fails (the file cannot be read, or the sound cannot start), nothing is held.

**Stopping.** `stop_all` stops every counted sound at once, the one looping voice included, and counts none after it. The
game sends it when it loads a game and at a few other moments (each of the 134 stored logs holds exactly one: at tick 0 in 131
of them (in `frontend-skirmish` and `frontend-endgame` after their menu sounds of tick 0), and at ticks 100 (`load-camera`),
150 (`load-targets`) and 900 (`load-midgame`)); a sound
started by an earlier request does not survive it. The sounds read from files stay held against the limit of 8
until finished sounds are next noticed and release them. It does not stop the music or the stream.

**The looping sound.** The only `loop` requests in the stored logs are three `loop BGM -585`: at tick 0 of `frontend-skirmish`,
and at ticks 0 and 30 of `frontend-endgame` (the second after the `stop_all` of tick 0): the table's `BGM` entry (file `drone2`, 2.922 s) plays unplaced, repeating from its first sample
to its last without a gap, until `stop_all`.

**The plain path.** A startup preference can switch the game to a path with one voice: `wav` starts the entry's file
image as the platform's single system sound (a new sound replaces the one playing), `wav_loop` starts it repeating and restarts it
each frame, without replacing a sound that is playing, `wav_file` reads the named file from the game files and starts it as `wav`, and `stop_all` stops the voice. No volume, no
placement and no count of sounds apply on this path. No stored log has a plain-path line (Unreached).

**Master volumes.** The effects volume setting `e` and the music volume setting `m` (integers; the game's defaults are 27 and
32; a negative setting gives 0 by the clamp; since interface 1.19 `m` is the `volume` of the presentation's latest
`SetMusicVolume`, 0 to 64, "Music") reach the host as the volume of a mixer line: the value `v = min(setting * 1024, 65535)` (clamped to 0 to 65535) is put in both halves of the packed value `host_mixer_set` takes, `(v << 16) | v`, so left and right are equal and each is 0 to 65535 (the default settings give 27648 and 32768). The effects setting is the volume of the logical line `HOST_MIXER_WAVE` and the music setting the volume of `HOST_MIXER_CD` (`kit:interfaces/host.h`). **A host applies them to its own
output only and never changes the machine's mixer**: the two lines are the host's own, not the machine's. The effects line scales every sound
voice and the stream by `value / 65535` in amplitude, the music line scales the music by the same. An effects setting of 0
is a request filter, not a gain (the first condition above).

**The stream.** The campaign briefing and the glamour sound of a mission are played as a stream, not as one of the counted sounds. Since interface 1.18 the delay before it is the host's: the module asks with `StartNarration`, and the host's music player makes the stream request when the narration's delay has run out ("Music", "The narration"), to play the file the request names, as a stream, at volume 0 (hundredths of a decibel: full, unattenuated), unplaced; the stream request carries no delay of its own, and the host starts the file when it is asked. A `stop_stream` that comes before the delay has run out cancels it, so that no request is made. The file's path is the one the request gives (since interface 1.18 the path of `StartNarration`, which the module builds from
the mission's key, `specs/presentation-music.md`, 4.10), read through the files service as written; the layouts are those of "The sound files". It plays once and the stream ends by itself at the end of the
file. `stop_stream` stops it at once. Starting a stream while one plays stops the first. (Decision: the kit says only that
the host streams the file the request names and that `stop_stream` ends it, `kit:interfaces/presentation.h`,
`StartNarration`; the stream's volume, its playing once and the replacement of a stream that plays are this spec's, judged
by ear only.) The start of a stream
has no line in the sound log (Unjudged), and a `stop_stream` has one, tick and name `-`, volume `-`. No stored log has a
stream's start; `frontend-endmission` and `frontend-cc-mission` hold `stop_stream` lines.
Since interface 1.18 the narration's request is `StartNarration`, logged as a `narration` line; `frontend-cc-mission` and `frontend-endmission` hold `narration` and `stop_stream`
lines (`specs/presentation-music.md`, example 2).

#### Music

**The requests.** Since interface 1.18 the presentation asks for its music with the calls of `MusicCalls`
(`specs/presentation-music.md`, section 2): `TrackCount`, `Playing`, `SetCategory(category, fade)`, `PlayTrack(track)` and
`StartNarration(name)`, and since 1.19 `StopMusic`, `PauseMusic`, `ResumeMusic` and `SetMusicVolume(volume)`, and it is told of each end of the music by one input, `PRESENTATION_INPUT_TRACK_END` (kind 12), and since 1.20 of the console's music commands by three more (kinds 13 to 15, "The gate's host"). Like
the sound requests they are not slots of `kit:interfaces/host.h`: the core hands them over in the order the module made them
and delivers the ends (`specs/engine-play.md`, 4.12). The host's part is a **music player** that runs on a clock of 30
units a second (`kit:docs/presentation-interface.md`, section 4, "`music`": the fade and its gap are counted in timer
units, a timer unit being a thirtieth of a second): it answers the two questions at once, plays tracks on the music device of the
`host_music_*` slots, fades the music line with `host_mixer_set`, times the gap after a fade and the delay of a narration, and
reports each end. None of this reads or moves the game clock. The requests are the module's and are judged in its sound log;
what the player does with them is judged by listening only (section 2.5). Each rule of the player below either follows
the kit, the text of its call or input (`kit:interfaces/presentation.h`, `MusicCalls` and `PRESENTATION_INPUT_TRACK_END`) or `kit:docs/presentation-interface.md`, section 4, "`music`", and cites it, or is
this spec's choice where the kit leaves the host free, and carries a Decision label.

**The device.** The music device is the numbered-track device of the `host_music_*` slots; the native host's is
`specs/host-window.md`, section 4.7 (the retail directory's `music/0.mp3` to `music/17.mp3`, 18 tracks, every one audio). The
player calls `host_music_open` once, before the module's `Load` (Decision: the kit does not say when the device opens; the
module asks `TrackCount` at `Load`), and uses the slots only as the table below and "The focus and
a device change" say: it never calls the disc and CD player window slots (Decision). The module's tracks start at the device's first audio
track (`kit:interfaces/presentation.h`, `TrackCount` and `PlayTrack`): `first`, the **first audio track**, is the lowest track 1 to
`host_music_track_count()` for which `host_music_track_is_audio` returns 1, found once, after `host_music_open`. The native device's
tracks are all audio, so its `first` is 1, and the module's track k is the device's track `first + k - 1`: with the native
device, `music/<k-1>.mp3`, so the module's track 1 is `music/0.mp3` (`specs/host-window.md`, section 4.7). (Decision: the kit says "the host's first audio track"; the lowest one is this spec's reading.)

| Request | What the player does |
| --- | --- |
| `TrackCount()` | Answers 0 in a session that starts in a match (`PresentationLoad.map` set), for the whole of it. Otherwise it answers the number of tracks from the first audio track, `host_music_track_count() - first + 1`, when `host_music_open` gave 1 and the device has an audio track, and 0 otherwise, as no music plays then (Decision: `host_music_open` gives -1 when the device opened but its positions could not be set to milliseconds, `kit:interfaces/host.h`; the player then answers 0 and plays nothing, since its resume after a focus loss works in milliseconds; the device stays open, unused). The same answer for the whole run, a device change included (`kit:interfaces/presentation.h`, `TrackCount`; `kit:docs/presentation-interface.md`, section 4, "`music`"). With the native device it answers 18. |
| `Playing()` | Answers 1 when `host_music_playing()` returns 1, and 0 otherwise (Decision: the kit gives the meaning, 1 while a track the module asked for still plays, `kit:interfaces/presentation.h`, `Playing`; taking it from the device's playing state is this spec's choice). |
| `PlayTrack(k)` | Ends a fade or a gap that runs and reports its one end at once, with the track that was faded out, or 0 when none played, as the fade's end below does (the kit's one end for each fade, `kit:interfaces/presentation.h`, `SetCategory`; Decision: the kit does not say what a `PlayTrack` does to a fade that runs, and a fade that ran on would lower and stop the track just asked for); sets the music line to the music volume (Decision); plays the module's track k from its start (`kit:interfaces/presentation.h`, `PlayTrack`: track 1 is the host's first audio track): it calls `host_music_play_tracks(first + k - 1, first + k)`, and when `first + k` is above `host_music_track_count()`, the device's count (k is then `TrackCount()`), it calls `host_music_play_tracks(first + k - 1, 0)` instead, whose `last` 0 plays to the end of the device (`kit:interfaces/host.h`, `host_music_play_tracks`). When that play reaches its end by itself (`HOST_EVENT_MEDIA_NOTIFY` with `a` 1: the kit leaves an event's `a` and `b` to the platform, and `specs/host-window.md`, section 4.7, gives this one for the native device), the player reports an end with the track `k` (the same call, and `PRESENTATION_INPUT_TRACK_END`). A play that does not start (the slot returns 0) leaves a play that it would have replaced going on, as the device's does; with none, the player reports an end with the track `k` 30 units later, unless a `PlayTrack` or a `StopMusic` comes first (Decision: the module waits for an end before it picks again, so a file that cannot be decoded would silence the music, and the delay keeps the module from asking in every frame). |
| `SetCategory(category, 0)` | Nothing: what plays goes on (`kit:interfaces/presentation.h`, `SetCategory`). |
| `SetCategory(category, 1)` | The fade below. A fade or a gap that runs is replaced by the new fade, which starts from the music volume `v`, and only the new one reports an end. The module can ask for a fade while an earlier one or its gap still runs here, after a change of category with `fade` 0 has ended its own fade in progress before the end came (`specs/presentation-music.md`, 4.3); the new fade replaces it (`kit:docs/presentation-interface.md`, section 4, "When a fade ends"; `kit:interfaces/presentation.h`, `SetCategory`). |
| `StartNarration(name)` | The narration below. |
| `StopMusic()` | Stops the track that plays, if any, with `host_music_stop`, and ends a fade or a gap that runs, with no end reported for either, an end that came before and was not yet delivered included (Decision: the kit does not say what a stop does to one); then plays nothing, a fade or a gap included, until the next `PlayTrack` (`kit:interfaces/presentation.h`, `StopMusic`; `kit:docs/presentation-interface.md`, section 4, "`music`", "Stops, pauses and the volume"). The line goes back to `v` (Decision: the kit does not say where a fade it ends leaves the line). |
| `PauseMusic()` | Pauses the track that plays where it is, with `host_music_pause` when `host_music_playing()` returns 1 (a play the focus has paused stays paused, "The focus and a device change"); no end comes while it is paused (`kit:interfaces/presentation.h`, `PauseMusic`). A fade or a gap that runs goes on (Decision: the kit says what the pause does to the track only). The ends that have come and are not yet delivered, and those that come later, are kept until the next `ResumeMusic` or `PlayTrack`, whether or not a track plays, and a `StopMusic` drops them (Decision: the module picks nothing at an end while it is paused, nor at its resume, `specs/presentation-music.md`, 4.6 and 4.9, so an end delivered then would leave the music silent). |
| `ResumeMusic()` | Plays the paused track on from where it paused, by the rule of "The focus and a device change" for a paused play, and reports its end by itself as the end of its track; with nothing paused it changes nothing it plays, and the ends kept since the pause are delivered (`kit:interfaces/presentation.h`, `ResumeMusic`; `kit:docs/presentation-interface.md`, section 4, "`music`", "Stops, pauses and the volume"). |
| `SetMusicVolume(volume)` | The music volume setting `m` := `volume` ("Master volumes"), and the line is set to the new `v` at once with `host_mixer_set` (`kit:interfaces/presentation.h`, `SetMusicVolume`), with a fade that runs included: its later steps lower the line from there, each by the step of the `v` the fade started from, until it reaches 0; a fade that started from a `v` of 0 has no step and ends at its first one, whatever the volume is then (Decision: the kit says that a later fade starts from the volume, and not what the volume does to a fade that runs). |

The host refuses a category outside 0 to 4, a track outside 1 to `TrackCount` and a volume outside 0 to 64 (`a music
volume is outside 0 to 64`; the presentation interface's section 4, "`music`").

**The fade.** The music line's volume `v` is the music volume setting's ("Master volumes"), which `SetMusicVolume` sets; the
module calls it at the session's start, before any other request (`specs/presentation-music.md`, 4.6), and before a first
call `v` is the default setting's, 32 × 1024 = 32768 (Decision). A fade starts from the `v` of the latest call
(`kit:interfaces/presentation.h`, `SetMusicVolume`). The fade lowers
the line every 2 units of the clock by a step of `v` divided by 18, rounded down, `v` being the line's volume when the
fade starts, until it reaches 0 or below, when it is set to 0: 19 steps, about 1.3 seconds, but 18 when the music volume
setting is a multiple of 9 above 0, and one when it is 0 (`kit:docs/presentation-interface.md`, section 4, "`music`"). Each step is one
`host_mixer_set` of the CD line (the step works on the 16-bit volume, and each call passes the new volume in both halves of
the packed value, as "Master volumes" says; every `host_mixer_set` of the player passes the line `HOST_MIXER_CD` and,
as the device, the answer of `host_mixer_cd_device()`, read once when the player starts (Decision); the native host answers 0, `specs/host-window.md`, section 4.7). After the last step `host_music_stop` ends the track that played (Decision: the kit says that the fade lowers the
music and not whether the faded track plays on, and one that did would be heard again when the line comes back. The
consequence: after a fade on this host `Playing` answers 0, so the module's rule that keeps a playing track of its category,
`specs/presentation-music.md`, 4.4 step 5, does not apply after a fade; it still applies to a track started outside a fade,
such as one the music page's `CDPLAY` started in a match, which plays on at the pick of the page's close,
`specs/presentation-music.md`, 4.7). When the new category is 0 the player then waits 120 units more (`kit:docs/presentation-interface.md`, section 4, "`music`": the gap of 120 units after a fade to
category 0). Then it sets the line back to `v` (Decision) and reports one end for the fade and its gap, with the track that
was faded out, or 0 when none played; a fade runs, and reports its end, whether or not a track plays (`kit:interfaces/presentation.h`, `SetCategory` and
`PRESENTATION_INPUT_TRACK_END`). A track that ends by itself while a fade or its gap runs reports its end at once, and the
fade goes on, unless a `PlayTrack` ends it (its row), and reports its own end too: the kit's end of a track
and its end of a fade are two ends (`kit:interfaces/presentation.h`, `PlayTrack` and `SetCategory`).

**The narration.** `StartNarration` starts a timer of 60 units, two seconds (Decision: the kit says only "the host's own
short delay", `kit:interfaces/presentation.h`, `StartNarration`, and a stream's start is
not judged); when it runs out the player makes the stream
request of "The stream" with the name as the module gave it (`kit:interfaces/presentation.h`, `StartNarration`). When no file of that name opens, the request plays nothing
and leaves a stream that is playing as it is (Decision). A `stop_stream` before then cancels the timer, and no stream
request is made (the `stop_stream` request ends the narration: `kit:interfaces/presentation.h`, `StartNarration`). No sequence of the module's calls makes a second `StartNarration` while the timer runs: each call is the
session's first or comes after a `stop_stream` (the briefing's `Start` and `PrevMenu` and its `SHUTUP` to stage 0, which comes
before `SHUTUP` to stage 1 asks again, and the glamour screen's key: the frontend spec's 4.B.6.4 and 4.F.6), so what the host
does with one is free.

**The ends.** Each end the player reports reaches the core, which delivers it to the module as `PRESENTATION_INPUT_TRACK_END`
with `a` the track's number (0 after a fade that ended none) and `b` 0 (`kit:interfaces/presentation.h`, `PRESENTATION_INPUT_TRACK_END`), in the next
frame (`specs/engine-play.md`, 4.12).

**The focus and a device change.** Both are the host's, not the module's: the module makes no request for either, the host
pauses its music while the window lacks the focus and resumes it after, and `TrackCount` keeps
its answer for the run, a device change included (the presentation interface's section 4, "`music`", "The window's focus
and the music device are the host's"). The module's `PauseMusic` and `ResumeMusic` are its in-match options menu's, not
the focus's (`specs/presentation-music.md`, 4.6). What the player does at either is not judged
(the same section). The player's rule (Decision: the kit says only that the host pauses its music while the window lacks the
focus and resumes it after; how, and the rest of this rule, are this spec's choice): when the window loses the focus (`HOST_EVENT_FOCUS` with `a` 0) and `host_music_playing()` returns 1,
it pauses the play with `host_music_pause`; a play that `PlayTrack` starts while the window lacks the focus is paused at once
the same way. When the window has the focus back, a play it paused, and has not stopped or replaced since, goes on with
`host_music_play_range(-1, host_music_track_start(first + k))`, k being the track of that play, or with `host_music_play_range(-1, -1)` when
`first + k` is above `host_music_track_count()` (`kit:interfaces/host.h`, `host_music_play_range`: `to_ms` -1 plays to the end), so that it ends where the
play would have ended; its end by itself (the `MEDIA_NOTIFY` of the `PlayTrack` row) is reported as the end of track k. A play that was paused at its very end, so that the slot returns 0, ends then, and its end is reported the same way. The two pauses are kept
apart (Decision: the kit does not say how the host's pause and the module's meet): a play that `PauseMusic` paused stays
paused when the focus comes back, and a `ResumeMusic` while the window lacks the focus leaves it paused until the focus
is back, when it goes on by the rule above. The fade, the gap and the narration's timer go on
while the focus is lost, and an end that comes while no frame runs is delivered in the next frame that runs
(`specs/engine-play.md`, 4.12). The player ignores a device change event (`HOST_EVENT_DEVICE_CHANGE`), so the music goes on
and `TrackCount`'s answer does not change.

**The gate's host.** In a test-mode run the gate's host answers `TrackCount` 16 in a session that starts at the menus and 0
in one that starts in a match, and `Playing` 0, and plays nothing (`kit:interfaces/presentation.h`, `TrackCount` and `Playing`;
`kit:docs/module-abi.md`, section 17, "What the host does with a call"); it makes no mixer set, and it sends the end of each fade it is asked for as a
`PRESENTATION_INPUT_TRACK_END` (`a` 0, `b` 0) on its frame clock, 38 frames after the frame of the `SetCategory` and 159 frames
after one to category 0, as the last input of its frame; a later `SetCategory` with `fade` 1 replaces the end with its own, a
`StopMusic` drops it and a change with `fade` 0 leaves it running (`kit:docs/presentation-gate.md`, "The music's fades"); it passes the
console's `musicmode`, `cdplay` and `cdstop` lines to the module as the inputs of kinds 13 to 15 (`kit:docs/presentation-interface.md`,
section 4, "The console's music commands"); it refuses a volume outside 0 to 64 and writes the `music_category`, `music_track`, `narration`, `music_stop`,
`music_pause`, `music_resume` and `music_volume` lines of the sound log from the calls (`kit:docs/module-abi.md`,
section 17, "What the host does with a call"; `specs/engine-play.md`, 4.10). The draws the module makes from the view random stream for its picks depend on these
answers: `Playing` decides whether a pick is made, and `TrackCount`'s answer which track a pick names
(`specs/presentation-music.md`, 4.4). A host that answers otherwise changes the module's `view` records and `music_track`
lines, so a host that is judged on the stored logs gives the gate's host's answers.

**What the player does not do.** It stops, pauses, resumes and sets the volume of the music only at the module's requests
and by its own rules above (the stop at a fade's end, the pause while the window lacks the focus). The console's music
commands reach it only as the module's requests: the module's rules for them are `specs/presentation-music.md`, 4.12, and a command makes no call of its own.

### 4.9 Input

This section says in what form raw input reaches the presentation, what each event carries, and, in the appendix (section 9), every place the
game's interface reads a modifier key. `kit:docs/ui-log.md` ("Scripted input") says what a scenario gives; this section is the host's
side of the same events. The events and their fields are those of `struct host_event` and the `HOST_EVENT_*` and
`HOST_BUTTON_*` values of `kit:interfaces/host.h`. The queue depths are informative; the delivered events are what a host must give.

**What is the host's.** The host's part of this section is: the events and their fields, the order they arrive in, the
queues that hold the events until the game reads them (the depths, 19 mouse events and 29 key presses, are informative), the latest move (every move is queued as an event, and each replaces the earlier ones when the game reads it), the delivery of one mouse event and one press to the
interface in each frame, the timestamps, the `buttons` bits and the polled key state, with the exact tables below. What the game's interface does with those events and
that state (which layer takes an event, a click or a box, what a modifier changes, what a key press does, the scroll by the screen edge and by the arrow keys) is the
rules of the presentation specs; section 9 (informative) lists it for completeness (the host provides every state it needs), and the host's obligation is only that the
state is available at the stated moments.

#### The events

The host gives the game a queue of events, each with a type, two details `a` and `b`, a position `x y`, a `buttons` field and
a time `time_ms` (the host's millisecond clock when the host received the event). The game takes the events at the start of
each frame, in the order they arrived, and handles all of them at once.

| Event | Fields | What the game does |
| --- | --- | --- |
| `HOST_EVENT_KEY_DOWN`, `HOST_EVENT_SYS_KEY_DOWN` | `a`: the Windows virtual-key code | Makes a key press by the rules of "Key presses". The `SYS` form is a key that goes down while Alt is held, and F10. |
| `HOST_EVENT_KEY_UP`, `HOST_EVENT_SYS_KEY_UP` | `a`: the virtual-key code | **Ignored.** A key's going up matters only through the key state ("Key state"). |
| `HOST_EVENT_CHAR` | `a`: the character code, 1 to 255 ("The character set") | Makes the key press whose value is the code ("Key presses"). |
| `HOST_EVENT_MOUSE_MOVE` | `x y buttons time_ms` | The game, reading it, replaces the *latest move* of the mouse ("The mouse"). |
| `HOST_EVENT_LBUTTON_DOWN`, `HOST_EVENT_LBUTTON_UP`, `HOST_EVENT_RBUTTON_DOWN`, `HOST_EVENT_RBUTTON_UP` | `x y buttons time_ms` | Adds the event to the mouse queue. |
| `HOST_EVENT_LBUTTON_DOUBLE`, `HOST_EVENT_RBUTTON_DOUBLE` | same | Adds the event to the mouse queue, with the double-click flag set. |
| `HOST_EVENT_FOCUS` | `a`: 0 lost, nonzero gained | While the game does not have the focus it runs no frame, only events, unless it is a network game (`specs/engine-play.md`, 4.11, "The loop", step 2). Since interface 1.18 the music player pauses its play while the focus is lost and resumes it after ("Music", "The focus and a device change"). |
| `HOST_EVENT_CLOSE` | none | The player asked to close the window: the game's own close handler runs, or the window closes. |
| `HOST_EVENT_DESTROY` | none | The game quits. |
| `HOST_EVENT_DEVICE_CHANGE`, `HOST_EVENT_MEDIA_NOTIFY` | `a b` | Taken by the music player ("Music"): a `MEDIA_NOTIFY` with `a` 1 is the end of the track it started (`specs/host-window.md`, section 4.7, for the native device); a `DEVICE_CHANGE` is ignored (Decision, "The focus and a device change"). |
| `HOST_EVENT_PALETTE_QUERY`, `HOST_EVENT_PALETTE_CHANGED` | `a` | The game realises its palette again, except when `a` is nonzero on a `PALETTE_CHANGED`. |
| `HOST_EVENT_MBUTTON_DOWN`, `HOST_EVENT_MBUTTON_UP`, `HOST_EVENT_WHEEL` | | **Ignored.** The game uses no wheel and no middle button, and every other event type is ignored. |

During the intro movie the game reads the queue itself: Alt+F4 (a `SYS_KEY_DOWN` of code 115) quits the game, and any
`CHAR` event stops the movie.

**Timestamps.** A mouse event's time is its `time_ms`, the host's millisecond clock (32 bits, wrapping) when the host
received it, not the platform's own message time. The game turns it into ticks of 30 a second as
`time = (time_ms * 30) mod 2^32 / 1000` (unsigned 32-bit multiplication, then integer division), and the only use of it is
the click rule (section 9, "Click or box"). The time wraps (Q6.17). A scripted event's `time_ms` is `(tick * 1000 + 29) / 30` (integer division),
which the formula reads back as exactly `tick` for every tick from 0 to 200000. Key and character events carry no time that
the game reads.

**The frame time.** The presentation's frame time is, in a stored run, the frame's steps, "the number of game ticks run
since the frame before it" (`kit:docs/display-log.md`, "Frames"): the particles, camera and picture animation advance one step
for each tick. The scroll by the keys and the screen edge reads the clock units of 1/30 s since the previous frame, the
module's `frameTime`, which the core passes (section 9, "Edge and key scroll"; `specs/engine-play.md`, 4.11). A test-mode run does not read
the clock for the frame rate and the animated cursor: it advances a clock by 33 ms for each frame it draws
(`kit:docs/display-log.md`), so the animated cursor of the menus is the same picture at a given frame on every run. In a test-mode run
the number of units since the previous frame is 0 (`kit:docs/presentation-interface.md`, section 2, `frameTime`), so the scroll by the keys and
by the screen edge never moves the camera in a stored run: no stored scenario shows it (Unreached).

#### The mouse

- **Position.** `x` and `y` are the pointer's position in the game's window, in pixels from the window's top left corner, in the
  game's screen, which is 640 by 480 unless the scenario has a `screen` line (`kit:docs/scenario-format.md`, section 3.7): `x` from 0 to the width less 1 and `y` from 0 to the height less 1 (639 and 479 at
  640 by 480). The pointer cannot leave the window in a
  full-screen display; a position outside it is whatever the platform reports (16-bit values, taken unsigned).
- **The pointer the game reads.** The game also asks the host for the pointer's current position (`host_cursor_get`) to draw
  the cursor and to scroll at the screen edge, and moves the pointer (`host_cursor_set`) when it scrolls by dragging
  ("Modifiers"). Both are in the screen's coordinates, whereas the `x y` of an event are measured from the window's top left corner;
  a host maps both to the screen's space (the size of "Position"). In a test-mode run the host's own pointer never reaches the game: the mouse is the harness's, it starts at
  320 240 (`kit:docs/display-log.md`, "The display list") and each mouse event of the scenario moves it to the event's `x y`. A move
  made by the game takes effect at once.
- **`buttons`.** Bit 0x01 (`HOST_BUTTON_LEFT`): the left button is held. 0x02 (`RIGHT`): the right button is held. 0x04
  (`SHIFT`): Shift is held. 0x08 (`CONTROL`): Ctrl is held. 0x10 (`MIDDLE`): the middle button is held. **Alt has no bit.**
  For a button event the field holds the state *after* the event for a press (a left press carries `LEFT`) and *after* it for
  a release too (a left release does not carry `LEFT`). A key counts as held for Shift or Ctrl whichever of the two keys of the
  pair is down. The game tests the bits 0x01, 0x02, 0x04 and 0x08 one by one, and in three places it tests the whole field for not
  being 0 (so `MIDDLE`, or Shift or Ctrl alone, counts there): the layer test (a layer takes a mouse event that is outside its rectangle only when its `buttons` is 0, so a held button, `MIDDLE`, Shift and Ctrl all stop it; Q6.15), the title screen of the frontend moves on, before its own delay has passed,
  at a key press or a battle-frame mouse event with a `buttons` field that is not 0, and the glamour screen that follows a mission is
  dismissed by a key press or by such an event once its delay has passed.
- **The latest move and the queue.** The game holds one *latest move* and a queue of button events. The host puts every move in the event queue, in order with the other events, and, except for the move that a later move follows (below), does not drop or merge moves that arrive between two reads. The game reads all the queued events at the start of each frame, in order: each move it reads replaces the latest move (`x`, `y`, `buttons`, the time, the type "move"), and no move is added to the game's mouse queue, so the game's own queue never holds a move. The game is what keeps only the last move; a host may drop a move that a later move follows with no button event between them, since the result is the same. A press, a release or a double
  click is appended to the queue; the queue holds 19 events (informative), and an event that arrives when it is full is dropped. (Decision: btm's play-test host keeps the release of a button whose press it queued, past the 19, so that no button stays down for the interface.) When the
  queue is empty the game's mouse event of the frame is the latest move.
- **One event for each frame.** The host's part is a queue of the mouse events (19 deep: informative), the latest move and the delivery of one mouse event in each frame; which event of the queue the interface takes (the layer that takes the first event, and which of two the battle view gets) is the interface's rule (section 9, "Which mouse event the interface takes"). This is the rule behind `kit:docs/ui-log.md`: the interface handles one mouse event for each frame.
- **Click or box.** Whether a left press and its release are a click or a box is decided by the interface (section 9, "Click or box") from the timestamps above.
- **Double click.** The window is created to receive double clicks. The platform sends, in place of the second press of a
  quick pair (the same button, within the system's double-click time and distance, 500 ms and 4 by 4 pixels by default), a
  double-click event, followed by the usual release. The menus read a double click as a press, and a list reads it as
  "open the row". **The battle view reads only presses, releases and moves, so a double click is not a click there** (Q6.13). A host
  without a double-click event never sends one, and then the second press of the pair is an ordinary press: the two differ
  only in the battle view.

#### Key presses

The game has one queue of key *presses*, 29 deep (informative; a press that arrives when it is full is dropped), and the battle
view takes at most one press for each frame (the oldest; a menu or a dialog that has the focus reads the same queue); the depth is informative, and the one press for
each frame is the host's part (Q6.16 for the characters the platform sends). The translation of a key event to a press, in the table below and in "Characters and keys", is interface behaviour
listed for completeness: the host's part is to give the `CHAR`, `KEY_DOWN` and `SYS_KEY_DOWN` events with the codes of "The events" and the key state of "Key state". A press is an integer from 1 to
255. The press values are the character codes where a press is a character, and the following where it is not; the
values are one space, so a character and a key can have the same value (Q6.11).

A `CHAR` event makes the press `a` (1 to 255 are defined). Escape, Tab, Enter and Backspace reach the game this way
(27, 9, 13, 8 on Windows), as do the letters, the digits and the symbols; **a key event of one of them makes no press** (Q6.10).

A `KEY_DOWN` or `SYS_KEY_DOWN` event of virtual-key code `k` makes presses as follows. `Ctrl` is the key state of Ctrl read at that
moment, and `sys` is 1 for a `SYS_KEY_DOWN`.

| `k` | Press |
| --- | --- |
| 37 (left), 38 (up), 39 (right), 40 (down) | 244, 245, 246, 247 |
| 45 (Insert), 46 (Delete) | 238, 239 |
| 36 (Home), 35 (End) | 240, 241 |
| 33 (Page up), 34 (Page down) | 242, 243 |
| 19 (Pause) | 248 |
| 112 to 123 (F1 to F12) | 226 to 237, or with `Ctrl` 206 to 217 |
| 48 to 57 (`0` to `9`), `Ctrl` | `k` + 148 (196 to 205) |
| 65 to 90 (`A` to `Z`), `Ctrl` | `k` + 105 (170 to 195) |
| 48 to 57, no `Ctrl`, `sys` = 1 | `k` (the digit's own character code) |
| 65 to 90, no `Ctrl`, `sys` = 1 | `k` + 32 (the lower-case letter) |
| 186 to 192 (the `;` `=` `,` `-` `.` `/` `` ` `` keys) with `Ctrl` or `sys` | the characters 59, 61, 44, 45, 46, 47, 96 |
| 219 to 222 (the `[` `\` `]` `'` keys) with `Ctrl` or `sys` | the characters 91, 92, 93, 39 |
| any other `k`, any other combination | none |

The first five rows (the arrows, Insert and Delete, Home and End, Page up and Page down, Pause) and the function keys make their press whatever the modifiers. The `KEY_UP` events make none.
Auto-repeat of a held key is the platform's: it sends the `KEY_DOWN` (and `CHAR`) event again for each repeat, the
game does not filter them, and each one is a press (Q6.14). The game reads no repeat rate or delay.

**Characters and keys.** The letters of the commands (`a` attack, `p` patrol, `m` move, `s` stop, `d` special attack, and
the others of the interface) come from `CHAR` events: the press of `a` is 97. `Ctrl+<letter>` and `Alt+<letter>` come
from key events (the table); the `CHAR` 1 to 26 that the platform also sends for a letter with Ctrl (Q6.16) makes a second press, taken as given, so `Ctrl+A` makes the presses 170 and 1. A digit comes from a `CHAR` event, and its plain `KEY_DOWN` makes no press (Q6.10); `Alt+<digit>`
comes from a key event (a `SYS_KEY_DOWN` makes the press that is the digit's character; the platform sends no character for a
key pressed with Alt). In the scenario form of `kit:docs/ui-log.md`, `key down 1` with Ctrl held is the press 197, `char 49`
is the press 49, and the harness delivers `key down` and `key up` as the `SYS` events while Alt is held (and for Alt's own key).

**The character set.** A `CHAR` event carries one byte, 1 to 255. The game does not interpret a code above 127 beyond the press table ("Key presses"): it takes the byte as given, with no translation table. The host passes the byte that the platform's single-byte character input gives. For the platform's current keyboard layout the host gives the code of the character that was typed, so a dead key or an AltGr composition gives the composed character. A code from 128 to 255 is passed as that byte, unsigned (never negative). The game takes whatever value it is given as the press of that value, with no range check, and a value of 0 reads as no press; the host never gives 0 or a value above 255. A code from 128 to 255 may also be the value of a function key or a Ctrl combination (Q6.11); some codes of that range belong to no key. No stored scenario has a `char` above 127, a 27 or a Backspace (8), so these are not judged.

#### Key state

The game also asks the host, at the moment it needs it, whether a key is held (`host_key_state`: bit 15 set while the virtual key is
held; bit 0, "pressed since the last call", is not used). It asks about these keys only: Shift (16), Ctrl (17), Alt (18), the space bar (32) and
the four arrows (37 to 40). For Shift, Ctrl and Alt, *held* means that either the left or the right key is down. The state is the
state at the time of the call, not of the event that is being handled (Q6.12): a key press is translated, and a modifier read, when the
game takes the event, which in a stored run is at the start of the frame after the one that queued it.

#### Modifiers

**(a) The host's contract.** The host gives the modifier state in two ways, and in no other:

| Way | What the host gives | Exact rule |
| --- | --- | --- |
| In a mouse event | `buttons`: 0x01 `LEFT` (the left button is held), 0x02 `RIGHT`, 0x04 `SHIFT` (either Shift key is down), 0x08 `CONTROL` (either Ctrl key is down), 0x10 `MIDDLE` | Alt has no bit. A press carries the state after the event (a left press carries `LEFT`) and a release the state after it (a left release does not carry `LEFT`) ("The mouse"). |
| Polled | `host_key_state` for the virtual keys Shift 16, Ctrl 17, Alt 18, the space bar 32 and the arrows 37 to 40: bit 15 set while the key is held | The state at the moment of the call, not of the event being handled; for Shift, Ctrl and Alt the left or the right key down is held ("Key state"). |

**(b)** Where the game's interface reads this state is listed in section 9 ("Where the interface reads modifiers and key state"); the host's obligation is only that the state is available at the stated moments.

## 5. Exactness

### 5.1 Palette, frame model and the 2D items

All of this holds to the pixel for the 640 by 480 frame.

1. A 2D item's pixels are exactly those of its kind's rule, with the clip rectangle equal to the item's area (a `blit` is cut by the size of its target, not by a clip: "The area and the clip"). Only `dither` (Q1.4) and `text` (Q3.1) can change a pixel outside their area, and no scenario list does (the `raster-made` list `dither-wide` has areas past the screen, which the frame crops: "dither" above).
2. Lines: the end clipping uses 32-bit products and divisions that truncate toward zero, applied in the eight steps in that order, with `toRight`, `down`, `dx`, `dy` fixed from the item's own ends. The pixels are those of the two loops above (the line is drawn from the end with the smaller `x`; for a line that steps in `y` every pixel the decision `e >= 0` steps in `x`).
3. `outline`, `outline_lit`, `circle`, `circle_dashed` are made of lines by that rule, each line clipped on its own.
4. `circle` and `circle_dashed` use the 512-entry sine table and the two formulas, with a 64-bit product, `+ 4096` and a shift of 13 that rounds down. Each point is `(cos + x, sin + y)`.
5. `polygon` draws nothing when its corners' extent misses the area (step 2); its columns come from `fx >> 16` of a fixed-point accumulator with the 32-bit slope and an initial `+ 65535`; the right boundary is cut to `R` (so column `R` is never set) and the bottom row is `ye - 1`.
6. `fade` and `gray` and `outline_lit` use the tables of section Palette and tables to the byte; `fade` has the sign rule of Q1.1; `outline_lit` and `gray` index with the pixel as 0 to 255.
7. `blit` copies the whole of the area from the source as it is at that moment (the copied rectangle cut to the target: the area in every stored list); `pixels` copies the picture; `clear` sets the whole plane.
8. The order of the items in the list is the order they are applied in.

### 5.2 Pictures and sprites

1. **Rectangle and placement**: `(X, Y) = (x - xoff + px, y - yoff + py)`, with `x`, `y`, `xoff`, `yoff` as signed
   integers; the offsets of a GAF record are 16-bit signed, `width` and `height` 16-bit unsigned. A frame with width or height
   0 has an empty rectangle.
2. **Clip**: a pixel is written only if `x0 <= X < x1` and `y0 <= Y < y1` of the item's own area; the area is already cut to the
   target and its clip rectangle. A picture rectangle larger than the area is cut, never scaled or wrapped.
3. **Which cells are absent**: uncompressed picture, cell byte equals `transparent`; compressed picture, cells the row commands
   skip, and nothing else; a made picture, as an uncompressed one with the line's `transparent`.
4. **Tables**: `Blend(s, d)`, `Gray(d)` and `Light(r, i)` are table reads with no arithmetic on the result; `s`, `d`, `r`
   and `i` are the unsigned bytes. The row of `sprite_shadow` is `s - 79`; 79 is the lowest index a shadow picture has, and a
   picture index below 79 or above 110 selects a row outside the 32 rows (not defined).
5. **Order**: items are drawn in list order. Within one item, layers in the file's order; pixels of a layer are independent.
6. **Erase parity**: `(X + Y) mod 2 = parity`, with `X`, `Y` target pixel coordinates inside the target (so not negative).
7. **Quad arithmetic**: 32-bit wrapping, truncating `/`, sign-keeping `>>`, as written above. `0xffff` is added once to each
   edge's start `x` before the shift, which rounds both ends of a row up to a whole pixel; the left end is included and the
   right end is not.
8. **Table lookups and `compressed`**: the kinds `sprite_gray` and `sprite_erase` test the `compressed` byte of the picture
   (of the parent for layers, and of each layer) and draw nothing when it is not 0; the other kinds draw compressed pictures.

### 5.3 Text and fonts

1. Glyph bits are a single MSB-first stream per glyph, `W x H` bits, no row padding; the glyph's first row is drawn at row `y - rise`
   with `rise` the signed byte at offset 2, not at `y`.
2. The width counts only characters `c >= F` with a non-zero table entry; the string ends at byte 0 or byte 10; the byte 10
   has no width and is not drawn.
3. Pixels equal to `key` are not written, whether they came from `fore` or `back`.
4. The clip test is the one above, with inclusive comparisons on the clip rectangle's last column and row, applied to the box
   `x, y, x + width, y + H`, not to the pixels.
5. The area is the box. The pixels written are the rows `y - rise` to `y - rise + H - 1`; they are the box's rows only when `rise = 0`.

### 5.4 Terrain

- Every pixel of the area is written, once, with the tile byte of the rule above; no pixel is left, skipped or blended.
- `sx` and `sy` are the map position of the view's top left corner (the area's, when the area is the whole view), as given; the host does not clamp or round them. A host that
  scrolls by whole pixels hides the first `sx mod 32` columns of the first tile column and the first `sy mod 32` rows of the first tile row of the view (the area's, when the area is the whole view).
- For an area that is the whole view (every stored list), the number of tiles across the area is `ceil((x1 - x0 + sx mod 32) / 32)` and down `ceil((y1 - y0 + sy mod 32) / 32)`; it follows from the rule
  above and is not a second rule.
- The item does not change the palette.
- No host receives an item for the tiles of the map's border or inside: the terrain item stands for all of them
  (`kit:docs/display-log.md`, "The replay").

### 5.5 The 3D items

- **Order of draws:** a `model` item draws, in this order: shadow; composite (kept picture, live pieces, cargo, effects);
  the composite's blit. Within a fill the polygons are drawn in the order above, each pixel by the depth test, and a
  later fill never changes an earlier pixel whose depth byte is above its own.
- **Wrap:** every product in the edge walks and every `<< 16` is a 32-bit wrap; every angle is a signed 16-bit number.
- **Rounding:** `round` in the pose is to nearest, ties even; the shade row is truncated toward zero then masked to 5 bits;
  the quotients in the edge walks and in the build effect truncate toward zero.
- **The clip:** the shadow, the composite and the screen faces change nothing outside the item's area; the picture
  rasterisers' right column and last row (`W - 1`, `H - 1`) are never written.
- **Depth bytes** are compared and stored as unsigned bytes; the cargo's sum is compared as an integer.
- **Shaded colour:** the shade table index is `shade row * 256 + colour`; a shade row outside 0..31 is not made by any rule here.
- **The structure options:** the fills of a picture (lit or plain) and its size (doubled or own) are chosen by the letters `l` and `a` of the item that makes it, each on its own; a doubled picture is shrunk by the blend arithmetic above, and a picture
  at its own size is not changed after the fills; the shadow, composite, live pieces and cargo do not read the letters.

### 5.6 Audio

- **E6.1** The log line is read from the right: its last four fields are `volume x y z`, the first two are `tick` and
  `kind`, and the name is whatever lies between, spaces included (the stored name `Victory Condition`).
- **E6.2** The file of an entry is `sounds/` plus its file name with the part from its last `.` removed, plus `.WAV`.
  Every stored `play` and `loop` name (64) and every stored `play_file` name but one (49 of 50) resolves to a file the retail
  files hold.
- **E6.3** Amplitude `10 ^ (v / 2000)` for `-10000 < v <= 0`.
- **E6.4** (Informative as to the mechanism, section 4.8.) The voice rules ("Starting a table sound" and "The count of sounds"): four voices to an entry, at most `N` sounds
  counted, the oldest start among the non-looping ones cut for room, one count for each start, a finished sound counting until
  finished sounds are next noticed.
- **E6.5** The sample layouts and the rates of "What is in the file", with the RIFF reading rules.
- **E6.6** The mixer value of a volume setting `s` is `min(s * 1024, 65535)`.

### 5.7 Input

- **E6.7** The press table above, including the shared value space.
- **E6.8** The `buttons` bits and the rule that a press carries its own button and a release does not.
- **E6.9** The timestamp formula, and that a scripted event's time reads back as its tick (the click rule of section 9 is the interface's, informative).
- **E6.10** The delivery rules: one mouse event and at most one key press for each frame, the latest-move rule, and events in arrival order. (The queue depths 19 and 29 and the drop of an event that arrives when a queue is full are informative, section 4.9.)
- **E6.11** The state the host provides for the modifiers: the `buttons` bits Shift and Ctrl in a mouse event (the event the game acts on), and the polled key state at the moment of the call; section 9 lists, for information, where the interface reads each.

## 6. Quirks

A quirk is a behaviour of the game that a conforming host reproduces in the judged 640 by 480 frame, including the ones that no stored frame reaches; at another size or depth it holds as section 2.4 allows.

### 6.1 Palette, frame model and the 2D items

**Q1.1. `fade` of a colour of 128 or more uses the row before.** For a pixel of value 128 or more `fade` takes the entry of the same colour in the row before the one the level selects (the row with the next lower number, as "fade" above says): the shade table at row `level+31` when `level` is below 0 (clamped at -32 first), the light table at row `min(level, 31) - 1` when `level` is 0 or more (row -1, for a `level` of 0 or -32, is not defined: 4.3). This is for the colours 128 to 255 only; below 128 the row is the selected one. At `level -24` (shade row 8) the colour 159 becomes `shade[7*256+159]`, which is 0, not `shade[8*256+159]`, which is 159. (`gray` and the lit lines do not have this; they index with the pixel as 0 to 255.)

**Q1.2. A polygon is drawn only when its corners run with the left boundary first.** The boundary reached from the first corner of least `y` by stepping to lower indices is taken as the left side and the other as the right side, whichever side is really left. The four corners `(10,10) (30,10) (30,30) (10,30)` fill the 20 by 20 pixels at columns 10 to 29 and rows 10 to 29; the same corners in the order `(10,10) (10,30) (30,30) (30,10)` fill nothing.

**Q1.3. A polygon never sets the last column or the last row of its area.** The columns end before the right boundary (and the boundary is cut at `R`), the rows end before `ye` (cut to `B`). A polygon with corners at `x = 640` (area to 640, clip right 639) fills up to column 638 and not column 639.

**Q1.4. `dither` also sets pixels to the right of its area.** In each row the pixels set are all `x >= L` with `x + y` of the parity of `phase`, up to the last column `X` of the row: `X = R` for `R` of 0 or 3 mod 4 (nothing beyond the area), `X = R + 1` for `R` of 2 mod 4 and `X = R + 2` for `R` of 1 mod 4. The pixels beyond `R` that have the parity are set to 0 although they are outside the area. The rule is the same for every `L` and `R`: it holds for an area of any width, including an area of 1 or 2 columns (for `L = R = 5`, `X = 7`: the pixels `5` to `7` with the parity are set; for `L = 1`, `R = 2`, `X = 3`), because the last column `X` is a function of `R` alone and the row starts at `L`. It holds on every target: the pixels beyond `R` are not cut by the clip rectangle and not cut at the width of the target. The wrap to the next row does not apply to an item whose area reaches past column 639 of `screen`: it shows the same pixels of the frame as one that ends at 639 ("dither" above, `dither-wide`). On `screen` (640 wide) the overshoot never reaches the width, since `R` of 1 or 2 mod 4 is at most 638 and `X` at most 639. On a target whose rows are as long as its width `W`, a pixel `X >= W` of a row `y` is the pixel `X - W` of the row `y + 1` of the same target (set to 0 if `X + y` has the parity of `phase`), and on the last row it is outside the target's pixels and is dropped. `W` is the width of the target as the game made it. For a target other than `screen` a list does not give it (4.2 "Targets": a host may keep such a target as a 640 by 480 plane, whose width is 640), and no stored list has a `dither` that ends within three columns of the right edge of such a target, so the wrap at `W` of a target other than `screen` is not judged: a host uses the width of its own plane. No scenario list has a `dither` with an area end `x1` above 639 or an area that ends in the last three columns of a target; the `raster-made` list `dither-wide` has areas whose `x1` is 641 to 1000, judged as "dither" above says. This is one of the two cases (the other is the `text` cell of Q3.1) where the logged area (`kit:docs/display-log.md`, "The area") is smaller than the pixels written; no scenario list has a `dither` with `R` of 1 or 2 mod 4 (an area end `x1` of 2 or 3 mod 4; every dither of a scenario list ends at a multiple of 32; the `dither-wide` areas that end at 1 or 2 mod 4 are cut at column 639, so their frame does not show it either), so no stored frame shows it, and a host must reproduce it for conformity.

**Q1.5. A lit corner is lit twice.** The four corners of an `outline_lit` rectangle go through the light table twice (once for each of the two lines that reach them).

**Q1.6. A line is clipped by its end points, not by pixels.** The two ends are moved by the integer division of "Clipping of the ends"; the line drawn then goes from the moved ends, so its pixels in the visible part can differ from the part of the unclipped line that lies in the clip.

### 6.2 Pictures and sprites

- **Q2.1 Gray and erase skip compressed pictures.** `sprite_gray` and `sprite_erase` draw nothing for a picture whose
  `compressed` byte is not 0, however many of its cells are present. (All stored gray and erase pictures are uncompressed.)
- **Q2.2 Lit pictures.** A compressed picture is drawn through `Light(row, s)` and the target is not read. An uncompressed picture
  is drawn as a blend with the light table and the key `row` (not `transparent`), and a picture with layers has every layer drawn
  as a blend with the blend table, `row` unused.
- **Q2.3 Quad edges.** A quad fills the rows from its top corner's row up to the row before its bottom corner's, and on each row the
  columns from the left end up to the column before the right end: a quad with corners `(132,5) (152,5) (152,25) (132,25)`
  fills `132 .. 151` x `5 .. 24`. The item's logged area is the corners' bounding box plus one (`132 5 153 26`), larger than what
  is drawn. And the clip rectangle's own right-most column and bottom-most row are never drawn by a quad, even when the quad
  covers them.
- **Q2.4 Quad corner order.** The left side goes through the corners in decreasing index and the right side in increasing
  index: a quad whose corners are in the other order (counter-clockwise on the screen, `a` at the top right) has `right <= left`
  on every row and draws nothing.
- **Q2.5 Quad ignores the transparent index.** A texel equal to the picture's `transparent` is written like any other. A quad
  samples the picture's raw bytes, not its cells, so it cannot draw a compressed or layered picture (undefined).
- **Q2.6 Shadow rows.** `sprite_shadow` reads row `s - 79` of the light table for a picture index `s`, so the made shadow pictures hold
  indices 79 to 110 (32 values, one per row of the table).
- **Q2.7 Layered `sprite_opaque`.** On a picture with layers `sprite_opaque` draws keyed layers, not opaque ones.
- **Q2.8 A picture's `blend` byte.** For a picture of one piece it is never read; in a `sprite` or `sprite_opaque` of a picture with layers,
  a nonzero byte makes that layer blend (`Blend(s, d)`, the one blend table, whatever the value from 1 to 255) and a zero byte
  makes it a plain `sprite` layer. `sprite_blend` blends every layer.
- **Q2.9 Pixels equal to the transparent index in compressed pictures.** A pixel that a compressed row copies or repeats is drawn
  by `sprite`, `sprite_blend`, `sprite_shadow` and `sprite_lit` even when it equals the frame's `transparent` byte; only an
  uncompressed picture is keyed (no stored compressed picture holds such a pixel: "Unreached").

### 6.3 Text and fonts

- **Q3.1** The cell is drawn `rise` rows above the box (`rise` is 1 for `console` and `comix`), so the first row of the cell is
  above the area's top row and the box's last row is never written. The area is the box, not the pixels' rectangle, and a
  rasteriser that draws a `text` clipped to its area, as the rest of the kinds allow, loses pixels of such a
  glyph row whenever a glyph has a stroke in its first row (none in the stored lists: the first row of every
  `console` and `comix` glyph used is blank). The cell is `H` rows from row `y - rise` (4.5), so the rows a `text` item may write are `y - 1` to `y + 9` of
  `console` and `smlfont` (H = 11) and `y - 1` to `y + 12` of `comix` (H = 14): the whole cell when `back` differs from `key`. In every stored list `back` equals `key`,
  so only the `fore` pixels are written, and those lie in the rows `y` to `y + 9` of `console` and of `smlfont` and `y` to `y + 10` of `comix`.
- **Q3.2** A string stops at byte 10 (`FRATE: 19` followed by a line feed is drawn and measured as `FRATE: 19`),
  and the line feed is in the item's text. 127 stored items end so (`comix`).
- **Q3.3** (Unreached: no stored list has a `text` item with the text `-`. The presentation does the cutting; the host draws what the list gives: a `text` item whose text is `-` has the area its line gives (the box of the first glyph) and draws no pixel.) A string drawn with a maximum width `M` that is
  wider than `M` loses its last character, again and again, until its width is at most `M`. If that leaves nothing (even the
  first character alone is wider than `M`, so its glyph width `W` is above 0), the string is empty and the item is `text`
  with the text `-` (the empty string) and the width `W` of that first character: its area is the box `x y` to `x + W, y + H`,
  when that box passes the test of "Width, box and area" (otherwise there is no item). No pixel is written. This is the only
  item whose area is not the box of its own text; a string that is empty from the start, or whose characters have no glyph, has
  width 0 and is not an item.

### 6.4 Terrain

There are none for the terrain: the arithmetic above is plain. 

### 6.5 The 3D items

- **Q5.1** When the composite is larger than the kept picture, the depth plane is copied with the key 1 as its transparent
  value: a depth byte equal to 1 is not copied and the composite's byte stays 0.
- **Q5.2** A cargo whose picture lies left of or above the composite's top left corner (`ex < 0` or `ey < 0`) draws nothing (the copy returns without
  drawing).
- **Q5.3** A live piece of a structure, and the picture of each cargo item behind it, is drawn with the plain fills at its own size (flat and textured fills, unlit, not doubled) even though the
  structure's kept picture is lit and doubled; the letters `l` and `a` change nothing of it.
- **Q5.4** A negative lit shade row wraps: `byte5(-1)` is 31. The stored lit structures reach negative rows (for example in
  the `base` of the `armlab` of `ui-build-menu`, line 4843).
- **Q5.5** The water cut and tint compare with `byte(d + bias)`, so a sum above 255 wraps (unreached).
- **Q5.6** A textured fill of a texture 128 wide into a picture with no depth plane draws every span twice over the same pixels, with the same start values: the second
  time as if the width were 64, so the texture is indexed as 64 wide (no stored frame shows it: the only stored pictures without a depth plane are those of the 131 `corfav` items of `ui-held-timers`, which no stored frame holds; the `raster-made` lists `model-letters-a`, `model-letters-la` and `model-again-p-noz-1` to `-3`, among others, reach it on a structure with `a` and no `z`, on a texture 128 wide).
- **Q5.7** A lit textured fill into a picture with no depth plane writes each texel as it is, with no shade row, and a texture 128 wide draws each span twice as Q5.6 says (the picture of a structure with `a`, no `z` and `build` `00000000` is such a picture: `model-letters-a`, `model-again-p-noz-1` to `-3` and `model-again-r-noz-1`, `raster-made`, among others, have lit textured fills on one; the big picture of a doubled one has a depth plane).
- **Q5.8** An edge's column is its fixed-point `x` rounded up to a whole pixel (a whole `x` stays), so a pixel is covered from the first whole column at or after the edge's position (an edge at 10.3 starts at column 11) (the start `+ 0xFFFF` of
  the edge rule in "The picture rasterisers"); and the last column and the last row of a picture or clip are left out (above).

### 6.6 Audio

Q6.1 and Q6.2 are not judged by any gate; they are informative statements of the two audible facts of the count.

- **Q6.1** (Not judged: see the sentence above.) A sound that has finished keeps counting until finished sounds are next noticed (at a `play_file` request, or in the
  first frame drawn after 100 ms of the clock). A game that fires many short sounds therefore fills the count with finished
  sounds, and the next request cuts the oldest start, which may be a sound that is still playing (Q6.2).
- **Q6.2** (Not judged: see the sentence above.) The start cut for room is the oldest *start*, even when a newer start belongs to a sound that has
  finished and would do. A voice that was restarted still counts for its old start, which is older than every start since, so
  cutting that start stops the voice that has just been restarted.
- **Q6.3** A second `loop` is dropped, not queued. Looping voices are never cut for room.
- **Q6.4** A table entry sounds four times at most; a fifth `play` of it cuts the furthest-along voice and restarts it.
- **Q6.5** A sound whose file cannot be read, whose `data` chunk is truncated, or whose `fmt ` chunk is shorter than 16 bytes plays
  nothing, and no error shows. A request that fails is still logged, and a `play` of such an entry still cuts the oldest
  start of a full count before it finds nothing to play.
- **Q6.6** A `play_file` request while 8 file sounds are held is dropped.
- **Q6.7** Chunks of a RIFF file are read without padding to an even size, and a limit taken from the RIFF size field;
  the format tag is ignored; 11000 Hz in the headered layout is 11025.
- **Q6.8** A name's extension is replaced by `.WAV` whatever it was, so two names that differ only in their extension are
  one file.
- **Q6.9** The sound table is capped at 255 entries (a weapon sound name that would be the 256th or later is entry 0, the first entry of the table, so its request, and its logged name, is entry 0's name (its logical name, or its file name if it has none), not the name asked for; an `allsound.tdf` record that would be the 256th or later is not in the table and a request for its logical name is not made).

### 6.7 Input

- **Q6.10** A key event makes a press only for the keys of the table: a letter, a digit, Escape, Tab, Enter and Backspace make
  none, except a letter or digit that goes down with Ctrl or Alt held. A scenario's `key down esc` (virtual key 27) and its `key up esc` therefore do nothing: no press is made and no state the game reads changes. Escape is a `char 27`, Tab a `char 9` and Enter a `char 13`; the scenario `ui-keys` has `key down esc` and `key up esc` at ticks 70 and 71, and the game does nothing at them.
- **Q6.11** Characters and key presses share one value space. A character 128 to 255 is a press of the same value as the
  function key or the Ctrl combination that has it: `char 226` is F1, and `char 170` is Ctrl+A. The scenario loader
  accepts `char` codes from 1 to 255.
- **Q6.12** A modifier is read from the key state when the event is *handled*, not when it arrived. When two events are
  handled in one frame, a modifier that changed between them has its last state for both. The stored scenarios change a modifier
  at most once in a frame.
- **Q6.13** A double click is not a click in the battle view (see "Double click").
- **Q6.14** Holding a key sends a press for each platform repeat. At the repeat rates of the platform the queue of 29 presses (informative)
  can fill, and the rest are dropped.
- **Q6.15** A mouse event outside the top layer whose `buttons` field is not 0 (a held button as well as Shift or Ctrl) is not taken by it (the host's part is that the event carries its `buttons` bits; section 9, item 6, informs); a menu has the event only after the
  layer has taken the ones before.
- **Q6.16** The host gives a `CHAR` event for whatever the platform's character input gives, and no other. On the reference platform that is
  a `CHAR` event with the control character (1 for `A` to 26 for `Z`) for a letter pressed with Ctrl (`Ctrl+I` and `Ctrl+M` are the characters 9 and 13, which the game reads as Tab and Enter),
  and no `CHAR` event for a letter pressed with Alt. Other Ctrl combinations (Ctrl with a non-letter key, such as Ctrl+[ giving 27) follow the platform's character input. A host on another platform gives the same: a `CHAR` 1 to 26 for Ctrl with a letter, none for Alt with a letter, so the game sees the same events. A scripted `key down` sends no character.
- **Q6.17** The mouse time wraps: `time_ms * 30` overflows 32 bits when `time_ms` passes 143165576 (about 39.8 hours of the clock),
  and the time then jumps back.

## 7. Examples

### 7.1 Palette, frame model and the 2D items

Every number below follows from the stored list and the stored frame by the rules above; "line K" is the K-th line of the decompressed list, counting `bt-display 1.2` as line 1.

**Palette.** `kit:reference/frames/display-tab-menu/20.bin` bytes 16 to 1039 are the palette (entry `i` is the four bytes at offset `4*i`, the fourth 0), and `HB` of them is `28d82e7e3b99a38e`, the `palette` field of every `frame` line of `kit:reference/displaylists/display-tab-menu.txt.xz`. All 102 files of `kit:reference/frames/` (the frames of 20 of the 37 scenarios) have the same 1024 bytes, whose SHA-256 `cda95c32d22297103ac0e375602a2480a9530fe7f7315c9d270aab3abd7367fa` is the palette hash of each of the 102 `draw` answers of `kit:reference/core/raster.json`.

**Tables.** Building the blend, shade, light and gray tables from the palette bytes of `kit:reference/frames/display-tab-menu/20.bin` with the rules above gives the values of "Example values": `blend[1*256+255]` is 20, `blend[0*256+255]` is 248, `shade[8*256+159]` is 159, `shade[7*256+159]` is 0, `light[6*256+233]` is 162, `gray[198]` is 248, the gray table has the 22 values 0, 62, 63, 80 to 95, 247, 248, 255, and the first positions of the brightness order are 0, 10 to 15 and 240. The SHA-256 of the tables are those of "Example values" (blend `93ec860f...`, shade `0fb5eca9...`, light `54ab5e15...`, gray `1e0b7ad7...`, tint `f64e0f7f...`).

**`clear`.** Line 3 of `kit:reference/displaylists/display-tab-menu.txt.xz` is `clear screen 0 0 640 480 0`; the screen of `kit:reference/frames/display-tab-menu/20.bin` is built on it.

**`pixels`, `fade`, `blit`, and Q1.1.** In `kit:reference/displaylists/display-tab-menu.txt.xz` line 15 is `pixels ARMMAIN2.GUI 0 0 128 352 @ARMMAIN2.GUI:128x352:471347fa79a62c47`; line 1231 is `fade ARMMAIN2.GUI 0 0 128 352 -24`; line 1446 is `blit screen 0 128 128 480 ARMMAIN2.GUI 0 128`, which puts row `j` of `ARMMAIN2.GUI` on the row `128 + j` of the screen. The picture's pixels (0,0), (4,0) and (6,0) are 78, 159 and 95. In `kit:reference/frames/display-tab-menu/20.bin` the pixels (0,128), (4,128) and (6,128) are 79, 0 and 63. Level -24 is shade row 8: 78 becomes `shade[8*256+78]` = 79; 95 becomes `shade[8*256+95]` = 63; 159 is 128 or more, so it takes `shade[7*256+159]` = 0, whereas `shade[8*256+159]` is 159. All 45056 pixels of the panel on the screen equal the picture through this rule (4276 of them are colours that Q1.1 changes; the plain row gives 4276 wrong pixels).

**`dither`.** `kit:reference/displaylists/display-chat-dither.txt.xz` line 3300 is `dither screen 160 48 192 80 0`. In `kit:reference/frames/display-chat-dither/27.bin` the pixel (176,48) is 0 (176 + 48 is even, phase 0) and so is (178,48); the pixel (177,48) is 167 and (176,49) is 182 (odd sums are left as they were); the pixel (177,49) is 0 (even). Of the pixels with an even `x + y` in the area, 372 of 512 are 0; the rest are covered by later items of the frame. Line 3292 is `dither screen 160 32 192 48 0`.

**`polygon`, Q1.2 and Q1.3.** `kit:reference/displaylists/display-debug-overlay.txt.xz` line 15940 is `polygon screen 624 160 640 177 203 624,160 640,160 640,176 624,176`: an axis-parallel rectangle whose corners run clockwise on the screen (so the left boundary comes first, Q1.2), as in all 452 `polygon` items of the lists (152 in that list, 300 in `view-overlays`). By Q1.3 it paints the columns 624 to 638 and the rows 160 to 175, 15 by 16 pixels, and not column 639 or row 176. No frame that the kit holds draws a `polygon` (the scenario is held out), so this is judged only by the `raster` group on the game directory; in the stored frame of that scenario column 639 of the area never has the colour 203 and the column 638 has it in the rows that no later item covers (a held-out frame: the kit does not hold it; the example is informative).

**`circle`.** `kit:reference/displaylists/ui-debug-keys.txt.xz` line 5573 is `circle RADAR%20FINAL 5 0 34 23 19 8 14 233`. Centre 19,8, radius 14: the 33 points are (33,8), (33,11), (32,13), (31,16), (29,18), (27,20), (24,21), (22,22), (19,22), (16,22), (14,21), (11,20), (9,18), (7,16), (6,13), (5,11), (5,8), (5,5), (6,3), (7,0), (9,-2), (11,-4), (14,-5), (16,-6), (19,-6), (22,-6), (24,-5), (27,-4), (29,-2), (31,0), (32,3), (33,5), (33,8). Several lines go above row 0 and are clipped at row 0. Line 5591 is `blit screen 0 36 126 89 RADAR%20FINAL 0 36`; in `kit:reference/frames/ui-debug-keys/44.bin` the screen pixel (5,41) is 233, which is the circle's pixel (5,5) of `RADAR%20FINAL`; 57 screen pixels that the circle's lines paint are 233 there. That the ends are moved, rather than the pixels cut one at a time, shows in one stored pixel: lines 33438 and 33439 of `kit:reference/displaylists/ui-scroll-groups.txt.xz` are `circle RADAR%20FINAL 2 0 31 28 16 13 14 233` (tick 205), put on the screen by line 33443, `blit screen 0 36 126 89 RADAR%20FINAL 0 36`, and the screen pixel (20,36), the pixel (20,0) of the target, is 168 in `kit:reference/frames/ui-scroll-groups/205.bin`, where cutting pixel by pixel would paint it 233.

**`circle_dashed`.** `kit:reference/displaylists/ui-antinuke-range.txt.xz` line 434339 is `circle_dashed RADAR%20FINAL 0 0 74 53 21 10 52 255 32 1`: `step` is 2048, `i` starts at 1, so the lines 1, 3, 5 ... of the 32 are drawn: the first goes from (73,10) to (72,20), the second drawn from (69,30) to (64,39), the third from (58,47) to (50,53). It is shown on the screen through `blit screen 0 36 126 89 RADAR%20FINAL 0 36` at line 434355. No frame that the kit holds has a `circle_dashed` (the scenario is held out), so this rule is judged only by the `raster` group on the game directory; in the stored frame of that scenario 30 screen pixels that these lines paint are 255 (a held-out frame: the kit does not hold it; the example is informative).

**`line`, `outline`, `fill`.** In `kit:reference/displaylists/ui-debug-keys.txt.xz` line 5602 is `line screen 368 256 401 257 368 256 400 256 233`: in `kit:reference/frames/ui-debug-keys/44.bin` the pixels (368,256) to (400,256) are all 233, the pixel (401,256) is 73 and (367,256) is 72. In `kit:reference/displaylists/ui-build-menu.txt.xz` line 1667 is `outline screen 10 37 28 51 10 37 27 50 194`: in `kit:reference/frames/ui-build-menu/16.bin` the rectangle (10,37) to (27,50) is 194 on all 60 pixels of its four edges and the pixels (28,37) and (10,51) are 0. Line 1654 is `fill screen 471 12 583 15 208`: the 112 by 3 pixels (471,12) to (582,14) are all 208.

**`gray`.** `kit:reference/displaylists/combat-deaths.txt.xz` line 7020 is `gray screen 192 32 224 48`: the 512 pixels of the area in `kit:reference/frames/combat-deaths/60.bin` (no later item covers one) take 5 values, 62, 90, 91, 92 and 93, all in the 22 values of the gray table.

**`outline_lit`.** The 60 `outline_lit` items of `kit:reference/displaylists/display-tab-menu.txt.xz` are on `TABMENU.GUI`; 1,824 pixels of `kit:reference/frames/display-tab-menu/20.bin` that come from them through a `blit` hold values that the light row of their item has (the pixels they replaced are not known here, so only that is checked). The 456 `outline_lit` items of `kit:reference/displaylists/ui-dialogs.txt.xz` are on `ARMOPT.GUI`, `EXITMENU.GUI`, `SPEEDSRT.GUI`, `YESORNO.GUI` and `PREFS.GUI`; the kit does not hold a frame of that scenario.

**What the stored frames show.** The rules above, applied to the list of each of the 20 scenarios whose frames the kit holds, from blank targets, for every kind of this part, give the stored frame's value at each of the 102 stored frames for the pixels the rules know exactly (all that do not lie under an item of another part's kind, or under a pixel the rules for those kinds cannot give): of 4,674,454 such pixels none differs. Of them, by what drew them last: 2,142,760 `fill`, 1,696,088 `pixels`, 227,192 `fade` through the exact table, 438 `dither`, 14,743 `line` and `outline`, 1,476 `circle`, 113 `pixel`, and 591,644 pixels still at their initial 0 (a `blit` copy keeps what drew the pixel it copies). Where an item reads pixels that another part's item drew (so the pixel cannot be known here), the result is a value of the table that the item reads: 80,421 pixels for `gray`, 360,892 for `fade` at other levels and on other panels, 1,824 for `outline_lit`. The sloped `line` items are shown only in part, a later `model` item has the whole view as its area and may cover what they drew: the 105 sloped `line` items of 32 of the stored frames have 4,292 distinct pixels by these rules, and 2,828 of them show their colour (233, 179, 212 or 180) in the frame; in the 8 stored frames of `ui-scroll-groups` and `ui-build-menu` (32 sloped lines, 1,868 pixels of colour 233, 1,178 showing) no pixel of 233 inside those lines' areas lies outside the rules' pixels. The 222 `outline_lit` items of `view-shadow-again` and of `view-picture-again` and the 180 of `ui-score-panel` leave no pixel in their stored frames. No frame that the kit holds has a `polygon` or `circle_dashed` item. In total the 37 lists hold 25,584 `blit`, 968,648 `fill`, 12,622 `outline`, 93,396 `line`, 1,744 `circle`, 2 `circle_dashed`, 452 `polygon`, 50,341 `gray`, 1,437 `fade`, 1,524 `outline_lit`, 8 `dither`, 10,006 `pixel`, 112 `clear`, 278 `pixels`.

### 7.2 Pictures and sprites

Frames below are `kit:reference/frames/<scenario>/<tick>.bin`, the frames that the kit holds; the frame of a tick is the first frame the list draws at that tick (in the
stored lists the only one with `steps` above 0, section 2.2), and an item of a scenario whose frames the kit does not hold is cited by its list line alone. A pixel's "before" value is what the replay of the list's earlier items leaves at that pixel (every
number follows from the rules above).

- **Offsets and clip, compressed picture.** `kit:reference/displaylists/display-tab-menu.txt.xz` line 2880,
  `sprite screen 129 0 640 32 anims/armint.gaf:PANELTOP:0 130 0`. The picture is 513 x 32, offsets 1 0, compressed,
  transparent index 9. Its rectangle is `129 0 642 32`, the area ends at `x1 = 640`: picture columns 511 and 512 (target
  `x` 640 and 641) are cut. In `kit:reference/frames/display-tab-menu/20.bin`, pixel 129 0 is 94 (picture pixel 0 0 is 94),
  pixel 130 0 is 223 (picture pixel 1 0), pixel 300 31 is 63 (picture pixel 171 31).
- **Uncompressed picture, keyed.** Line 2953 of the same file, `sprite screen 587 336 608 368 anims/fog.gaf:Black4:9 576 336`:
  21 x 32, offsets -11 0, uncompressed, transparent 9, rectangle `587 336 608 368`. Picture pixel 5 0 is 0: target pixel
  592 336 was 94 before and is 0 in `20.bin`. Picture pixel 0 0 is 9, the transparent index: target pixel 587 336 is 39 before and
  39 after (left).
- **Layers.** `kit:reference/displaylists/ui-build-menu.txt.xz` line 1267, `sprite ARMLAB1.GUI 72 222 117 239 anims/commongui.gaf:ARMNEXT:0 -16 240`: two
  layers, both compressed with `blend` 0 and transparent index 9, with offsets and sizes `(-88,18) 45x17` and `(-89,17) 36x15`; their rectangles placed at
  `-16 240` are `72 222 117 239` and `73 223 109 238`, and the area is their union. Layer 0 has 693 present pixels and layer 1 has 113, all of them on a present pixel of
  layer 0, and the two layers differ at 106 of those. `blit screen 0 128 128 480 ARMLAB1.GUI 0 128` puts row `j` of the target on the screen row `128 + j`. The item is in the frame of tick 13 and its `blit` is line 1408 of the list; the frame of tick 14 draws the same sprite (line 1413 of the list) and blits it again (line 1539), and the frames of ticks 15 and 16 draw neither, so the screen keeps those pixels and the dumped frame of tick 16 shows what the sprite drew. In
  `kit:reference/frames/ui-build-menu/16.bin` the 113 pixels of layer 1 hold its value, the last layer's: target pixel 73 223 (layer 0: 60, layer 1: 91) is 91 at the screen pixel
  73 351, and 73 224 (layer 0: 121, layer 1: 91) is 91 at 73 352; the 580 pixels that only layer 0 has hold its value (target pixel 72 222 is 95 at the screen pixel 72 350).
- **Offsets given in the name.** `kit:reference/displaylists/display-chat-dither.txt.xz` line 3388, `sprite screen 229 53 236 65
  anims/hattfont12.gaf:Haettenschweiler%20(120):104:0,-1 229 52`: the frame record's own offsets are 0 11, the name's are 0 -1, so
  the picture's top is at `52 - (-1) = 53` (with the record's offsets it would be at 41). Picture pixel 0 0 is 71; pixel 229 53
  of `kit:reference/frames/display-chat-dither/27.bin` is 71.
- **Blend.** `kit:reference/displaylists/combat-deaths.txt.xz` line 207560, `sprite_blend screen 412 207 429 219 anims/fx.gaf:smoke%201:3 423 213`
  (17 x 12, offsets 11 6, compressed): picture pixel 7 0 (index 247) lands on pixel 419 207, which was 65: `Blend(247, 65)` is 84,
  and `kit:reference/frames/combat-deaths/900.bin` holds 84 there. Picture pixel 1 1 (index 114) on pixel 413 208, which was 176:
  `Blend(114, 176)` is 8, the frame holds 8.
- **Gray.** `kit:reference/displaylists/combat-deaths.txt.xz` line 7046, `sprite_gray screen 160 112 192 144 anims/fog.gaf:Gray4:6 160 112` (32 x 32,
  offsets 0 0, uncompressed, transparent 9): picture pixel 0 0 is 0, not 9, so pixel 160 112 is drawn. The 840 pixels of the item that no later item of the frame covers hold, in
  `kit:reference/frames/combat-deaths/60.bin`, only values of the gray table (92 at 160 112 and 91 at 161 112); what was under them is terrain that the rules of this part do
  not give, so only that the result is a value of the table is checked here (for the arithmetic, `Gray(159)` is 63 and `Gray(198)` is 248, "Example values").
- **Erase.** `kit:reference/displaylists/display-chat-dither.txt.xz` (tick 27): the 36 `sprite_erase` items of the frame, over the pixels no
  later item of the frame covers, have 4867 present pixels whose `X + Y` has the item's parity, and all 4867 are 0 in
  `kit:reference/frames/display-chat-dither/27.bin`; of the 4889 present pixels of the other parity none is 0.
  Line 3349, `sprite_erase screen 224 400 256 432 anims/fog.gaf:Gray3:12 224 400 0` (uncompressed): picture pixels 0 0 and 1 0, at
  target pixels 224 400 and 225 400, are both present (index 0, the transparent index being 9); 224 400 has even `X + Y` and is 0 in the frame, 225 400 has odd
  `X + Y` and is left (168 in the frame).
- **Lit.** `kit:reference/displaylists/display-chat-dither.txt.xz` line 3238, `sprite_lit TALK.GUI 16 15 23 22
  anims/hattfont12.gaf:Haettenschweiler%20(120):43:0,-5 16 10 15`: a compressed 7 x 7 glyph, row 15. Picture pixel 2 0 (index 93) is at target pixel 18 15 of
  `TALK.GUI` and becomes `Light(15, 93)` = 92; picture pixel 2 1 (index 70) at 18 16 becomes `Light(15, 70)` = 68. The pixels of a `TALK.GUI` item reach the screen through
  `blit screen 128 447 640 480 TALK.GUI 128 447`; the frame of tick 27 has `blit screen 128 447 640 480 SAVE%20UNDER 128 447` after these items instead, so no frame that the kit holds shows the result (not reached, below).
- **Quad.** `kit:reference/displaylists/ui-build-menu.txt.xz` line 1653, `quad screen 132 5 153 26 textures/logos.gaf:32xlogos:0 132,5 152,5 152,25
  132,25 0,0,32,0,32,32,0,32`; the picture is 32 x 32 (`W` = 32). `ymin` is 5 (`imin` 0), `ymax` 25 (`imax` 2). The left side's
  edge `0 -> 3` has the rows 5 to 24: `dx = 0`, `x >> 16 = 132`, `u = 0`, `du = 0`, `dv = (32 << 16) / 20 = 104857`, so `vl = n * 104857`
  for row `5 + n`. The right side's edge `0 -> 1` gives no row (`y0 = y1`), the edge `1 -> 2` has them: `right = 152`, `ur = 32 << 16`, `vr = n * 104857`. A row has
  `n0 = 20`, `du_row = 2097152 / 20 = 104857`, `dv_row = 0`: pixel `(132 + k, 5 + n)` reads the byte at offset `((((n*104857) << 5) & 0xffe00000)
  + k*104857) >> 16`, which is texel `(k*104857 >> 16, n*104857 >> 16)`: for `k` = 0, 1, 2, 3, ... the columns 0, 1, 3, 4, ... So pixel 140 12
  (`k` 8, `n` 7) reads texel `(12, 11)`, index 227, and pixel 151 24 (`k` 19, `n` 19) reads texel `(30, 30)`, index 106; both are what
  `kit:reference/frames/ui-build-menu/16.bin` holds. All 400 pixels `132 .. 151` x `5 .. 24` are equal to the stored frame; pixels 152 5 and 132 25
  are not drawn (the frame holds 175 and 143, not the texture's). A second size, `kit:reference/displaylists/commander-death.txt.xz` line 28294,
  `quad screen 138 136 150 148 ... 138,136 149,136 149,147 138,147 0,0,32,0,32,32,0,32`: `du_row = 2097152 / 11 = 190650`, the columns are
  0, 2, 5, 8, 11, 14, 17, 20, 23, 26, 29; pixel 141 139 reads texel `(8, 8)` (227), pixel 148 146 reads `(29, 29)` (105). The same shape is in a frame the kit holds:
  `kit:reference/displaylists/view-defeat.txt.xz` line 3636, `quad screen 138 52 150 64 textures/logos.gaf:32xlogos:0 138,52
  149,52 149,63 138,63 0,0,32,0,32,32,0,32`: all 121 pixels equal `kit:reference/frames/view-defeat/30.bin`, in which pixel
  141 55 is 227 and pixel 148 62 is 105.
- **Picture line.** `kit:reference/displaylists/combat-deaths.txt.xz` line 186055 is
  `picture @ExplosionFrame:200x200:9490ceab36968823 100 100 255 ...` (80000 hexadecimal digits): a 200 x 200 picture, offsets 100 100, transparent 255.
- **Shadow.** Shadow pixels show in `view-defeat` line 3534 (tick 30, `sprite_shadow screen 363 207 427 271
  @ExplosionFrame:64x64:ae8f401341755fe2 395 239`): pixel (396, 214), of index 83 over terrain 168, becomes `Light(4, 168)` =
  167, as `kit:reference/frames/view-defeat/30.bin` holds; and `view-mars-burn` line 23916 (tick 149,
  `@ExplosionFrame:52x52:0c9bf0986ad3910b 164 84`): pixel (160, 67), of index 86 over terrain 24, becomes 22. By arithmetic,
  `kit:reference/displaylists/combat-deaths.txt.xz` line 192170, `sprite_shadow screen 409 186 532 309
  @ExplosionFrame:123x123:757f9e7d1db0cd66 470 247` (picture offsets 61 61, transparent 255, indices 79 to 110): picture pixel 71 61
  has index 104, so row 25, and a target pixel whose value is 1, 2 or 3 becomes `Light(25, 1)` = 249, 250 or `Light(25, 3)` = 209.
  Every pixel of this last item is drawn over again by a later item.

### 7.3 Text and fonts

All pixel claims below are about the stored list and frame, and the rules above reproduce them.

1. `kit:reference/displaylists/display-chat-dither.txt.xz`, line 3263 (the frame of tick 27, frame dump
   `kit:reference/frames/display-chat-dither/27.bin`): `text screen 529 18 547 29 console 255 254 254 529 18 970`.
   `console` has `H = 11`, `rise = 1`, `F = 0`. The glyphs `9`, `7`, `0` have `W = 6, 6, 6`, so the box is
   `529 18` to `529 + 18, 18 + 11` = `547 29`: the area. The glyph `7` is the 10 bytes `06 00 0f 82 10 84 10 80 00 00`: `W = 6`
   and 66 bits. Bits 0 to 11 (rows 0 and 1) are 0, bits 12 to 17 (row 2) are `111110`. Row 2 is drawn at row `18 - 1 + 2 = 19`; the `7` is the second
   character, so its cell is the columns 535 to 540: the frame has pixels 535 to 539 of row 19 equal to 255 (`fore`), and pixel 540 of row 19 is 46, what was
   there already, since a 0 bit is `back` = `key`. Rows 17 and 18 and 26 to 29 have no `fore` pixel.
   The 43 `fore` pixels of the item are all in the frame.
2. `kit:reference/displaylists/ui-debug-keys.txt.xz`, line 8778 (tick 70, `kit:reference/frames/ui-debug-keys/70.bin`):
   `text screen 131 32 180 46 comix 255 254 254 131 32 FRATE:%2018%0A`. The string is `FRATE: 18` and a line feed. `comix` has `H = 14`,
   `rise = 1`. The widths are 5, 6, 7, 7, 5, 3, 6, 4 and 6 for the nine characters and none for the line feed, whose sum is 49,
   so the box is `131 32` to `180 46`. The cell is rows 31 to 44 (`y - rise` to `y - rise + H - 1`), and `back` equals `key`, so only the 232 `fore` pixels are written: they are in rows 32 to 42 and columns 131 to 178, all in the frame; pixel
   (131, 32), the top left corner of the `F`'s stem, is 255.
3. The 74596 `console`, 834 `comix` and 8320 `smlfont` items of all 37 stored lists have the area `x y x+width y+H` computed by
   the rules above. In the first frame of each of the 70 stored ticks of the 16 scenarios other than `ui-build-place`, `ui-held-timers`, `ui-score-panel` and `view-picture-again`, the 409 `text` items on `screen` have
   18,033 `fore` pixels that no later item hides, and every one equals the frame's pixel. A later item hides a pixel when its
   area holds the pixel (`text` items hide only the pixels they write). The 32 stored ticks of those four scenarios hold 56 more `text` items on `screen`, whose pixels the gate judges.

### 7.4 Terrain

All follow from the stored list, the stored frame and the map file `The Pass`,
by exactly the rule above. A frame's file line is the line of `kit:reference/displaylists/<scenario>.txt.xz`, decompressed; the frame
line is the `frame` line of the first frame that has the tick (the frame the frame dump keeps), and the pixel is one that no later item of
the frame covers (the later items' areas on `screen`; the `model` and `cargo` items, whose area is the whole clip, are taken as covering
only the square with `x` from `cx - 90` up to but not including `cx + 90` and `y` from `cy - 90` up to but not including `cy + 90`, `cx cy` being their `x y`).

- `kit:reference/displaylists/ui-build-menu.txt.xz`, line 1651, `terrain screen 128 32 640 448 The%20Pass 304 32`, the frame of tick 16 (frame line 1646).
  `sx mod 32` is 16 and `sy mod 32` is 0, so the first tile column shows its right half. Pixel 210,32: `mx = 304 + 210 - 128 = 386`,
  `my = 32`; grid cell (12, 1) holds tile 5, byte (row 0, column 2) of it is 72. `kit:reference/frames/ui-build-menu/16.bin`, pixel 210 32 is index 72.
  The same position is at line 10766 of `kit:reference/displaylists/ui-scroll-groups.txt.xz` (tick 100): pixel 620,446: `mx = 796`, `my = 446`, cell (24, 13), tile 5, row 30,
  column 28: 168; `kit:reference/frames/ui-scroll-groups/100.bin` has 168.
- `kit:reference/displaylists/orders-air-fights.txt.xz`, line 98378, `... The%20Pass 3040 1088` (a position that is a multiple of 32 on both axes: 16 whole tile
  columns, 13 whole rows), the frame of tick 600 (frame line 98371). Pixel 414,250: `mx = 3326`, `my = 1306`, cell (103, 40), tile 4, row 26, column 30: 166.
  No frame that the kit holds has this position (the scenario is held out), so the rule for whole tiles is judged only by the `raster` group on the game directory; the stored
  frame of that scenario has index 166 at that pixel (a held-out frame: the kit does not hold it; the example is informative).
- `kit:reference/displaylists/ui-scroll-groups.txt.xz`, line 99433, `... The%20Pass 182 190` (both offsets not 0: `182 mod 32` is 22, `190 mod 32` is 30), the frame of tick 655
  (frame line 99428). Pixel 204,32: `mx = 258`, `my = 190`, cell (8, 5), tile 5, row 30, column 2: 168. `kit:reference/frames/ui-scroll-groups/655.bin`, pixel 204 32 is index 168.
  Pixel 639,447 (the last pixel of the area): `mx = 693`, `my = 605`, cell (21, 18), tile 10, row 29, column 21: 168; the frame has 168.
- Of the 102 stored frames the kit holds, the frames of ticks 154 and 205 of `ui-scroll-groups` (positions `1999 756` and
  `2563 1088`), 120 and 150 of `load-camera` and 130 and 140 of `view-fog-edges` have every pixel of the area covered by a
  later item, so no pixel of them is checked.

What the stored frames show: of the 70 stored frame files in `kit:reference/frames` of the 16 scenarios other than `ui-build-place`, `ui-held-timers`, `ui-score-panel` and `view-picture-again`, the 48 whose frame has no `projectile`,
`debris` or `shard` after the terrain item (those three also have the whole clip as area) agree with the rule above on every
pixel of the area that no later item of the frame covers (later items on `screen` other than `model` and `cargo`: by area;
`model` and `cargo`: the square with `x` from `cx - 90` up to but not including `cx + 90` and `y` from `cy - 90` up to but
not including `cy + 90`, `cx cy` being their `x y`): 42 of them have such pixels, 4,741,852 in all, and none differs; the other
six have none. The other 22 have such items after the terrain, whose pixels the square rule does not cover: of them, tick 870 of
`combat-deaths` agrees on its 92,158 checked pixels and tick 900 differs on 798 of 90,927, all of them drawn by the `debris`
and `shard` items of that frame (section 7.5). Of the other 20, ticks 130, 140, 180, 190, 240 and 250 of `view-bars-builds`, 120
of `view-mars-burn`, 166 of `view-pause-pieces` and 159 of `view-steps-pieces` agree on every checked pixel; ticks 200 to 230 and
260 to 290 of `view-bars-builds`, 200 of `view-pause-pieces` and 189 and 219 of `view-steps-pieces` differ on some. In these 11
frames, and at tick 900 of `combat-deaths`, every differing pixel lies within 28 pixels on each axis of the screen position
`(whole(ox) + 128, whole(oz) - (whole(oy) >> 1) + 32)` of a `debris` or `shard` item of the frame, whose pixels the square rule
does not cover. The 32 stored frames of those four scenarios have 14 frames with no such item after the terrain and 18 with one (the six of `ui-held-timers` and 12 of the 15 of `ui-score-panel`); whether they agree with the rule is judged by the gate and not stated here. The stored lists hold 12483 `terrain` items, every one on the target `screen`
with the area `128 32 640 448`: `The Pass` 10620, `Lava Run` 262, `Gasplant Plain` 560, `Slated Fate` 514, `Hundred Isles` 339 and `Mounds of
Mars` 188 (all of version `0x2000`; their scroll positions include offsets that are 0 and not 0 on both axes). Of these, the
items in the first frame of a stored tick are covered as above; the others have no stored pixels.

### 7.5 The 3D items

Every example follows from exactly the rules above (the textured fill, the
lit fills, the shrink, the shadow, the composite, the build effect, the cargo, the shard rules) applied to the stored list over the terrain
tiles, and agrees with the stored frame in every pixel below. The line numbers are lines of the stored list
after `xz -d`.

- **Placement and the kept picture.** `kit:reference/displaylists/display-tab-menu.txt.xz`, line 2905 (tick 20) is
  `model screen 128 32 640 448 armcom armcom 384 240 ... 1 k tzu ...`. Its kept picture (made by an earlier item of
  key 1) is 36 wide and 43 high with its origin at (18, 25); drawn with its origin at (384, 240), its 557 pixels that are
  not the key are the pixels of `kit:reference/frames/display-tab-menu/20.bin` at the same places: pixel (380, 218) is index 101,
  (381, 218) is 98. The same picture and the same 557 pixels are in `kit:reference/frames/ui-build-menu/16.bin`.
- **The shadow of a unit.** `kit:reference/displaylists/ui-scroll-groups.txt.xz` line 99447 (tick 655), `armpw` at (554, 242): its silhouette, drawn 5 to the right through
  the blend table, makes pixel (560, 223) 171 where the terrain is 166 (`blend[(0 << 8) + 166]`), (561, 223) 61 where the
  terrain is 72; 111 pixels in all that neither the unit's own picture nor a later item covers, all equal to `kit:reference/frames/ui-scroll-groups/655.bin`.
- **The shadow of a structure.** `kit:reference/displaylists/orders-factory.txt.xz` line 178683 (tick 700), `armlab` key 2 at
  (464, 256): of the 563 pixels its shadow picture changes outside its own picture, 560 are `blend[(0 << 8) + terrain]`
  in `kit:reference/frames/orders-factory/700.bin` (the other three are covered by later items); pixel (472, 202) is 172 over a
  terrain of 168.
- **Pose and projection.** `ui-click-select` line 3027: the piece `rloarm` has `tx = 16384` (a quarter turn about the x axis)
  and no move, its offset from its parent (mirrored) is (265420, -227082, -58327); its first vertex `(0, 0, 0)` is posed
  to `(557382, 1073480, -111410)` after the steps of `rloarm`, its parents, and the root with `ax ay az` 0, whose
  picture position is `px = 8`, `py = 16`, `pz = 1`, the picture point (8, -7).
- **The light.** `kit:reference/displaylists/ui-build-menu.txt.xz` line 4843 (tick 45), `armlab` with the light
  `(-0.800000011920929, 1, 0.25)`: the first face of the piece `base` has the vertex indices 20, 23, 22, 21; the shade rows of
  its vertices come out 1, 1, 0, 0 (vertex 20: averaged normal over 2 faces, `light = 0.239...`, `trunc(5 * light) = 1`).
  The whole item's 5534 pixels that are not the key agree with `kit:reference/frames/ui-build-menu/45.bin`.
- **The build effect.** `orders-factory` line 178683 again: `build` is `3d29af12` (0.0414...), `alpha = 10`, key 2 and tick
  700 give `a = 777`, `b = 1341`, `c1 = 169`, `c2 = 162`; the level is `byte(10 * 255 / 30) = 85`, `low = 81`; the 619 pixels
  of the composite that are 162 include the outline pixels (465, 199), (471, 199) and (460, 200), each index 162 in
  `kit:reference/frames/orders-factory/700.bin` (the nano particles drawn later by `fill` items of the colours 161 to 167
  are not part of it).
- **A cargo.** `orders-factory` line 289708 (tick 1450) is a `cargo armpw` after the `armlab` of line 289707 at (464, 256):
  its `wx wy wz` minus the factory's give `(ddx, ddy, ddz) = (-1, 0, -4)`, so its picture is copied into the composite
  `(-1, -4)` from where the origins put it; pixel (462, 230) of `kit:reference/frames/orders-factory/1450.bin` is index 175 and
  is drawn only by the cargo (the factory's composite alone leaves the terrain there).
- **A cloaked model.** `kit:reference/displaylists/display-debug-overlay.txt.xz` line 17072 (tick 30), `cloak` 1: the composite
  is drawn through the blend table: a pixel with terrain 168 and composite colour 101 becomes `blend[(101 << 8) + 168]` =
  117 (the stored frame of that scenario has 117 at pixel (380, 218); it is a held-out frame that the kit does not hold, and the example is informative). No frame that the kit holds has a cloaked model (not reached, below).
- **A structure with `a`.** `kit:reference/displaylists/view-anti-alias-off.txt.xz` line 4026 (frame 36, tick 21, `steps` 0) is
  `model screen 128 32 640 448 armrad armrad 432 256 ... 2 n smtzua base,7,0,0,0,0,0,0 dish,1,... ear1,1,... ear2,1,...`. It makes the kept picture of key 2 under `a`, so it is built at its own size, lit
  (there is no `l`): 46 wide and 82 high with its origin at (23, 61), as when it is doubled, and 850 of its pixels are not the key (888 when it is doubled and shrunk). Line 6997 (frame 58, tick 28) is the `k` item of
  key 2: its composite, the kept picture with the live pieces `dish`, `ear1` and `ear2` drawn plain at their own size, is 46 wide and 86 high with its origin at (23, 65), and its 1260 pixels that are not the key are the
  pixels of `kit:reference/frames/view-anti-alias-off/28.bin` at `(409 + x, 191 + y)` for the composite's `(x, y)` (the sprite's top left corner is `(432 - 23, 256 - 65)`). On row 228: (422, 228) is the key, so the frame shows the terrain's 168 (the
  doubled and shrunk picture would make it 68, an edge pixel mixed with the key); (423, 228) is 67 (66 doubled); (424, 228) is 90; (425, 228) and (426, 228) are 92. The `armsolar` of line 7004 (key 3, `n`, 79 wide and 82 high with its
  origin at (40, 44), 2519 pixels of its composite that are not the key) agrees with the frame in all of them.
- **A structure with `l`.** `kit:reference/displaylists/view-shading-off.txt.xz` line 4026 (frame 36) and 6997 (frame 58, tick 28) are the same two items with `smtzul`: the picture is plain and doubled, 46 by 82 with its origin at (23, 61), and the composite
  of line 6997 is 46 by 86 with 1284 pixels that are not the key (the footprint of a doubled picture; for this picture the light leaves it as it is, so it is the same number as with both options on, though in general a lit pixel whose shaded colour is the key would leave the footprint); its flat and textured faces are drawn with no shade row (the stored frame of tick 28 is held out and the
  kit has no pixel of it, so no pixel is given here; the gate judges it).
- **A debris.** `kit:reference/displaylists/combat-deaths.txt.xz` line 207512 (tick 900) is `debris screen 128 32 640 448
  armsolar:dish1 0 ...`: pixel (446, 296) of `kit:reference/frames/combat-deaths/900.bin` is index 90 and pixel (447, 296) 92.
- **A shard.** The same frame, line 207517 `shard ... textures/armbldg.gaf:stone2:0 ...`: all 68 pixels it changes
  are the frame's (the first two, (385, 231) and (386, 231), are 188 and 71).

### 7.6 Audio

Each follows from the stored sound logs and files named.

- `kit:reference/sounds/combat-deaths.txt`, line 3: `36 play_file nanlath1.WAV -585 - - -`. The host reads `sounds/nanlath1.wav`
  from the game files: RIFF WAVE, PCM 8-bit mono 11025 Hz, `data` 14189 bytes, 1.287 s (38.6 ticks), and plays it once,
  unplaced, at amplitude 0.5099.
- `kit:reference/sounds/combat-deaths.txt`, line 14: `964 play xplomed1 -585 - - -`. `xplomed1` is not a record of
  `allsound.tdf`, so it is the file name of a weapon sound: `sounds/xplomed1.wav`, 20840 data bytes, 1.890 s.
- `kit:reference/sounds/frontend-skirmish.txt`, line 2: `0 loop BGM -585 - - -`. `BGM` is a record of `allsound.tdf` with `sound=drone2`,
  so the file is `sounds/drone2.wav` (32214 bytes, 2.922 s) and it repeats.
- `kit:reference/sounds/mission-capture.txt`, line 4: `499 play Victory Condition -585 - - -` has a name with a space; its record
  of `allsound.tdf` names `victory2`.
- `kit:reference/sounds/long-greenhaven-8p.txt`, line 2738: `53952 play_file hovsmof1.WAV -585 - - -`. The retail files hold no
  `sounds/hovsmof1.wav` (they hold `hovsmof2`, `hovsmok1` and `hovsmok2`): the host plays nothing.
- 458 of the 459 RIFF files and the DIGI file are 11025 Hz. The remaining RIFF file, `sounds/cdoggy.wav`, is 22254 Hz mono, 90112 bytes,
  4.049 s.
- Volume: -585 is 0.5099 (-5.85 dB) and -1585 is 0.1613. Of the 13949 `play` and `loop` lines of the 134 stored logs, 11980
  are -1585 and 1969 are -585 (3 of them `loop`); all 1593 `play_file` lines are -585.
- The count of sounds, applied to a stored log. `kit:reference/sounds/orders-attack-nomove-range.txt`, lines 3 to 14, with the
  assumption that a request is made at tick / 30 seconds and that finished sounds are noticed at each 0.1 second. At line 14
  (`104 play xplomed2 -1585`) 8 starts are counted, for 4 voices: five for the one voice of `lasrfir3` (one for each time it started or
  restarted), one for the file sound `warning1.WAV`, and two for the voices of `lasrhit2` (one of which has finished). The oldest
  start counted is the first start of `lasrfir3`; that voice was restarted at line 12 (tick 102, 0.07 s before) and still sounds,
  and line 14 cuts that start, which stops the voice, for room (Q6.2).

### 7.7 Input

Each follows from the stored scenarios and logs.

- **Ctrl+digit makes a group.** `kit:reference/scenarios/ui-groups.txt`: `input 20 key down ctrl` (17), `input 21 key down 1` (49),
  `input 22 key up 1`, `input 23 key up ctrl`. `kit:reference/ui/ui-groups.txt` holds `22 group 1 2,3`: the key
  event with Ctrl held makes the press 197 and the units 2 and 3 are in group 1. The command log
  `kit:reference/commands/ui-groups.txt` has `23 AI_SET_SQUAD unit 2 squad 1` and `23 AI_SET_SQUAD unit 3 squad 1`. All 12 Ctrl+digit presses of
  the stored scenarios have their `group` record.
- **Alt+digit recalls it.** `input 60 key down alt` (18), `input 61 key down 1`: the harness sends a `SYS_KEY_DOWN` for the
  digit, the press is the character 49, and `kit:reference/ui/ui-groups.txt` has `62 groupsel 1 2,3` and `63 select 2,3`. All 3 Alt+digit presses
  have their `groupsel` record.
- **Shift toggles on a click.** `kit:reference/scenarios/ui-click-select.txt`: `input 31 key down shift` (16), `input 32 mouse left down 324 300`,
  `input 33 mouse left up 324 300`; the log has `23 select 2` before and `34 select 2,3` after: the release carries `SHIFT`
  and the unit is added.
- **Shift queues an order and keeps the mode.** `kit:reference/scenarios/ui-build-place.txt`: Shift goes down at tick 30 and up at 37; presses
  at 32 and 35 and 61. `kit:reference/commands/ui-build-place.txt` has `33 ORDERS_GROUP_BUILD ... queue 1`, `36 ORDERS_GROUP_BUILD ... queue 1`
  and `62 ORDERS_GROUP_BUILD ... queue 0`: the first two presses are queued with Shift in their event, and the second is placed while the mode
  stays; the third has no Shift. In all 22 interface commands of the stored scenarios that follow a button event of the tick before (ORDERS_GROUP_COMMAND
  and ORDERS_GROUP_BUILD), the `queue` field is the Shift state at that event.
- **Letters are characters, Shift is polled.** `kit:reference/scenarios/ui-keys.txt`: `input 40 key down shift`, `input 41 char m`, `input 43 mouse left
  down 500 250`; `kit:reference/commands/ui-keys.txt` has `44 ORDERS_GROUP_COMMAND ... mode 2 ... queue 1`. The `char m` gives the move mode, and
  Shift in the press' event queues the move.
- **Ctrl+A.** `kit:reference/scenarios/ui-scroll-groups.txt` has `input 300 key down ctrl` and `input 301 key down a` (65): the press is 170 and
  `kit:reference/ui/ui-scroll-groups.txt` has `303 select 1,2`; `input 321 key down v` (Ctrl held) is followed by `323 select -`.
- **Ctrl+D.** `input 80 key down ctrl`, `input 81 key down d` (68) makes the press 173 and `83 ORDERS_GROUP_COMMAND ... mode 0 type 38` follows;
  the second time (`input 91`) `93 ORDERS_CANCEL unit 1 type 38` follows.
- **A key event of Escape.** `kit:reference/scenarios/ui-keys.txt` has `input 70 key down esc` (27) and `input 71 key up esc`;
  `kit:reference/ui/ui-keys.txt` has only the two `input` records (`70 input key down 27`, `71 input key up 27`) and no
  record before tick 80. The log cannot tell a press that did nothing from no press (nothing was selected to clear), so Q6.10
  is read from the rules, not from a log.
- **Function keys, Tab and Enter.** `kit:reference/scenarios/ui-debug-keys.txt` has `input 40 key down f11` (122): the press is 236 with no
  modifier. `kit:reference/scenarios/display-tab-menu.txt` has `input 10 char 0x09` and `kit:reference/scenarios/display-chat-dither.txt`
  has `input 10 char 13`: Tab and Enter arrive as characters, as the scenarios of the kit give them.
- **The click rule.** `ui-click-select`: press at tick 32 and release at 33 are 1 tick apart and 0 pixels: a click. `ui-groups`:
  press at 11 and release at 15 with moves of 130 pixels: a box (select `2,3` at 16).
- **The stamp.** The stamp of tick 33 is `(33 * 1000 + 29) / 30 = 1100` ms, and `1100 * 30 / 1000 = 33`.

### 7.8 Not reached by any stored frame

The kit holds the lists of all 37 scenarios and the frames of 20 of them. The frames of the other 17 are not in the kit: `commander-death`, `display-debug-overlay`, `orders-air-fights`, `ui-antinuke-range`, `ui-click-select`, `ui-dialogs`, `ui-message-keys`, `ui-share-chat`, `ui-view-place`, `view-acid-plants`, `view-fleet`, `view-follow-structure`, `view-los-off-shots`, `view-overlays`, `view-shadows-off`, `view-speed` and `view-victory`. What only a scenario whose frame the kit does not hold shows is
judged only by the `raster` group on the game directory, and is not a rule that a stored frame of the kit checks: the `polygon` and `circle_dashed` items, the cloaked models, `smlfont` text, the terrain at the position `3040 1088`, the maps `Gasplant Plain` and `Hundred Isles`, the models below the sea, the letters `h` and `v`, an animated texture drawn live, a player texture of colour 5, and torpedo, depth-charge and bomb projectiles. The skewed quad is in no stored frame. The sections below list, in
addition, what no stored list reaches at all.

#### Palette, frame model and the 2D items

No stored frame or list reaches, so the rules below are stated as the behaviour a host must have and are not checked by a stored pixel:

- `copy`, which no stored list holds.
- A line, an `outline`, an `outline_lit`, a `circle` or a `circle_dashed` with a moved end that lies outside the clip rectangle again after step 8 (not specified here).
- Sloped lines are checked only in part (see "What the stored frames show"): the 105 sloped `line` items of dumped frames are partly covered by a later `model` item, so a pixel the rules put in a line that the frame does not show cannot be told from a pixel that was covered. The exact checks of lines are the horizontal and vertical ones and the 32 chords of a `circle`, which are of many slopes.
- `polygon` of any shape but the rectangles of the lists (all 452 are four corners, an axis-parallel rectangle running clockwise on the screen); the slope, the rounding, the cut at the top and the bottom and the winding rule of Q1.2 are not checked by a stored frame.
- `fade` with a row of 0 and a colour of 128 or more; the levels -22, -21 and -19 (on `screen` in redraws of `view-defeat` and `view-victory` only); `gray` and `outline_lit` pixel by pixel.
- The retail tables for a palette other than `PALETTE.PAL`.
- `dither` with `R` of 1 or 2 mod 4 (an area end `x1` of 2 or 3 mod 4, Q1.4) or with a phase of 1.
- A `blit` whose source is the target it draws on, and a `copy`; a `blit` whose target has a clip rectangle smaller than the target, so that its copied rectangle cut to the target is larger than its area (the `blit` is cut by the target's size, the list gives only the area, and a host draws the area: "The area and the clip").
- A `fade`, `gray`, `outline_lit` or `dither` on a target other than `screen` or a `.GUI` target of the lists.
- A palette other than the retail one.
- **A side that turns back in a `quad` or `polygon` item**: no stored `quad` or `polygon` item has a side with an edge that
  goes up before `imax`. The `raster-made` lists `polygon-side-turns-back` and `quad-side-turns-back` have one, and the gate judges it there.

#### Pictures and sprites

No stored list or frame reaches these (a host must implement them as stated, except `lens`, below):

- `sprite_opaque` (every case).
- `lens`: no stored list has one and no frame judges it. A `lens` item cannot be drawn from a list alone (its displacement map is not in the list); a host that draws nothing for it conforms (the list lacks the displacement words); the rule of 4.4 applies to a host that has them.
- A picture entry whose name another entry of the same file also has (the first of them in the file is the one, ignoring case): in the files the stored lists draw from, only three names repeat (two entries each, in the trees file), and no stored list names any of them, so no stored frame judges the rule.
- A compressed picture with a drawn pixel equal to `transparent` (Q2.9): none of the 844 compressed or layered GAF pictures that stored items name has one.
- A layer with `blend` not 0 in a `sprite`; layers in `sprite_gray`, `sprite_erase`, `sprite_shadow`, `sprite_lit` and `sprite_blend`
  (the stored layered pictures are only drawn as `sprite`, all layers with `blend` 0 and compressed); a layer with layers of its own.
- `sprite_gray` and `sprite_erase` of a compressed picture (Q2.1); `sprite_lit` of an uncompressed picture or of one with layers (Q2.2);
  `sprite_shadow` of a picture index outside 79 to 110.
- A made, unknown or target picture as the source of a `sprite`, `sprite_blend`, `sprite_gray`, `sprite_lit` or `sprite_erase` (only
  `sprite_shadow` names made pictures); a picture whose hash is `-`.
- `quad`: in stored frames only axis-aligned quads of a 32-pixel picture: the whole picture scaled to 20 or 11 pixels, and the source `1,1,31,1,31,31,1,31` on 112 by 36 pixels, some cut at the right of the screen (in stored frames of `ui-held-timers` and `ui-score-panel`, and in held-out frames of `view-overlays` and `view-speed`). The skewed quad (`target:FLIPSURFACE`, source `1,1,127,1,127,351,1,351`) is in redraws only. Not reached: picture widths other than 32 and 128, a source outside the picture or with negative corners, a quad with counter-clockwise corners (Q2.4), a target picture
  in a stored frame, a quad of a compressed or layered picture. A quad taller than a frame holds is not defined.
- The cursor line (nothing in a stored frame, by the frame dump's definition).
- A clip rectangle of a target narrower than the target for a `quad` (the stored quads are drawn on the whole `screen`).

#### Text and fonts

- A `back` that is not `key` (the cell filled with `back`), a `key` that is not 254, a `fore` other than 255, 233, 211 and 83.
- The characters 0 to 31 other than 10 and the characters 126 to 255 in a string (only 10 and 32 to 121 occur); a character
  without a glyph other than 10.
- A target that is not `screen`; a clip rectangle that is not the whole target; strings with `x`, `y` at the target's
  first row or column (the rows `y - rise` of the cell may be off the target when `y < rise`; the rows above row 0 are not written:
  no stored pixel is there); a language variant of a font; a font name other than `console`, `comix` and `smlfont`.
- A very long string (none is made).
- Centred and outlined strings, and Q3.3.

#### Terrain

- The version `0x1020` header (the words 1 to 6 and 9 are at the same positions in both versions, and nothing else of the header is read by the drawing).
- A grid value at or above `tilecount`, an odd `width` or `height` (the grid has `width / 2` columns; the last cell column of 16 pixels
  past an odd width is not in the grid), and a map position whose tile row or column is outside the grid. No stored list has a terrain
  area outside the map; a host may do anything outside it.
- A language directory: when the game's language is set the game first looks for `Maps-<language>\<name>.TNT` and uses it if it exists. No stored
  scenario has one; a host without a language reads `Maps\<name>.TNT`.
- An area that is a cut of a larger view (the view partly outside the target's clip rectangle at the time): the item's `sx sy` is the position of the *view's*
  top left corner in the game, which is then not the top left corner of the logged area. No stored list cuts a terrain item (all are the full `128 32 640 448`), so the result is not judged. A host that follows this rule conforms: at 640 by 480 the view's top left corner is at `128 32` on the screen, so a pixel `(x, y)` of the area shows `mx = sx + x - 128`, `my = sy + y - 32` in the formula of section 4.6 (that formula's `vx vy` is the view's top left, which is `x0 y0` only when the area is the whole view).
- The map's minimap data (the radar picture the sim builds from the same tile set) is not part of this item and is described with the `pixels` items.

#### The 3D items

No stored frame (or no stored list) reaches these, so they are stated as the behaviour a host must have and no stored frame judges them (where a bullet names `raster-made` lists, those judge them):
- **A flat (`#`) shard**: no stored list has one; the `raster-made` list `shard-flat` does, and judges it.
- A player texture of a colour other than 0, 1, 2 and 5 (2 only in frames of `ui-score-panel` that no stored frame holds, 5 only in held-out frames), and a `cache` of `-` on an item whose `draw` has `s` or `z`.
- **`r` and `p`**: no stored frame shows a pixel that depends on either. The stored lists with `r` are `view-shadow-again` (frame 42, tick 21, `steps` 0, a redraw: lines 6493 and 6497, the keys 2 and 3, `draw` `smtzur`) and `view-picture-again` (frame 42, tick 21, `steps` 0, a redraw: line 13618, the key 2, `draw` `stzurp`, the only stored item with `p`). Each of these items has the pose and every other field but `cache` and `draw` of its key's `cache` `n` item of frame 36 (lines 4675 and 4677 of `view-shadow-again`, line 11142 of `view-picture-again`), from which the key's kept picture was made and which drops the key's shadow picture ("What is kept"); the key's items of frames 37 to 41 have `n` in `draw` and need no shadow, so at frame 42 a host that ignores `r` makes the shadow picture from that item's pose all the same (step 1), and one that ignores `p` keeps a kept picture of that pose, so it makes the same pixels there. The next item of key 2 in `view-picture-again` (frame 43) has `cache` `n`. The `raster-made` lists judge both: in `model-structure-shadow-again` a structure's `k` item with `r` follows an `n` item of its key at another turn, and the key's next `k` item draws the shadow it made; `model-structure-picture-again` is the same with `rp`, so the `p` item and the key's next `k` item draw the kept picture made from the `p` item's turn.
- **The path of a model without `z` and with `build` `00000000` in `draw`** ("The `draw` letters", "A model without `z`"): the only stored ones are the 131 `corfav` items of `ui-held-timers` (`draw` `u`, frames 5 to 135), which no stored frame holds; `m` occurs only on models with `z`, where it changes nothing. The `raster-made` lists have them (with `m`, `s`, `h`, a `cache` of `-`, a cloak, an animated texture, a lit textured fill and a texture 128 wide; `model-noz-cache-build` has items whose `cache` is `-` with neither `s` nor `z`, a `build` other than `00000000` and a `cargo` item after each, the last bullet of "A model without `z`"), and the gate judges them there.
- **`l` and `a`**: the stored lists reach `l` alone (`view-shading-off`) and `a` alone (`view-anti-alias-off`), on the structures `armrad` and `armsolar` (key 2 and key 3: `n` at frame 36 and `k` from frame 37 on, and `n` again for the `armsolar` from frame 52 on), and the
  gate judges them there. The `raster-made` lists judge the rest of what the rules above say of the two letters. In `model-letters-l`, `model-letters-lz`, `model-letters-a`, `model-letters-az`, `model-letters-la` and `model-letters-laz` a structure with `l`, `a` or both (`sl`, `sa`, `sla`, and `slz`, `saz`, `slaz` with a depth plane) has a `cache` `n` item, a `k` item with the same letters and a `k` item with the other state's letters (`s` or `sz`), on a flat model and on textures 64 and 128 wide (the texture pieces with and without flag bit 2): both letters on one item, and the picture of a structure with `a` and no `z`, which has no depth plane (Q5.6, Q5.7), are judged there. `model-again-r-noz-1` and `model-again-r-z-1` have a letter on an item with `r` (the letters change nothing of the shadow made again or of the kept picture), and `model-again-p-noz-1` to `-3`, `model-again-p-z-1` and `-2` a letter on an item with `rp` or on the `n` item before it, where the `rp` item makes the picture again with its own letters; the next `k` item draws that picture. `model-letters-build` has the letters on a structure with a `build` of 0.5 and of 0.2, on a flat model and on textures 64 and 128 wide (for 0.2, one texture 64 wide), with a `cache` `n` item and a `k` item with the same letters. No stored or `raster-made` list reaches the following, which are stated by the rules above and judged by no gate: a letter with a `build` other than `00000000` on an item with `r` or `p`, and on a `k` item that has the other state's letters.
- **The water without `t`**: no stored model below its sea level lacks `t`. The tint with `t` is reached by `view-fleet` (held out). The `raster-made` lists `model-k-path-sea` (with and without `t`) and `model-k-cargo-path` (without `t`) have a model below the sea level (a `Wy` of -6 or -10) and judge the removal and the tint there.
- **Textures 128 wide** are reached by the `raster-made` lists `model-noz-wide` and `model-noz-lit-rows`, and judged there.
- **A key with `cache` `k` and no earlier picture**.
- **A kept picture a `cargo` item made** ("Drawing a `model` item", step 5): no stored list has a `k` item draw one (no item of that key follows it, or a `model` item with `n` replaces it first). The `raster-made` lists `model-k-over-cargo` and `model-k-cargo-path` have it and judge it: a `k` item with `z`, `-`, `sz` and `s` over a picture a `cargo` item made, in `model-k-cargo-path` with a live piece placed inside the picture by its offsets or the item below the sea level; the path follows the picture ("The `draw` letters", `z`), and the frames of `model-k-cargo-path` are those of the depth-plane path (those of `model-k-over-cargo` are the same on either path). Not judged: what a `cargo` item with another `cache` leaves of the shadow picture.
- **The path of a `k` item over a picture of the other path, and the shadow a `cargo` item drops**: no stored list has them. The `raster-made` lists `model-k-path-live`, `model-k-path-sea` and `model-k-other-path` have a `k` item whose own letters give the other path than its picture's (`s` over `sz`, `sz` over `s`, `-` over `z`, `z` over `-`), and the path follows the picture; `model-cargo-drops-shadow` has a `cargo` item with `cache` `n` replace the picture of a key that holds a shadow picture ("What is kept"). Not judged: a `p` item whose new picture has the other path than the one it replaces (it stays not defined, and no list has one).
- **A picture, a layered GAF frame or a 3DO model past a host's own resource bound**, and a picture a `cargo` item made past that bound: not judged, and no stored or `raster-made` list reaches one. A host may refuse the input and draw nothing for the item, and goes on with the next item; the bounds are the host's, and this spec names no number. What depends on a refusal is not judged either, whatever it is: what the item's key holds afterwards, a later `k` item over that key, the `cargo` items after a refused `model` item (a `cargo` item is drawn by the model it follows) and the model that a refused `cargo` item follows.

#### The cursor

Which picture of the cursor's animation the host draws is the host's own: the list does not give it (every list has cursor lines); the cursor lines themselves are as in section 4.4, "cursor".

#### Audio

No stored log has: a placed request (the 3D mode); a plain-path line; a `stop_stream`; a `loop` requested while a looping sound plays; a `loop` other than the
frontend's `BGM`; a `play_file` for a file with another layout than RIFF WAVE 8-bit mono 11025 Hz (the
headered and headerless files are requested by the `sing` and `honk` commands of the console, `sing.wav` and `honk.wav`, which no
scenario types); a `data` chunk that is truncated; a `fmt ` chunk of another length than 16; a sound table of more than 255
entries; a mixing-voices setting other than 8.

#### Input

No stored scenario has: a double click, the wheel or the middle button, a held key's repeat, a `KEY_UP` that matters,
an edge or arrow scroll that moves the camera (the number of clock ticks since the previous frame is 0), Alt+F4, a modifier changing inside one frame, a `char` of 128 to 255, a `char 27` (Escape) and a Backspace character,
a `Ctrl` + letter whose effect shows in a stored log other than `Ctrl+A`, `Ctrl+D` and `Ctrl+V` (`Ctrl+C`, `Ctrl+S` and `Ctrl+Z` of
`ui-scroll-groups` leave the selection as it was), text entry in a frontend menu, and the movie.

#### Cases the rules leave undefined

For each of these none of the 37 stored lists, held-out scenarios included, has one (every list was scanned for each case; the counts are in "The counts" below); the result is not judged, and a host may draw whatever it likes for the item, or nothing, as long as it goes on with the next item:

- `sprite_lit` of an uncompressed picture with a byte `s` of 32 or more: not defined.
- `sprite_shadow` of a picture with an index outside 79 to 110: not defined.
- `lens`: cannot be drawn from a list alone; no stored list has one.
- `fade` at row 0 of a colour of 128 or more.
- A `line` end still outside the clip rectangle after step 8.
- A `blit` whose copied rectangle cut to the target is larger than its logged area.
- A target read as a picture that no item has written whole from 0,0.
- A `terrain` item whose area is a cut of its view (section 4.6).

#### The counts

Each case above, searched in every one of the 37 stored lists (an exact search of each item, with the rules of this spec), occurs in none. The numbers are the items of the kind that the search covered, and each case's count is 0 in every row: `fade` at row 0 (a `level` of 0, or of -32 or below; the stored levels are -24, -22, -21, -20, -19, 20, 30 and 31, rows 8, 10 to 13, 20, 30 and 31, so no colour of 128 or more is read before the table), `sprite_shadow` with an index outside 79 to 110 (the indices of the drawn pixels of the 317 made shadow pictures are 79 to 110 and the transparent index is 255), `sprite_lit` of an uncompressed picture (all 249 are compressed glyphs of the font `anims/hattfont12.gaf`: 191 with the row 15, and 58 on `screen` in `ui-held-timers` with the rows 2, 4, ..., 28 (four items each) and 30 (two)), a `blit` whose copied rectangle cut to the target's size is larger than its area (checked for all 25,584 `blit` items, the 49 whose source is a `SAVE%20UNDER` plane by the size that an earlier `blit` gave that plane), a `line` end outside the clip rectangle after step 8 (the 50,488 lines of the `outline` items, the 6,096 of `outline_lit`, the 93,396 `line` items, the 55,808 of the `circle` items and the 32 of the two `circle_dashed` items, of which 12,410 draw nothing and the others have both ends inside), a target read as a picture without a whole write (the eighteen `quad` items of `target:FLIPSURFACE`, three in each of `ui-dialogs`, `ui-message-keys`, `ui-score-panel`, `view-picture-again`, `view-shadow-again` and `view-shadows-off`, each after a `pixels` item of the area `0 0 128 352`), and a cut `terrain` item (all 12483 are `128 32 640 448`).

| list | `fade` | `sprite_shadow` | `sprite_lit` | `blit` | `line`, `outline`, `outline_lit`, `circle`, `circle_dashed` | target picture | `terrain` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `combat-deaths` | 0 | 177 | 0 | 1801 | 900 | 0 | 900 |
| `commander-death` | 0 | 23 | 0 | 501 | 250 | 0 | 250 |
| `display-chat-dither` | 1 | 0 | 42 | 76 | 40 | 0 | 27 |
| `display-debug-overlay` | 0 | 0 | 0 | 61 | 13358 | 0 | 30 |
| `display-tab-menu` | 1 | 0 | 0 | 54 | 124 | 0 | 20 |
| `load-camera` | 0 | 0 | 0 | 101 | 50 | 0 | 50 |
| `orders-air-fights` | 0 | 0 | 0 | 1801 | 900 | 0 | 900 |
| `orders-factory` | 0 | 0 | 0 | 2901 | 1450 | 0 | 1450 |
| `ui-antinuke-range` | 27 | 0 | 0 | 7225 | 3621 | 0 | 3610 |
| `ui-build-menu` | 29 | 0 | 0 | 160 | 303 | 0 | 70 |
| `ui-build-place` | 0 | 0 | 0 | 201 | 670 | 0 | 95 |
| `ui-click-select` | 28 | 0 | 0 | 97 | 203 | 0 | 40 |
| `ui-debug-keys` | 0 | 0 | 0 | 145 | 449 | 0 | 70 |
| `ui-dialogs` | 5 | 0 | 0 | 225 | 1542 | 3 | 120 |
| `ui-held-timers` | 779 | 1398 | 58 | 615 | 328 | 0 | 262 |
| `ui-message-keys` | 1 | 0 | 0 | 329 | 1317 | 3 | 163 |
| `ui-score-panel` | 213 | 1292 | 0 | 673 | 1437 | 3 | 313 |
| `ui-scroll-groups` | 39 | 0 | 0 | 1354 | 2305 | 0 | 655 |
| `ui-share-chat` | 31 | 0 | 3 | 162 | 220 | 0 | 55 |
| `ui-view-place` | 0 | 0 | 0 | 237 | 300 | 0 | 115 |
| `view-acid-plants` | 0 | 2478 | 0 | 1121 | 1147 | 0 | 560 |
| `view-bars-builds` | 18 | 3129 | 0 | 591 | 3511 | 0 | 290 |
| `view-defeat` | 4 | 1 | 0 | 61 | 30 | 0 | 30 |
| `view-fleet` | 0 | 1872 | 0 | 679 | 483 | 0 | 339 |
| `view-fog-edges` | 0 | 0 | 0 | 1033 | 514 | 0 | 514 |
| `view-follow-structure` | 20 | 536 | 0 | 305 | 799 | 0 | 150 |
| `view-los-off-shots` | 0 | 2962 | 0 | 400 | 1391 | 0 | 199 |
| `view-mars-burn` | 0 | 330 | 0 | 299 | 149 | 0 | 149 |
| `view-overlays` | 69 | 2935 | 146 | 1015 | 69514 | 0 | 482 |
| `view-pause-pieces` | 0 | 1603 | 0 | 401 | 200 | 0 | 205 |
| `view-picture-again` | 1 | 0 | 0 | 103 | 539 | 3 | 52 |
| `view-shadow-again` | 1 | 0 | 0 | 103 | 539 | 3 | 52 |
| `view-shadows-off` | 1 | 0 | 0 | 104 | 494 | 3 | 55 |
| `view-speed` | 165 | 0 | 0 | 139 | 69 | 0 | 69 |
| `view-steps` | 0 | 0 | 0 | 157 | 39 | 0 | 39 |
| `view-steps-pieces` | 0 | 501 | 0 | 293 | 73 | 0 | 73 |
| `view-victory` | 4 | 0 | 0 | 61 | 30 | 0 | 30 |

### 7.9 Notes
#### Pictures and sprites

- A `lens` item cannot be drawn from a display list alone: its picture line holds half of the `2*width*height` bytes of the
  displacement map. No stored list has the item, so no stored frame is affected.
- The frame dump's frame for a tick is the first frame of the list with that tick (no other frame of a tick has `steps` above 0, section 2.2); the frames drawn after
  it at the same tick (for example the paused options screens of `ui-dialogs`, `view-shadow-again` and `view-picture-again`, `steps` 0) are redraws, in the list but in no stored frame, so the
  one skewed quad of the stored lists (`target:FLIPSURFACE`, eighteen items: three in each of `ui-dialogs`, `ui-message-keys`, `ui-score-panel`, `view-picture-again`, `view-shadow-again` (its lines 2722, 2858 and 2994) and `view-shadows-off`) is judged by no stored frame.

#### The 3D items

The stored frames that hold a 3D item show:
commanders, a walker, a lab (a lit and doubled structure with its shadow), a radar tower and a solar collector with the anti-aliasing off (`view-anti-alias-off`) and with the shading off (`view-shading-off`, held out), a solar collector and a laser tower under
construction (the five cases of the build effect), a lab with a unit built inside it (the cargo), debris and shards, and
missiles and a D-gun shot (`view-bars-builds`, `view-mars-burn`); held-out frames also show ships and a submarine in water,
torpedoes, depth charges and bombs. (Cloaked models are in held-out frames only: `display-debug-overlay`, `view-overlays`.)
Where a tick has several frames in the list (a dialog open), the stored frame is the first of them.

## 8. Kit version

Kit `interfaces-v202` and `reference-traces-v103`.

A scenario's `screen` line came after this pin (`kit:docs/scenario-format.md`, section 3.7): every stored run at `interfaces-v202` is
640 by 480, and where a passage stated at this pin says 640 by 480 of the stored runs, a later scenario with a `screen` line has
its own size, `PresentationLoad.width` and `height`. The pointer's space (section Input, "The mouse") and the edges of section 9,
"Edge and key scroll", are stated with that line.

The music (section 4.8, "Music", and the passages that point to it) is stated at `interfaces-v249` and `reference-traces-v119`, presentation 1.20, where the presentation asks for its music with `MusicCalls` (`specs/presentation-music.md`); that statement replaces this spec's earlier one of the game's own use of the music slots. The pin above holds for the rest of this spec.

Judged against the kit tags `interfaces-v202` and `reference-traces-v103`; `kit:interfaces/host.h` version 3.2. The pair moves when the maintainer merges (the tag is set at merge).

## 9. Appendix: where the interface reads input (informative)

This appendix is non-normative. It lists what the game's interface does with the events and the key state of section Input (`kit:docs/ui-log.md` records its effects). These are rules of the presentation specs, listed as the states the host provides; nothing here is a rule for the host, whose obligation is only that the state is available at the stated moments.

#### Which mouse event the interface takes

The host's part is the queue, the latest move and the delivery of one mouse event in each frame ("The mouse", "One event for each frame"); which event of the queue the interface takes is this rule. Let `E1` be the oldest queued event, or the latest move when the queue is empty. When the queue is not empty and a menu or dialog layer is on top, that layer removes `E1` from the queue and keeps it as its own event of the frame if `E1`'s position is inside the layer's own rectangle or `E1`'s `buttons` field is 0; otherwise it leaves it. Let `E2` be the oldest queued event, or the latest move, after that. The battle view's event of the frame is: the oldest queued event, removed (the latest move when the queue is empty), when `E1` and `E2` have the same type (only the types are compared: move, left press, left release, and so on); otherwise `E1` when `E1` is a left or a right release; otherwise `E2`, which then stays queued and is read again in the next frame.

#### Click or box

The host's part is the timestamps of section Input. A left press at time `p` and its release at time `r` in ticks are a click when `r - p` is under 25 and the ground position under the cursor, in the frame before the release, is less than 32 world units from the ground position under the press on each axis; a box otherwise (this is the rule of `kit:docs/ui-log.md`, "A click or a box", the stamp being the time above).

#### Where the interface reads modifiers and key state

Every place the game's interface reads a modifier or another key state is in the lists below. "Event" means the `buttons` bits of the mouse event the game acts on; "polled" means the key state, read when the place is reached.

**Carried by the mouse event** (Shift 0x04, Ctrl 0x08):

1. **Shift, the queue bit.** The `queue` field of a group command (`kit:docs/commands.md`) is the Shift bit (0 or 1) of the
   battle view's mouse event of the frame in which the command is made, whatever kind of event that is (a move included). A left
   press that gives an order in an order mode, a right press that gives an order in the right-click interface (interface type 1)
   and a left press that places a building are *queued* orders when the event has Shift: **the event is the press**. The same
   bit is read for the order-panel buttons (stop, the standing move and fire orders, activate and deactivate, cloak on and off),
   for Ctrl+D when it issues self-destruct rather than cancelling it, and for the console's order commands, whose event is the
   frame's, whatever it is.
2. **Shift, the mode stays.** After such a left press with Shift in the event, the order mode (the cursor and the building to
   place) stays, and the next click gives the next order. The mode ends in the first battle frame in which the *polled*
   Shift is not held. Without Shift in the event the mode ends with the click.
3. **Shift, selecting by click.** A click that selects (a left release that is a click, as in "Click or box", over one of the
   player's own units) *toggles* that unit's selection when the event has Shift, and replaces the selection when it has not.
   **The event is the release.** A toggle that selects a unit also makes it speak.
4. **Shift, selecting by box.** A box (a left release that is not a click) selects, with Shift in the event, by toggling every
   selectable unit of the player inside the box (a selected unit is deselected, an unselected one selected), and replaces the
   selection otherwise. **The event is the release.**
5. **Ctrl, mouse scroll.** In the default interface (type 0), a right press with the pointer in the main view and Ctrl in the
   event starts a scroll by the mouse: the pointer is moved to the middle of the screen (320 240 in the 640 by 480 display) and
   the cursor is hidden. In each frame after that the camera's scroll is set to `(d + s) * 16` on each axis, with
   `d = (p - middle) / 4` (integer division, truncating toward 0), `p` the position of that frame's mouse event (the latest
   move when the queue is empty) and `s` the camera's scroll divided by 16
   as the step before left it (for the first step, the scroll at the press), and the pointer is moved back to the middle.
   The step's scroll is held on each axis from 0 to the playable size less the view's size (512 by 416 at 640 by 480;
   `kit:docs/view.md`, `playWidth`, `playHeight`), and `s` is that held value divided by 16: what moves the camera after the step
   in the same frame (the arrow keys, a screen shake) does not enter the next step's `s`. The frame that takes the right
   press only starts the scroll; the first step, and so the first move of the `terrain` item, is in the frame after it (in a
   stored run an event is taken at the start of the frame after the one that queued it, "Key state": in `view-fog-edges` the
   press queued at tick 8 is taken in the frame of tick 9, whose item is still at `864 176`, and the item first moves at tick
   10).
   In a test-mode run the game's own move of the pointer is no mouse event and does not change the latest move, so the
   same `p` scrolls again in each frame until the next event (`view-fog-edges`: after the one move to `340 260` at tick 9,
   the `terrain` items of ticks 10, 11 and 12 are at `944 256`, `1024 336` and `1104 416`; at tick 17 the sum gives a `y` below
   0 and the item is at `304 0`). Outside a test-mode run the latest move may follow the game's own move of the pointer; no
   stored run shows that.
   The scroll ends in the first frame whose mouse event has no `RIGHT` bit (that frame still scrolls); the pointer is then moved
   to where the mouse event was at the press and the cursor is shown. Without Ctrl, the right press clears the selection.
6. **Buttons held.** A menu control stays in focus while the last mouse event the menu took has `LEFT` or `RIGHT` in its
   `buttons`; the same two bits end a drag of a slider or a list. A mouse event whose `buttons` is not 0 and whose position is
   outside the top layer is not taken by that layer ("Which mouse event the interface takes"), so Shift or Ctrl held changes which layer takes an event
   outside its rectangle (Q6.15).

**Polled:**

7. **Shift**
   - ends the order mode that "the mode stays" kept (item 2);
   - makes a click on a build-menu button (or on a unit's build-queue button) order 5 units instead of 1 (the left click adds, the right click subtracts);
   - with the camera-follow option on, the camera follows the selected units in turn, a unit for each 90 ticks counted; the count stops
     while Shift is held;
   - draws the orders of the selected units over the main view while it is held;
   - is read when a key press is handled: `Alt`+digit recalls a control group and **with Shift keeps the units already selected** (without it
     the selection is replaced by the group); `Ctrl`+letter selects the units of a category and **with Shift adds them** to the selection;
     F1 (the press 226) with Shift tracks the unit under the cursor in the unit-information window and without Shift opens the window;
     F2 (227), and Tab (9) outside the multiplayer rules, with Shift track the unit under the cursor in the builder window and
     without Shift open the in-game options (under the multiplayer rules, game type 3 (`kit:docs/sim-events.md`, Terms), Tab toggles the tab menu instead);
   - in a menu, makes Tab (the press 9) move the focus to the other neighbour of the focused gadget than the one it moves to
     without Shift;
   - on the main menu's intro button (frontend): the intro movie loops when Shift is held (the polled state at the click).
8. **Ctrl**, polled when a key event is translated ("Key presses"): Ctrl makes the function keys and the digits and letters their
   Ctrl presses. `Ctrl`+digit `n` (the presses 197 to 205 for the digits 1 to 9) makes control group `n` of the selected units
   (the units now in group `n` are the selected ones, and every other unit of that group leaves it: records `group` of
   `kit:docs/ui-log.md`). `Ctrl+F5` to `Ctrl+F8` (presses 210 to 213) save the camera in slot 0 to 3, and `F5` to `F8` (230 to 233) restore it.
   `Ctrl+F9` (214) saves a screenshot in every state: it is taken before the battle view or a menu reads keys. `Ctrl+F10` (215),
   when a debug option is set, starts the capture of the frames as a movie, and stops one that is running.
   `Ctrl+A` (170) selects every idle unit, `Ctrl+S` (188) every visible unit of the player, `Ctrl+Z` (195) every unit of the types
   already selected, `Ctrl+D` (173) toggles self-destruct, and the other letters except `Ctrl+C` select the units of
   the category the unit definitions name for that letter (`Ctrl+C` does so for the commander's category and finds the
   commander).
9. **Alt**
   - decides what a digit press (49 to 57) means when it is handled: with Alt held it recalls control group `n`, and without
     Alt it opens page `n` of the build menu. A game option swaps the two meanings (`ui-groups` has the option off; `ui-groups-switchalt` turns it on with the chat line `+switchalt`, `specs/presentation-interface.md` 4.7);
   - lets the hotkeys of the gadgets of a menu work while a text field has the focus (a text field with the focus ignores them
     unless Alt is held), and, while Alt is held, hands the text field no typed key.
10. **Space** (32), held, slides the score panel (the multiplayer one) and the status panel into view and, released, out of
    it. The score panel ignores Space (it slides out) while a text field has the focus, and while bit 0x80 of the visual options
    is set it is in view whatever Space does. The status panel ignores Space when the local team's entry of the team table has the
    value 3 (and the game has a local team).
11. **The four arrows** (37 to 40), held, scroll the camera in the direction of the arrow, unless the chat dialog is the top
    screen ("Edge and key scroll").

#### Edge and key scroll

The host's part is the pointer position and the arrow keys' events of section Input. In each frame, the camera moves by `min(scrollSpeed * frameTime, 128)` pixels in each direction asked (`kit:docs/presentation-interface.md`, section 2, `frameTime`), where `frameTime` is the frame time the core passes (`specs/engine-play.md`, 4.11, "Scrolling"; the core passes it by the same rule at every frame, and the frames where the module scrolls by 0 whatever it holds are the module's, `specs/presentation-battle.md`, "Edge and arrow scrolling") and `scrollSpeed` is the scroll-speed setting (default 32) and the direction is asked by an arrow key that is held (and no chat) or by the pointer at an edge of the screen, as `specs/presentation-battle.md`, "Edge and arrow scrolling", gives them: on the 640 by 480 screen `x` 0 for left, `x` 639 for right, `y` 0 for up and `y` 479 for down; on a screen of another size, which a scenario's `screen` line gives (`kit:docs/scenario-format.md`, section 3.7), which positions count as its edges is the module's choice (Unrecorded). The host's part, the pointer in the screen's space, is the same at every size. Left wins over right and up over down. A camera moved this way stops following a unit. A pointer outside the screen reaches the module as the platform reports it, mapped into the screen's space ("The mouse"); no stored pointer lies outside the scenario's screen (`kit:docs/ui-log.md`; `kit:docs/scenario-format.md`, section 3.7), so what the module makes of one is not judged (Unrecorded).
