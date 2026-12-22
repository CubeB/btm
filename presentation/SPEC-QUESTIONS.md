# Questions on the presentation sound spec and kit

Each entry gives what the spec or kit says, what the stored data shows (read from `reference/presentation`,
`reference/sounds` and `reference/ui`), and what the module does meanwhile. I replayed all 104 recordings through a
local host of my own (node, the recordings' frames, synthetic game files), so the evidence below is from the stored
data and not from a gate verdict (see question 1).

## 1. The gate answers every request with an error

Requests `req1` to `req6` (the module, a probe module that only makes `FrameBegin` and `FrameEnd`, and a 283-byte
module with no imports) were all answered `{"error": "the gate stopped with an error", ..., "reason": "unknown"}`,
within one to three minutes. `docs/presentation-gate.md` says an `error` with reason `unknown` is a fault of the host.
So no file-reading assumption of the module (questions 8 and 9) has been checked against the real game files, and no
verdict is available. Is the gate up for this task?

## 2. (CLOSED) Which frame holds the stop at the match load

Closed by spec 4.8 (interfaces-v141): a session whose `PresentationLoad.map` is empty starts at the menus and makes no `StopAll` at
frame 2 (it makes `Loop` "BGM" at frame 3); a session with a map makes the `StopAll` at frame 2. Implemented.

## 3. The speech step comes one frame after the events that queue the line

Spec 4.1, step 3: the speech queue steps after every event of the frame. The stored data has the line played by the
next frame: `combat-deaths`, the `SIM_EVENT_UNIT_SPEECH` of tick 36 is in frame 39 (tick 36), and its `play_file` is
counted in frame 40 (stamp 36); the same one-frame delay at ticks 433, 700, 730 and so on. The module steps the queue
at the start of each frame, before that frame's inputs and events, with the tick counter as the frame's ticks left it
(`tick - steps`). With that rule `long-great-divide-2p` (2,900 requests) and `skirmish4-long` (4,178) are equal in my
replay.

## 4. Input: when the interface acts

Characters and mouse events act one frame after the frame that holds them (a click's `SelectMultipleUnits` is counted
in the frame after the button's release, and the select line it queues is played one frame after that); key events
(virtual keys) act in their own frame, on the key's release for a control group digit and for F5 (`CreateSquad` and
`SelectSquad` are counted in the frame of the digit's `key up`). The spec says the frame of the event that completes
the action. The module follows the data. Is this the intended rule?

## 5. Scripted `order` commands ask for `addbuild`, and the recording has nothing of them

`ai-antinuke-intercept` (2), `ai-antinuke-pair` (6), `orders-weapon-build` (1), `ui-antinuke-range` (1) and the second
of the two `ADDBUILD` of `sensors-los-off` tick 800 are the sounds of scripted `qbuild` orders (a silo's or a launcher's
stockpile, or another player's factory). There is no sim event of kind 23 and no change in the view at the tick (checked
field by field for `ai-antinuke-pair` ticks 19 to 21). For a factory of the controller's the order does show in the view
(a queue order of kind 12, `created` = the tick), and the module asks for `addbuild` when one appears and no click or
`SIM_EVENT_BUILD_QUEUE_SOUND` has asked for it: that makes `orders-air`, `orders-factory`, `units-transport` and
`quad-lava-highground` equal. The others cannot be told apart from silence. Where does the module learn of them?

## 6. `+iwin` and `+ilose` ask for `MessageArrived`

`console-iwin` (tick 30) and `console-ilose` (tick 30, after the commander's `xplonuk4`) have a `MessageArrived` and no
event of kind 13, 22 or 33 (the one event is a unit speech at tick 1). Spec 4.7 says a line from a console command
asks for nothing. Is the line the end-of-game announcement, and if so what in the frame tells the module? (The last
frame of `console-iwin` is before the match's end, so `endFlags` is not yet set in it.)

## 7. Sounds of the last tick, after the last frame

Nine scenarios have a `tail` row with sounds (`conditions-dark-side`, `console-ilose`, `console-iwin`,
`edges-targeting-lead`, `load-targets`, `mission-defeat-passes-x`, `orders-guard-attacked`, `save-targets`,
`ten-lava-run`): the events of the final tick(s), which no frame carries (dark-side: the last frame is tick 3199, the
sound is `SIM_EVENT_SOUND_AT` of tick 3200). The module has no input from which to ask for them. Does the gate leave
the tail out for a module, as it does for the three sounds of `ui-dialogs`?

## 8. Unit definitions: the index and the file

Spec 4.6 reads the unit definition's file, and `ViewUnit.unitDefIndex` is an index. Nothing in the spec or the kit says
which file is index `i`. The module takes the `i`-th entry (from 1) of the listing `FindFirst("units\*.fbi", fd, -1, 1)`
(the disk first, then the archives, as `reference/files/listing.json` shows), which fits `ARMCOM` 34, `ARMLAB` 68 and
`ARMPW` 95 only if the listing is in the archives' order. Is it right? The same goes for the layout of `fd` (the module
reads the name at byte 44, as a `WIN32_FIND_DATA`, and the directory bit at byte 0) and for the path separator (the
module uses `\`; `units/core.fbi` fails in `reference/files/lookup.json`).

## 9. The TDF fields

The module reads `[name] { key=value; }` with `//` and `/* */` comments, trims the key and the value, and ignores
nested sections for the fields of a record (`depth` 1). Are the values of the sound files in `sound.tdf` without
extension (the spec's `.WAV` is added), and does a category lack `<name>` while having `<name>1`? (The spec reads
`<name>`, `<name>1`, `<name>2`, ... until one is missing.)

## 10. The shared view stream

Spec 4.6: the file of a speech line is `(r * n) / 32768` of a draw `r` of the stream shared with the battle view's
particles and screen shake. This part draws only for speech, `SIM_EVENT_FORCES_DESTROYED` and `SIM_EVENT_PLAYER_LEFT`,
so `r` differs from the reference's whenever another part drew before, and a category with more than one file of a
kind may give another file. `interface.View` therefore cannot be right either. No stored scenario shows a category with
two files of a kind that I could find, so this is unobserved.

## 11. The camera and "drawn on the screen"

The sound part needs the camera scroll (spec 4.5) and the set of units the battle view drew (spec 4.6). Both belong to
the battle view's spec, which is not in the kit. The module centres the camera on the viewer's first unit at the first
frame with a view, clamped to `[0, map size - 544]` (this gives the stored `scroll` record at tick 1 of every skirmish
scenario), moves it for the minimap and the camera places, and takes a unit as drawn when its position, less half its
height, is within the 512 by 416 view. The four mission scenarios whose first `scroll` is not at a unit
(`mission-build-unit`, `mission-defeat-passes-x`, `mission-passes-z`, `mission-radius`) differ in the volume of off
screen sounds (-1585 against -585). Where does the mission camera start?

## 12. The interface's controls

The spec lists the sounds of 4.7 without the controls' places. The selection (a click within 16 pixels of an own unit,
a box of own units), the build menu's buttons (`y` 155 to 219, `x` below 128), the placement, the command characters
(`a p m d s` with a selection), the share dialog's three buttons (`x` 400 to 480, `y` 295 to 345, 366 to 392) and the
frontend's six controls (`frontend_click`) are read off the recordings. `ui-dialogs` (the F2 options and exit menus,
`Panel`, `Options`, `Exit`) is not done: its 14 sounds do not follow from the spec's rows without the dialogs' layout.
Is there a spec of the in-game interface and the frontend to read?

## Gate still answers `error` (reason `unknown`)

Third session: req1 (`all`) and req2 (`tier`) with the module built from the merged spec's branch (passes `wasm_fuel.py --check` and `wasm-tools validate`) were answered `{"error": ..., "reason": "unknown"}` again, so no verdict on any scope is available. The earlier probe modules (empty frames, no imports) got the same, so it is not the module as far as I can tell. Not a spec question; recorded because nothing further can be checked against the gate.

## 13. Gate verdicts of the fourth session: the sound scope and two gaps the gate judges

Verdicts (sound scope, first difference in name order): `all` (req1): `ai-antinuke-intercept`, frame 23, tick 20, `count`
(the two scripted `qbuild` orders at tick 20, question 5: the stored event log has no event at tick 20, only the `tick`
digest line, and the frame has no input or view change that announces them). `tier` after the fixes below (req5):
`conditions-dark-side`, frame null, item `tail` (question 7: the stored tail is one `play lasrhit2 -1585` stamped 3200,
and the last frame is tick 3199, so no frame carries the event; `Shutdown` carries nothing).

The spec says (section 4, "Scripted build-queue orders" and "The tail") that a module cannot reproduce these, and
`docs/presentation-gate.md`, "Known gaps of the recording", does not list either as left out of the comparison. So the gate
judges something the spec says no module can produce. Does the gate leave them out for the `sound` scope, or what in the
frame input tells a module of them? Because a verdict names only the first difference, scenarios after these two in name
order cannot be seen until they are decided.

Found from the verdicts and fixed (not spec questions, but the spec or the kit left them open): the record `FindFirst` fills
has no documented layout (the module now takes the first printable run holding a dot as the name, which made
`commander-death` equal); a sound category's numbered files may start at `<name>1` with no `<name>` field (the spec says
so in 4.9; the module wrongly needed `<name>` first, which made `conditions-dark-side` frame 724 equal); unit definitions
are ranked by `UnitName` as 4.9 says.

## 2b. (CLOSED) How a module knows it is in a menus run at frame 3

Closed: the empty `map` of `PresentationLoad` (spec 3 and 4.8). The old `viewSeed` 3122 test is gone.

# Questions of the battle view


## B-Q1. The text of speech line 43 and the length of a log line (4.A.7, 4.A.8 "the glyph text")

`view-bars-builds` frame 253 (and every later frame to 302) stores the log line of the construction kbot's speech line
`Construction KBot: Waiting for target area to clear` with 43 glyph items. `docs/sim-events.md`, "Speech texts", gives line 43 as
`Waiting for target area to clear.` with a final period: the 52nd character, the period, has no glyph item (the last glyph, `r`, ends at
x = 499; the period would end at 504). I first cut a line at a pixel limit (x > 500) and then at 51 characters; both broke other
lines (`long-greenhaven` frame 9104 has a longer one). The module now has line 43 without the period and no limit, which equals every stored
list. So either the table of the game has no period in 43, or lines have a width limit between 499 and the longest stored line. Which is it?

## B-Q2. The height of a build order's place in its trail (4.A.6.2, A-U25)

4.A.6.2 says the module takes the view's `y` (0) for the end of the trail of a build order (kinds 25 and 54) and records the gap
(#1604). With `y` 0, 36 of the 40 frames 27 to 66 of `view-bars-builds` differ. I take the ground height of the order's place
(`defs::ground`, the map's interpolated height, 1 at (600, 408), which is the 65536 the spec names) when the order's `y` is 0, and
all 40 frames then equal the stored list in my local replay. Is the ground height the game's rule, or only the one value the stored
frames show? (If the game's rule is another one, such as the build site's own height, the module is wrong for every other site.)

## B-Q3. `view-shadow-again`: what the menu's clicks do to the battle frame (4.C.9, 4.A.2)

Frame 31 (the first frame with items before the terrain that the page flow makes), frame 36 (the shadows switch) and frame 42
(Undo Changes) are made by the in-game options menu, which is #1288's. Two things the page leaves open for the battle part:
(a) the `set` digest of frame 42 cannot be equal for any module (7.U.C, ozgb/byte-tactics-moddable#1603: the host keys the two
`VISUALRT.GUI` surfaces by name), so the scenario is not judgeable in `battle`; (b) the `set` of frame 31 needs the exact
chain of `blit` items that the page changes make before the terrain (reads of `screen` change the layers of every battle item after
them). The spec lists their areas (4.A.2) but not their sources and targets, which `ui-dialogs` frame 36 shows to matter: my
first version of that frame had one `blit` too few (a copy of the preferences page into `SAVE UNDER`) and differed in `set`. I
made the chain of `ui-dialogs` frame 36 exact and left the shadow-menu flow of `view-shadow-again` to #1288.

## B-Q4. The view-stream draws of a frame's drawing: lightning before the exploded pieces (4.D.2.1, 4.D.6.3)

4.D.2.1 puts the lightning draws of a frame's drawing before the smoke puffs' and flames' of its exploded pieces. 4.D.6.3 says the
creations are made "each frame drawn" without a place among the stages of 4.A.2; the earlier version of my code made them before
stage 1. `view-los-off-shots` frame 152 (the first frame with lightning and exploded pieces together) showed the order of 4.D.2.1 is
the one: I now make the pieces' creations at the start of the explosion pass of stage 11, after the projectiles. Suggest saying so
in 4.D.6.3 ("at stage 11, after the projectiles").

## B-Q5. `Text` items in the gate's host (open)

The first frame with the debug text (`display-debug-overlay` 14, `ui-debug-keys` 44) and the first frame with a group digit in
`view-overlays` (21) differ in `battle` by `count`, always short by exactly the `Text` items of the frame. My replay of the same
recordings with my own host equals the stored lists. What I tried (each as one gate request, the probes use only the module's own
state): the spelling of the text, an explicit `Clip` before the text, the font name (`console`, `comix`, the side font), a different
`y`, a dummy `Fill` item to see whether the host counts items at all (it does; only the `Text` items are missing), the palette call and
a target reset before the text. Nothing changed the count. Which rule of the host drops a `Text` item? (4.A.1's rule that an item with
an empty area is dropped, and the rule that a `Text` whose box is not inside the clip is dropped, are the only ones I know; the
boxes of these texts are inside `Clip(0,0,640,480)`.)

## B-Q6. The mission scenarios (answered by the gate)

The 13 game type 1 scenarios differed at frame 4. The cause was the file `camps/useonly/<UseOnlyUnits>.tdf`: the mission's
`UseOnlyUnits` value carries a directory and an extension in some missions (and 4.B.2 does not say how the name is turned into a
file). The module now takes the base name (strips directory and `.tdf`) and tries `trim(name)` and `name + ".tdf"` as fallbacks;
all 13 are `equal` in `battle` and the four `sound` scenarios of the missions are `equal` since. Suggest that 4.B.2 says so.


# Spec questions of the battle view (fourth battle session, spec 1.10 / kit interfaces-v174, reference-traces-v88)

B-Q1, B-Q2, B-Q5 and B-Q6 above are answered by this spec (line 43 has no period and a line is not cut; the build trail takes the view's `y`;
the `Text` items count in `battle` on this kit's host; the use-only file's name) and are closed. B-Q3 is answered by the five-item list of 4.A.2.

## C-Q1. The picture memory still differs in `long-great-divide-2p` (frame 48007) and `skirmish4-long` (frame 22212)

Both differ in the `ordered` digest of `battle` at the frame where the game's memory wraps for the first time (the `armmex`'s `model`
item reads `n` in the stored list of the spec's 4.C.6a, "The two letters are judged"); my module has the item's letter as `k`, so its memory
has not wrapped there. Everything before those frames is `equal`, so the camera, the visible lists and the letters are right; what is
left is the sum of the sizes (kept pictures and shadow pictures) before the wrap: the module's is smaller than the game's by some bytes.
`view-fleet` (four wraps, 16,149 kept pictures, 8 shadow pictures) is `equal`. The spec's rules are implemented as written (4.C.6a, and the
host spec's "The picture of a model" and "Drawing a `model` item"; the shadow picture is cut by the stored kept picture since the fourth
session), and a variant that fills the faces of every kind flat in the shadow measure changed no verdict. Cannot the kit say more of 3.1c's
own log for these two runs, for instance the first 30 sizes it logs for kept pictures and shadow pictures, with the frame and the unit (the
stored values of 4.C.6a, "Evidence", are `view-fleet`'s alone)? Or is there a rule of the sizes that no stored list reaches: a model whose
extent depends on a piece the item does not list, `Turn2` of a piece with a large angle in extended precision, a face with more than four
vertices in the kept picture, a texture whose key texel decides a pixel (the cut keeps the pixel of the key index when the texel is the key)?
## C-Q1. `skirmish4-long` differs in the `ordered` digest of `battle` at frame 22212 (tick 22209)

`long-great-divide-2p` is `equal` since the fault of the module that drew no face (`formats::Piece::prim`, see the notes) was found with the
`raster-made` frames; `skirmish4-long` stays at the same frame it differed at before that fix, with an equal count of items: some item has other
content (a letter, a position or a frame number), or the order of two items. Everything before the frame is `equal`. What I checked: the frame has no
new unit or feature type; its events are of kinds the run holds hundreds of times (3, 11, 12, 27, 30, 34); the module's replay of the recording (made-up
files) never reaches the 1000 systems nor the 401 of a list at that frame (list 6 holds 400 from frame 17927 on, equal until 22212); its camera and visible
lists are right up to the frame; and the picture memory is not the cause I can name, because the frame did not move when the shadow pictures went from
all-key rows to the real ones (a change of 1 % or more of the memory's use). The spec does not mention this recording. Which item differs? The verdict
gives the digest only; the spec's evidence for rules that no list tests is `view-fleet`'s and the two letters of `long-great-divide-2p`. Can the kit
give a display list (or the first differing item) for this recording, or say which of the spec's rules marked **[S]** this run reaches?

## C-Q2. The unit panel's pages and the build menu (4.A.2, "an input event of #1288")

`ui-score-panel` frames 204, 214, 224, 236, 246, 254 and 264 hold the four `blit` items of a page change before the `terrain` item (the
panel read from `screen` into `ARMCOM2.GUI`, ..., and copied into `SAVE UNDER`), and their `battle` `set` digest needs them. The spec
lists the five items of the options menu's first page click but none of the unit panel's: which keys and controls change the page
(`.`, `,` and a release on the arrows at y 345 to 380 are what the recording shows), what the pages are (`ARMGEN`, `ARMCOM1` to `ARMCOM3`;
a ring is my guess from `ARMCOM1` to `ARMGEN` on the `,` of frame 263), and what the first page of other builders is. The module has
the commander's four pages only.

## C-Q3. The build placement (4.A.5): its validity and the order mode

`ui-build-place`, `ui-view-place` and `view-overlays` are left out from the frame of their first placement box (the definition being placed is
#1288's). The module also ends the placing mode at any click at a site, where the game keeps it while the site is refused:
`ui-view-place` has `NOTOKTOBUILD` at ticks 71, 81 and 110 and `OKTOBUILD` at 130, and in frames 86 to 98 the camera must not follow the
minimap drag of ticks 81 to 85. The build test of `specs/map.md` needs the definition's yard map and limits, which the build menu's files hold
and no document describes. Is the build test meant to be in the interface's part? The `sound` of `ui-build-place` (tick 81,
`NOTOKTOBUILD`) and of `ui-view-place` (ticks 71, 81, 110) differ for the same reason (`presentation-sound.md` has "a build site is
refused" with no scenario).

## C-Q4. The game speed slider's other requests, the score panel's and the options menu's sounds

The module makes the slider's right end (`ui-message-keys` tick 121: `Speed` 20 and the line) from one recorded drag to x 300 and calls
every drag to x 290 or more the right end; no recording gives the slider's geometry. The slider's other requests (`ui-score-panel` ticks 271)
make no `Speed` call in the module. The sounds `PANEL` and `OPTIONS` of the score panel's and the status panel's slide and of the options
menu (`ui-held-timers` 6 and 23, `ui-message-keys` 121, `ui-score-panel` 126, `view-speed` 15) are in none of the module's parts: the
sound spec has them for `ui-dialogs` alone, and its table does not say when the menu itself asks for `OPTIONS`/`PANEL`.

## C-Q5. The `sound` scope of the re-recorded `ui-build-place`

`reference-traces-v86` re-records `ui-build-place` with `ADDBUILD` at tick 72 (the commander's menu again after a placement; the release of
the placing click must not clear the selection, fixed) and `NOTOKTOBUILD` at tick 81 (C-Q3). The second is the only `sound` difference of the
scenario left.

# Spec questions of the fifth battle session (spec 1.11 / kit interfaces-v176, reference-traces-v89)

## D-Q1. The `sound` scope of the two new scenarios and of the re-recorded `ui-*` ones (the options menu's `OPTIONS` and `PANEL`)

Verdict req1 (battle `equal` but for the left-out list and `skirmish4-long`): `sound` differs in `view-picture-again` (frame 28, `count`),
`view-shadows-off` (frame 28, `count`) and `view-shadow-again` (frame 28, `count`). The three stored sound logs hold `stop_all`, then at tick 21 a
`play OPTIONS` for each click on the options menu and one `play PANEL` (the spec's section 9 says so); the module makes none of them. As in C-Q4
no part of the module (the sound spec has them for `ui-dialogs`, 4.6/"BigButton"-class tables do not say when the menu itself asks for
`OPTIONS`/`PANEL`) specifies when the options menu asks for them. `view-shadow-again` was different on `main` for the same reason; the
other two are new. The same open question holds for `ui-held-timers` (frame 9), `ui-message-keys` (128), `ui-score-panel` (129),
`ui-dialogs` (33), `view-speed` (18); `ui-build-place` (line 9) and `ui-view-place` (85) are C-Q3's `NOTOKTOBUILD`. All of those but the three new/re-recorded
`ui-build-place`, `ui-view-place` and the two new ones are on the list of scenarios that differed on `main` or are named in C-Q3 to C-Q5.
Which part asks for the menu's sounds, and with which sound (and at which of the click's frames)?

## D-Q2. `skirmish4-long` frame 22212 (`ordered`) is unchanged: C-Q1 stands

The revision of the spec gives no evidence for it (the new `p`/`n` rules are all in lists with a shadow switch; no stored list or recording holds
`skirmish4-long`'s memory). It is the one `battle` difference that is neither a left-out placement box nor understood.

## Seventh session: sound differences of scenarios not in the earlier kit's list (req1)

The newer kit's sound scope differs on `ui-build-place` (frame 84, line 9), `ui-held-timers` (9, count), `ui-message-keys` (128, count),
`ui-score-panel` (129, count), `ui-view-place` (85, count), `view-picture-again` (28, count) and `view-shadows-off` (28, count), which the
task's earlier-kit list does not name. Evidence is only the verdict's first item per scenario; the sound spec was not found to cover them,
and most plausibly they are sounds the options menu / dialogs / interface parts of the module make (not specified here). Please say
whether these are expected differences.

## Eighth session: the menus' draws and map name (review item 4)

`Load` of a session that starts at the menus makes 942 or 862 draws, chosen by the view seed (3122, 3498), and names the map `Coast To Coast`.
Spec 4.D.2 takes these numbers "as given" and says the menus' draws are #1289's. Evidence: the UI logs' `1 view 943` and `1 view 863`. Is the
module expected to derive them (from what rule, the menus' own screens' draws?) or may they stay as the stand-in of the menus part?

# Spec questions of the ninth battle session (stand-ins removed; spec 1.11 / kit interfaces-v178)

## B-Q8. A change of the viewer (the console's `view`) and the fog's masks (4.B.6, rule 2): `console-economy` frame 93, `ui-view-place` frame 23

**What the spec says.** 4.B.6 "When the masks are taken", rule 2: a frame takes the masks anew when its `sightOptions` or the
`ViewSight` of a cell of its `sight` is not that of the last frame that drew the fog, "the one exception is B-Q7"; B-Q7 explains
the mechanism as 3.1c's: it takes the masks "for a change of the viewer's own seen cells". 7.U.B 14 says that what takes the
masks anew in 3.1c and the view does not show is a unit's watching and a death.

**What the recordings show.** In `console-economy` (frame 93, tick 90, and the frames after it until the `+control 0` of tick 120)
and in `ui-view-place` (frame 23, tick 20) a console `+view` makes the viewer another player (`PlayerView.viewer` changes; `sight` is
now that player's). The stored `battle` count of every such frame is 99 (as before the switch), and the module that follows rule 2 draws
239: the first `battle` difference of the two scenarios is `count` at frame 93 / tick 90 and frame 23 / tick 20 (gate verdict req2 of
the ninth session). A module that took the masks from the first viewer's saved sight grid while the viewer was another player drew
99 in both (the earlier verdicts of the branch had both scenarios equal); that code was keyed to these two recordings and is removed
(maintainer's decision), so the two scenarios are open.

**The gap.** No rule says that a change of the viewer is not a change of "the viewer's own seen cells". The reading that fits both
recordings, which the module does not implement because the spec does not state it: when `viewer` differs from the last frame that drew
the fog, the frame's `sight` becomes the grid the next frame compares with, and the masks are not taken anew for that reason; a later
change of a cell of the new viewer's `sight` takes them anew. Is that 3.1c's rule (and does a switch back, `+view` of the first
player, take them anew)?

## E-Q9. Silent limits of the module (review findings 9, 15, 26)

The spec states no cap for these, and the module has one for each, none reached by a stored recording: unit definitions 1024
(`defs::MAX_DEFS`, taken in the order of the file listing before the sort of 4.C.3, so a larger set would shift every `unitDefIndex`),
feature records 8192, feature table entries 4096, directory names 4096 for one listing, particle records 48 a list after the draw,
the picture memory's stretches 65536, a shadow picture above 4,000,000 pixels (its `L` is then 0), a map above 4,194,304 cells (no
heights, no fog comparison above the same count for the sight grid). What should a module do beyond these (draw nothing for the
excess, as it does, or fail)? Also: shot kind 2 (a lens) draws no item because no rule names the picture (GAP-D10).

## F-Q1. The unit panel's page keys `.` and `,` (`ui-score-panel` frame 204, tick 201)

The module no longer turns the unit panel's page: the arrows' click handling was named by the maintainer, and the keys `.` and `,`
(char 46 at ticks 200 and 210, char 44 at ticks 220 and 250 of the UI log of `ui-score-panel`, whose `battle` verdict was `equal` before) were
fitted to the same recording with no rule of the spec: 4.E.6's table of keys has neither. The first `battle` difference of `ui-score-panel`
is now `set` at frame 204 / tick 201, the frame that handles the char 46 listed in frame 203 (the panel's `blit` items of the page
change; 4.A.2 and 4.E.6 name only that the panel "loads a page"). Which part keeps the page, and is a key that turns it #1288's like the
arrows? The scenario is on the left-out list as the unit panel's page state, which the task names only as click state.

## G-Q1. The sound part's interface stand-ins (not removed)

`lib.rs` holds the click rectangles of the frontend's menus (`frontend_click`), of the share dialog (`share_click`), of the build panel
(`a < 128`, `155 <= b < 219`, 64-pixel buttons), of the tab menu and the share dialog's surfaces, and the selection by click and by box,
all read off the recorded clicks. `specs/presentation-sound.md` 4.8 gives "which control asks for which name" to the frontend spec and "which
control the input hits is the interface spec's" (4.6). Removing them would make `frontend-skirmish`, `ui-share-chat`, `ui-build-menu`,
`display-tab-menu` differ on `sound` and the selection boxes differ on `battle` (a state no allowed left-out kind covers); the task asks
to keep the sound scenarios equal, so they stay. Does the maintainer want them removed too?

## H. `sound` after the removals

The `sound` verdict of req2 differs in the same 15 scenarios as the earlier session's (`frontend-endgame` 334, `ui-build-place` 84,
`ui-dialogs` 33, `ui-held-timers` 9, `ui-message-keys` 128, `ui-score-panel` 129, `ui-view-place` 85, `view-fog-edges` 139, `view-overlays` 474,
`view-picture-again` 28, `view-shadow-again` 28, `view-shadows-off` 28, `view-speed` 18, `view-steps` 8, `view-steps-pieces` 15), at the same
first items, and is equal in the other scenarios, the seven required ones among them. Removing the menus' 942/862 draws made no
scenario differ on `sound`.

# Spec questions of the eleventh session (spec re-pinned to interfaces-v180 / reference-traces-v91; the click geometry of the sound part removed)

## I-Q1. `sound` of the score panel's and the status panel's slide: `ui-held-timers` 9, `ui-score-panel` 129, `view-speed` 18 (and `view-overlays`)

These three scenarios differ first at a **key**, not at a click, a box or a control's rectangle, so they are not on the left-out list; they are the
old D-Q1/C-Q4 question with its evidence made exact. The stored sound logs (`/data/reference/sounds/`) and UI logs (`/data/reference/ui/`):

- `ui-held-timers`: `key down 115` (F4) at tick 5, `key up 115` at tick 6; the log has `6 play PANEL` and `23 play OPTIONS` (17 ticks later). `ui-score-panel`:
  `key down/up 115` at ticks 125/126, 180/181; the log has `PANEL` at 126, `OPTIONS` at 143, `PANEL` at 181, `OPTIONS` at 198. So F4's release slides the score
  panel (#1288's, stage 19) and the slide takes 17 ticks.
- `view-speed`: `key down 32` (Space) at tick 15; the log has **two** `PANEL` at 15, `OPTIONS` at 24 and `OPTIONS` at 32, and at the release (`key up 32`, tick 70) two
  `PANEL` at 70, `OPTIONS` at 79. 24 = 15 + 9 is the status panel's slide of battle spec 4.A.8 (`v` -10 to -31 in ten steps; the battle part keeps it), and 32 = 15 + 17 is the
  score panel's slide again, which `docs/host-display`'s rule 10 says Space moves too ("slides the score panel and the status panel into view").
  `view-overlays` has the same: two `PANEL` at tick 466 (Space down), one `OPTIONS` at 475 (the status panel's), one `PANEL` at 478 (Space up).

The sound spec's table (4.7) states the two rows ("starts to slide ... reaches its fully shown or fully hidden position") and cites only `ui-dialogs`; it does not
state which key or what slides the score panel, nor its 17-tick slide, and the module has no state of that panel (#1288's). The status panel's own part (4.A.8's `v`) is the battle
part's, but each of these scenarios needs the other panel's sound in the same frame. Question: which part asks for these sounds and by which rule is the score panel's slide (key F4, Space, 17 ticks) given?
The module makes none of them.

## I-Q2. `sound` of `view-steps` (frame 8, line 3) and `view-steps-pieces` (frame 15, line 3): the stamp of a 3-step frame

Both record three ticks a drawn frame. The stored lines are stamped with the **event's** tick or the speech step's counter, and the host stamps every `Play`/`PlayFile` with the frame's tick
(`docs/presentation-gate.md`, "Sound stamps": the gate accepts the frame's tick or the tick before it):

- `view-steps`: stored `13 play Flamhvy1` (a `SIM_EVENT_SOUND_AT` of tick 13); the frame that holds it has tick 15 (frames of ticks 3, 6, 9, 12, 15), where 4.1 step 2 says the request is
  made. A module has no frame of tick 13 or 14. (Local replay with the made-up files: mine `15 play ...`, the same lines otherwise; `view-steps` line 4, tick 24, a frame's own tick, agrees.)
- `view-steps-pieces`: stored `36 play_file count2.WAV` (speech line played by the step of 4.1 step 1, stamp = `tick - steps` of the playing frame); the playing frame has tick 39, host stamp 39.
  Playing it in the frame of tick 36 would contradict 4.1 ("played in the next frame, never in its own") and the per-frame `sc` counts.

With `steps` 3 the stored stamps are 2 or 3 ticks before the host's; the rule "the frame's tick or the tick before" cannot accept them for any module that follows 4.1. Is the gate's stamp rule meant to be wider for
frames of several steps (as it is for the unit lists, "frame_driven_ui")? Until then these two scenarios cannot be `equal` on `sound`; they were different in the earlier kit too.

## I-Q3. `view-fog-edges` sound (fixed, for the record)

The module asked for `SelectSquad` on a camera-place key only after a Ctrl+F-key had saved a place (a state fitted to `ui-scroll-groups`); `view-fog-edges` presses F6 and F5 with nothing saved and its log has `SELECTSQUAD` at each
(ticks 136, 236, 346, 476). The sound spec's row says "save or restore a camera place"; the condition is removed.

# Questions of the interface part (`specs/presentation-interface.md`)

Questions where the spec or the kit was unclear or silent while the interface part was written. Each says what the module does.

## J-Q1. `ViewOrder.buildDefIndex` is 0 for a factory's queued builds (kind 12); the count texts of a build page (4.4.5)

The spec sums `ViewOrder.count` over the orders "whose `buildDefIndex` is `v`" for the `+<q>` text of a build button. The stored views
(`reference/views/ui-build-menu`) give `buildDefIndex` 0 for the queue orders of a factory (order kind 12, the flag 0x100 set), so the
type a queue order builds is not in the view. The module keeps, for each factory it has queued for (`side.rs`, `qm`), the types it
sent in order and the count of each, drops the first entries when the factory's queue is shorter than the list (a build finished), and
reads the count of a queue row from the view. A queue of a scripted order (kind 12 with no entry of the interface) comes first and
counts for no type. Asked: whether the view should carry `buildDefIndex` for kind 12, or the spec say the type is the interface's to remember.

## J-Q2. A unit's self-destruct order is in its second order list (4.7, "Self-destruct")

The spec says "an order of type 38 among its `orders`". In the stored views (`ui-message-keys` tick 25) the unit's first list
(`firstOrder`, `orderCount`) holds only its `Standby` (kind 41); the self-destruct order (kind 38) is row 1 of `orders`, in the second list
(`ViewUnitMore.firstOrder2`). The module looks in both lists (as the queued count of 4.4.5 does). Asked: that the spec's word "orders" name both lists.

## J-Q3. File names in the spec's tables are written with `/`; the files service takes `\` for an archive's names

`docs/module-abi.md` section 17 and the `lookup` vectors of `reference/files` say an archive's names are separated by `\` only (`units/core.fbi`
is missing, `units\core.fbi` is found). The tables of 4.2 write `guis/<name>.gui`, `anims/...`, `palettes/...`, `gamedata/...`, `fonts/...`. The module
turns every `/` of a path into `\` before the call (`fs.rs`); the display names of pictures (`anims/armint.gaf:PANELTOP:0`) keep `/`.
A first submission that passed the spec's spelling to the files service found none of these files. Asked: a sentence in 4.2 (or in the
files seam's text) saying names are given to the service with `\`.

## J-Q4. The opener of the chat line (`TALK.GUI`) in a game that is not a multiplayer one (4.7, "The chat line", 4.8)

Enter opens `TALK.GUI` (dimmed, no background). In `ui-share-chat` and `display-chat-dither` the stored list shows, besides the full draw, a draw
of the input with its caret, then with its text emptied, then a redraw without the send-to control (`OPTIONS`) in a game of type 1 or 2; in game
type 3 the control stays. The spec states the redraw, not this sequence, and not why it depends on the game type. The module does what the
lists show, keyed on the game type of the load (`dlg::key_enter`), not on a scenario. Asked: the rule of the opening of `TALK.GUI`.

## J-Q5. Defaults the `.GUI` reading leaves open (4.3.1, 4.3.3)

- `active` when the key is missing: the spec says a missing key reads 0 and that `active` 0 means "not drawn and not hit-tested"; read literally,
  a gadget with no `active` key is off. The module reads a missing `active` as 0 (so such a gadget is off) as written.
- `defaultfocus` when missing: no gadget is current.
- A layer's changed flag after a page's refresh writes the count texts (4.4.5): the module sets it (`side::apply_bits`), as the stored frame 17 of
  `ui-build-place` shows a redraw the step before it did not make, and the spec's "changed" rule lists no such writer.

## J-Q6. `select -` of the first frame with a view in a frame of three steps (`view-steps`, `view-steps-pieces`)

The spec's step 2 of frame 4 calls `Select` with no units and the stored log has `1 select -`. In `view-steps` frame 4 has tick 3 (three steps)
and the host stamps the call with the frame's tick, so the module's record is `3 select -`. `Select` carries no tick (`Scroll` and `View` do). The
module cannot make `1 select -` there. Asked: a tick argument for `Select`, or a rule that the first one is stamped with the tick of the frame's first step.

## J-Q7. A pass before step 1 in the frame that ends a stall (4.1, the table of passes)

The pass before step 1 of a frame with `steps` 0 following frames with `steps` 0 uses the view of the frame before, per the table. For the frame
that ends the run of frames with `steps` 0 the module takes the pass as the table does (the frame's own view), with the stamp `t - 1` the table
gives; no stored scenario distinguishes the two views. Left as the spec reads.

# Questions on the frontend part (specs/presentation-frontend.md, kit interfaces-v186 / reference-traces-v96)

The module reproduces, in a local run on made-up data with the stored glyph sizes, the stored display digest of 274 of the 275 menu frames of
`frontend-skirmish` and of `frontend-endgame` (the 275th is the loading frame with the match's own minimap) and of the 126 end-of-game
frames of `frontend-endgame` (`tools/recon.py`, the notes). The points below are where the spec was open, said two things or
had to be read against the stored digests. The readings of chapters 4.B, 4.D, 4.E and 4.G (no recording reaches them) are in `notes/fe_camp.md`,
`notes/fe_opt.md`, `notes/fe_mp.md` and `notes/fe_save.md`, each with its section "Where the spec is open".

## F-Q1. Where a wrapped label breaks when the space after a word that fits is past the width (kit 4.3.2, frontend 5.C.8, 4.C.5)

4.3.2 says a wrapped line "ends at the last break before the word that makes it wider than M". Read with the glyph widths of the stored lines
(`7 X 4  Water between two coasts. Weak` / `tides.` at M = 235), the line `... Weak` is 234 wide: the word `Weak` does not make it wider, the
*space after it* does. The stored lines break at that space. The first version of the module broke at the space *before* `Weak`
(the break test ran on every glyph, a space included) and was `differs` in frame 123 of both menu scenarios. Fixed: a space never makes the
overflow, the first non-space glyph past M does, and a space past M ends the line itself. Asked: say so in 4.3.2 (a space that goes past M
is itself the break).

## F-Q2. The name of a picture the module made (4.A "Words used", 4.C.6, battle spec 4.E.10)

4.A says the module passes `Picture` and every draw call (`Pixels` included) the string `@<target>:<w>x<h>:<hash field>`. The battle spec says a
`pixels` item's `@` name is spelled by the host from the target and the pixels, and the minimap's pictures are given with the target's plain name; both
are right for what the gate shows (the loading frames and the screens' `pixels` items are `equal`). The module gives `Pixels` and its `Picture` the
plain target name and the item calls of the map selector's pictures (`sprite`, `quad`) the full `@` string, which is what the battle part does for the
explosion's shadows. No stored difference tells the two readings apart for a `sprite`; the spec could say which calls take which form.

## F-Q3. A map file's `Schema <k>` sections: inside `GlobalHeader` or at the top (4.C.5, "The map list", "Loading a map")

The spec says the file "has a `GlobalHeader` section and at least one section `Schema <k>`". The game's `.ota` files hold the schemas inside
`GlobalHeader`; the spec does not say at which level they are looked up. The module looks inside `GlobalHeader` first and then at the top of the
file. The stored run's 99 listed maps and 10 start positions agree with either. Asked: the level.

## F-Q4. The bar of an empty list (kit 4.3.8, "Knob size from the list", and frontend 4.C.5)

4.3.8 says an empty list sizes its bar's knob to 10; the map selector's first redraw (frontend 4.C.5) draws the knob of the file, 175, with the list
empty. The module keeps the file's knob for the frontend's layers (`gui::size_bar`, `LK_FE`) and the 10 for the in-game ones.

## F-Q5. Which keys enter a layer's record of typed keys (kit 4.3.10, frontend 4.B.2.6, 4.C.3)

4.3.10 says a key the layer's commands do not take is shifted in; 4.C.3 says a quick key or hot key acts on the same key press (the `I` of `*III`
also cycles the line of sight). The module records every key that the keyboard commands (Tab, Escape, Enter, Space, the arrows) left, before the
gadgets see it, and the gadgets still act on it. Not recorded; stated as read.

## F-Q6. `SELMAP.GUI` is two screens' layer (4.C.5, 4.G.3.1)

The skirmish map selector and the multiplayer map selector are the same layer file with different handlers. The module tells them apart by the
screen that opened it (`fe_save::mp_selector()`). The spec could say it.

## F-Q7. The frame of the second update of an end state and of a message box's opening update (4.A.1.2, 4.F.4, 4.F.9)

4.A.1.2's "second take" is said for the first update of a frame; 4.F.7 says a second update "made as the first". The module makes the second take after
the first update only (the second update takes one more button event and no second take); the stored run does not tell.

## F-Q8. The music page, one frame after `TRACKMODE` becomes `Repeat` (4.D.5, "The music page"; `ui-options-music-page`, frame 53)

The stored run clicks `TRACKMODE` four times (frames 42 to 56: `Play All`, `Random`, `Repeat`, `Custom`). Frame 52 draws `Repeat` (play order 3) and the page as before; **frame 53, which has no input**,
draws `TRACKNUM` as `1` (font 11, at x 198, not `NO DISC` at x 180) and `TRACKTYPE` at its first stage, `Building` (stage 0, still covered by `gray` and `fade`, 274 items in frame 52 and 264 in frame 53), and frame 54
is the page of frame 52 again (`NO DISC`, `Battle`). No other click of the four visits has such a frame (`Random` and `Play All` have none; frames 106, 119, 136 and 171, the page's openings, draw `#` from the file). The spec says
for the page with no disc only "`TRACKNUM` reads `NO DISC`, `TRACKTYPE` shows the category of track 0" (4.D.5) and that `TRACKMODE` "sets the play order to its stage plus 1". It says nothing about a play order of 3 (Repeat)
making the page read a track number (`1`, the category of track 1, which is `Building` because track 0's is the one the page changed: D-Q4) for one frame. The module draws the rule as the spec states it and so
differs in `ui-options-music-page`, frame 53, tick 4 (`interface` count, `display` digest line 55). Asked: the rule that gives that frame (what the page does when the play order is Repeat: which values it writes, in
which frame it writes them and which frame resets them), or a statement that it is a kit fact the module does not reproduce.

## F-Q9. `frontend-still-mouse`: the commands log's line 2 (`UNITS_FORGET_ATTACKER unit 1`, stamped 12) differs in the gate whatever the module sends (4.A "Frame 276 and after", 7.A.10; interface spec 4.7 "The debug keys")

Kit v189. The module hands over the pointer as the spec says (the current mouse event is the last move the menus took, 385 155) and the key `]` of tick 10 handles in frame 286 with the commander as the hover unit and debug mode on. `interface` still differs first at frame 287, tick 12, `line 2`, and the local host (made-up files) gives the stored line. Probes (each a full request, none of them in the branch) show where it is not:

1. req2: `]` handled in frame 286 with debug mode on (an extra sound there showed it); the command sent as before: `line 2`.
2. req3: the hover unit is unit 1 at that moment (the extra sound played for `hover == Some(1)`).
3. req4: `row(1)` finds the unit, and the command sent unconditionally for unit 1 in that pass: `line 2`.
4. req5: no other command was attempted before it (a probe that dropped every other `Send` saw none dropped), and that one `Send` of `UNITS_FORGET_ATTACKER` for unit 1 in frame 286 (stamp 12 by the rule of `docs/commands.md`, section 1): `line 2`.
5. req6, req7: the same `Send` in frame 285 (with the key's input) and, alone, in frame 287: `line 2` too.

So a single `Send(398, unit 1)` at frames 285, 286 and 287 each leaves line 2 different, though `ui-debug-keys` (same kind, same payload shape, the key handled one frame after its listing) is `equal` in the same gate. What is different in `frontend-still-mouse` is that the match is the one the menus started (the host streams its recording and the module's `StartMatch` was accepted). The question: what does the host write in `commands.txt` for a `Send` in a match the menus started (its tick, or whether it is recorded at all)? The spec's 7.A.10 says what the module must hand over, which it does; no module-side rule explains the line. Left out in the notes.

### F-Q9: answered (fifth session)

Answered by the host's fix in `interfaces-v191` (the constant line `units 3315584 280` in the commands log), not by the module: req1 of the fifth session, with the unchanged module, is `equal` on `frontend-still-mouse` in `interface` (and in every other scope).

## Ninth session: the amended frontend spec (`interfaces-v197`, `reference-traces-v101`)

Points where the amended spec is silent or its numbers do not follow from its own rules. None blocked the work; each was settled with the made-up files and then by the gate
(req4: `frontend`, `display`, `battle` and `sound` `equal` over all recordings).

- **F-Q17. The row length of the campaign screens' lists.** 4.F.7 ("Recorded") lists `4: CORE Contamination Spreads...` and `2: CORE Kbot Base, Destroy It!` as rows of the mission list,
  with a mark byte and a space before them: 34 bytes, more than the 31 that a 32-byte row of the kit holds (the module's rows were 32 bytes). The stored item counts only add up with
  the full names. The module's lists of the campaign screens now hold 64-byte rows. No spec section states a row length. Answered: frames 56 to 97 and 261 of `frontend-endmission` are `equal`.
- **F-Q18. The `Missions` list's height.** 4.B.5.3 step 3 says the geometry (`Missions` h := 62) is set before the layout and the full draw of step 4 cuts a list's height to a multiple of
  LH + 2 (4.3.5: 62 would become 48), yet the stored copy rectangle is 62 high with four rows; the end mission screen's list likewise (73 high, `copy ENDMSN.GUI 16 385 331 458`). Answer
  (gate: frame 261 of `frontend-endmission`): the full draw cuts only a list that is active in its file; both lists are activated by the code later. 4.3.5 says "active gadget" in step 2; the
  sentence about the cut could say it.
- **F-Q19. `SHUTUP`'s caption.** 4.B.8.2 step 1 and 4.B.6.3 say the stage-1 button is drawn with "the 8 glyphs of `Narration`"; the word has 9 letters. The module draws every glyph; frames 98 to
  159 are `equal`, so the stored frames hold what the module draws (the sentence should say 9, or the 43 items of the redraw are 1 + 10 + 7 + 2 + 1 + 10 + 6 + 6).
- **F-Q20. How a key waits.** 4.F.6 says a key pressed in the screen fade waits in the queue for the glamour screen's deadline, while 4.F.4 says the end states 0 to 6 run with no layer, so no update
  takes the frame's events. The module takes every frame's events into the key and mouse queues in those end states (`ui::take_events`). Answered: frame 257 of `frontend-endmission` is `equal`.
  Nothing says how many mouse events such a wait may hold; the stored run has none.
- **F-Q21. A label whose text holds only control characters** (a blank line `\r`): whether the kit makes a `text` item for it is not stated (4.3.2 says control characters are not drawn). The module
  makes one item for each non-empty string; the stored briefings (frames 98 to 159, 326 to 343) are `equal`.
- **F-Q22. A page's `UNDO` and `RESTORE` and the page's backing picture** (4.D.6, frames 199 and 215): the spec names the reopened layers (`STARTOPT.GUI#2`, `MUSIC#2`, `SAVE%20UNDER#3`, `#5`) but not the
  backing picture's target. The stored digests equal the local list only when it is `bitmaps\optmusic4x.PCX` (not `#2`): the picture's surface stays live through the page's close. Answered by the
  digests (a check the kit allows: `tools/verify_digest.py`).
- **F-Q23. `ui-watch-speed` reaches the watch-mode gap of the interface spec.** The stored UI log of `ui-watch-speed` (game type 3, the local player in watch mode after the watch-mode notice) has no `speed`
  record, while the module, which "takes watch mode as clear in game type 3" (the battle spec's A-U19; the interface spec, section 2, "What the interface reads"), asks `Speed` when the speed page opens
  (the `GAME` slider's rule, 4.8.3) and so writes `346 speed 10` after the press on `SPEEDS`: the gate's first difference is `interface`, frame 349, tick 346, `line 92`. The interface spec calls every
  rule that names watch mode Unrecorded; this recording reaches it. The notice `SIM_EVENT_WATCH_MODE_NOTICE` (4.8.7) says the controller is placed in watch mode and could set the flag; no spec section
  says so. Not changed (it is not a rule of this change).

## Stack depth session. `frontend-endmission` is refused for the unmodified `main`
Note (second stack session): the refusal is the unmodified module's and has its own cause: the scenario `frontend-endmission` was recorded after the module's last gate, and its rules are the task of another issue (the frontend spec amendment). It does not depend on the toolchain that built the module or on the stack change, and it is not a question of this task; there is nothing to answer here.

## Screen sizes and swapped digits (interface 4.11, 4.7; battle 4.A.10)

- **S-Q1. (ANSWERED by interface 4.11, "The screen of a module at another size", main b90d583: no `screen` exists at `Load`, a `TargetCreate` there gives its size, it only grows.)** What size is the host's `screen` before the module asks, and can it be made smaller?** Interface 4.11 says frames 1 and 2 clear a
  640 by 480 screen at every size and frame 3 the match's (`clear screen 0 0 1600 1200 0`), and `docs/presentation-gate.md` ("The names of
  surfaces") says `TargetCreate` of `screen` "only grows it". Neither says the size the host's `screen` has at `Load`. The module was
  judged different from the stored frame 1 of `screen-hover-1600`, `screen-options-1024` and `screen-panels-1024` (display, `frame 1`, `digest line 3`;
  frontend, `ordered`) while it never called `TargetCreate` of `screen` and drew the cursor at (320, 240) as the stored list has it. So the
  `clear` of frame 1 was not 640 by 480 in the host. The module now calls `TargetCreate` of `screen` at 640 by 480 in frame 1 when the match's
  size is another (a no-op if the host starts there), and at the match's size in frame 3. If the host starts at the recording's size and cannot
  shrink, no module could draw frame 1 as the stored list holds it; the spec should say which size the host starts at. Answered by req4: the host's `screen` is the recording's size at `Load` and `TargetCreate` in a frame did not make frame 1 equal (req2, req3); a `TargetCreate` of `screen` at 640 by 480 made by `Load` did. The gate's document and the interface spec should say that the host's `screen` starts at the display size of the recording and that a module makes it 640 by 480 in `Load`.
- **S-Q2. (ANSWERED by 4.11, frame 19: the button of the page that closes is released; `SOUND`, `MUSIC` recorded, `PREV` not, the rest Unrecorded.)** Which radio button does a page's switch release in the menu?** 4.11 says frame 19 (the press on `MUSIC` on the sound page) "draws the
  menu's items" between the page's items and the new menu's blits, and the stored list has one: the menu's `SOUND` button drawn released
  (`BUTTONS0:24` at 13 24 and its underline). The spec does not say why. The module sets the menu's pressed button of the new page, which
  releases and draws the previous one (the owner's radio set of the frontend spec 4.B.5.6), for `SPEEDS`, `VISUALS`, `SOUND` and `MUSIC`
  and not for `PREV` and `CANCEL` (frame 28 has no such item).
- **S-Q3. (ANSWERED by 4.3.3: a negative `ypos` adds the screen's real height; the pages take the menu's top 126.)** The `ypos` of the side panel's layer files.** 4.3.3 now says the files give a positive `ypos` (128, and 126 for the options menu), where
  it said -352 before. The module cannot read the file's value from the kit; it treats a negative `ypos` as counting from 480 so that either
  value gives the stored place at every size.

## Which run asks for the graphics runtime (frontend spec 4.A.3.1 and 4.F.1, "Which run asks")

The spec says a run whose first `Load` has a map makes the machine checks at its first opening of the main menu, "whether the match ended by a leave or by its rules", and that the gate's host answers 1 to `GraphicsRuntimeTooOld` in every recording. `frontend-endgame` is such a run (battle frames, then the end screens) and its frame 424 is the main menu's third opening frame with 78 items, "item for item" frame 3 of `frontend-skirmish`, so it holds no message box. Both cannot hold. The module asks only at the opening that follows a leave (where `ui-exit-to-menu` frame 41 shows the box) and not at the reopening after an end by the rules, which keeps `frontend-endgame` as recorded. The reopening after an end by the rules in another run is Unrecorded either way.

## Music part (`specs/presentation-music.md`, interface 1.20)

- **M-Q1. The place of a page's `OPTIONS` among its `UNDO`/`RESTORE` requests.** The music spec (4.7) says a page button's calls come before the `OPTIONS` that the reopened page plays, and the frontend spec (4.D.6) puts the sound `OPTIONS` after the reopening. The stored logs show two orders: the sound page (`ui-options-sound-pages` frames 57, 98, 102) has `music_volume`, `music_volume`, `OPTIONS`; the music page (`ui-options-music-page` frames 80, 115, 119; `frontend-menu-settings` frames 199, 215) and the visual page (`ui-options-visual-restore` frames 60, 68, 119, 165) have `OPTIONS` first, then the requests. The module follows the logs; neither spec says why the sound page differs.
- **M-Q2. The sampler and the controls of a captured pass.** The spec's 4.1 puts the controls (step 3) before the sampler (step 4). A control's requests come with the sound column of the frame after its pass (interface spec 4.1), after the speech step, so in a frame that has both a control's music request and a mood change the module logs the mood change first. No stored frame has both; which order 3.1c has is not stated.
- **M-Q3. `quad-king-of-the-hill` and `ten-ring-atoll` end the host with code 2.** With the branch's base source plus the `music` imports and nothing else of the music part (`req13`), the gate's host ends these two scenarios with `the game exited with code 2` and no refusal; every other scenario runs. The kit does not say what code 2 is for a module (the gate's doc gives a trap, a refused call or running out of fuel as ending a run with status 2 and a refusal line, which the answer would show as `refused`). Is a run of these two recordings known to need something a module must do, or is it the host's?
