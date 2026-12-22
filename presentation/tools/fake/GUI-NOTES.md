# The made-up GUI data of the in-game panels and dialogs

Plug-ins (all in `tools/fake/`, run after `base` in this order: `gui_gaf`, `gui_layers`, `gui_palette`, `gui_units`; `_guikit.py` is their
shared helper):

| File | Writes |
|---|---|
| `gui_layers.py` | `guis/*.GUI`: `ARMMAIN2 CORMAIN2 ARMGEN ARMCOM1 ARMCOM2 ARMCOM3 ARMLAB1 ARMLAB2 ARMCA1 CORFMD1 ARMOPT PREFS SPEEDSRT VISUALRT EXITMENU YESORNO TABMENU SHARE TALK` |
| `gui_gaf.py` | the entries of `anims/commongui.gaf`, `armcom1/2/3.gaf`, `armca1.gaf`, `armlab1.gaf`, `corfmd1.gaf`, `armopt.gaf`, `talk.gaf`, and both fonts (`hattfont11.gaf`, `hattfont12.gaf`: 256 glyph frames) |
| `gui_units.py` | the abilities, `BMcode`, `YardMap` of the unit types the pages show, and the 17 unit types the build pages name that no list shows |
| `gui_palette.py` | `C[17] = 82`, `C[20] = 84` (wraps `common.guipal`, which `palette.py` calls in its `finish`) |

Check: `python3 -I fake/build_all.py DIR && python3 -I fake/_selfcheck_gui.py DIR` (a small model of the widget kit of interface spec 4.3 that
reads the files back and draws 15 first full draws, 10 second passes (the order bits of 4.4.3 from the FBI files, the opener's texts), the two
main layouts' pixel hashes and the first current gadget of four dialogs, and compares them with the stored lists: all equal).
`_selfcheck.py` is unchanged (its six `root box` failures exist without these plug-ins too).

## The file format

A `.GUI` file is a TDF: one top-level section `[GADGET<n>]` for each gadget, the panel first; the common keys (`id assoc name xpos ypos width
height attribs colorf colorb active commonattribs`) are in the section's `[COMMON]` subsection (spec 4.3.1: "the keys below `[COMMON]`"),
the kind's own keys (`text quickkey stages grayedout panel crdefault escdefault defaultfocus itemheight maxchars range knobsize link`) in the
section itself. `active=1` is written for every gadget (a missing key reads 0: not drawn). Every gadget that is not meant to share a group has
a group of its own (no gadget uses `assoc` 0).

## What every layer was read from

Positions, sizes and texts are those of the stored items of the layer's **first full draw** (items come in gadget index order; a button's text
is the glyph run after its sprite; a gadget's top left is the sprite's area top left; a sprite's origin less the gadget's position is the
frame's offsets). `# choice` marks what no list determines.

| Layer | Panel | Stored frames | Gadgets, in index order (name x y w h; kind/attribs; group) |
|---|---|---|---|
| `ARMMAIN2`, `CORMAIN2` | 128 x 352, xpos 0, ypos -352, `panel=ARMPAN2` / `CORPAN2` | `ui-click-select` 2, 4; `ui-antinuke-range` | none |
| `ARMGEN` | 128 x 352, ypos -352, `panel=ARMPAN` | `ui-click-select` 26 and 37, `ui-score-panel` 264, `ui-scroll-groups` 305, 655, `view-follow-structure` 16, `view-overlays` 134, 201 | `ARMORDERS` 3 4 58 18, `ARMBUILD` 65 4 58 18 (radio 0x10, group 1); `ARMMOVE` 5 247, `ARMSTOP` 64 247 (plain), `ARMPATROL` 64 282, `ARMATTACK` 5 317, `ARMDEFEND` 5 282 (54 x 30, toggles 0x40, group 2); `ARMFIREORD` 6 35, `ARMMOVEORD` 6 59, `ARMONOFF` 6 92 (113 x 21, cycle 0x100, groups 3, 4, 5); `ARMCAPTURE` 64 207, `ARMRECLAIM` 5 172, `ARMREPAIR` 5 207, `ARMLOAD` 64 317, `ARMCLOAK` 6 116 (cycle, group 6), `ARMBLAST` 64 317, `ARMUNLOAD` 64 172. Quick keys: `o b m s p a g f v x c e r l k d u` (spec 4.4.3) |
| `ARMCOM1` `ARMCOM2` `ARMCOM3` `ARMCA1` `ARMLAB1` `ARMLAB2` `CORFMD1` | 128 x 352, ypos -352, `panel=ARMPAN` (`CORPAN` for CORFMD1) | `ui-click-select` 16, `ui-score-panel` 204 and 214, `view-bars-builds` 22, `ui-build-menu` 16, `ui-antinuke-range` 3612 | `<P>PREV` 8 222 45 17, `<P>NEXT` 72 222 (plain, groups 7, 8); the six slots (0,27) (64,27) (0,91) (64,91) (0,155) (64,155), 64 x 64 (`ARMROCK` 65 wide), `attribs` 0x20 (bottom text: the `+1` count), `commonattribs` 4 (build button; `CORMAKEANTI` 8, stockpile), group 9, named after the unit type; an empty slot is `igpatch` with `grayedout=1`; then `<P>ORDERS <P>BUILD <P>MOVE <P>STOP <P>PATROL <P>ATTACK <P>DEFEND <P>BLAST` as on ARMGEN. The slots are `ARMSOLAR ARMWIN ARMESTOR ARMMSTOR ARMMEX ARMMAKR` (COM1, CA1), `ARMLAB ARMVP ARMAP ARMSY ARMLLT ARMRAD` (COM2), `ARMSONAR ARMTIDE ARMUWES ARMUWMS ARMUWMEX ARMFMKR` (COM3), `ARMCK ARMPW ARMROCK ARMHAM ARMJETH igpatch` (LAB1), `CORMAKEANTI` + 5 `igpatch` (CORFMD1). `ARMLAB2` (six empty slots) is a choice: the spec says it exists (4.4.1) and no list shows it |
| `ARMOPT` | 128 x 352, ypos -352, `escdefault=OK`, `defaultfocus=OK` | `ui-dialogs` 29, 33 | picture `OPTBG` 0 0; `OK` 14 291 `Resume`, `SAVEGAME` 13 64 `Save Game`, `PREFS` 13 105 `Options`, `EXIT` 13 231 `Exit`, `MISSION` 13 147 `Briefing`, `LOADGAME` 13 22 `Load Game`, `HELP` 13 189 `Help` (96 x 31, attribs 2, no file keys: every key is the first free letter of the text, as the stored underlines show, `Settings` takes `t`) |
| `PREFS` | 128 x 354, ypos -354, `defaultfocus=PREV` | `ui-dialogs` 33, 36 | picture `IGOPT` 0 2; `SOUND` 13 24 `SOUND`, `SPEEDS` 13 108 `INTERFACE`, `VISUALS` 13 150, `PREV` 13 251 `OK`, `CANCEL` 13 293 `Cancel`, `MUSIC` 13 66 `MUSIC` (96 x 31; the four panel buttons radio 0x10, group 10) |
| `SPEEDSRT` | 150 x 352 (merged at dx 128, dy 1) | `ui-dialogs` 36 | picture `SPEEDSRT`; `GAME` 13 24, label `Game` 13 8; `SCREEN` 13 63, label `Screen Scroll` 12 45; `TXTSCROL` 13 180, label `Text Delay (secs)` 13 164; `LEFTCLICK` 13 219 (`Left Click|Right Click`, 2 stages); label `Button Interface` 13 202; `RESTORE` 13 269 `Restore Defaults`; `UNDO` 13 304 `Undo Changes` (120 x 20); labels `Unit Chat` 13 84, `Text Lines` 13 126; `MAXLINES` 12 142; `UNITCHAT` 13 101 (`Off|Medium|Full`). Sliders 120 x 16, attribs 1 |
| `VISUALRT` | 150 x 352 | `view-shadow-again` 31 | picture `VISUALSRT`; label `Shading` 13 47; `SHADING` 13 63 (`Off|On`); label `Antialias` 13 91; `ANTI` 13 108; `GAMMA` 13 24; label `Gamma` 13 8; `RESTORE`, `UNDO` as above; label `Shadows` 13 135; `BSHADOWS` 13 152 |
| `EXITMENU` | 150 x 155, xpos 0 | `ui-dialogs` 96 | `MAINMENU` 16 20 `Exit to Menu`, `EXITGAME` 16 50 `Exit Game`, `CANCEL` 15 123 `Cancel`, `RESTART` 15 81 (`active=0`, no text: the opener makes it active with `Restart`) (120 x 20) |
| `YESORNO` | 400 x 100 | `ui-dialogs` 108 | `CHOICE1` 80 55 `Yes`, `CHOICE2` 225 55 `No` (96 x 20), label `TITLE` 20 25 360 20 centred `Title` (centre 200 gives the stored x 188 and 76) |
| `TABMENU` | 510 x 33, xpos 130, ypos 447 | `display-tab-menu` 14 | `OPTIONS` 8 6 `Options Menu`, `SHARE` 255 6, `ALLIES` 132 6, `CONTROL` 379 6 (120 x 20). No `CANCEL` (see questions) |
| `SHARE` | 233 x 396, xpos 324, ypos 51 | `ui-share-chat` 19, 20, 40, 41; `ui-held-timers` 179 | label `TITLE` 64 14 `TRANSFER RESOURCES`; `CANCEL` 65 348, `OK` 65 312 (96 x 31); slider `METAL` 49 188, label 49 173; `ENERGY` 49 222, label 48 207; `SHARUNIT` 53 246 (`Chosen Units|Chosen Units`, attribs 0x4000); labels `METAL#` 174 191, `ENERGY#` 175 223 (texts `METAL#` / `ENERGY#` until the opener writes `0`); list `PLYRLIST` 39 59 133 x 96, `itemheight` 15; label `Select Player:` centred; `MAPINFO` 53 271; vertical slider `PLYRBAR` 176 56 16 x 105 (the same group as the list; layout gives bar y 66, h 85) |
| `TALK` | 512 x 33, xpos 128, ypos 447 | `display-chat-dither` 14 to 16, `ui-share-chat` 54 | picture `console` 2 0; input `TALK` 16 7 350 x 19 (attribs 1, `colorf` 15: the stored text is `sprite_lit` row 15); stage button `OPTIONS` 375 6 `Options` |

### The gadget names the spec's rules need

* the pages: `ORDERS BUILD MOVE STOP PATROL ATTACK DEFEND FIREORD MOVEORD ONOFF CAPTURE RECLAIM REPAIR LOAD CLOAK BLAST UNLOAD` (found by `contains`), `<O>PREV`, `<O>NEXT`, unit-type names, `CORMAKEANTI` (stockpile mark);
* `ARMOPT`: `PREFS EXIT OK LOADGAME SAVEGAME HELP MISSION` (`OK` is the `escdefault`); `PREFS`: `SOUND SPEEDS VISUALS MUSIC PREV CANCEL`;
* `SPEEDSRT`: `GAME SCREEN MAXLINES TXTSCROL LEFTCLICK UNITCHAT UNDO RESTORE`; no gadget is named `MAXLINESTEXT` or `TEXTSCROLLTEXT` (frontend D-Q3);
* `VISUALRT`: `GAMMA SHADING ANTI BSHADOWS UNDO RESTORE`; `EXITMENU`: `MAINMENU EXITGAME RESTART CANCEL`; `YESORNO`: `CHOICE1 CHOICE2 TITLE`;
* `TABMENU`: `OPTIONS SHARE ALLIES CONTROL`; `SHARE`: `METAL ENERGY METAL# ENERGY# PLYRLIST SHARUNIT MAPINFO OK CANCEL`; `TALK`: `TALK`.

## The GAF files

A frame is (w, h, x offset, y offset); the offsets of a gadget's own picture are the item's origin less the gadget's (x, y). Frame counts follow the
selection rules of 4.3.7:

* order buttons (`ARMMOVE` ... `CORBLAST`, `ARMORDERS`, `ARMBUILD`, `ARMPREV`, `ARMNEXT`, unit buttons): 3 frames (released, pressed, grayed `B + min(n - 1, S + 2)`); the lists show frames 0, 1, 2. `ARMFIREORD`, `ARMMOVEORD`: 6 frames (frame 5 grayed: `n - 1` of a cycle button, `ARMFIREORD:5`; 3 is the mixed value); `ARMONOFF`, `ARMCLOAK`: 5 (`:4` grayed). `CORMOVE` frame 2 is 55 wide (`CORFMD1` item `5 247 60 277` against the gray border `5 247 59 277`).
* `igpatch`: 1 frame, 64 x 64, offsets (171, 142) (the same in every slot of the lists).
* `BackTile` 9 frames 64 x 64; `LISTBOX` 9 frames 16 x 16; `SLIDERS` 20 frames (vertical 0 to 9: 16 x 16, 16 x 16, 16 x 16, 10 x 1, 10 x 3, 10 x 1, ends 16 x 10; horizontal 10 to 19: 16 x 16 x 3, knob 10 x 10, ends 9 x 16; the pressed frame of an end is the next one: `SLIDERS:19`); `stagebuttn1` and `stagebuttn2` 5 frames of 120 x 20 (`n - 2 = 3` is the pressed frame the lists show), `stagebuttn3` 6, `stagebuttn4` 7 (choice); `BUTTONS0` 28 frames in groups of 4: the groups the lists use are B 8 (120 x 20), 12 (96 x 20), 24 (96 x 31), the other four are sizes no stored button has (choice); `CHECKBOX` 8 frames (choice).
* generic entries (`BackTile LISTBOX SLIDERS stagebuttn* BUTTONS0 CHECKBOX`) are written with offsets that are not 0 (w/2, h/2): the lists name their frames `...:0,0`, which only a frame whose file offsets differ has.
* `IGOPT` 128 x 352, `SPEEDSRT` and `VISUALSRT` 149 x 354 (areas `128 1 277 354`: 149 wide, only the bottom edge is the target's), offsets (320, 240); `OPTBG` 128 x 352 (320, 240); `console` (`talk.gaf`) 508 x 32, offsets (319, 240) (area `2 0 510 32`).
* `ARMPAN`, `CORPAN`: 128 x 352. `ARMPAN2`, `CORPAN2`: the real pixels, copied from the `picture @ARMMAIN2.GUI` / `@CORMAIN2.GUI` line of `ui-click-select` / `ui-antinuke-range` (the layer target is exactly the frame; `_selfcheck_gui.py` checks HB of the frame: `471347fa79a62c47`, `447cac27febf6beb`; no pixel is 9, the transparent index). Every other picture's pixels are a flat colour.
* `LIGHTBAR` is `base`'s entry; `gui_gaf.finish` extends it to 3 frames when it has fewer (spec 4.8.3 draws its frame 2).
* Fonts: both fonts have 256 frames; the codes the stored lists draw (on the layers and unclipped on `screen`) have the widths, heights and offsets the lists show (the y offset in the file is the displayed one plus the height of frame 73: 12 for `hattfont12`, 10 for `hattfont11`, so LH is 14 and 12); a space is 7 wide in both (the gaps of the stored strings). The other codes are made up (`_guikit.glyph_default`). This replaces `base`'s font entries (which had the small font's frame 73 at the default 14 because `I` of the small font is drawn only on layers).

## Units (`gui_units.py`)

Abilities are FBI keys (spec 4.4.3), derived from the stored pages (the comments in the file say which frame). `BMcode` 1 for mobile units; `YardMap`
`o` x 27 for `armsolar`; the 17 build-page names that no list shows (`armrock armham armjeth armwin armestor armmstor armmex armmakr armvp armap
armsy armsonar armtide armuwes armuwms armuwmex armfmkr`) take the place of filler definitions (the nearest filler below the next fixed name,
from the last name to the first), so every stored definition number is kept and `ARMWIN` is 135 as the spec says (4.4.7 example 7.6). They are
needed because a build button of a page other than the first is grayed when its name is no unit type (4.4.5, step 7): all the stored buttons of
`ARMCOM1..3`, `ARMLAB1`, `ARMCA1` are not grayed. `Name`, `BuildCostMetal`, `BuildCostEnergy`, `Description` of `armpw armsolar armck armwin` are the
hover texts of the stored bottom panel (`Peewee  M:53 E:697`, `Infantry Kbot`, `Solar Collector  M:145 E:760`, `Produces Energy`, `Construction
KBot  M:120 E:2410`, `Tech Level 1`, `Wind Generator  M:52 E:509`).

## Palettes

`palettes/guipal.pal` (written by `palette.py` with `ctx.guipal`) makes `C[0..20]` = `0 4 2 6 213 5 203 85 90 9 233 32 211 253 194 255 16 82 18 19 84` against
the retail battle palette: every number the specs name (C[0] 0, C[2] 2, C[4] 213, C[7] 85, C[8] 90, C[9] 9, C[10] 233, C[12] 211, C[14] 194,
C[15] 255, C[17] 82, C[20] 84) comes out (checked with the spec's rule, lowest index on a tie).

## Choices the lists do not determine (all marked `# choice` in the code)

1. `defaultfocus=OK` (ARMOPT) and `PREV` (PREFS). With the key empty the spec's rule (4.3.3 step 6: the "next" step from the panel by row-major keys) gives `MISSION` and `VISUALS`; the stored selection boxes are on `OK` and `PREV`. `TABMENU` (OPTIONS) and `EXITMENU` (MAINMENU) come out by the rule with no key.
2. File quick keys that make the stored underlines: `ANTI` (VISUALRT) has `quickkey=c` (stored `Ca`, the line under the `a`: `C` is held by a gadget laid out after `CANCEL`), `UNITCHAT` (SPEEDSRT) has `quickkey=o` (stored `OK`, the line under the `K`). In the real files some gadget holds those letters; which one is unknown.
3. `Game` is the whole text of the first label of SPEEDSRT (the stored run is `Game`; a longer text in a narrower label draws the same).
4. `SHARUNIT` / `MAPINFO` read `Text|Text` with attribs 0x4000 so that stage 1 shows the same words (frame 41).
5. Frame counts above, the `BUTTONS0` groups the lists do not use, `CHECKBOX`, the glyphs no list shows, `ARMLAB2`, the unit footprints of the new types, the `YardMap` of `armwin` (`y` x 16).

## Open questions (spec sections)

* 4.3.3 step 6 and 4.8.2/4.8.3: see choice 1; the sentence "starts on its lowest button (y 291), the first one below the panel's own position" does not follow from the keys of 4.3.10.
* 4.3.11: see choice 2 (which gadget holds `c` in `VISUALRT` and `o` in `SPEEDSRT`).
* `TALK.GUI` (4.7 chat line): the stage button `Options` is drawn in the full draw of frame 14 and in no later redraw of the layer (frames 14 to 30 draw the picture, the input and its caret only): who makes it inactive is not in the spec (the file says nothing, so the module must).
* `TABMENU.GUI`: 4.8.5's table lists a `CANCEL` gadget that no list shows; none is in the file (an inactive one would be the Escape gadget).
* 4.4.5 step 2: "gadget `BUTTON` + 4": with the panel as gadget 0 and `PREV`, `NEXT` first, the first slot is gadget 3, so a download entry's `BUTTON` 0 is not gadget 4 in these files (Unrecorded).
* The `@FLIPSURFACE` hash of the options panel (`pixels FLIPSURFACE`, 4.8.3) is a function of every picture's pixels (BackTile, OPTBG, BUTTONS0, the glyphs): it cannot match with made-up pictures.
