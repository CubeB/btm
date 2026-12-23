# presentation-battle

This is the contract of the battle view of the presentation module: what the module asks the display to draw for the world of a battle, on every frame it draws. The panels, the cursor, the selection, the commands (ozgb/byte-tactics-moddable#1288), the menus outside a battle (#1289), what is heard (#1290) and the rasteriser (the host's, `specs/host-display.md`) are other specs. Where a frame of the battle view also makes an interface record, a sound or a command, this spec says that it does and who owns it, and gives only what the battle scope needs.

A name of the form `4.X.n` is a part of the chapter `4.X` of section 4; the chapters are `4.A` (the frame, its terrain, its overlays), `4.B` (the features, the fog of war, the sight test and the animation clock), `4.C` (the units and their models), `4.D` (the sim events, the particles, the projectiles, the explosions and the screen shake) and `4.E` (the camera and the minimap). A text that says "area X" means the chapter `4.X`. "(Unrecorded)" marks a rule that no stored scenario reaches (section 7.U lists them); "(Gap)" marks a rule the module cannot fulfil from what the kit gives it today (section 7.U lists them).

## 1. Role

The module is one `presentation` module (`kit:interfaces/presentation.h`). For each frame the run draws, the core calls `Frame` with the view at the end of the frame's last tick, the sim events (every kind that reaches the viewer, with their radar snapshots and the poses of the units' models) and the raw input since the frame before, and the frame's time in steps. In a frame that has a view, the module makes the items of the battle view: the terrain, the features, the units and their models, the particles, the projectiles, the explosions, the fog of war, and the overlays of the world (selection boxes, order overlays, health bars, messages and the debug text). It also keeps, outside the view and between frames, what 3.1c keeps: the camera, the particles, the kept pictures of the models and the posed turns of the units, all stepped once for each tick the frame covers. It draws the minimap's picture on the targets `RADAR PICTURE`, `RADAR MAPPED` and `RADAR FINAL`.

Frame numbers count from 1. In the 126 stored runs of this part's own kit (`reference-traces-v85`) that begin in a match, frames 1 to 3 have no view (loading screens) and frame 4 is the first with one. Its tick is 1 (3 in `view-steps` and `view-steps-pieces`, three ticks a frame), so that while each frame runs one tick the frame of tick `t` is numbered `t + 3`, except in the three loaded saved games, whose frame 4 has tick 901 (`load-midgame`), 151 (`load-targets`) or 101 (`load-camera`). Frame 2 carries the match load's sim events (tick 0) and radar snapshots, which draw the minimap's first pictures (4.D.1, 4.E.14). `frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse` start in the menus and start their match from there: in all three, frames 1 to 275 have no view, the load's events come with frame 274, and frame 276, of tick 1, is the first frame with a view. `frontend-menu-settings` does the same with its load's events in frame 832 and its first view in frame 834 (tick 1), and `frontend-endmission` with its load's events in frame 161 and its first view in frame 163 (tick 1). `frontend-endgame`'s match ends at tick 30: its frame 305 has `matchEvent` `PRESENTATION_MATCH_ENDED` and still holds a view (4.A.1), and its frames 306 to 431, the end-of-game screens and the menus, have none (frame 306 holds the events of the removal of the match's units, 4.D.1, "The match's end"). `endgame-army` begins in its match, which also ends at tick 30: its frame 33 has `matchEvent` `PRESENTATION_MATCH_ENDED` and a view, its frame 34 has no view and holds the removal's events, and its frames 35 and 36 have neither. A frame with `steps` 0 (a pause or a dialog, and the frames after a match end until a match loads) repeats the tick of the frame before it, but for frame 2 of the three loaded saved games, the first that holds the saved tick.

Besides the view and the frame input, the battle view needs three things. It reads the game's files (the map, the definitions, the pictures, the models, the palettes) at run time through the `files` group of the manifest (`kit:docs/presentation-interface.md`, "The view and the files"); the data kit holds none of them. The hovered unit, the selection, the order mode, a drag box in progress and the other state of the panels, the cursor and the commands are the same module's, kept by the part that ozgb/byte-tactics-moddable#1288 specifies, and the battle view reads them (4.A.5, 4.A.6, 4.E.6). The unit speech queue, whose lines draw from the view stream, is the sound part's (`specs/presentation-sound.md`; 4.D.1, step 1).

The battle view is judged by the `battle` scope of `kit:docs/presentation-gate.md`: the items on the target `screen` whose clip rectangle lies inside the battle view `128 32 640 448` (`128 32 W H-32` at another size, 4.A.10), counted and digested for each frame, in the order the module made them for the items that depend on each other (`kit:docs/display-log.md`, "Which orders count"). The minimap's items are on other targets and are in the `interface` scope; they are in the whole-frame `display` digest, so they are specified here.

## 2. Interface

### Slots (`kit:interfaces/presentation.h`, version 1.11)

| Slot | When the core calls it |
| --- | --- |
| `Load` | once, before the first frame of a session; the module reads `viewSeed`, `width`, `height`, `crtSeed`, `fromSave`, `cameraX`, `cameraZ`, `map`, `interfaceType`, the page bits, `difficulty` and `side` of its `PresentationLoad` (`side`, the viewed player's side, is for the in-game interface, #1288: of what this spec says only the panel's name in the load frame's list of 4.E.14 depends on it) |
| `Frame` | once for each frame the run draws; the module draws the battle view in a frame whose `view` is not null |
| `Shutdown` | once, after the last frame |

`Load` returns 0. The battle view never ends a session: for its part `Frame` returns 0 in every frame (the host ends a run after
a `Frame` that returns 1; when the session itself ends is #1289's). `Shutdown` returns nothing, and the battle view asks for
nothing there.

### The manifest entry

The kit's manifest (`kit:wasm/modules.json`) has the module's entry, and the module must match it exactly (`kit:docs/module-abi.md`, sections 9.1 and 17). In full:

- `name` and `interface`: `presentation`.
- `exports`, in this order: `Load`, `Frame`, `Shutdown`.
- `data`: empty (the module has no state block).
- `majors`: `presentation` 1, `display` 1, `sound` 1, `interface` 1, `commands` 1, `files` 3, `view` 3.
- `data_base` 688128, `table_base` 528, `blocked` (no budgets yet), no `fuel_budget` and no `size_budget`.
- Slot kinds: `Load` `[linear] -> int`, `Frame` `[linear] -> int`, `Shutdown` `[] -> void`.
- Memory, from the manifest's top level (`kit:docs/module-abi.md`, section 2.1): the window is 32768 bytes from `data_base`; `scratch` `[720896, 327680]`, where the host puts the load record and each frame's input with its arrays; the `view` region, where it puts the frame's view; and `presentation_memory` `[354025472, 67108864]`, which only this module reads and writes, holds zeros at the start, and in which the module allocates itself; `memory_pages` is 6426.
- Imports: `env.memory`, `env.__indirect_function_table` and, each as a function, the calls of this list, every one listed and nothing else (the host refuses a module that imports anything else, before any of its code runs: `kit:docs/presentation-interface.md`, section 4). The `display` group has all 41 calls of `DisplayCalls`, with the kinds the manifest gives (a name is `linear`, a position or a colour `int`):

| Import | Kinds |
| --- | --- |
| `display.FrameBegin` | `[int, int, int] -> void` |
| `display.FrameEnd` | `[] -> void` |
| `display.Palette` | `[linear] -> void` |
| `display.TargetCreate` | `[linear, int, int] -> void` |
| `display.TargetFree`, `display.Target` | `[linear] -> void` |
| `display.Clip` | `[int, int, int, int] -> void` |
| `display.Picture` | `[linear, int, int, int, int, int, linear] -> void` |
| `display.PictureFromTarget` | `[linear, linear, int, int, int, int] -> void` |
| `display.Cursor` | `[linear, int, int] -> void` |
| `display.Sprite`, `display.SpriteOpaque`, `display.SpriteBlend`, `display.SpriteGray`, `display.SpriteShadow`, `display.Lens`, `display.Blit` | `[linear, int, int] -> void` |
| `display.SpriteLit`, `display.SpriteErase` | `[linear, int, int, int] -> void` |
| `display.Quad` | `[linear, linear, linear] -> void` |
| `display.Copy` | `[linear, int, int, int, int, int, int] -> void` |
| `display.Clear` | `[int] -> void` |
| `display.Fill`, `display.Fade`, `display.Dither`, `display.Outline`, `display.OutlineLit`, `display.Line` | `[int, int, int, int, int] -> void` |
| `display.Gray` | `[int, int, int, int] -> void` |
| `display.Pixel` | `[int, int, int] -> void` |
| `display.Circle` | `[int, int, int, int] -> void` |
| `display.CircleDashed` | `[int, int, int, int, int, int] -> void` |
| `display.Polygon` | `[int, linear, int] -> void` |
| `display.Text` | `[linear, int, int, int, int, int, linear] -> void` |
| `display.Pixels` | `[int, int, linear] -> void` |
| `display.Terrain` | `[linear, int, int, int, int, int, int] -> void` |
| `display.Model`, `display.Cargo` | `[linear] -> void` |
| `display.Projectile`, `display.Debris` | `[linear, int, int, int, int, int, int, int] -> void` |
| `display.Shard` | `[linear, int, int, int, int, int, int, int, linear] -> void` |
| `sound.Play`, `sound.Loop` | `[linear, int, int, int, int, int] -> void` |
| `sound.PlayFile` | `[linear, int] -> void` |
| `sound.Wav`, `sound.WavLoop`, `sound.WavFile` | `[linear] -> void` |
| `sound.StopAll`, `sound.StopStream` | `[] -> void` |
| `interface.Scroll` | `[int, int, int] -> void` |
| `interface.View` | `[int, int] -> void` |
| `interface.Select` | `[int, linear] -> void` |
| `interface.Group`, `interface.Groupsel` | `[int, int, linear] -> void` |
| `interface.Pause` | `[int] -> void` |
| `interface.Console` | `[linear] -> void` |
| `interface.StartMatch` | `[linear] -> int` |
| `interface.Speed`, `interface.RestoreSpeed` | `[int] -> void` |
| `commands.Send` | `[linear, int] -> void` |
| `files.OpenRead` | `[linear] -> handle` |
| `files.Close`, `files.Length` | `[handle] -> int` (`Close`, `Length`) |
| `files.Seek` | `[handle, int] -> int` |
| `files.Tell` | `[handle] -> int` |
| `files.Read` | `[handle, linear, int] -> int` |
| `files.LengthByName` | `[linear] -> int` |
| `files.ReadAt` | `[linear, linear, int, int] -> linear` |
| `files.MatchWildcard` | `[linear, linear] -> int` |
| `files.FindFirst` | `[linear, linear, int, int] -> int` |
| `files.FindNext` | `[int, linear] -> int` |
| `files.FindClose` | `[int] -> int` |
| `files.CountDirectoryEntries` | `[linear, int] -> int` |

What this spec's battle view uses of them: every `display` call it names, in its chapters; `interface.Scroll` and `interface.View` (4.E.15, 4.D.2); `interface.Speed` for the speed keys and `interface.RestoreSpeed` where the options menu puts the speed back (4.A.8; the menu, whose slider asks with `Speed` too, is #1288's); the `files` group for the game's data (4.A to 4.E name each file and each key the module reads); `sound`, `commands`, `interface.Select`, `Group`, `Groupsel`, `Pause`, `Console`, `StartMatch` and `display.PictureFromTarget` belong to the other presentation specs and are not made by the battle view.

### Events

None.

(The module reads the sim events it is given and records none. What each kind does to the picture is in 4.D.3, which cites `kit:docs/sim-events.md`, Terms, for the terms it uses.)

### Fuel

The entry has no `fuel_budget` yet: a budget for a frame is set when a gate records what a frame burns (`kit:docs/module-abi.md`, section 17). The fuel rule is `kit:docs/module-abi.md`, section 11.

**NaNs.** The presentation module keeps the canonical-NaN rule, version 1 (`kit:docs/module-abi.md`, section 3.3, in
the kit from `interfaces-v237`). Its build runs the kit's canonical-NaN pass, or one written from the rule, on the
linked module, before or after the fuel pass, and last the kit pass's `--check` on the module as it ships, which must
exit 0 (`specs/TEMPLATE.md`, section 2, "NaNs", gives the tool, its exit status and why the order does not matter).
The engine's loader refuses a module that breaks the rule, and the module cannot count on the engine to rewrite it at
load (`specs/engine-core.md`, section 4.9).

### Arguments that are not in the block

- `PresentationLoad`, `PresentationFrameInput`, `PresentationEvent`, `PresentationInputEvent`, `PresentationRadar`, `PresentationPose`, `PresentationPageBits`: the layouts of `kit:interfaces/presentation.h`. The `view` of a frame is a `PlayerView` (`kit:interfaces/view.h`, `kit:docs/view.md`) at the base of the manifest's `view` region, valid for the call alone. The load record, and a frame's input with its arrays (at most 327680 bytes), are in the scratch area, valid for the call alone.
- **Sight and unit rows** (view 3.0, `kit:docs/view.md`, "Sight" and "The controller's units"). A byte of `PlayerView.sight` holds its cell's `ViewSight` in the bits `VIEW_SIGHT_STATE_MASK`, and has `VIEW_SIGHT_CONTROLLER_EYE` set besides while the controller is not the viewer and has an eye on the cell, whatever the viewer knows of it. Where this page names a cell's value (`VIEW_SIGHT_HIDDEN`, `VIEW_SIGHT_MAPPED`, `VIEW_SIGHT_IN_SIGHT`, a cell `sight` calls hidden or in sight) or compares the `sight` of two frames, it means the bits under the mask, never the whole byte; the eye bit is read only where this page names the controller's eye (4.A.5, 4.A.6.2). A row of `units` whose `relation` has `VIEW_RELATION_UNSEEN` is a unit of a controller that is not the viewer which the viewer may not draw: it has the fields of the controller's other units and no pieces. Such a row is a unit's row like any other wherever this page reads `units`, but that the visible list leaves it out (4.A.2.1), and with the list everything made from it; 4.C.7 says what a drawn carrier does with one.
- `DisplayModelItem` and `DisplayModelPiece`: `kit:interfaces/presentation.h`. The strings passed to the display calls are NUL-terminated strings of the module's memory, spelled as `kit:docs/display-log.md`, "Names", spells them. The module does the spelling: a space is passed as `%20`, wherever the string comes from, a game file included. Where this spec gives such a name or a `Text` string in plain form (the targets `RADAR PICTURE`, `RADAR MAPPED` and `RADAR FINAL`, the GAF entry `smoke 1`, the map `The Pass`), the string passed is the spelled one (`RADAR%20PICTURE`, `anims/fx.gaf:smoke%201:0`, `The%20Pass`). The host refuses a `Target` whose name, or a model item with a type, model or piece name that, holds a byte below 0x21 or above 0x7e.
- The display calls make the items of `kit:docs/display-log.md`; a draw whose area is empty may be made or left out, and the host drops it (`kit:docs/presentation-interface.md`, section 3). A `Text` whose box is not inside the clip is no item either, and a box whose right edge (`x` plus the string's width) or bottom edge (`y` plus the font's height) reaches the clip's `x1` or `y1` is not inside (the same section; `specs/host-display.md`, 4.5, "Width, box and area").
- A frame starts on the target `screen` with its whole surface as the clip, and makes one `FrameBegin` and one `FrameEnd` (`kit:docs/presentation-gate.md`, "Running a module"). The chapters say where the clip rectangle is set.

## 3. State

The module keeps all of its state in its own memory: its window and the presentation memory (section 2, "The manifest entry"). The speech queue, the cooldowns and the view stream are shared with the sound part (`specs/presentation-sound.md`, section 3). No field of the state block is read or written. What is kept, by chapter (each chapter's State subsection lists its rows with when they are made and stepped):

**What this page cannot make from its own rules.** Some of what the battle view is drawn from is state of the module's other
parts, and neither the view nor the recording carries it. This page gives no rule for how it comes to be; its rules for the
items drawn from it apply to whatever those parts hold.

- State of the interface part (#1288): the selection, the hovered unit, the build menu's unit (the *unit index* unit), the order
  mode, the definition being placed, and a box drag in progress with its start. Drawn from them: the selection boxes (4.A.5);
  which units get order overlays, and with that their footprints and the footprints' colours, their markers, trails and range
  rings (4.A.6); the drag box and the placement box (4.A.5); and the minimap's `radlogohigh` and range rings (4.E.12). The
  camera's rules read some of it too (4.E.6, 4.E.8). The squad numbers that a squad key gives are this part's too in the frame
  that takes the key (4.A.8, the group digit).
- State set by clicks in the in-game options menu (#1288 as well). The shadows switch of its visuals page, that page's
  Undo Changes and Restore Defaults and the menu's Cancel set the three shadow options (4.C.9), and so decide the `n` and
  `r` letters of `draw`, the `p` letters that go with `r`, the `n` letters of `cache` that follow the switch's drop of the
  kept pictures, and the shadow items of features (4.B.4).
  That Undo Changes and the Cancel put the dithered fog option back too (4.B.6). Its switches for shading and anti-aliasing
  drop the kept pictures too (4.C.9) and so decide `n` letters. The speed
  slider, its page's Undo Changes and Restore Defaults and the menu's Cancel decide the `Speed` and `RestoreSpeed` calls, the slider's
  speed line, the speed held and the speed the status panel shows (4.A.8). #1288 also holds whether a text line is open,
  which takes the keys (4.E.6), and whether the focused control is a text field, which keeps the status panel from rising
  (4.A.8).

### 3.A State of chapter 4.A

All of it is the module's own, created when the match loads (it exists from the first frame after the load, the one that carries the
load's events with tick 0 and has no view: frame 2 of the 126 stored runs of this part's own kit that start in a match, frame 274 of `frontend-skirmish`,
`frontend-endgame` and `frontend-still-mouse`, 832 of `frontend-menu-settings`, 161 of `frontend-endmission`, 4.D.1) and not touched between matches except where said:

| State | Created | Steps |
|--|--|--|
| the debug-mode flag, the debug-info flag, the map overlay mode | off, off, 0 | by the keys of 4.A.4, once per key taken (4.E.6) |
| the frame-rate counter `(read, accum, frames, rate)` | all 0 at the start of the *run* (not the match) | 4.A.9, once per frame that draws the debug text |
| the message log (30 slots, `head`, `tail`) | empty, `head` = `tail` = 0 | adds as in 4.A.7; the expiry once per frame with `steps` above 0 (after the ticks of the frame); emptied as 4.A.1 item 5 says and by the key F12 (4.E.6) |
| the view stream state | `viewSeed` (at the load) | one draw each time 4.A.7's table says; the number of draws goes to the interface call `View` |
| the border cells (4.A.4) at which a row of `features` has been anchored | none, when the match loads | added from the `features` of every frame with a view |
| the map's name | `PresentationLoad.map` at the match start, or the name the module passed to `StartMatch` when `PresentationLoad.map` is empty | not stepped (4.A.3) |
| the last seen place of an order's target (one for each order) | none | set by 4.A.6.2 when it draws that order's marker with the target in `PlayerView.units`, and the controller sees the target or the order has none yet |
| the options `selection boxes` on, `damage bars` off, `clock` off, `textLines` 10, `textScroll` 10, `screenchat` 1 | at the run's start | `damage bars` by its keys (4.E.6); `clock`, `screenchat` and `selection boxes` each turned over by the console lines `Clock`, `ScreenChat` and `SelBoxes` (3.1c runs the last only with the debug keys enabled, as 4.A.4 assumes them); 3.1c also sets `selection boxes` on whenever it reads its settings, as it does the shake switch (4.D.7) **[S]**; `textLines` and `textScroll` by the in-game options panel (#1288): their sliders; on the sliders' page, Undo Changes (back to their values when the options panel was last opened) and Restore Defaults (both 10); and the panel's Cancel (as Undo Changes). `view-overlays` types `+clock` with the Enter listed in frame 32 and draws the clock from frame 33 |
| the option "show ranges" (4.A.6.4) | off, at the run's start | toggled by each console command `ShowRanges` (#1288; `view-overlays` types `+showranges`) |
| the status panel's slide `v` (4.A.8) | 0, when the match loads | at stage 20 of every battle frame |
| the game speed held (4.A.8, "The speed held"): the speed last given to `Speed` or `RestoreSpeed`, or a later view's `gameSpeed` | from the match's first view | by the views of frames of steps above 0 (4.A.8), by every `Speed` and `RestoreSpeed` call the module makes |
| the input-driven state read here: selection, the primary selected unit, the unit index, the hovered unit, the order mode, the definition being placed, the drag box's corners, the cursor world position, Shift held, paused | #1288 | #1288 |
| the box's start and end points and their height, shared by the drag box and the placement box, and the build site's validity (4.A.5) | the validity 0 when a match loads; the points not specified before their first write | by #1288 while a box is dragged, and by 4.A.5 at the start of the frames it names |

### 3.B State of chapter 4.B

This chapter's module state is:

- the feature table of 4.B.2 and the definitions it needs (4.B.2's keys), built on the frame that loads the match (`matchEvent` `PRESENTATION_MATCH_LOADED`, the first frame with a view) from the match's map file, its mission file and the game's files, and kept until the match ends;
- the clock of the animating feature types (4.B.10), or no state at all: the frame is a function of the number of ticks run since the match loaded, which a module may count (the sum of `steps` of its frames from the one that loads the match) and compute at each frame;
- the options `B-Opt-1` (feature shadows, default on) and `B-Opt-2` (dithered fog, default off), which the console area owns and this chapter reads at each frame; the in-game options menu (#1288) sets `B-Opt-1` too (4.C.9), and its visuals page's Undo Changes and its Cancel put `B-Opt-2` back (4.B.6).

The fog's masks of 4.B.6 are state too: the module keeps the `NX` by `NY` pairs of masks (4.B.6) from frame to frame of a match, with what 4.B.6 ("When the masks are taken") needs to decide when to take them anew: the cells' `ViewSight` and the `sightOptions` of the last frame that drew the fog, its `viewer`, the viewer's unit numbers in it, the death's watching points that live, and whether a camera operation or a tick's camera step since then calls for it. The fog's items and the features' items are not state: they are made in every frame.

### 3.C State of chapter 4.C

The module remembers, for each unit number (the `ViewUnit.id`, the number a pose names with `pose.unit`), the four things of
the table below: the unit's **memory**. A memory is **clear** (the "Made" column) at the start of a match and again after each
`SIM_EVENT_REMOVE_UNIT_SPEECH` event whose argument 0 is the unit's number. Nothing else clears it: not the unit's leaving the
view or returning to it, not its type. There is no memory to make or to drop: a unit never seen has a clear memory, and its
first pose or first draw steps it from there. A number goes to a new unit only after the death of the unit that held it, and every death raises one such event
(a unit the viewer cannot see included), so the module never has to tell a new unit from the one before it by what the view
shows. A frame applies its `SIM_EVENT_REMOVE_UNIT_SPEECH` events and its poses together in tick order (a tick's events, in the
order the frame gives them, before that tick's poses).
For each model feature spot of `ViewFeature` there is one memory of the same four things (the table below), made in the
first frame whose view has a model row with that spot number (4.C.8). A row with `drawn` 0 gives only its cell and its
`featureIndex` (`kit:docs/view.md`, "Features"). The memory is dropped in the first frame whose view has a model row with that
number and another `featureIndex`, `cellX` or `cellZ` (another feature has the number then, and the same frame makes its
memory anew), or has no model row with that number and no row with `drawn` 0 on the memory's cell with its `featureIndex`.
While there is such a row the feature is only out of the viewer's sight: its memory is kept, and so are its kept picture and
shadow picture in the picture memory (**[S]**: in no stored run does a model row turn to `drawn` 0). (`mission-radius`,
frame 1698: one `corpt_dead` takes the number of another that goes, with the same `featureIndex` and `cellX` 100 in place
of 101, and its picture is placed anew in the picture memory, 4.C.6a.) A feature that takes the place of one with the
same `featureIndex` on the same cell, with its number or while it is out of sight, cannot be told from it (**[S]**).

| Field | Made | Steps |
|---|---|---|
| pose angles (3 x signed 16-bit) | 0 0 0 | 4.C.5: set by each pose of the unit; set in each frame that draws the unit |
| draw count (the `model` items asked for the unit since it was last 0; only whether it is 0 is read) | 0 | 4.C.5: 0 by a pose with `dropped`; 4.C.6: 0 by a turn, plus 1 for each `model` item |
| kept picture (exists; full or plain, 4.C.6; where it lies in the picture memory, 4.C.6a) | none | 4.C.6, 4.C.6a; dropped by 4.C.9 |
| last drawn pose (turn, move, shown, cached, shaded of each piece, and the unit's `buildLeft`) | none | 4.C.6, in each frame that draws the unit |

All of it steps by frame, not by tick: the poses of a frame step the first two rows before the frame's first item, in
the order the frame gives them (tick, then unit), and the draw steps the rows as above in each frame that draws the unit.
A frame with `steps` 0 has no poses. A match start clears all memories. The module also keeps the options **shadows** and **unit shadows**
(4.C.9; the option **feature shadows** is read by area B, 3.B and 4.B.4, and owned by the console area) and the picture memory's stretches
and position (4.C.6a: one stretch of the whole memory and position 0 at a match start), which stretch holds the shadow
picture of which unit or feature (4.C.6a: none at a match start), and the debug overlay's mode and
the light (4.C.9). Nothing here is random.

The unit definition table, the footprints and each model's height, piece tree and COB piece names are built once per match
from the files service and not stepped.

### 3.D State of chapter 4.D

All of it is the module's own, in its memory, never in the view.

- the view stream: the 32-bit state and the count of draws; the count of the last `View` call;
- the ten lists of systems, each in order, with their records (4.D.4); the number of systems alive; created empty at a match
  start, dropped at its end;
- the shake: `running`, `strength`, `counter`, `sumX`, `sumY` (4.D.7), zero at a match start;
- the three explosion shadow animations (4.D.6.4): 42 pictures made once, from the load stream seeded with `PresentationLoad.crtSeed`, when the match is set up;
- the map's cell heights (area B's grid, 4.B.9), read for the wakes (4.D.4.8);
- the visible list of the latest frame with a view (4.A.2.1), which the speech events of a later frame test (4.D.1, step 1),
  and that view's unit rows (`id`, `owner`, `unitDefIndex`), where a speech event from before a frame's ticks looks its unit up
  (4.D.1, step 0);
- nothing for explosions, debris, exploded pieces and projectiles: they are drawn from the view alone.

Steps: the lists and the shake step once for each tick (4.D.1); creations happen at events (the tick's) and at the drawing of a
frame (4.D.6.3); resets at a match start.

### 3.E State of chapter 4.E

Created at the match's start (the first frame with a view, or the loading frames), reset with it (a new match), stepped as stated:

| State | Created | Stepped / changed |
|---|---|---|
| `scroll`, `target` | 4.E.3 | 4.E.4 each tick; 4.E.6, 4.E.7 |
| follow: `followedUnit` (id or none), and the hold memory of `specs/presentation-interface.md` 4.10 (`followHold` and the three followed coordinates of the view of the tick before, and whether a `StopFollow` came since) | none, none | 4.E.4 each tick; `followedUnit` set by `Follow`, the hold memory by 4.10 (no pinned count of the module's own) |
| shake: `running`, `strength`, `counter`, `sumX`, `sumY` (the same state as 4.D.7's, kept once) | all 0 | 4.E.5; draws from the view stream |
| `saved[0..3]` | all `(0, 0)` | `Save` |
| drag flag, mouse-scroll flag with `saved`, `start`, `C` | off | 4.E.6 |
| the current mouse event: kind, position, held state | once, at the run's start (a match load does not set it again): no kind, `(0, 0)`, nothing held; in a run that starts in the menus, the menus' last mouse move (E-U19) | replaced by each mouse move input, taken in by the frame that handles it (4.E.6; E-U19) |
| the queue of button events (at most 19, each with kind, position, held state) | once, at the run's start: empty | each button input appends, taken in by the frame that handles it; each frame takes from it as 4.E.6 says; emptied when the main menu opens (#1289) |
| held buttons and keys (left, right, Ctrl, Shift, Alt) | at the run's start: none | each button input and each key input of 17, 16 and 18, in listed order, taken in with the event |
| the key queue (at most 29 keys) | at the run's start: empty; emptied when a match is set up and by panels and screens (4.E.6) | inputs append, each frame takes from it (4.E.6) |
| the visit marks, one for each unit number | all clear at the match's start | `n`, selection actions of #1288 and the commander focus (4.E.6) |
| the geometry `rw rh posX posY`, the three targets, the picture, the mapped surface (and the final surface of the load), the hot spots | the match's first radar event | per radar event, 4.E.9 to 4.E.14 |
| `t0` of the blink | the first frame with a view | never (4.E.12) |
| the interface type | `PresentationLoad.interfaceType` | `PRESENTATION_INPUT_INTERFACE_TYPE` events, 4.E.6 |
| `GRAY` | once, from `palettes/palette.pal`, at the module's load or before its first use | never |
| the last `Scroll` call's value, the last `View` call's count | none | 4.E.15 |

## 4. Behaviour

Within one call of `Frame`, the observable result is the display calls, the interface calls and the other imports the module makes, in the order it makes them, and nothing else; each chapter says which of them depend on each other. A frame is a function of the view at the end of its last tick, the sim events and the input since the frame before, the frame time `steps`, and the module's state at the end of the frame before.

### 4.A Chapter A: the frame, its terrain and its overlays

Everything here is the `battle` scope: items on the target `screen` whose clip rectangle is inside the battle view
`128 32 640 448` (`128 32 W H-32` at another size, 4.A.10). Words used below, defined once:

- **View rectangle** `VR`: `Clip(128, 32, 640, 448)` on `screen`. Its inclusive form is `128 32 639 447`, `VW` = 512, `VH` = 416. This is the view of a screen of 640 by 480; at another size, 4.A.10.
- **scrollX, scrollY**: the camera, in pixels of the map. Area E gives them (the same two numbers the `terrain` item carries).
- **s16(v)**: the low 16 bits of `v` as a signed number. **whole(v)**: `s16(v >> 16)` with `>>` an arithmetic shift of a 32-bit
  value (the whole part of a 16.16 number). `>>` and `/` on possibly negative numbers: `>>` is arithmetic, `/` truncates to zero.
- **Screen position of a world point** (`wx`, `wy`, `wz` 16.16 fixed point, `wy` the height):
  `SX(wx) = whole(wx) - scrollX + 128`, `SY(wy, wz) = whole(wz) - (whole(wy) >> 1) - scrollY + 32`.
- **UiColour[0..15]**: the palette indices the interface draws in, the 16 first entries of the table of
  `palettes/guipal.pal` (4 bytes an entry, red, green, blue, unused) matched to `palettes/palette.pal`: entry `n` is the index
  `i` of the palette entry that has the least `|r - pr| + |g - pg| + |b - pb|` to guipal entry `n`, the lowest `i` on a tie.
  The result, checked against the stored frame palette: `0, 4, 2, 6, 213, 5, 203, 85, 90, 9, 233, 32, 211, 253, 194, 255`.
  `KeyColour` is 254 (the colour the `Text` calls leave out, and the back colour of every text of this area).
- **Input timing** (taken from #1288, observed here): a key or mouse event listed in the input events of frame `F` is handled
  before the picture of frame `F + 1`, except that the *held state* of the Shift key (key code 0x10) changes in the picture of
  frame `F` itself (a `key up shift` listed in frame 50 of `ui-scroll-groups` removes the overlays of frame 50; a `key down f11`
  listed in frame 13 of `display-debug-overlay` shows its text first in frame 14, and a `mouse left down` listed in frame 14 of
  `ui-click-select` shows its box first in frame 15). A frame reads at most one mouse event (4.E.6), so
  button events that arrive together take successive frames. When `F` has `steps` 0, or the frame before `F` has a view and `steps` 0
  (the ticks were stopped), an event listed in `F` is handled before the picture of `F` itself (4.E.6). Stored cases: in
  `view-overlays` the `key down` of the Pause key listed in frame 218 (the pause picture, drawn in frames 213 to 217, is gone
  in frame 218); in `view-pause-pieces` the `key down` of the Pause key listed in frame 174 (the pause picture, drawn in frames
  169 to 173, is gone in frame 174); and in `ui-dialogs` the `key down` of the Pause key
  listed in frame 19 (the pause picture is gone in frame 19); the mouse button events listed in frames 36, 49, 100, 108, 112 and 120,
  whose redraws of a panel or dialog (4.A.2) are in the same frame; the `mouse left up` listed in frame 53, a frame that runs ticks again, which closes
  the options panel (the pause picture is gone in frame 53); and the one listed in frame 124 that confirms the exit (frame 124 is the exit
  frame of 4.A.1). In `view-shadow-again` (the in-game menu that the key F2 opens, with the options menu in it) the redraws of a menu
  for the button events listed in frames 31, 42, 48 and 52 are in the same frame, as is the effect on the battle items of the
  `mouse left up` events listed in frames 36 and 42 (4.C.9); the one listed in frame 52, a frame that runs ticks again, closes the
  in-game menu (the pause picture is gone in frame 52).

### 4.A.1 The frames that hold a battle frame

A frame with a view (view mode 1, 2 or 3 of `kit:docs/presentation-recordings.md`) holds a battle frame, with these exceptions and
facts, observed in the 30 stored lists and in `scopes.txt`:

1. A frame with no view has no battle item. In the 126 stored runs of this part's own kit that start in a match, the frames with no view are the loading
   screens numbered 1 to 3, and, before any match ends, the first view is in frame 4 (tick 1 in 121 of them, tick 3 in
   `view-steps` and `view-steps-pieces`, 901 in `load-midgame`, 151 in `load-targets`, 101 in `load-camera`). `frontend-skirmish`, `frontend-endgame`, `frontend-still-mouse`, `frontend-menu-settings` and `frontend-endmission` start in the menus and start a match from there (`StartMatch`): of
   the 574 frames of `frontend-skirmish`, 1 to 275 have no view and 276 to 574 have one (299 frames, ticks 1 to 299); of the 431
   frames of `frontend-endgame`, whose match the console line `+iwin` ends at tick 30, 1 to 275 have no view, 276 to 305 have one
   (30 frames, ticks 1 to 30) and 306 to 431 have none (of the three others, `frontend-still-mouse` has its first view in frame 276, `frontend-menu-settings` in frame 834 and `frontend-endmission` in frame 163, each preceded by the frame of the load's events, 274, 832 and 161). The frame whose ticks end a match (`matchEvent`
   `PRESENTATION_MATCH_ENDED`) holds a view and a whole battle frame like any other (`frontend-endgame` frame 305: `scopes.txt`
   counts 106 `battle` items), and the frames after it, in the menus, have no view and no battle item. In the 128 recordings
   `scopes.txt` counts battle items in every frame with a view but `ui-dialogs` frame 124 (item 3), and in no frame without one; the leave's recording `ui-exit-to-menu` has the held view of tick 11 in its frames 38 to 86 and no battle item in them (the frontend spec's 4.F.1).
2. Every frame with a view draws the whole battle frame again, whether or not ticks ran: a frame with `steps` 0 holds the same
   stages as one with `steps` 1. What differs is only what steps by tick (D's particles, E's camera, GAF animations of the
   pictures) and what depends on the input alone. No tick steps anything in a frame of 0 steps and no message expires in it;
   what drawing moves on once a frame still moves, such as the smoke and flame each trailing exploded piece makes anew
   (4.D.6.3). The pause, the options panel and the exit
   menu stop the ticks (`view-overlays` has a pause too, frames 214 to 218, and `view-pause-pieces` one, frames 170 to 174; the
   menus that F2 opens hold frames 25 to 51 of `view-shadow-again` at `steps` 0, tick 21, and, in two lists of
   `reference-traces-v86`, frames 125 to 147 of `ui-message-keys` and 275 to 297 of `ui-score-panel`): the 60 frames of `ui-dialogs` with a view and `steps` 0 are 15 to 19 (the pause), 30 to 52 (the options
   panel) and 93 to 124 (the exit menu), and 59 of them have a battle frame (124 is the exit frame of item 3).
3. The frames with a view that hold no battle frame are the frame in which the exit menu's Yes is clicked and the
  interface leaves the match (#1288), and, in `ui-exit-to-menu`, frames 38 to 86 (the held view of tick 11; frame 38 is the click's, the others are the menus' frames of the frontend spec's 4.F.1): the click's frame holds `Clear` of the whole `screen` and the dialog's own items, and no `Terrain`
   (`ui-dialogs` frame 124: `clear screen 0 0 640 480 0`, the last frame of that run; frame 38 of `ui-exit-to-menu` ends with the same blank after its closings).
4. The battle frame has two conditions, "draw the objects" and "present". Every frame of every stored scenario
   runs it with both 1 ("present" only flips the finished picture to the display: no item). With "draw the objects" 0 (a
   screenshot of the whole map and the movie capture, both reached only by debug keys that no stored scenario presses) the
   battle frame leaves out: the units of stages 9 and 12 (their selection boxes too), particle layers 6, 7 and 9, the
   projectiles, the explosions, the hit bars and group digits, the goal drawing, the fog, the drag box and the placement box,
   the messages, the debug text and the profile bars; the features, the other particle layers and the rest stay. No scenario reaches it (Unrecorded
   A-U1). The module draws the frame as "draw the objects" 1 only.
5. A match of game type 3 whose end screen opens draws the battle frame a second time in one frame, with the message log
   emptied (`head` = `tail` = 0) before it; no stored scenario does.

### 4.A.2 The order of the items of a battle frame

The groups of items of a battle frame, in the order the module asks for them (a row whose condition fails asks for nothing). The row
numbers are labels that the other chapters use ("stage 9"); only the order matters. Items of different rows depend on
each other whenever their areas overlap on `screen` (`kit:docs/display-log.md`, "Which orders count"), so the order below is the order
that counts for everything two rows can both touch. Other areas' items are named by their row; a row's own items are in
the section named.

| # | Stage | Clip | Items | Owner |
|---|-------|------|-------|-------|
| 0 | `Clip(128, 32, 640, 448)` | VR | none | A |
| 1 | the terrain | VR | `Terrain` | 4.A.3 |
| 2 | the map debug overlay, when the map overlay mode is not 0 | VR | `Line`, `Polygon`, `Text`, `Fill` | 4.A.4 |
| 3 | the cursor cross, when the map overlay mode is 2 | VR | 2 `Line` | 4.A.4 |
| 4 | the resource panel, unit panel and minimap | `Clip(0, 0, 640, 480)` | interface scope | #1288, E |
| 5 | `Clip(128, 32, 640, 448)`; the unit rows of 4.A.2.1 are those of this frame's scroll | VR | none | A |
| 6 | particle layers 0, 1, 2 | VR | D | D |
| 7 | every feature that is *not tall* (4.A.2.2), row by row of the feature window | VR | B | B |
| 8 | particle layers 3, 4 | VR | D | D |
| 9 | for each row `r` of the unit rows, `r` from 0 up: the units of row `r` whose `ViewUnit.ground` is 1 (each: its selection box, then its model), then the *tall* features of the tile row that row `r` maps to | VR | A (box), C, B | |
| 10 | particle layer 5 | VR | D | D |
| 11 | particle layer 6; the projectiles; the explosions; particle layer 7 | VR | D | D |
| 12 | for each row `r` of the unit rows, `r` from 0 up: the units of row `r` whose `ground` is 0 (each: its selection box, then its model) | VR | A (box), C | |
| 13 | particle layer 8 | VR | D | D |
| 14 | the order overlays, when Shift is held | VR | 4.A.6 | A |
| 15 | for each unit of the visible list: its hit point bar and group digit; then particle layer 9 | VR | 4.A.8; D | A, D |
| 16 | the goal drawing, when the debug masks 1 and 2 are both on | VR | 4.A.8 | A |
| 17 | the fog of war | VR | B | B |
| 18 | the drag box, or the placement box | VR | 4.A.5 | A |
| 19 | the score panel (game type 2 or 3), `Clip(0, 0, 640, 480)` first and `Clip(128, 32, 640, 448)` after | | interface | #1288 |
| 20 | the status panel (Space held, and while it slides away) | VR | 4.A.8 | A |
| 21 | the network statistics | VR | 4.A.8 | A |
| 22 | the message log | VR | 4.A.7 | A |
| 23 | the debug text, when debug mode is on | VR | 4.A.9 | A |
| 24 | the pause picture; the banners; the game clock; the lag hourglass | VR | 4.A.8 | A |
| 25 | `Clip(0, 0, 640, 480)`; the menu layers (dialogs) | their own | #1288 | #1288 |
| 26 | the profile bars and the options scroll bar | | 4.A.8 | A |

The clips of this table are those of a 640 by 480 screen. At another size `Clip(128, 32, 640, 448)` is `Clip(128, 32, W, H - 32)` and `Clip(0, 0, 640, 480)` is `Clip(0, 0, W, H)` (4.A.10).

Stages 4 and 19 (and the sound and interface calls of #1288 and #1290) are not battle scope, but their items are in the
frame's list and the layers of the scope's digest are the whole frame's (`kit:docs/presentation-recordings.md`, "The rule"): the
module keeps stage 4 between stage 3 and stage 5 and stage 19 between stage 18 and stage 20, as the table has it.

A frame that handles an input event of #1288 before its battle frame may make items of that event first: in 29 frames of 8
of the lists (`ui-click-select` 26 and 37, `ui-dialogs` 36, 49, 53, 100, 108, 112 and 120, `ui-scroll-groups` 36, 285,
295, 305, 315 and 325, `display-chat-dither` 30, `ui-share-chat` 51 and 52, `view-bars-builds` 88, `view-overlays` 33, 47,
55, 134, 201 and 227, `view-shadow-again` 31, 42, 48 and 52) one or two `blit` items on the target `screen` come before
the `terrain` item (and before the `Clip` of stage 0): each copies a saved picture (`SAVE UNDER`, `SAVE UNDER#2`, ...)
back onto `screen` where a panel or dialog has just closed or changed, or (`ui-dialogs` 36, `view-shadow-again` 31) the
picture `BKUPSURFACE`. Their areas are `0 128 128 480` (`ui-click-select`, `ui-scroll-groups`, `ui-dialogs` 53,
`ui-share-chat` 52, `view-bars-builds` 88, `view-overlays` 134, 201 and 227, `view-shadow-again` 52), `0 126 128 480`
(`ui-dialogs` 36, 49, `view-shadow-again` 31, 42 and 48), `0 0 300 480` (`ui-dialogs` 36 and `view-shadow-again` 31, last
of their items), `128 447 640 480` (`display-chat-dither` 30, `view-overlays` 33, 47 and 55), `309 162 459 317`
(`ui-dialogs` 100, 108, 120), `184 190 584 290` (`ui-dialogs` 112) and `324 51 557 447` (`ui-share-chat` 51). Their owner
is the panels and dialogs of #1288, and they are **not** items of the `battle` scope even when their area lies inside the
view (`309 162 459 317`, `184 190 584 290` and `324 51 557 447` do): they are made before the frame's `Clip` of stage 0,
so the clip of `screen` is not `VR` and the scope rule of `kit:docs/presentation-recordings.md` puts them in the `interface`
scope. Checked on every frame with a view of the 30 lists (11429 frames): the count of `battle` items of a frame (`bc` of
`scopes.txt`) is exactly the number of its items on `screen` with an area inside `128 32 640 448` (`128 32 W H-32` in the five recordings of another size, 4.A.10) that are not `blit`, but
in `view-overlays` frames 474 to 485 and `view-speed` frames 18 to 72, where the score panel (stage 19, `interface` scope)
has 19 to 30 items inside the view that `bc` does not count either. Of the lists `reference-traces-v86` and `reference-traces-v87` add, `ui-message-keys`, `ui-view-place` and `ui-build-place` agree in every frame; `ui-score-panel` frames 129 to 200 and `ui-held-timers` frames 9 to 265, where the score panel is up, hold more such items than `bc` counts, the panel's. The module makes these items in the order above (they
are the first of the frame's list) when its interface part (#1288) asks for them. None is a `battle` item, but a frame's
`battle` `set` depends on those of them that draw on `screen` or copy from it, and on the copies that made their sources: they
set the layer of the `terrain` item and of what overlaps it (`kit:docs/display-log.md`, "Which orders count"). A panel, menu or
dialog that opens copies the pixels of `screen` under it into a new surface (a `blit` on that surface whose source is
`screen`), and one that closes copies them back. The unit info dialog of the interface spec's 4.8.8 is one: in `ui-unit-info` the opening's `blit UNITINFOx.GUI 0 0 325 190 screen -221 -145` (frames 28 and 62) and the close's `blit screen 221 145 546 335 SAVE%20UNDER#2 221 145` (frames 41 and 87) are such items, and they are `interface` items: they reach the `battle` `set` of those four frames only through the layer they raise on the terrain item, whose layer the `battle` `set` hashes (the frames' battle count is not raised by them). In the in-game options menu, the first click on a page button after the
options panel opened makes, before the `Clip` of stage 0 and in this order:

1. `blit PREFS.GUI#2 0 0 128 354 screen 0 -126`
2. `blit SAVE%20UNDER#3 0 0 128 354 PREFS.GUI#2 0 0`
3. `blit screen 0 126 128 480 SAVE%20UNDER#3 0 126`
4. `blit VISUALRT.GUI 0 0 278 354 screen 0 -126`
5. `blit screen 0 0 300 480 BKUPSURFACE 0 0`

(`view-shadow-again` frame 31, where the frame's `battle` `set` takes all five.) A later page change **[S]**, a page's Undo
Changes (`view-shadow-again` frame 42) and its Restore Defaults **[S]** make 1 to 4. Item 4 is the page's own surface
(`SPEEDSRT.GUI` for the Interface page, `ui-message-keys` frame 131); item 5 puts back that rectangle of `screen` as it was
when the panel opened. A surface's name is the game's name for it, with a suffix when that name is taken
(`kit:docs/display-log.md`, "Names"): a name is taken while a surface made under it is not freed, and until the end of the frame
when one made under it was freed earlier in the frame after an item drew on it or read it. A surface made under a taken name
is `<name>#<n>`, `n` the smallest from 2 whose name is not taken, so no two surfaces have one name in a frame. A module names
a surface as the game does and never spells the suffix (`kit:docs/presentation-gate.md`, "The names of surfaces"). In frame 42 of
`view-shadow-again` the frame's first items draw on the page's surface `VISUALRT.GUI`, the game frees it and makes it again,
and item 4 is `blit VISUALRT.GUI#2 0 0 278 354 screen 0 -126`: the dialog's items of frames 43 to 48 are on `VISUALRT.GUI#2`
too, and a surface keeps its name until the game frees it.

In the 8240
frames of the 14 lists of `reference-traces-v80` the items of stages 1, 2, 4, the group 6 to 13, 14, 17, 18, 22, 23, 24
and 25 (told apart by their kind or picture) come in the table's order; in their 8197 frames with a battle frame the
units' `model` items come in the order of stages 9 and 12 (the ground units by unit row inside the feature window, then
the others by unit row).

What each other area's stage must know:

- **Particle layers.** Layers 0 to 9 of D sit at stages 6, 8, 10, 11 (layers 6 and 7, around the projectiles and explosions),
  13 and 15, as the table says; layers 0 to 5 and 8 are drawn whatever else, 6, 7 and 9 only with "draw the objects".
- **Features (B).** Stage 7 and the tall features of stage 9 use the *feature window*, below. Fog (B) is stage 17, after
  everything of the world and before the boxes and the text.
- **Units (C).** A unit is a stage 9 unit when `ViewUnit.ground` is 1 and a stage 12 unit otherwise. For a unit, in either
  stage, the module makes in this order: the selection box of the unit when it is selected (4.A.5; made even when the unit
  has no model to draw), then the unit's `Model` (and the `Cargo`, `Shard` and other items C specifies) when the unit "has a
  script": the rule of 4.C.2, that the file `scripts/<unitname>.cob` of its definition is present in the files
  service. `ViewUnit.pieceCount` is not that test (it is 0 too for a truncated view, and for a script with no pieces) and the module does not read it for this.

#### 4.A.2.1 The visible list and the unit rows

Each frame, before stage 1, the module makes the **visible list**: the units of `PlayerView.units` whose `relation` has no
`VIEW_RELATION_UNSEEN`, in table order (ascending id), that pass this test (a unit with `unitDefIndex` 0 is not in the
table; every unit of the table is live). 3.1c lists a unit that passes the test when it is the viewer's or the viewer sees
it, which is what the rows without that bit are **[S]**; `ui-view-place` frame 22 draws the
selected commander's model and selection box, and from frame 23, the first after `+view 1`, when it is such a row of the
controller's, the list holds neither **[V]**.

- Let `fx`, `fz` be the footprint in cells of the unit's definition (`unitDefIndex`) and `H` its model height (16.16), exactly as
  4.C.3 gives them: this section needs from chapter C those three quantities of each unit definition and nothing else. With a
  footprint below 2048 cells a side, the model's box is `mx0 = -8 fx`, `mx1 = 8 fx`, `mz0 = -8 fz`, `mz1 = 8 fz`, `my0 = 0` and
  `my1H = whole(H)` (the box is centred on the unit's position in x and z, stands on its y, and is `whole(H)` high). `ux, uy, uz` are `whole` of the unit's `x, y, z`.
- `x1 = mx0 + ux - scrollX`, `x2 = mx1 + ux - scrollX`, `z1 = mz0 + uz - scrollY`, `z2 = mz1 + uz - scrollY`,
  `y2 = my1H + uy`, `y1 = my0 + uy`.
- When `ViewUnit.ground` is 0, `y1` is cut to at most
  the height byte of the map cell `(ux >> 4, uz >> 4)` (cell heights are byte 0 of the 4-byte records of the map's `.tnt`
  attribute table, `MW * MH` records row by row; the map is the one `Terrain` names, except that for a campaign match the menus started it is the mission's file, 4.B.2; a cell outside the map changes nothing).
- `left = x1 + 128` and `right = x2 + 128`; `top` is `z1 + 32` less half of `y2` (`y2 >> 1`), and `bottom` is `z2 + 32` less half of `y1`.
- The unit is in the list when `left <= 639`, `right >= 128`, `top <= 447` and `bottom >= 32` (at another size `W - 1` and `H - 33` replace 639 and 447, 4.A.10).

The **unit rows** (58 and 44 are those of a 640 by 480 screen; `VH / 16 + 32` rows and `VW / 16 + 12` slots at another size, 4.A.10): 58 rows of 44 **slots** each, one array of `58 * 44` slots, slot `row * 44 + k` being the `k`-th of
row `row`, and a count for each row, all counts 0 at the start of the frame. For each unit of the visible list in order,
`row = (uz - scrollY) / 16 + 16` (C division, toward zero; `uz` the unit's `whole(z)`). When `0 <= row < 58`, with `n` the
units already counted in that row, the unit is written to slot `row * 44 + n` and the row's count becomes `n + 1`. Nothing
holds `n` below 44, and a slot holds what was written to it last. When every unit is in, **the entries of row `R`** are what
the slots `R * 44` to `R * 44 + count(R) - 1` then hold, in slot order; stages 9 and 12 walk these entries. For rows of at
most 44 units they are the row's units in list order. When `count(R) > 44`:

- for `R` below 57, the entry `44 + k` of row `R` (`k` from 0) is read from slot `k` of row `R + 1` (row 57 has no row
  after it: below);
- when `count(R + 1) > k`, that slot was written both by the unit counted `44 + k` in row `R` and by the unit counted `k` in
  row `R + 1`, and holds the one that comes **later in the visible list**; the other is in no entry and is not drawn;
- the unit the slot then holds is an entry of both rows: it is drawn twice, each time in full (its selection box, its
  `model`, its `cargo` items, with 4.C.6 followed in turn, so that the second drawing sees what the first kept);
- when `count(R + 1) <= k`, the slot holds the unit of row `R`, which is drawn once, as an entry of row `R`.

An entry is tested for its own `ground` in each stage, and is drawn at its own position; only the order of the items, and
which units have one, follow the entries. The visible list itself, which stage 15 walks, is not changed.

Checked: the unit keys of the `model` and `cargo` items of every frame with a view of `view-fleet` (339) and `view-fog-edges`
(514) are those of these entries, in order, with cargo as 4.C.7 gives it. Rows of more than 44 are in `view-fleet` frames 268
to 342 (row 36, 45 to 57 units; in 63 of those frames row 37 has units of its own, which lose their slots: 176 slots in all,
each to a unit of row 36 later in the list, which then has two `model` items, the letters `n` then `k` in 136 cases and `k`
twice in 40) and `view-fog-edges` frames 480 to 517 (row 34, 46 units, row 35 empty). No stored list holds a shared slot that
the unit of row `R + 1` wins, a unit drawn twice with a cargo or a selection box, two rows over 44 in one frame, a row of
more than 57 units, or a row 57 over 44. In that last case 3.1c writes past the end of the memory of its array, and what it
then draws is not specified (Unrecorded A-U3).

#### 4.A.2.2 The feature window and the rows of stage 9

With `vx = scrollX / 16`, `vy = scrollY / 16` (truncating), and `MW`, `MH` = `PlayerView.mapWidth`, `mapHeight` (cells):

- (`h = 58` and `w = 44` below are `HR` and `WS` of 4.A.10 at another size.) `y0 = vy - 16`, `h = 58`; when `y0 < 0`: `skip = -y0`, `h = h - skip`, `y0 = 0`; else `skip = 0`. When `h + y0 > MH - 1`:
  `h = MH - y0 - 1`.
- `x0 = vx - 10`, `w = 44`; when `x0 < 0`: `w = w + x0`, `x0 = 0`. When `w + x0 > MW - 1`: `w = MW - x0 - 1`.
- Stage 7 visits the cells `(x, y)` for `y = y0 .. y0 + h - 1`, `x = x0 .. x0 + w - 1`, row by row, left to right. B says what a
  cell draws; the cells that hold a feature whose height is 10 or more ("tall") are *marked* and not drawn in stage 7.
- Stage 9, for `i = 0 .. h - 1` (not for every unit row): the ground units of unit row `i + skip`, then the marked
  cells of tile row `y0 + i`, `x = x0 .. x0 + w - 1`, each drawn as B says. A ground unit in a unit row below `skip` or from
  `skip + h` on is never drawn (A-Q12). Stage 12 walks every unit row `0 .. 57` (`0 .. HR - 1` at another size, 4.A.10) and draws no feature.

### 4.A.3 The terrain item

Stage 1, once in every battle frame: `Terrain(map, scrollX, scrollY, 128, 32, 640, 448)` (`128, 32, W, H - 32` at another size, 4.A.10: `terrain screen 128 32 1600 1168` at 1600 by 1200).

- `map` is the match's map name, as the scenario's `map` key spells it (`The Pass`, `Hundred Isles`, ...; in a run that
  starts from a saved game, the saved game's map as the save holds it), passed spelled (section 2: `The%20Pass`):
  `PresentationLoad.map` (the bytes up to the first 0) when the run began in a match, a run that starts from a saved game
  (`PresentationLoad.fromSave` 1) included, and for a match the module started with `StartMatch`, the `map` of that call's
  `PresentationMatch`. It is the same for every frame of the match (`PresentationLoad.map` is empty for a run that starts at
  the menus).
  The name for a campaign match started with `StartMatch` (game type 1) is the same: the record's `map`, which the menus fill with the stored settings' map name, **not** the mission's name in the campaign (the frontend spec's 4.B.9; recorded in `frontend-endmission`, whose `Terrain` items carry `Canal%20Crossing` while the match's cells, features and start position are those of the mission's file, 4.B.2). Which other settings' names occur is Unrecorded A-U4.
- `scrollX`, `scrollY` are E's camera of this frame (`terrain screen 128 32 640 448 The%20Pass 304 32` in every frame of
  `ui-scroll-groups` that has not scrolled).
- The rectangle is always the view rectangle: `x0 = 128`, `y0 = 32`, `x1 = 128 + 512`, `y1 = 32 + 416` at 640 by 480, the size of every
  recording but five; at another size it is `x1 = W` and `y1 = H - 32` (4.A.10).
- There is exactly one `Terrain` item in each battle frame (checked in all 30 lists, 11428 items; in the 14 of `reference-traces-v80`: 900, 250, 27, 30, 20, 900, 1450, 3610,
  70, 40, 70, 120, 655 and 55 items for as many frames with a view, and none in the exit frame of 4.A.1).

### 4.A.4 The map debug overlay and the cursor cross

Both need debug mode and are the module's own state, set from input (the keys are #1288's; this section says what they set):

- **Debug mode** (the debug-mode flag): toggled by each `key down` of F11 (key code 122) without Ctrl held; a `key up` does
  nothing. Turning it off also clears *Info* and sets the map overlay mode to 0. This key, `i` and `m` are keys of the key
  queue (4.E.6), one a frame.
- **Info** (the debug-info flag): toggled by the character `i` while debug mode is on. In the battle view its only effect is the
  last word of the third debug text (4.A.9), `ON` or `OFF`; no stored run types `i` (Unrecorded A-U17).
- **Map overlay mode** (the map overlay mode, 0 to 4): the character `m` adds 1 to it, 4 wrapping to 0, while debug mode is on.
- The 3.1c game enables F11 only after the cheat code (a console line, `kit:docs/commands.md`, section 3) or the setup
  key `debug_keys 1`; no field of the recording says so (Unrecorded A-U5). The stored scenarios that press F11 enable
  it (`display-debug-overlay` and `view-overlays` by the cheat code, `ui-debug-keys` by `debug_keys 1`), so the module treats the debug keys as
  always enabled.
- Other characters typed in debug mode belong to #1288: it has debug keys that send commands to the game, among them `=` (61)
  and `]` (93), which `ui-debug-keys` types (listed in frames 48 and 54); and while debug mode is on the characters `+`, `-`, `=`
  and `_` do not change the game speed: the module makes no `Speed` call for them and adds no speed line (4.A.8). `=` and `]` change none of the three
  states above and make no item of this chapter: what the game does with them reaches the battle view through the view alone.

**Stage 2, the map overlay mode other than 0.** Let `cx0 = scrollX / 16`, `cy0 = scrollY / 16` (truncating, the camera is not
negative), `cx1 = min(32 + cx0 + 1, MW - 1)`, `cy1 = MH - 1`, and `h(x, y)` the height byte of cell `(x, y)` (the map's
`.tnt`: the 4-byte records of the attribute table, byte 0 of each; `MW * MH` records, row by row). For each `y` from `cy0`
while `y < cy1`, then for each `x` from `cx0` while `x < cx1`, with
`p0 = (16 (x + 8) - scrollX, 16 (y + 2) - (h(x, y) >> 1) - scrollY)`, `p1` the same for `(x + 1, y)`, `p2` for `(x + 1, y + 1)`
and `p3` for `(x, y + 1)`, and `sea` = `PlayerView.seaLevel`, mode 2 makes:

1. `Line(p0, p1, c)` and `Line(p0, p3, c)` with `c = UiColour[15]` (255) when `h(x, y) > sea`, else `UiColour[13]` (253).
2. With `c = PlayerView.cells[y * MW + x]` (an entry past `cellCount` is 0) and `u = c & VIEW_CELL_UNIT_MASK`: a cell with `u` not 0
   makes `Polygon(u & 255, p0 p1 p2 p3)` (`u` is the unit's `ViewUnit.id`). A cell with `u` 0 whose **feature number** `o` is
   not `0xffff` makes `Polygon((o - 56) & 255, p0 p1 p2 p3)`. `cells` holds no feature number: the module makes `o` from
   `features`, the footprints of the feature definitions and the map file, as the first of these that applies: the
   `featureIndex` of a row of `features` at its anchor cell (`cellX`, `cellZ`); `0xfffc` at a cell whose feature in the map
   file's attribute table is `0xfffc` (4.B.9, version 0x2000); `0xfffd` at a **border cell** at which no row of
   `features` has been anchored in an earlier frame of the match **[S]**; `0xfffe` at another cell of the
   footprint of a row of `features`; else `0xffff`. The border cells are: every cell of the columns `MW - 2` and `MW - 1`; in
   each column `x` the cells `y = 0, 1, ...` for as long as `16 y - (h(x, y) >> 1) < 0`; in each column, for
   `y = MH - 1, MH - 2, ...` for as long as `16 y - (h(x, y) >> 1) > 16 MH - 128`, the cell `(x, y - 1)`; and, when the key
   `lavaworld` of the mission file's `GlobalHeader` is not 0, every cell for which the least of the heights of `(x, y)`,
   `(x + 1, y)`, `(x, y + 1)` and `(x + 1, y + 1)` is at most `sea`. (No stored overlay frame holds a void cell or a border
   cell, Unrecorded A-U6.)
3. A cell with a **second unit** `q` (the unit in the air over it) makes two more `Line`s of colour `q & 255`:
   `Line(p0, p2)`, then `Line(p1, p3)`. The view has no such field; the module makes `q` from `units`. The units in the air
   are those with `ViewUnit.ground` 0 and `carrier` 0. Such a unit, of footprint `(fx, fz)` cells (4.C.3), has the origin
   cell `ax = (x - fx * 0x80000 + 0x80000) >> 20` and `az` the same with `z` and `fz` (`x`, `z` the 16.16 position, `>>`
   arithmetic); it holds no cell when `ax < 0`, `az < 0`, `ax + fx >= MW` or `az + fz >= MH`, and else the cells
   `(ax + i, az + j)`, `0 <= i < fx`, `0 <= j < fz`. `q` is the `id` of the unit in the air that holds the cell. When
   several hold one cell, 3.1c's field has the one of them that took it and has kept it since, which depends on how they came
   there and is in no view (Gap, A-U6): the module takes the lowest `id`. A unit in the air that is not in `units`
   (`kit:docs/view.md`, "Units": a unit neither the viewer's nor the controller's that the viewer does not see) cannot be known
   (Gap, A-U6); a row with `VIEW_RELATION_UNSEEN` counts like any other. Checked: the
   eight lines of colour 5 in each of `view-overlays` frames 424 to 433, those of the four cells of the viewer's `armpeep`
   (`id` 5, footprint 2 by 2) in the air; no cell of those frames is held by two. Then, when `c` has `VIEW_CELL_FLAG`, four `Line`s of colour 255, with `mid(a, b) = ((a.x + b.x) / 2, (a.y + b.y) / 2)`
   (`/` truncating toward zero): `mid(p0, p1) + (0, 2)` to `mid(p1, p2) - (2, 0)`, then `mid(p1, p2) - (2, 0)` to `mid(p2, p3) - (0, 2)`,
   then `mid(p2, p3) - (0, 2)` to `mid(p3, p0) + (2, 0)`, then `mid(p3, p0) + (2, 0)` to `mid(p0, p1) + (0, 2)`. No stored overlay
   frame holds a flagged cell, so no stored list holds these lines (Unrecorded A-U6).

After each row, if no cell of the row had `p0.y < 480`, the overlay stops (the row is finished first; the bound 480 is the screen's height at 640 by 480, and at another size it is Unrecorded: no stored run draws the overlay there). `Line` items whose box lies
outside `VR` are dropped by the host. Occupancy, checked on `display-debug-overlay` frames 26 to 33: the commander at `(560, 240)`
(footprint 2 by 2) holds the cells `(34, 14)`, `(35, 14)`, `(34, 15)`, `(35, 15)`, each with unit 1, and gets colour 1 (its id); the other player's
commander holds four cells with unit 251. A feature of footprint `(a, b)` (the feature definition's `footprintx`, `footprintz`) anchored at
`(cellX, cellZ)` (`ViewFeature`) puts `(featureIndex - 56) & 255` on the anchor cell and `(0xfffe - 56) & 255 = 198`
on the other cells `(cellX + i, cellZ + j)` for `0 <= i < a`, `0 <= j < b`: the anchor is the footprint's corner of lowest x and z, and the footprint extends towards higher x and z. The anchor `(33, 19)` of feature 0 (colour 200) has the 8 other cells of its 3 by 3 footprint, `(34..35, 19)`, `(33..35, 20)` and `(33..35, 21)` (colour `198`). The 8 frames hold
every line and polygon of this stage in the order above (the lines of one cell, then its polygon, cell by cell); no other kind of cell is in them.

Modes 1, 3 and 4. The stored frames of any of them are `display-debug-overlay` 24 and 25 (the first `m`, listed in frame
23: mode 1 with no selected unit, which makes no item of stages 2 and 3) and frames of `view-overlays` (A-U6 says what
they show):

- Mode 1: 3.1c draws two things here that the view does not carry, and **neither is judged**
  (`kit:docs/presentation-gate.md`): for each cell, when the first selected unit has a movement class, the two diagonals
  `p0 p2`, `p1 p3`, coloured by what the pathfinder holds for the class there; and, whatever is selected, for a cell the
  pathfinder holds in its search, a `Text` `G` (font `smlfont`, its colour one draw of the view stream `& 255`) and the
  lines of an arrow. The view has no pass map and no pathfinder cell: the module makes no item, and no draw, in mode 1.
- Mode 3: for each cell the two lines of step 1 of mode 2, then
  `Text("smlfont", UiColour[15], KeyColour, KeyColour, p0.x + 2, p0.y + 2, metal)`, `metal` the cell's metal value in
  decimal. The view has no metal per cell; the module makes the values when the match loads, and they do not change during
  it:
  1. every cell takes the low 8 bits of the integer key `SurfaceMetal` of the match's schema (4.B.2, step 2; the key lies
     in the schema's record), or 0 when the key is absent or negative;
  2. then, for each row of `features` of the match's first view, in the table's order (anchor cells, row by row) whose
     definition (4.B.2) has the integer key `indestructible` with its lowest bit 1, and the integer key `metal` with low 16
     bits `v` not 0 (each 0 when absent): the cells `(cellX + i, cellZ + j)`, `0 <= i < footprintx`,
     `0 <= j < footprintz`, that are inside the map take `v & 255`.
  A loaded saved game brings its own values, which are in no view or load record, and a map file of a version other than
  0x2000 is Unrecorded (A-U6). Checked: every line and number, in order, of `view-overlays` frames 434 to 443, 832 numbers
  a frame: 823 `3` (The Pass's schema has `SurfaceMetal` 3) and 9 `223`, the cells `(33..35, 19..21)` of the `RockMetal3`
  anchored at `(33, 19)` (`indestructible` 1, `metal` 223, footprint 3 by 3).
- Mode 4: `Line(p0, p1, UiColour[0])`, `Line(p0, p3, UiColour[0])`, and when the viewer's explored count of the sight grid cell `(y / 2) * gridWidth + x / 2`
  is not 0 (`sight` says `VIEW_SIGHT_IN_SIGHT`; a hidden cell may have a count the view does not give; the controller's eye takes no part): `Fill(p0.x - 5, p0.y - 5, p0.x + 6, p0.y + 6, UiColour[15])`.
- The console command `contour` (typed in the chat dialog, #1288) with a spacing other than 0 adds contour lines to every
  cell of this stage, and makes the stage draw with the mode 0 too: not specified (Unrecorded A-U6).

**Stage 3, the cursor cross**, when the map overlay mode is 2: with `(cx, cz, ch)` the cursor's world position in whole pixels (x, z, height; #1288
and 4.E.8 keep it: the world point under the mouse, `PlayerView` has none), `X = cx - scrollX + 128`, `Y = cz - (ch >> 1) - scrollY + 32`:
`Line(X - 2, Y, X + 2, Y, UiColour[15])` and `Line(X, Y - 2, X, Y + 2, UiColour[15])`. These come right after the overlay's
lines of the last row. In `display-debug-overlay` no mouse event has happened, the cursor is at the window position 0 0,
clamped to the view's corner, and the cross is at `128 32` (the two lines `126 32 130 32` and `128 30 128 34`).

### 4.A.5 Selection boxes, the drag box and the placement box

**What this section is given.** Which units the selection holds (the unit a click picks, the units a drag takes, the keys and
the groups), when a box drag is on, the drag box's start and end world points, the order mode and the definition being placed
are the interface's state, which ozgb/byte-tactics-moddable#1288 specifies (the cursor's
world point is 4.E.8's); the same holds for the hovered unit and
the unit index that 4.A.6 reads. Neither the view nor the recording holds any of them (the view clears the selection's bit from
`ViewUnit.flags`, `kit:docs/view.md`), and this spec gives no rule for any of them: it says only what is drawn for them, and until
the module has that part it cannot make the items of this section. What the data kit lets a check of this section use in its place:

- **Selection boxes.** The UI logs (`kit:reference/ui/<scenario>.txt`, `kit:docs/ui-log.md`) hold the selection in their `select`
  records. With the units of the last `select` record whose tick is at or before the frame's tick, the rules below give the 573
  boxes of the 14 lists of `reference-traces-v80` (in 546 frames of 7 of them) and no other, except in frames 305, 325 and 655 of `ui-scroll-groups`: there a
  selection made by a key already shows, and the record of it is stamped with the tick after the frame's.
- **The drag box.** The 30 lists hold 17 drag boxes that are a single pixel. 16 of them are each in the frame after a left mouse down in the view
  (`ui-antinuke-range` 3611, `ui-build-menu` 15, `ui-click-select` 15, 25 and 36, `ui-debug-keys` 10, `ui-dialogs` 10,
  `ui-scroll-groups` 15 and 35, `ui-share-chat` 15, `view-bars-builds` 21 and 74, `view-follow-structure` 15, `view-overlays` 15, 117 and 226),
  with the mouse position of the down as both corners; the other is `view-bars-builds` 75, the frame after 74, with no mouse input between. They check
  the outline's colour and area; `view-overlays` frames 118 to 133 also check a moving end point right of and below the start and the inner outline,
  and `view-bars-builds` frames 76 to 87 an end point left of and above it (the swap of the corners).

**The selection box of a unit** (stages 9 and 12), made for each unit that the selection (#1288) holds, and only when the
view option "selection boxes" is on (it is on by default; no scenario turns it off; the console line `SelBoxes` turns it
over, 3.A). The four corners are made from the unit's model:

1. `root` is the first piece of the unit's `.3do` model (`objects3d/<objectname>.3do`; the unit definition's FBI key
   `objectname`, the unit's name when the key is absent), at file offset 0; a piece is the 13 little-endian 32-bit words
   `version, vertexCount, primitiveCount, selectionPrimitive, xFromParent, yFromParent, zFromParent, name offset, 0,
   vertexOffset, primitiveOffset, siblingOffset, childOffset`, and its vertices are `vertexCount` triples of 32-bit 16.16 numbers
   at `vertexOffset`. **The game negates every x and every z: use `-x` and `-z` for the root's `xFromParent` and `zFromParent`
   and for each vertex** (A-Q1).
2. `lo` and `hi` start at (0, 0, 0). When `vertexCount > 2`, each vertex `v` (with `v + root offset` per axis) raises `hi` and
   lowers `lo` per axis. Only the root piece counts, not its children or siblings.
3. The corners, in order: `(lo.x, lo.y, lo.z)`, `(hi.x, lo.y, lo.z)`, `(hi.x, lo.y, hi.z)`, `(lo.x, lo.y, hi.z)`.
4. With the unit's angles `(bank, heading, pitch) = (ViewUnit.bank, ViewUnit.heading, ViewUnit.pitch)`, each corner `c` goes through `Turn3` (Exactness), giving `(sx, sy, sz)`; then
   `xx = s16((sx + (ViewUnit.x - (scrollX << 16))) >> 16)`, `yy = s16((sy + ViewUnit.y) >> 16)`,
   `zz = s16(((ViewUnit.z - (scrollY << 16)) - sz) >> 16)`; the point is `(xx + 128, zz - (yy >> 1) + 32)` (all 32-bit
   integer arithmetic).
5. Four `Line` items, in order, colour `UiColour[10]` (233): point 0 to 1, 1 to 2, 2 to 3, 3 to 0.

Checked on 573 boxes in 7 lists of `reference-traces-v80`, every one of a unit whose `bank` is 0; the 25 boxes of a banked aircraft in `view-overlays` frames 202 to 226 agree too.

**The drag box** (stage 18) is made when the interface (#1288) is dragging a selection box in a frame with "draw the
objects", unless the order mode is then 14: stage 18 makes one box at most, and in order mode 14 it is the placement box
below. Its corners are the screen positions of the box's start and end world points,
with the box's start point `(bx, bz, bh)` and end point (whole pixels, not 16.16), `sx = bx - scrollX + 128`, `sy = bz - (bh >> 1) - scrollY + 32`, and `(ex, ey)` the same for the end point; swap so that
`sx <= ex` and `sy <= ey`. It makes `Outline(sx, sy, ex, ey, UiColour[15])` and then the inner outline
`Outline(sx + 1, sy + 1, ex - 1, ey - 1, UiColour[0])`, left out when its area is empty (a box of 1 or 2 pixels in a
direction; the host drops it). The box is a single pixel `Outline(x, y, x, y, 255)` in the frame after the mouse goes down
(`view-overlays` drags, frames 118 to 133, and `view-bars-builds`, frames 76 to 87):
`outline screen 424 300 425 301 424 300 424 300 255` where the mouse went down at 424 300. Dragged up and left (`view-bars-builds`, down at
430 350, the pointer at 330 290 in frame 80): `outline screen 330 290 431 351 330 290 430 350 255` and
`outline screen 331 291 430 350 331 291 429 349 0`. For a mouse inside the view the corner is the mouse position itself in the stored samples (the world point under the mouse is
found by #1288's projection back to the ground, a function of `G`); outside the view it is the clamped point.

**The placement box** (stage 18) shows the build site while the interface's order mode is 14, a build site being placed
(#1288). The module makes it from the order mode and the definition being placed (both #1288's), the pointer and the
cursor's world point (4.E.8), the camera and the view.

*When it is drawn.* In a frame with "draw the objects" in which the order mode, as the interface has it when the battle
view draws, is 14, and either the pointer `(mx, my)` of the frame (4.E.8) is inside `VR` (`128 <= mx <= 639` and
`32 <= my <= 447`; `W - 1` and `H - 33` at another size, 4.A.10) or a selection box is being dragged (#1288). Nothing else is tested: neither a pause nor an open panel
or dialog keeps it away.

*Its values* are the box's start and end world points, their height and the site's validity. They are made anew at the
start of a frame, right after the cursor's world point (4.E.8, so with the scroll as the frame before left it) and before
the frame's first tick step, from the state at the end of the tick before (the view of the frame before), in every frame,
one with no tick too, in which the order mode is then 14 and the pointer is inside `VR`. In every other frame they stay as
they were, and a box drawn then has the old ones, under that frame's scroll. The start and end points and their height are
the drag box's own (#1288 writes them while a box is dragged), so each writer replaces what the other left. The validity is
0 when a match loads; what the points hold before their first write is not specified (Unrecorded A-U23).

*The cell and the box.* With `(fx, fz)` the definition's `footprintx` and `footprintz`, signed 16-bit numbers, and
`(px, pz)` the cursor's world point in 16.16 (`px` is 4.E.8's `cx` shifted left by 16, `pz` its 16.16 `z`), the cell is

    cell.x = s16((px - (fx << 19) + 0x80000) >> 20)        cell.y = s16((pz - (fz << 19) + 0x80000) >> 20)

(32-bit arithmetic), the box's start point is `(16 cell.x, 16 cell.y)` and its end point the start point plus `16 (fx, fz)`.

*The height* `r` of both points is the ground level `G` of the definition's footprint at the cell (`specs/map.md`, "The
ground level of a footprint"; a cell's `low` is the least and its `high` the greatest of the map heights (4.B.9) of
`(x, y)`, `(x + 1, y)`, `(x, y + 1)` and `(x + 1, y + 1)`, and `sea` is `PlayerView.seaLevel`), **whether the site is
valid or not**. The one exception to `r = G` is a footprint off the map, where `r` is 0: `cell.x < 1`, `cell.y < 1`,
`cell.x + fx >= mapWidth` or `cell.y + fz >= mapHeight` (`PlayerView`).

*Validity.* The site is valid when the build test of `specs/map.md` ("The build test of a unit type at a cell, with a type
id and a player") gives 1 for the definition at the cell, with the type id 0 and the controller as the player. The view
gives that test's visibility inputs. The site's cell is the one that page makes,
with the height of the cell `(cell.x, cell.y)`, the map height there (4.B.9); its explored map is the grid of
`PlayerView.sight`, `gridWidth` by `gridHeight`, so a site cell outside that grid is outside the explored map. The visibility
word of the site holds the viewer's bit exactly when the site's cell is not `VIEW_SIGHT_HIDDEN`, whoever the controller is.
For a site cell that is not hidden, `S` is 0 when `sightOptions` has bit 0x2 (line of sight on) and the controller has no
**eye** on the cell, and 1 otherwise. The controller has an eye on a cell when, while it is the viewer, the cell is
`VIEW_SIGHT_IN_SIGHT`, and, while it is not (the console's `view`), the cell's byte has `VIEW_SIGHT_CONTROLLER_EYE`, whether
the viewer has the cell mapped or in sight. How the definition's yard map, draft and limits and each
cell's unit, flag and feature are had from the game files and the view is #1288's to state, for its build site, which the
clicks act on too.

*The items.* The screen corners are made from the start point, the end point and `r` as the drag box's are, with this
frame's scroll, and swapped in the same way. The colour `c` is `UiColour[10]` (233) when the site is valid and
`UiColour[4]` (213) when it is not. The module makes `Outline(sx, sy, ex, ey, c)` and then
`Outline(sx + 1, sy + 1, ex - 1, ey - 1, c)`: the inner outline has the same colour, not 0. During a drag in order mode 14
the colour and both outlines are these too.

Checked on `view-overlays` frames 66 to 107, in both colours (7.A, example 9); frame 108, in which the order mode is 1
again, has no box. Of `reference-traces-v88`, `ui-view-place`
shows the rule after `+view 1`: every box of its list (frames 44 to 83 and 99 to 118) is at a site cell the viewer has never
mapped, on which the controller has an eye (the byte is 0x80), and is 213; at tick 130 the build click at a site over a Core
solar collector, whose cell is `VIEW_SIGHT_IN_SIGHT` with no eye of the controller's, is taken (the sound `OKTOBUILD`, and the
order in the command log at tick 131), the unit on the cells refusing nothing while `S` is 0 **[V]**.

### 4.A.6 The order overlays (markers)

Stage 14, only while Shift is held. For each unit of the controller (`VIEW_RELATION_CONTROLLED`; the units whose `id` is from `firstUnit` to `firstUnit + unitSlots - 1` of the controller's `ViewPlayer`) with `flags & 0x10000000` set and `flags & 0x4000` clear, in ascending id
(the controller's own table order; every such row, those with `VIEW_RELATION_UNSEEN` included: 3.1c asks no sight of a
unit whose overlay it draws **[S]**), with `ViewUnit.orderCount` orders from `firstOrder` (`ViewOrder`), choose the draw mask:

- `0x1f` (all kinds of overlay) with `trail` 1 when the unit is the *followed unit* (E's camera follow target, 4.E.7; at a
  match's start none is followed), the *unit index* unit (#1288's build-menu unit) or the hovered unit (#1288);
- `0x1f` with `trail` 0 when the unit is selected and none of those;
- `0x01` (footprints only), `trail` 1, otherwise when any of the followed, the unit-index or the hovered unit has a build menu
  (its `UnitDef` lists builds);
- nothing otherwise.

`trail` is the flag that lets the path overlay draw its trail: with `trail` 0 the path overlay makes its marker (4.A.6.2) and
no trail. This is why a selected unit that is none of the followed, the unit-index and the hovered unit shows `cursormove`
and no `pathicon`.

For each order of the unit in order (`kind` indexes the order table below; `base` starts as the unit's position), with `m` = the table's mask of that kind and `anim` its marker animation:

The items of an order, in order, each item list starting from `base` (the place the orders before it left, step 6; the unit's
position for the first order):

1. `m & mask & 1`: the footprint (4.A.6.1).
2. `m & mask & 2`: the marker at the order's place (4.A.6.2), then the trail from `base` to that place when `trail` is 1.
3. `m & mask & 4`: the order range ring (4.A.6.3). (No kind has bit 4 in the table.)
4. `m & mask & 8`: the marker at the order's place only (4.A.6.2, without the trail).
5. `m & mask & 0x10`: unit range rings (4.A.6.4), at most once for the unit.
6. When step 2 or 4 ran, `base` becomes the marker's place as 4.A.6.2 makes it: the order's position, or the place made from
   the target, which, when the controller does not see the target and the order has a last seen place, is the last seen place's
   `x` and `z` with the target's `y`. When step 3 ran, `base` becomes the order's place (the target's position or the order's own).
   When of steps 1 to 4 only step 1 ran, with a `buildDefIndex` not 0, `base` becomes the order's own position. When none of
   them ran, or only step 1 with a `buildDefIndex` of 0, `base` stays as it was, so a later trail starts from the last place before the order **[S]** (no
   stored trail follows such an order in its unit's orders, Unrecorded A-U22).

The order table (kinds with a mask other than 0; the kind number is the order's index in the table of the 68 order types sorted by
their name without regard to case; `ViewOrder.kind` and `ViewUnit.orderKind` are that number):

| kind | name | mask | anim | kind | name | mask | anim |
|--|--|--|--|--|--|--|--|
| 2 | AirStrike | 0x08 | 2 | 34 | RepairPatrol | 0x12 | 7 |
| 3 | AirToAir | 0x08 | 1 | 35 | RepairUnit | 0x12 | 6 |
| 4 | AirToGround | 0x08 | 1 | 36 | RepairUnitNoMove | 0x18 | 6 |
| 5 | AirToGroundHover | 0x08 | 1 | 37 | Resurrect | 0x12 | 11 |
| 6 | Attack_Chase | 0x08 | 1 | 41 | Standby | 0x10 | 15 |
| 7 | Attack_Kamikaze | 0x08 | 1 | 42 | Standby_Mine | 0x10 | 15 |
| 8 | Attack_NoMove | 0x08 | 1 | 46 | Suppress | 0x08 | 1 |
| 9 | AttackSpecial | 0x08 | 1 | 47 | Teleport | 0x08 | 9 |
| 14 | Capture | 0x08 | 4 | 49 | VTOL_Follow | 0x02 | 5 |
| 18 | Follow_Ground | 0x12 | 5 | 51 | VTOL_HelpBuild | 0x08 | 6 |
| 20 | Ground_Pickup | 0x08 | 12 | 53 | VTOL_Landing | 0x08 | 14 |
| 21 | Ground_Unload | 0x08 | 13 | 54 | VTOL_MobileBuild | 0x03 | 0 |
| 23 | HelpBuild | 0x18 | 6 | 55 | VTOL_Move | 0x02 | 14 |
| 25 | MobileBuild | 0x13 | 0 | 56 | VTOL_Patrol | 0x02 | 7 |
| 26 | Move_Ground | 0x12 | 14 | 57 | VTOL_Pickup | 0x08 | 8 |
| 29 | Patrol | 0x12 | 7 | 58 | VTOL_Reclaim | 0x02 | 11 |
| 30 | QMove | 0x02 | 14 | 59 | VTOL_ReclaimUnit | 0x02 | 11 |
| 31 | QPatrol | 0x02 | 7 | 60 | VTOL_RepairPatrol | 0x02 | 7 |
| 32 | Reclaim | 0x12 | 11 | 61 | VTOL_RepairUnit | 0x02 | 6 |
| 33 | ReclaimUnit | 0x12 | 11 | 65 | VTOL_Unload | 0x08 | 9 |

Every other kind (including kind 0, 12, 19, 38 and the others) has mask 0 and draws nothing. Marker animation `anim` selects the
`anims/cursors.gaf` entry: 1 `cursorattack`, 2 `cursorairstrike`, 3 `cursortoofar`, 4 `cursorcapture`, 5 `cursordefend`,
6 `cursorrepair`, 7 `cursorpatrol`, 8 `cursorpickup`, 9 `cursorteleport`, 10 `cursorrevive`, 11 `cursorreclamate`,
12 `cursorload`, 13 `cursorunload`, 14 `cursormove`, 15 `cursorselect`, 16 `cursorfindsite`, 17 `cursorred`, 18 `cursorgrn`,
19 `cursornormal`, 20 `cursorhourglass`; `anim` 0 means no marker.

**An animation's `duration`** (used below) is the second 32-bit value of the first frame record of the GAF entry (low 16 bits;
GAF entry: 40-byte header, then one 8-byte `(frame offset, value)` record per frame). `cursormove` has 8 frames of duration 8,
`pathicon` 1 frame of duration 3.

#### 4.A.6.1 Build footprint (kinds 25 and 54)

For order `o` with `buildDefIndex` `b` (the unit definition that is built) and `lo`, `hi` = the order's position plus the
low and high model corners that 4.C.2 makes for that definition, from its footprint and model height (16.16 sums, component
by component):
`L = SX(lo.x)`, `T = SY(lo.y, lo.z)`, `Rr = SX(hi.x)`, `B = SY(lo.y, hi.z)`,
`level = clamp(tick - created, 0, 10)`, `dx = (Rr - L) * level / 10`, `dy = (B - T) * level / 10`;
when the order's unit is selected the outer lines are `UiColour[3]` and the inner lines `UiColour[10]`; otherwise `UiColour[1]` and `UiColour[9]`. An order whose `buildDefIndex` is 0 draws nothing. Eight
`Line`s: outer (`L + dx - 1, T - 1, L + dx - 1, B + 1`), (`Rr - dx + 1, T - 1, Rr - dx + 1, B + 1`),
(`L - 1, T + dy - 1, Rr + 1, T + dy - 1`), (`L - 1, B - dy + 1, Rr + 1, B - dy + 1`), then the four inner lines
(`L + dx, T, L + dx, B`), (`Rr - dx, T, Rr - dx, B`), (`L, T + dy, Rr, T + dy`), (`L, B - dy, Rr, B - dy`). `pos` = the order's position.

Checked: `view-overlays`, kind 25 in the colours of a selected unit's order; `view-bars-builds` frames 27 to 66, two footprints of
`ARMSOLAR` in each of the 40 frames: kind 25 in the colours of a unit that is not selected (the `ARMCK`'s) and kind 54 in the selected ones
(the `ARMCA`'s, one of whose eight lines lies wholly outside the view and is no item).

#### 4.A.6.2 Weapon coverage and the path trail (kinds with mask 2 or 8; checked for kind 26)

*Marker.* The place is the order's position (`ViewOrder.x y z`), or, for an order with a target unit (`ViewOrder.target`, the
target's id plus one), a place made from the target. 3.1c asks whether the ordering unit's owner, the controller, **sees** the
target (below). When it does not and the order has a **last seen place**, the place is `x` and `z` of that (each shifted left
by 16) and the target's `y`. Otherwise, the controller seeing the target or the order having no last seen place yet, the place
is the target's position, and the order's last seen place is set to the whole parts of its `x` and `z` **[S]**. The last seen
place belongs to the order, is set only here (so only in a frame whose overlay draws that order) and is never cleared. A target
that is in `PlayerView.units`, with or without `VIEW_RELATION_UNSEEN`, gives its position from its row. Of a target that is not
in `units` (neither the viewer's nor the controller's, and unseen by the viewer) the view holds no position: with a last seen
place the module takes the target as unseen by the controller, the target's `y` still lacking, and with none it has no place at
all (not specified, A-U9). While the controller is not the viewer the view does not say either whether the controller sees such
a target, where 3.1c would take its position anew (Gap, A-U9).

*The controller sees a target* when the target is the controller's own unit. Else it does not when bit 0x4 of the target's
`activateFlags` is set (cloaked), nor when its `flags` lack bit 0x200 (sonar has it) and `y + H` is below `seaLevel << 16`
(`y` the target's 16.16 height, `H` its definition's model height, 4.C.2). Else it does when one of four points counts. With
`lo` and `hi` the target's position plus the low and high model corners of its definition (4.C.2; 32-bit 16.16 sums), the points
are `(lo.x, hi.y, lo.z)`, `(hi.x, hi.y, lo.z)`, `(hi.x, lo.y, hi.z)` and `(lo.x, lo.y, hi.z)`. A point counts when its cell of
the sight grid, found as 4.B.7 finds it, lies in the grid and, with line of sight on (`sightOptions` bit 0x2), the controller
has an eye on the cell (4.A.5), or, with line of sight off, the cell is not `VIEW_SIGHT_HIDDEN` **[S]** (`kit:docs/view.md`,
"Orders"). While the controller is the viewer this finds seen the targets that are in `units`. When `anim` is 0 nothing is drawn and `pos` is that place. Else, with the "show ranges" option on and `anim` 1 or 2, the *weapon
circles* below come first. Then, with `nn = (tick / (2 * duration)) % nframes`
of the animation `anim` names, `SpriteBlend("anims/cursors.gaf:<entry>:<nn>", SX(place.x), SY(place.y, place.z))` and
`pos` is the place. (`tick` is `PlayerView.tick`.)

*Weapon circles.* Circles (4.A.6.4) centred on the place, all in the **weapon colour**, `UiColour[4]` (213) when `tick` is odd
and `UiColour[12]` (211) when it is even. For each weapon slot `i` = 0, 1, 2 of the unit whose order this is, when bit 0x2 of
`unitsMore.weapons[i].flags` is set, with `w` the slot's weapon (4.A.6.4):

1. when `w`'s `areaofeffect` is not 0: a circle of that radius, label `weapon <i> - area of effect` (`<i>` is 0, 1 or 2), label
   number 0;
2. when `w`'s `coverage` is not 0: a circle of that radius, label `weapon <i> - coverage`, label number 1.

Then, when the unit definition's `attackrunlength` (as an unsigned 16-bit number) is not 0: a circle of that radius, label
`attack length`, label number 2. Checked: `view-overlays` frames 143 to 156 hold the area of effect circle of slot 0 of a
Peewee under a `Suppress` order (kind 46, `anim` 1), radius 8, 7 lines, and its label; no stored list holds a `coverage` or
`attack length` circle, a circle of slot 1 or 2, a circle for `anim` 2, or one around a target unit (Unrecorded A-U10).

*Trail* (mask bit 2 only, after the marker, and only when `trail` is 1). `start` = `base`, `end` = `pos` (the place), `d = end - start` per axis,
`t = max(tick - ViewOrder.created, 0)`, `dist = trunc(sqrt(dx^2 + dy^2 + dz^2))` (doubles), nothing when `dist < 65536`.
`p = (t % 30) * 0x300000 / 30` (integer), `idx = (t / duration) % nframes` with the animation `pathicon` (duration 3, so
the `max(duration, 1)` rule never applies). While `p < dist`: `f = (p << 16) / dist` (64-bit, truncating toward zero),
`o = (d * f) >> 16` per axis (64-bit product, arithmetic shift), `q = start + o`, `Sprite("anims/cursors.gaf:pathicon:<idx>", SX(q.x), SY(q.y, q.z))`,
`idx = (idx + 1) % nframes`, `p = p + 0x300000`.

*A build order's trail* (kinds 25 and 54). The end is the marker's place as above (these kinds' marker animation is 0, so no
marker is drawn): for an order with no target the order's position, its `y` as the view gives it (`kit:docs/view.md`, "Orders"),
and for an order with a target the place made from the target. In every view of the recordings of `reference-traces-v88` a row
of these kinds with a target has its target in `units`, at the row's own `x y z` **[V]**. The module takes no height from the
map. Checked: `view-bars-builds` frames 27 to 66, the `ARMCA`'s kind 54 order at
(600, 408), `y` 65536, all 158 `pathicon` items.

Checked: the only order overlay items of the 14 lists of `reference-traces-v80` are the 5 `cursormove` markers and 15 `pathicon` sprites of
`ui-scroll-groups` frames 46 to 49 (the orders of unit 1, kind 26), and the marker and trail rules give all of them. `view-overlays`
adds the trail of kind 25 (frames 84 to 106) and the marker of kind 46,
and `view-bars-builds` the trail of kind 54 (above); the markers and trails of the other kinds are in no stored list
(Unrecorded A-U16).

#### 4.A.6.3 Order range ring (mask bit 4, unchecked; no kind has it)

With `p` the target's position or the order's and `height` the target's `modelSizeXHigh` (whole part) or 32: 16 `Line`s of colour
`UiColour[12]` around `(SX(p.x), SY(p.y, p.z))`, radius `height` in x and `trunc(height * 0.89)` in y, angles 0x1000 to 0x10000 in
steps of 0x1000, points `(ScaleCos(a, height) + xc, ScaleSin(a, ry) + yc)`, the first line from `(xc + height, yc)`.

#### 4.A.6.4 Unit range rings (mask bit 0x10) and the "show ranges" circles

At most once for a unit in a frame, at its first order whose `m & mask & 0x10` is not 0. The circles are centred on the **unit's**
position (`ViewUnit.x y z`), not on the order's place. The "show ranges" option (State, 3.A; off at the start of a run, toggled
by each console command `ShowRanges`) picks the set.

**A circle** of radius `radius`, a whole number of world pixels: nothing at all when `radius` is 0. Else `n =
trunc(radius * 2 pi * 0.125)` (a double, truncated), `step = 0x10000 / n` (integer division), and `n + 1` `Line`s in the
circle's colour, segment `k` = 0 to `n` from the point at angle `k * step` to the point at angle `(k + 1) * step`. The point
at angle `a` has `x = pos.x + ScaleSin(a, radius << 16)`, `z = pos.z + ScaleCos(a, radius << 16)` (5.A, 16.16, `pos` the
centre), the height `h = max(whole(pos.y), G(whole(x), whole(z)))` (5.A), and is at `(whole(x) - scrollX + 128,
whole(z) - (h >> 1) - scrollY + 32)`. A circle with a **label** is followed, after its lines, by one `Text`:
`Text(side font, UiColour[15], KeyColour, KeyColour, lx, ly + 4, label)`, the side font that of 4.A.8's group digit, where
`(lx, ly)` is the second end of segment `3 j`, `j` the circle's **label number**; when `3 j > n` (or that point is `0 0`),
the second end of the last segment **[S]**. The module makes every line and every label; the host leaves out a `line` whose
box is outside the view and a `text` whose box is not inside it, one flush with the view's right or bottom edge
(`x` plus the width 640, or `y` plus the height 448, at 640 by 480; `W` and `H - 32` at another size, Unrecorded) included (`specs/host-display.md`, 4.5).

**With the option off** (the default): when the unit's `mincloakdistance` (below) is not 0 and its cloak bit
(`activateFlags & 4`) is set, a circle of that radius in `UiColour[15]`. Then, when the definition's `kamikaze` key has its
lowest bit set: with `r` = the `areaofeffect` of the record the definition's `explodeas` names (below), as unsigned 16-bit,
halved (`>> 1`), a circle in `UiColour[12]` of radius `min(r, max(8, ((tick % 60) * r * 2) / 60))`; then a circle in
`UiColour[12]` of radius `kamikazedistance` when `ViewUnit.immobile` is 0, else `sightdistance`. None of these has a label.
No stored selection reaches this set (Unrecorded A-U10).

**With the option on**, first up to nine circles in `UiColour[14]` (194), in this order, each made only when its value is
not 0:

| Radius: the unit definition's key | Read as | Label |
|--|--|--|
| `mincloakdistance`; when that is 0 and `cloakcost` is above 0, 80 | signed 16-bit | `mincloak` |
| `sightdistance` | signed 16-bit | `sight` |
| `radardistance` | signed 16-bit | `radar` |
| `sonardistance` | signed 16-bit | `sonar` |
| `radardistancejam` | signed 16-bit | `radarjam` |
| `sonardistancejam` | signed 16-bit | `sonarjam` |
| `builddistance` | unsigned 16-bit | `build distance` |
| `maneuverleashlength` | unsigned 16-bit | `maneuver` |
| `kamikazedistance` | unsigned 16-bit | `kamikazedistance` |

(each key an integer of the FBI's `UNITINFO`, `cloakcost` too; absent is 0). The label number of a circle of this table is
the count of the circles of the table made before it for this unit, so `mincloak` is 0 and, for a unit with no
`mincloakdistance`, `sight` is 0.

Then up to three circles in the **weapon colour** (4.A.6.2: by the parity of `tick`). In this table and below, a label or
key written in double quotes is that text without the quotes:

| Circle | Made when | Radius | Label number |
|--|--|--|--|
| `"weapon1 range"` | bit 0x2 of `unitsMore.weapons[0].flags` is set | slot 0's `range` | 0 |
| `"weapon2 range"` | bit 0x2 of `unitsMore.weapons[1].flags` is set | slot 1's `range` | 1 |
| `"weapon3 range"` | bit 0x2 of `unitsMore.weapons[0].flags` is set (slot 0's, not slot 2's) | slot 2's `range` | 2 |

each only when that radius is not 0. **A slot's weapon** is the record of `weapons/*.tdf` whose section name the unit
definition's key `"weapon1"`, `"weapon2"` or `"weapon3"` gives (names compared without regard to case); when the key is absent or
names no record, the record whose `ID` is 0 (stock: `[NOWEAPON]` of `weapons/weapons.tdf`, `range` 16). `explodeas` names
its record the same way. `range` is an integer key, 32767 when absent; `areaofeffect` and `coverage` are integers, 0 when
absent. So a unit with a first weapon and no third, such as a Peewee, draws a `"weapon3 range"` circle of radius 16.

Checked: every `line` item, every `text` item of these circles and every marker and trail sprite of stage 14 in `view-overlays`
frames 81 to 106 (the commander drawn with all overlays) and 143 to 156 (three selected Peewees; the commander has none) is
what 4.A.6 gives, in order, and no other: 16856 circle lines, colour 194 and, by the tick's parity, 211 or 213, and 100
labels: 26 `mincloak` and 26 `build distance` (frames 81 to 106), 6 `"weapon1 range"` (frames 96 to 101), 14 `weapon 0 - area
of effect` (143 to 156) and 28 `"weapon3 range"` (twice a frame, 143 to 156). The labels `sight`, `radar`, `sonar` and
`maneuver` fall outside the view in all those frames, so no stored list checks their places; the `radar`, `sonar` and
`maneuver` circles lie wholly outside the view in them, so no line of theirs is stored either (part of the `sight` circles'
lines is). Unrecorded A-U10: the set of the option off; the circles `radarjam`, `sonarjam`, `kamikazedistance` and
`"weapon2 range"`; the `mincloak` radius of 80; a weapon key that names no record; a label placed at the last segment; a
circle of radius 1 (`n` 0, for which 3.1c divides by zero; no stock value).

### 4.A.7 The message log

State: 30 entry slots numbered 0 to 29 (`text`, `time`, `kind`, `unit`, `player`, and a mark of the message key, below)
and two slot numbers `head` and `tail`, both 0 at the load. The log holds the slots from `head` up to, not including,
`tail`, counted upwards and wrapping from 29 to 0: `count = (tail - head) mod 30`, so `head = tail` is the empty log (and
it is the only way a log is empty). Options, defaults of the settings with no registry: `textLines` 10, `textScroll` 10,
`unitChatText` 5, `screenchat` 1, the message mode 3.

An **added message** (`text`, `key`, `unit`, `last`) does this, in order: nothing at all when `text` is empty or
`textLines` is 0. Otherwise (1) when `(tail + 1) mod textLines == head`, `head` becomes `(head + 1) mod 30` (the oldest
message is dropped); (2) slot `tail` takes the first 63 bytes of `text`, `time` = the message's tick (below),
`kind = key`, `unit`, `player = last`, and its mark stays as it is; (3) `tail` becomes `(tail + 1) mod 30`. A message with
`last` other than 10 also asks for the sound `MessageArrived` (#1290). A line is not measured or cut in width: its only limit is the 63 bytes the slot takes. Speech text 43 is `Waiting for target area to clear`, with no period: the period after it in `kit:docs/sim-events.md`, "Speech texts", ends that page's sentence (texts 23 and 26 do end in one). Checked: `view-bars-builds` frame 253, 44 glyph items, the last the `r` at x = 491. The test of (1) compares with `textLines`, not with
30, so it can be true only while `head < textLines`. Consequences of (1) to (3), derived for every number of messages
(with `textLines` 10 and no expiry, messages 1 to 70; the table gives `head`, `tail` and `count` after the message). The
stored lists agree, in the lines they show (at most nine, so none shows `head`, `tail` or `count`), with the rows for 1 to
10 messages (`combat-deaths` adds its 10 messages at frames 704, 734, 764, 794, 804, 824, 834, 854, 864 and 894, and frame
894 shows nine lines, the first message gone: the row for 10; `commander-death` adds 7, at frames 34, 64, 94, 124, 154,
184 and 185); the rows for 11 to 70 follow from the rules and are in no stored display list (the logs of the `view-*`
lists show at most six different lines) (Unrecorded A-U14):

| messages added | `head` | `tail` | `count` |
|--|--|--|--|
| 1 to 9 | 0 | the number | the number |
| 10, 11, ..., 19 | 1, 2, ..., 10 | 10, 11, ..., 19 | 9 |
| 20, 21, ..., 39 | 10 | 20, ..., 29, 0, ..., 9 | 10, 11, ..., 29 |
| 40 | 10 | 10 | 0 |
| 41, 42, ..., 69, 70 | 10 | 11, ..., 29, 0, ..., 9, 10 | 1, ..., 29, then 0 (the same again every 30 messages) |

So the log keeps the 9 newest only while `head` is below `textLines`; once `head` is `textLines` or more it only grows, and a log that reaches 29 messages is
emptied by the next one (that message is stored and then not in the log). Stage 22 shows at most `textLines - 1` of the newest messages of the log, whatever its count.

**Expiry**, once per frame that has `steps` above 0, after its ticks: when `tail != head` and `time(head) + (textScroll +
1) * 30 < tick`, `head` becomes `(head + 1) mod 30`; at most one message a frame. Besides (1), expiry, the key F12
(4.E.6), which empties the log, and the emptying of 4.A.1 item 5 are the only things that remove a message (the count also
falls to 0 when `tail` wraps onto `head`), and a `head` that expiry brings back below `textLines` (by wrapping from 29 to
0) makes (1) true again.

Sources of entries (the log's use is A's; the triggers belong to the owner named). The module reads the kinds below from `events`
of the frame input (every tick of the frames since the frame before, in the order of `events`; the match load's, with tick 0, come
in the first frame after the load, which has no view: frame 2, or frame 274 of `frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse`, 832 of `frontend-menu-settings`, 161 of `frontend-endmission`; those
raised between two frames come first, with the tick `tick - steps` of the frame input, 4.D.1), never from the view's `messages`,
which hold the last tick's only (in a frame of one tick, also those raised between the two frames). The **tick of a message** is the event's tick for one made from an event, and
`tick - steps` of the frame input for a line the speech step plays, for a typed chat line and for the speed line of a slider request
(4.A.8). A line that a full speech queue
plays while another is queued (4.D.1, step 1) is added there, at the place of the event or input that queues, with the tick counter
of that queueing (`specs/presentation-sound.md`, 4.6, "Queueing a line", step 1: the event's tick, or `tick - steps` for the
interface). In one frame the messages are added in this order: the typed chat line of the Enter the frame handles, which is acted on
before the frame's ticks, unlike the camera's key events of 4.E.6, and in the same place the speed line of a slider request (4.A.8);
those of the events raised between the frames; the line of the
speech step; then those of the events of the frame's ticks, in the order of `events`; the expiry comes after them all. The speed line of a speed the module did not ask for (4.A.8, "The speed held") comes after the line of the speech step and before those of the events of the frame's ticks (Gap, A-U13); the speed line of a speed key comes after all of these, the expiry included, with the tick `tick` of the frame **[S]**. Of these kinds only `SIM_EVENT_UNIT_SPEECH` occurs with tick 0 in the stored runs, in that load frame; it
adds no entry there: a spoken line becomes an entry when the speech queue plays it (#1290), which is in a frame with a view (the first
glyph of `combat-deaths` is in frame 704). The log exists, empty, from that frame on. The other kinds of `events` add nothing to the log. The texts are the English ones
of the game's translation table (the table the clock's `Game Time` is in):

| Source | key | unit | last | text | Owner |
|--|--|--|--|--|--|
| a spoken line shown as text, when the speech queue plays it | 1 | the speaking unit's id | 10 | `<UnitDef name>: <line text>` (checked: `Commander: five`, `Solar Collector: five`, `L.L.T.: four`, `Commander: zero`) | #1290 |
| `SIM_EVENT_FORCES_DESTROYED` (player `p`) | 4 | 0 | `p` | `<Arm or Core> <one of "forces have been obliterated", "vermin have been exterminated", "forces have gone to a better place">`, the side of the player's side data (Arm when side 0), the text chosen by one draw of the view stream `r` as `r % 3` (checked: `Arm forces have gone to a better place`, the 7th draw of seed 2434; `Core forces have gone to a better place`, draw 867 of seed 3498, in `frontend-endgame` frame 305) | here |
| `SIM_EVENT_MESSAGE` | 2 | 0 | 10 | `kit:docs/sim-events.md` "Message texts" with the event's arguments | #1288 |
| `SIM_EVENT_PLAYER_TOOK_LEAD` (player `p`, kills `k`) | 2 | 0 | 10 | `<PlayerView.playerNames[p]> has taken the lead with <k> kills` (`k` a signed decimal; not in a stored list) | here |
| `SIM_EVENT_PLAYER_LEFT` (network id `n`) | 4 | 0 | the slot `q` | `<PlayerView.playerNames[q]> <t>`, with `t` the text of index `r & 7` of "has left the scene", "has been shown the door", "has gone to a better place", "has bowed out", "has terminated", "has been eradicated", "has been liquidated", "has been obliterated", `r` one draw of the view stream; nothing, and no draw, when `n` names no slot (Unrecorded A-U14) | here |
| a line typed in the chat dialog (`PRESENTATION_INPUT_CHAR` events, ended by the Enter character 13; the dialog's editing is #1288's) | 4 | 0 | 10 | `<name> line`, the two angle brackets being characters of the text: `line` is the typed text without its leading spaces (nothing is added when that is empty), and `name` is `PlayerView.chatNames[controller]` (not `playerNames`, which in a network match can hold another name; every game type reads `chatNames`). A line whose first character is a digit, `a` or `e` (either case) and whose second is `,`, `:` or `;` is addressed: those two characters are dropped from `line` (after the test for empty, so `a:` alone is added with nothing after the space), and between the brackets `name` is followed by `->` and the recipient: `PlayerView.playerNames` (not `chatNames`) of the slot the digit names, or `Allies`, or `Enemies`. In a match of game type 1 or 2 the digit `0` drops the whole line, whatever slot 0 holds, and every other digit addresses `playerNames` of that slot, whatever the slot holds; which digits drop the line in game type 3 is Unrecorded (A-U21). No addressed line is in a stored list. A line that starts with `+` is also run as a console command, before it is added (so a line the command itself writes to the log comes first **[S]**), and is added all the same, with the `+` (checked: `<Player> +dither` at `x = 138`, `y = 52` in `display-chat-dither` frame 30, after the characters `+dither` and the Enter listed in frame 29; no logo, as `last` is 10. Checked against a stored digest: in `ui-share-chat`, a match of game type 3 with `playerNames[0]` `Player 0 First` and `chatNames[0]` `Player 0 Second`, the Enter listed in frame 61 adds the line of frame 62, and frame 58's `battle` lines followed by the glyphs of `<Player 0 Second> hello` at `(138, 52)` give the 87 items and the `battle` digest of frame 62 in `scopes.txt`) | #1288 |
| a speed line (4.A.8, "The game speed's keys and line") | 2 | 0 | 10 | `Game Speed Normal`, or `Game Speed`, two spaces and the difference from the normal speed (checked: `+1`, `+2` and `+1`, added in `view-speed` frames 34, 44 and 54) | here |
| the console replies and the share replies | 2, 4 or 8 | 0 | 10 or the player | their own: no stored list or recording holds one (no recording holds a `SIM_EVENT_MESSAGE` event, and the list of `ui-share-chat` ends at frame 58, before its chat line is sent) | #1288 |

The **view stream**: `state := viewSeed` at the match start (`PresentationLoad.viewSeed`), and each draw does
`state := (state * 214013 + 2531011) mod 2^32` and gives `(state >> 16) & 0x7fff`. Its draws are counted for the `View` record
of the interface.

**Stage 22.** Let `n = textLines` (10). When `n == 0` nothing. `i := tail`; repeat `n - 1` times: stop if `i == head`; `i := i - 1`
(0 to 29 wrapping). When `i == tail` nothing. `y := 52`. While `i != tail`: for the entry `i`, with message mode 3 and
`screenchat` 1 every entry is shown (with `screenchat` 0, only entries of kind 1, 4 and 8); a shown entry:

- when `player` is not 10: `Quad` of the side logo of player `player` (`textures/logos.gaf:32xlogos:<c>`, `c` the colour index of the player `ViewPlayer.color`): destination corners `(138, y)`, `(138 + t, y)`, `(138 + t, y + t)`, `(138, y + t)`, `t = 11` (`trunc(14 * 0.8)`,
  14 the height of the font `comix`), source `0,0,32,0,32,32,0,32`, and the text starts at `x = trunc(138 + 1.5 * 11) = 154`
  (16.5 truncated); when `player` is 10: no logo and `x = 138`.
- the text, as the **glyph text** below, at `(x, y)`;
- `y := y + 14`.

`i := (i + 1) % 30`. At most `n - 1` entries are shown, the newest of the log (9 for `textLines` 10). (The message key,
F3, marks the slot of a message whose unit it takes (4.E.6, "The message key"). The mark changes no pixel of this stage,
and a later message put in that slot has it still **[S]**.)

**Glyph text** `GlyphText(font, x, y, text)`: `font` is the GAF `anims/hattfont12.gaf`, entry `Haettenschweiler (120)` (256 frames,
frame `c` the glyph of the byte `c`); `hI` = the height of frame 73; for each byte `c >= 32` of `text` in order: frame `g = c`;
when `c != 32`: `Sprite("anims/hattfont12.gaf:Haettenschweiler%20(120):<c>:<xo>,<yo>", x, y)` with `xo` = the frame's x offset and
`yo` = the frame's y offset minus `hI` (the picture is named with these offsets);
then `x := x + width of frame g` for every such byte, the space included. Bytes below 32 draw and advance nothing. Checked
exactly on all 30724 glyph items of the three lists of `reference-traces-v80` that hold a log (lists of the `view-*` scenarios hold logs too, not counted here): every frame of `combat-deaths` (903 frames, 16460 items, up to nine lines), of `commander-death` (253 frames, 14249 items, up to seven lines, the last with a logo) and frame 30 of `display-chat-dither` (15 items). A space draws nothing and advances by the width of frame 32.

### 4.A.8 Hit point bars, group digits and the other stage items

**Hit point bar and group digit** (stage 15), for each unit of the visible list in order, when the view option "damage
bars" is on: only units whose owner is the viewer. The option is a setting the player's machine stores, off at the start of
every stored run, which its keys turn over (4.E.6); a match start does not turn it back **[S]**.
`X = whole(x) - scrollX + 128`, `Y = whole(z) - scrollY - (whole(y) >> 1) + 32`.

- The bar, only when `health > 0`: first `Fill(X - 17, Y + 8, X + 18, Y + 13, UiColour[0])` (the bar's frame: 35 by 5 pixels),
  then `Fill(X - 16, Y + 9, X - 16 + width + 1, Y + 12, colour)` with `width = health * 32 / maxHealth` (integers, `maxHealth`
  the definition's), `colour = UiColour[10]` when `health > (maxHealth / 3) * 2`, `UiColour[14]` when
  `health > maxHealth / 3`, else `UiColour[12]`. A width of 0 still fills one column (A-Q2).
- Then the group digit when `ViewUnit.group != 0`, whatever the health **[S]**:
  `Text(side font, UiColour[15], KeyColour, KeyColour, X, Y + 14, d)`, `d` the text of the one character whose byte is
  48 plus `group` (its digit, `1` to `9`); the side font is the key `font` of the viewer's side section in
  `gamedata/sidedata.tdf` (`console` for Arm).

Checked on all 1705 bars of `view-bars-builds` (frames 18 to 293): bars in `UiColour[10]`, in `UiColour[14]` (the first in
frame 164) and in `UiColour[12]` (the first in frame 177), 76 of width 0 (an `ARMSOLAR` with a `health` of 1 to 10 out of
326, frames 177 to 252), and no bar for unit 6, an `ARMFLASH`, in frame 267, where its `health` is -5. Of the 1512 group
digits that the list of `view-overlays` holds in the view, 1508 are at `(X, Y + 14)` of a unit of the viewer's with that
`group` in the frame's view, and none that these views call for is missing. The other 4 are in frames 21 and 137, which
take squad keys (Ctrl with `1`, listed in frame 20, and with `2`, listed in frame 136): those frames already show the
numbers the key gives (the one `1` of frame 21, where no unit of the view has a group; the three `2`s of frame 137, whose
view has one unit with a group, 1, whose digit is also drawn), and the views hold them from the next frame. The numbers of
such a frame are the interface part's (#1288).

**Goal drawing** (stage 16, when debug masks 1 and 2 are both on): the first selected unit's AI search goal; the view has no such
state (Unrecorded A-U12).

**The status panel** (stage 20). A panel that slides up from the bottom of the view while Space (key code 32) is held, and
down again after. The module keeps its **slide** `v`, 0 (hidden) to -31 (fully up), 0 at the start of a match. At stage 20 of
every battle frame, first the slide steps, once:

- when Space is held (the held state of a frame includes the key events the frame lists, as Shift's does) and the focused
  control of the interface is not a text field (#1288): if `v > -31`, `v := v - max(1, (v + 31) / 3)`;
- else, if `v < 0`: `v := v + max(1, (-v) / 3)`.

(`/` truncates. So it rises -10, -17, -21, -24, -26, -27, -28, -29, -30, -31 and falls -21, -14, -10, -7, -5, -4, -3, -2, -1,
0.) 3.1c steps it when more than 15 ms have passed since its last step; in a test-mode run that is once in every battle frame
(`kit:docs/scenario-format.md`, "The status panel"), a frame of stopped ticks included **[S]**. The sounds of the slide are
`specs/presentation-sound.md`'s. Then, when `v` is not 0, with `bottom = 447 + v` (`H - 33 + v` at another size, 4.A.10):

1. `Sprite("anims/commongui.gaf:LIGHTBAR:1:0,0", 128, bottom)`: frame 1 of the GAF entry `LIGHTBAR`, drawn with no offsets
   (the frame's own are not used);
2. three texts as **glyph text** (4.A.7) in the font `anims/hattfont11.gaf`, entry `Haettenschweiler (120)`, in place of
   `hattfont12` (`hI` this font's frame 73's height), all at `y = bottom + 10`:
   - at `x = 153`: `Game Time : HH:MM:SS`, the digits as the game clock's below (of `PlayerView.tick`);
   - at `x = 318`: `Total Units : <n>  (Max <m>)`, with two spaces before `(`: `n` the `unitCount` of the controller's
     `ViewPlayer` row, `m` `PlayerView.maxUnits`;
   - at `x = 508`: `Game Speed <s>`, `<s>` made from the view's two speeds (below).

   These x positions and the bar's own are those of a 640 by 480 screen. Unrecorded: the panel at another size (its bottom limit is `H - 33 + v`, 4.A.10, and no stored run shows the panel there); where its texts and bar stand there is the module's choice.

   `Game Time`, `Total Units`, `Game Speed` and `Normal` are the translation table's texts, in English here.

**The panel's speed.** The view holds two speeds, 1 to 20 with 10 the normal speed (`kit:docs/view.md`): `gameSpeed`, the speed set,
and `effectiveGameSpeed`, the speed the game runs at. `<s>` is `Normal` when `effectiveGameSpeed` is 10, else
`effectiveGameSpeed - 10` as a signed decimal (`+1`, `-3`); when `gameSpeed` differs from `effectiveGameSpeed`, one space and
`(<d>)` follow, `<d>` being `gameSpeed - 10` as a signed decimal (`+0` for 10). In a frame in which the module makes a `Speed` or
`RestoreSpeed` call (below), and in the frames of 0 steps that follow before the next frame of steps
above 0, whose views are an earlier tick's, both are instead the speed held when the panel is drawn. Checked: every `sprite`
item of this stage in `view-overlays` frames 474 to 485 (Space down listed in frame 474; `v` from -10 to -31; `Total Units : 5
(Max 250)`, 53 items in frame 485; the sound log of the run has `OPTIONS` at tick 475, where `v` reaches -31, and `PANEL` at
tick 478, where Space goes up, after the list's last frame), and in `view-speed` frames 18 to 72 (Space down listed in frame
18): the bar in all 55 of them and the texts in the 54 from frame 19, with `Game Speed Normal` to frame 33, `Game Speed +1` in
frames 34 to 43, `Game Speed +2` in 44 to 53 and `Game Speed +1` from 54. The views of frames 34, 44 and 54, whose keys ask,
still hold the speed from before; the new one is first in the views of frames 35, 45 and 55. No stored list shows two speeds
that differ, a speed below 10, the panel sliding down, or Space held while a text field has the focus (Unrecorded A-U13).

**The game speed's keys and line.** The characters `-` and `_` (45, 95) ask for a speed one below the speed held (below),
`+` and `=` (43, 61) for one above it. They are keys of the key queue (4.E.6): one a frame, after the frame's last tick
step, in a frame of 0 steps too. A speed key does nothing (no call and no line) when debug mode is on (4.A.4), when the
controller's player (`PlayerView.controller`) is in watch mode (as for the banners below; A-U19), or when the speed held
is already 1 or less (`-`, `_`) or 20 or more (`+`, `=`). Nor does a character that an open text line takes (4.E.6, "The
chat dialog") reach these rules: a `+` typed into a chat line asks for no speed. `ui-debug-keys` shows the refusal in
debug mode: F11, listed in frame 43 (tick 40), turns debug mode on, the character `=` is listed in frame 48 (tick 45),
the run's UI log has no `speed` record, every view keeps both speeds at 10 and the list holds no speed line. Otherwise:

1. the module calls `InterfaceCalls.Speed(s)`, `s` the new speed (`kit:docs/presentation-interface.md`, section 2);
2. `s` is the speed held, and the status panel shows it as said above; the views hold it from the next frame of steps above 0;
3. the speed line of `s` is added to the message log (4.A.7), after the frame's other messages and its expiry, with the tick `tick` of
   the frame **[S]**; this frame's stage 22 draws it.

The **speed line** of a speed `s` is `Game Speed Normal` when `s` is 10; else `Game Speed`, two spaces, `+` when `s` is above 10 and a
third space when it is below, `s - 10` as a decimal, and a newline (byte 10, which draws and advances nothing): `Game Speed  +1`,
`Game Speed   -3`. `Game Speed Normal` and `Game Speed` are the translation table's texts, in English here. Checked: the glyphs of
`view-speed`'s log in every listed frame, one line from frame 34, two from 44 and three from 54.

**The speed held** is the game speed as far as the module knows it, which a view can lag. The match's first view gives it,
with no line; each `Speed` or `RestoreSpeed` call of the module makes it the speed given. In a later frame of steps above 0,
a view whose `gameSpeed` is neither the speed held when the frame begins, nor one given to `Speed` or `RestoreSpeed` in that
frame, nor one the views hold while they lag its requests (below) is a change the module did not ask for,
as after another machine's in a network match: the module takes it as the speed held and adds its speed line
(`kit:docs/presentation-interface.md`, section 2). **Views that lag the requests**: a network match carries a request to
the ticks only after the input delay and the link, and applies the requests in the order made. So the module keeps its
`Speed` and `RestoreSpeed` calls that no view of a frame of steps above 0 has shown yet, oldest first. The calls of one frame reach
the same tick, so a call replaces the one kept from the same frame, and also the newest kept when 64 are kept; a call is not kept
when it gives the speed of the call kept before it or, with none kept, the `gameSpeed` of the last such view. While any are
kept, such a view that holds the `gameSpeed` of the last such view is not compared until the view's `tick` is more than 300
ticks after the module's last call (the views passed over the kept calls within one frame's steps, or a call never reached
the ticks): then none is kept, and the view is compared as when none is kept; one that holds the speed of a kept call shows that call applied, with every older one,
and they are no longer kept; any other speed is a change the module did not ask for, and none is kept after it. So one press of a speed key adds one line, not one for the older speed
of the lagging views and another when the request arrives. The view of a frame of 0 steps is an earlier tick's and is not compared.
The comparison comes after what the options menu does in the frame and before its speed key. (Gap, A-U13) 3.1c adds that
line when the change arrives, ahead of a tick's events or while the ticks are stopped, and the view does not say when that
was: the module adds it at the place 4.A.7 gives, with the tick `tick - steps + 1`. A change that arrives while a network
game is paused is seen only at the next frame of steps above 0: until then the panel and the speed keys use the older
speed.

**The options menu's requests and restores** are the in-game options menu's (#1288), and act where the interface acts,
before the frame's ticks. Its slider asks with `Speed`. A request it makes while it is at its right end asks for 20 and
adds the speed line of 20, also when the speed held is 20 already; that line has the typed chat line's place and tick
(4.A.7). Any other request of the slider adds no line, those that follow the Undo Changes and Restore Defaults of its page
included. The menu also puts the speed back without a request, with `InterfaceCalls.RestoreSpeed(s)`: on Cancel, `s` the
speed held when the options panel was last opened; and, for a player in watch mode, whose slider asks nothing, on the Undo
Changes of the page with that slider (that same speed) and on its Restore Defaults (10). It adds no line and writes no
`speed` record, and `s` is the speed held from then on. The Undo Changes and Restore Defaults of the menu's other pages
leave the speed as it is. Checked: `ui-score-panel` tick 271 (Cancel, after the slider has asked for 10 and then 1: every
view keeps 10); `ui-message-keys` tick 121 (the slider's right end: `speed 20`, `Game Speed  +10`; the views of frames 137
to 147, of stopped ticks, hold 10 and that of frame 148 holds 20). In watch mode `ui-watch-speed` records only that no `Speed` is asked and no `speed` record is written at those two buttons (the frontend spec's 4.D.4); the call itself is Unrecorded.

**The network statistics** (stage 21, `showBps` option): not specified (A-U13). **The pause picture** (stage 24): when the
interface's pause is on (the key Pause, key code 19, toggles it; the options and exit menus set it while open; #1288):
`Sprite("anims/igtitles.gaf:igpaused:0", 384, 240)`, centre `((640 + 128) / 2, 480 / 2)` at 640 by 480 and `((W + 128) / 2, H / 2)` at another size (recorded: `igpaused:0 576 384` at 1024 by 768 in `screen-options-1024` and `864 600` at 1600 by 1200 in `screen-options-1600`). The pause shows in the frame
after a Pause key press while ticks run (`ui-dialogs` frame 14) and in the same frame when ticks are already stopped
(frame 19 hides it). The 30 lists hold it only in `ui-dialogs`, frames 14 to 18 (the key), 29 to 52 (the options panel)
and 92 to 123 (the exit menu), in `view-overlays`, frames 213 to 217 (the key), in `view-pause-pieces`, frames 169 to 173
(the key), and in `view-shadow-again`, frames 24 to 51 (the in-game menu of the key F2, with the options menu in it); the
lists of `reference-traces-v86` add that menu in `ui-message-keys`, frames 124 to 147, and `ui-score-panel`, frames 274 to
297. When those panels open and close is #1288's.
In a match between people (btm's own) the picture instead shows while the session's notice is that a player has paused the match, whichever player
that is, and the pause of the interface draws nothing: any player's request turns the one pause of the match over. A notice that the match waits
for the host or a player is a centred line of text at the same place, with no picture.
**The banners** (stage 24, after the pause picture and before the clock), only
when the controller's player (`PlayerView.controller`) is not in watch mode (below):

1. when `PlayerView.endFlags` has bit 0x20 (won): `Sprite("anims/igtitles.gaf:igvictory:0", 384, 240)`;
2. then, when it has bit 0x40 (lost): `Sprite("anims/igtitles.gaf:igdefeat:0", 384, 240)`.

Each bit is read alone. The over bit 0x4, `matchEvent`, `steps`, the pause and the game type are not read: every battle frame
whose view has a bit holds its banner, after the pause picture when that shows. Watch mode is the player's info flag 0x40
(`kit:docs/sim-events.md`), which the view does not hold (`ViewPlayer.watching` is another flag). It is never set in a match of game
type 1 or 2. In game type 3 the module takes it as clear in the rules of this spec (A-U19); only the options panel's speed page reads the flag that the watch-mode events set (the frontend spec's 4.D.4).

What follows: a tick that sets bit 0x20 or 0x40 also sets bit 0x4. In a match of game type 1 or 2 the first battle frame with a
banner is the match's last: it has `matchEvent` `PRESENTATION_MATCH_ENDED`, and no later frame of the match has a view
(`frontend-endgame` frame 305: `endFlags` `0x24`, the banner `igvictory`, after the message of that tick). In game type 3 the
battle frames go on, each with the banner, until the match ends (4.A.1, item 5).
**The game clock** (stage 24), when the view option "clock" is on (off by default): `Text("comix", 255, 254, 254, 130, 432,
"Game Time : HH:MM:SS")` (the font is the last one set, `comix` when the message log's `textLines` is not 0) with `HH = tick / 108000`, `MM = (tick mod 108000) / 1800`, `SS = ((tick mod 108000) mod 1800) / 30`
(each a decimal padded with `0` to two digits), the word `Game Time` as the translation table gives (A-U13). No stored list
shows hours or minutes other than `00`, in this clock (`view-overlays` frames 33 to 485 alone, up to `00:00:15`) or in the
status panel's (A-U13).
**The lag hourglass** (stage 24): `anims/cursors.gaf:cursorhourglass:0` at `(640 - 16, 480 - 80)` at 640 by 480 (Unrecorded at another size: no scenario shows the lag) while the driver reports lag
(never in a stored run).
**The profile bars** (stage 26): off.

### 4.A.9 The debug text

Stage 23, when debug mode is on, three texts, all in font `comix` with `fore = UiColour[15]`, `back = KeyColour`, `key = KeyColour`,
`y = 14 * 3 - 10 = 32` (14 the height of `comix`):

1. `Text("comix", 255, 254, 254, 131, 32, "FRATE: <rate>\n")`, the text ending in a line feed. A text is passed spelled too (section 2):
   the string is `FRATE:%200%0A` for a rate of 0.
2. `Text(..., 188, 32, "[Release]")`.
3. `Text(..., 494, 32, "MODE%20DEBUG%20INFO%20OFF")` or `"MODE%20DEBUG%20INFO%20ON"` (INFO ON when *Info* is on; the word after MODE is always
   `DEBUG` here).

When the match is a network game a fourth text at `(188, 46)` carries the network statistics: Unrecorded A-U13.

**The frame rate** `rate`: a number of frames, counted against a time in milliseconds that is `33 * (F - 1)` at the frame numbered `F`
(the three loading frames included). State `(read, accum, frames, rate)`, all 0 at the start of the run. At each frame that draws the debug
text, before drawing it, with `clock = 33 * (F - 1)`: `accum += clock - read` and `read = clock`; `frames += 1`; if `accum > 2000` then
`accum = 1000`; if `accum > 1000` then `rate = frames`, `accum -= 1000`, `frames = 0`. The text shows the `rate` after this step.
Checked on 50 frames (`display-debug-overlay` 14 to 33, `ui-debug-keys` 44 to 73).

### 4.A.10 The view at other screen sizes

Five scenarios of `reference-traces-v115` show a match at 1024 by 768 or 1600 by 1200 (the interface spec's 4.11 lists them; `PresentationLoad.width` and
`height` are W and H). The size takes the sidebar's 128 pixels off the width and the bars' 32 and 32 off the height:

- **The view rectangle** is `Clip(128, 32, W, H - 32)`, `VW = W - 128`, `VH = H - 64`: 896 by 704 at 1024 by 768 (`terrain screen 128 32 1024 736 The%20Pass 112 0`) and 1472 by 1136
  at 1600 by 1200 (`terrain screen 128 32 1600 1168 The%20Pass 0 0`). The `Terrain` item's rectangle is that clip; every item of this chapter's `battle` scope is under it. The battle scope of the five recordings is judged
  there.
- **The start camera** (4.E.3) takes the half view `HX = VW / 2`, `HY = VH / 2` of this view (plain halves, 448 and 352 at 1024 by 768, 736 and 568 at 1600 by 1200; recorded through `HX` at 1024 by 768 only, where the scroll 112 is `560 - 448`, cell-rounded and plain halves agreeing; Unrecorded: `HY` at 1024 by 768 and both halves at 1600 by 1200, where the start clamps to 0), and the scroll limits are `MapW - VW` and `MapH - VH`: the player's commander starts at (560, 240) (the commander's start position, which 4.E.3 takes from the first view for game type 2, and which is the map's start position here: `304 32` at 640 by 480 is `560 - 256` and `240 - 208`), which gives `560 - 448 = 112` and a negative y that clamps to 0 at
  1024 by 768 (`112 0`), and negative on both axes at 1600 by 1200 (`0 0`). (Unrecorded: the upper limits at these sizes; no recording scrolls there.)
- **The minimap's view rectangle** (4.E.13) is the same formula with `VW` and `VH` for 512 and 416: on The Pass (`MapW` 3552, `MapH` 1504) at scroll (112, 0) and 1024 by 768,
  `r0 = 126 * 112 / 3552 = 3`, `r1 = 36`, `r2 = 126 * 896 / 3552 + 3 - 1 = 33`, `r3 = 53 * 704 / 1504 + 36 - 1 = 59`, `outline screen 3 36 34 60 3 36 33 59 194`; at scroll (0, 0) and 1600 by 1200 `outline screen 0 36 52 76 0 36 51 75 194`.
- **The pointer and the hover.** At W by H the pointer is in the view when `128 <= mx <= W - 1` and `32 <= my <= H - 33` (640 by 480: 639 and 447), and the ground point of a pointer outside it is that of the pointer clamped to those bounds (4.E.8, first step). Recorded by `screen-hover-1600`: the mouse rests at (688, 424) and (828, 356), to the right of 639 and inside the 1600 view, and the status bar shows the unit under it (frames 24 and 44; the interface spec's 4.11). The bounds `W - 1` and `H - 33` are this rule's own (4.E.8 repeats them for 640 by 480 and refers here), `W` and `H` being `width` and `height` of `PresentationLoad`; no recorded pointer lies on or beyond them, so the exact pixel of each bound and the clamp beyond the right and bottom bounds are not reached by a stored scenario (Unrecorded); a pointer left of the view (the options scenarios at x 61 and 62, `screen-panels-1024` at x 96) takes the low clamp, x 128, as at 640 by 480.
- **Which units are drawn** (4.A.3, the list of 4.A.2.1): `left <= W - 1` and `top <= H - 33` replace 639 and 447, `right >= 128` and `bottom >= 32` stay, and the unit's `bottom` limit of the slide in 4.A.8 is `H - 33 + v`. Recorded: the enemy model of `screen-hover-1600` is in the list at screen x 828 (frames 24, 44 and 74), which the 640 limit would drop. Unrecorded: the exact pixel of the right and bottom limits.
- **The sounds.** The on-screen test of the sound spec's 4.5 takes `VW` and `VH` for 512 and 416, and the positional sound's `HX` and `HY` (the half view in whole cells of 16 pixels, `(VW / 16 / 2) * 16` and `(VH / 16 / 2) * 16`, for 256 and 208 at 640 by 480, 448 and 352 at 1024 by 768 and 736 and 560 at 1600 by 1200; no stored sound is positional). Recorded: `lasrfir1` at tick 74 of `screen-hover-1600` is asked with volume -585 and no position (on screen) with the scroll at (0, 0), where the armed units the recording shows stand at map x 560 or more (the Arm commander at 560, the `CORAK` at 700, the `ARMPW` at 560), beyond the 512 of the 640 view, which would give -1585 (the sound log has three sounds, `lasrfir1` at ticks 74 and 99 and `lasrhit2` at tick 84, each at -585 with no position; the events of ticks 74 and 99 are at (574, 234) and that of tick 84 at (691, 321), beside the `CORAK`, all beyond the 512 of the 640 view; the shots are the Arm commander's, at (560, 240) (read from the positions: the sound events name no unit), and the `lasrhit2` of tick 84 is the hit on the `CORAK`, which stands at (700, 330) throughout the recording and whose health goes from 265 to 205 at tick 84; Unrecorded: the other player's commander start).
- **The feature window and the unit rows** at another size: `HR = VH / 16 + 32` and `WS = VW / 16 + 12` (integer divisions) replace 58 and 44 wherever 4.A.2.1, 4.B.3 and 4.C use them: the window's `h` starts at `HR` and its `w` at `WS`, `skip` is a number of the `HR` sort rows, a unit row is in range when it is below `HR`, stage 12 walks the rows 0 to `HR - 1`, and a row has `WS` slots. They are 103 and 104 at 1600 by 1200 (`VH` 1136, `VW` 1472), 76 and 68 at 1024 by 768 (704 and 896), 58 and 44 at 640 by 480. Recorded as a lower bound only (any window that covers at least the columns and rows below gives the same lists, so the recorded rule is these lower bounds, and `HR` and `WS` are the 640 by 480 formulas carried over that meet them): the feature items of `screen-hover-1600` reach cell column 92 and row 80, and those of `screen-panels-1024` column 63 and row 46, so the stored lists need a window of at least 93 columns and 81 rows at 1600 by 1200 and of at least 64 columns and 47 rows at 1024 by 768 (the formulas give columns 0 to 93 and rows 0 to 86 at scroll (0, 0), and columns 0 to 64 and rows 0 to 59 at (112, 0): `x0` -10 and `w` 94, `skip` 16 and `h` 87; `x0` -3 and `w` 65, `skip` 16 and `h` 60), which the 640 by 480 window (columns below 34 at scroll x 0 and below 41 at 112, rows below 42) would drop. The sizes of the five recordings are multiples of 16 on both axes; at 800 by 600 (`VH` 536) the division is Unrecorded.
- **The fog** at another size is recorded: its fills and pictures are in the `battle` scope of the five recordings, and the tiles are the `NX` by `NY` of 4.B.6 (30 by 24 at 1024 by 768, 48 by 38 at 1600 by 1200; the stored items need only NX of at least 47 and NY of at least 36 at 1600 by 1200 and 28 and 23 at 1024 by 768, so the rule of 3 more tiles on a size that is not a multiple of 32 is Unrecorded: no stored list tests it), the mask loops and the edge copies of 4.B.6 taking those counts. The top copy is reached at both starts (`gy0` is -1 at scroll y 0) and the left copy at (0, 0) only (at (112, 0), `rX` is 16, `gx0` is 3). Unrecorded: the bottom and right edge copies of the masks (no stored scroll of these five reaches them). **The model passes** (4.C) take the `HR` rows of `WS` slots above; the highest unit row any of the five recordings reaches is 41, in 4.A.2's rows.
- **Unrecorded.** The picture memory of 4.C.6a at 1600 by 1200 (by the formula 24,961,024 bytes; no stored item depends on it). The camera, the selection and the keys at 800 by 600 and 1280 by 1024, and at any size 3.1c does not offer, are the module's choice; so is the scroll by the window's edges (4.E.6) at another size.

#### 4.A.P Pointers of chapter 4.A

- From **E**: `scrollX`, `scrollY` of the frame (4.A.3, every stage), the cursor world position `(cx, cz, ch)`, the camera's clamp; the
  minimap (stage 4).
- From **#1288**: the selection (a set of unit ids), the primary selected unit, the unit index, the hovered unit, the order mode, the
  definition being placed, whether a box is being dragged and its start and end world points, Shift's held state, the pause state, the
  debug keys, the view options.
- From **#1288**: the menu layers (stage 25), drawn under a clip of the whole screen, are not `battle` items; the options panel
  changes the options of State.
- From **#1290**: when a speech line becomes a message (4.A.7).
- From **B**: the feature window and the rules of a feature cell (stage 7, stage 9), the fog (stage 17), the sight test.
- From **C**: a unit's `Model` item and its companions (stages 9, 12); the unit definition's model bounds for the visible list.
- From **D**: the particle layers' positions (stages 6, 8, 10, 11, 13, 15), the projectiles and explosions (stage 11).
- Provided: `UiColour`, `G(x, z)`, `ScaleSin/Cos`, `Turn2`, `Turn3`, the glyph text, the view stream, the order table
  and the marker animations table, for anyone who needs them.

### 4.B Chapter B: the features, the fog and the sight test

### 4.B.1 What this chapter covers

Four things the battle view draws or decides: the features (trees, rocks, wrecks, vents, scorch marks) of `PlayerView.features`; the fog of war over the view; the sight test that every world draw makes; and the clock of the GAF sequences that loop. Area A owns the order of the whole frame. This chapter gives its parts as named **stages** that A places:

| Stage | What it draws | Where A puts it |
| --- | --- | --- |
| `B.F1` | the features of pass 1 (4.B.3) | after the particle lists 0, 1 and 2, before particle list 3 |
| `B.F2(r)` | the features of pass 2 of map row `r` (4.B.3) | inside the row loop of the ground units: for `i` from 0 to `h-1`, first the ground units of sort row `i + skip`, then `B.F2(y0 + i)`. `skip`, `y0` and `h` are defined in 4.B.3 |
| `B.Fog` | the fog tiles (4.B.6) | after particle list 9 and the selected-unit goal overlay, before the drag rectangle, the score and status panels, the messages and every later text item |

Every item of these stages is on the target `screen`, with the clip rectangle `128 32 640 448` (`128 32 W H-32` at another size, 4.A.10; the battle view, `kit:docs/presentation-recordings.md`, "The rule"), so each is in the `battle` scope.

The camera is area E's. This chapter reads two integers of it, `scrollX` and `scrollY`: the map position, in pixels, of the top left corner of the view, as the `Terrain` call of the frame carries them (`sx`, `sy`, `kit:docs/display-log.md`, `terrain`). They include any shake offset. They are 32-bit signed. The recorded data never has one below 0.

The map's size is the view's `mapWidth` and `mapHeight`, in cells of 16 pixels (`W` and `Hm` below): the `+edge` console command does not change them (they are 224 and 102 on The Pass in `console-edge` before and after its `+edge 2000 1100`).

The display is 640 by 480 in every scenario but five (4.A.10). The view of the map is 512 by 416 pixels, the rectangle `128 32 640 448`. Every constant below that depends on that size is given for it; at another size it is Unrecorded where 4.A.10 does not give it.

### 4.B.2 The feature table: from `featureIndex` to a definition

`ViewFeature.featureIndex` is an index of the **feature table**. The module builds the table on the frame that loads the match (`PRESENTATION_MATCH_LOADED`, the first frame with a view: it reads that view's `gameType` and `players`), from the game's files, and it is the same for the whole match. The match's **map name** is `PresentationLoad.map` for a run that begins in a match, and the map the module started the match on otherwise (its `PresentationMatch.map`). The map file is `maps/<map name>.tnt` and the mission file `maps/<map name>.ota`, names ignoring case. **A campaign mission's two files are the mission's own**: `maps/<stem>.tnt` and `maps/<stem>.ota`, `<stem>` being the file name, without its last extension, that the campaign's mission list gives the mission (the key `missionfile`; `AC01` for mission 0 of `Arm Campaign`; the frontend spec's 4.B.4.2). The map name of a campaign mission is the mission's name in its campaign (`kit:docs/scenario-format.md`, section 3.1, the key `map`), and no file need be named after it. The module chooses the two files once, before it draws anything of the match, and keeps them for the whole match:

- **A match the module started with `StartMatch`:** in `gameType` 1 (the game type of its own `PresentationMatch`), the mission the menus' start branch chose, whose file name the module keeps (the frontend spec's 4.B.9); otherwise `maps/<map name>`. The name that the `Terrain` items carry is still the record's `map` (Terrain stage above, A-U4).
- **A run that begins in a match:** the load record holds no game type and names no campaign (`PresentationLoad.map` is a map's name or a mission's, and the record has no field for a campaign or a file), and the frame that loads the match (4.E.14), where the minimap picture of 4.E.10 is made from the map file, comes before the first view and its `PlayerView.gameType`. So the module chooses by the name alone, at `Load`, whatever the game type. It takes the campaign names of the frontend spec's 4.B.4.1 (the listing of `camps\*.TDF`, each name without its last extension, sorted without regard to case), reads each campaign file `camps/<name>.tdf` in that order, and in each its missions `MISSION0`, `MISSION1`, ... in order; the mission found is the first whose name, as the frontend spec's 4.B.4.2 gives it (`Error -- Unnamed Mission` when the key `missionname` is missing), equals `PresentationLoad.map` without regard to case. When a mission is found and its `missionfile` is present and not empty, the files are that mission's; otherwise (no mission has the name, or the mission found has no `missionfile` or an empty one) they are `maps/<map name>.tnt` and `maps/<map name>.ota`. A loaded saved game is chosen for the same way, from the name its record holds. `PresentationLoad.map` is never empty here: an empty one is a session at the menus (the frontend spec's 4.A), which looks nothing up.

  This conforms on the stock data. Its 14 campaigns hold 177 missions, each with a `missionname` and a `missionfile`, and no two with names equal without regard to case, so the order decides nothing. 100 of the names are also the stems of map files (`maps/<name>.ota`), and for every one of them the mission's `missionfile` is that same file: the missions of the Battle Tactics campaigns are named as their files (`Sub Hunting` is `Sub Hunting.ota`). The other 77 names are the stems of no map file: `1: Arm Arrives on Hydross` of `Core Campaign - Core Contingency ` is `EXP1CC01.ota` and `1: The Commander Reactivated...` of `Core Campaign` is `CC01.ota` (the stored `mission-cc-skeeters` and `mission-core-tanks`, whose load records hold those names; their minimap pictures, 4.E.10, start cameras, 4.E.3, and feature tables come from those files). So a skirmish or multiplayer match, whose map name is a map's, gets its own map's files from the name, and a campaign mission gets its mission's. Unrecorded, outside the stock data: a match of `gameType` 2 or 3 on a map whose name is a campaign mission's with another file (the game reads the map's own file), a campaign mission whose name no campaign file has or whose `missionfile` is missing or empty (the core refuses such a scenario, `specs/engine-play.md`, 4.13), and two missions with equal names.

Wherever this spec reads `<map name>.tnt` or `<map name>.ota`, it reads the files chosen here.

1. The names the map file lists (4.B.9), in the file's order. They take the indices 0 up.
2. The features the mission file places, in its order, each appended when no feature of that name (ignoring case) is in the table yet. Nothing is appended for a saved game (`PresentationLoad.fromSave` 1) or for a map file of a version other than 0x2000 (4.B.9). The mission file is a TDF file: its record `GlobalHeader` holds the records `Schema 0`, `Schema 1`, ... (numbered from 0; the first missing number ends them), and the mission's features are those of one schema, its record `features`, whose records in order have the keys `Featurename`, `XPos` and `ZPos` (an absent integer key is -1). A record with an empty `Featurename`, or with `XPos` or `ZPos` below 0, places nothing and appends nothing. **The schema** is chosen by its key `type` (compared ignoring case):
   - game type 1 (`PlayerView.gameType`): with `d` the match's difficulty, 0, 1 or 2 (`PresentationLoad.difficulty` for a run that begins in a match, a loaded saved game included, where it is the saved game's; for a match the module started with `StartMatch`, the `difficulty` of that call's `PresentationMatch`), the types are tried in the order Easy, Medium, Hard for 0, Medium, Easy, Hard for 1 and Hard, Medium, Easy for 2; the schema is the first one, in file order, whose `type` is the first type of that list that any schema has;
   - game types 2 and 3: `p` is one more than the index of the last `ViewPlayer` row of the view with `active` 1 **and** `type` not 0: the highest slot that holds a player, plus 1 (a skirmish and a multiplayer lobby alike). An open slot below the match's player count also has a row with `active` 1, with `type` 0, and does not count (in `frontend-skirmish` the rows 0 to 3 are active, of the types 1, 2, 0, 0, and `p` is 2). The schemas are taken in the order of the types `Network 1`, `Network 2`, `Network 3`, `Network 4`, and in file order within a type; `n` is the number of records of a schema's `specials` whose key `specialwhat` begins with `StartPos` (ignoring case), and a schema with `n` 0 is passed over. The schema is the **last**, in that order, whose `n` is `p`; when no schema has `n` equal to `p`, it is the **first**, in that order, of those with the largest `n`. With every `n` 0 there is no schema: such a match does not load (7.U.B, item 13).

   One schema is chosen for a match: it gives the mission's features here and the map's start positions (4.E.3).
3. The corpse of each unit type, in the order of the **unit type table** (the unit definitions of `ViewUnit.unitDefIndex`, which area C defines (4.C.3)), for each type whose FBI file has the key `corpse` and whose value names no feature of the table yet. A name is the same name as an earlier one when it is equal ignoring case. In game type 1 the unit type table holds only the unit types the mission allows. The key `UseOnlyUnits` of the mission's `GlobalHeader` names the mission's use-only file, and its value normally has an extension (in every stored mission it ends in `.tdf`, as `Force the Strait.tdf`). The file is `camps/useonly/`, then the key's value with everything from its last `.` on removed (the whole value when it has no `.`), then `.tdf` (the file name that `specs/mission.md`, "File names", gives slot 6 for a player with no preferred language). The types allowed are those whose `unitname` equals, ignoring case, the name of a record of that file. A mission without the key, with an empty value, or whose file is missing, allows every type.
4. Then, for each feature of the table in index order, including those this step appends (so the loop runs to the end of the growing table): its `featuredead`, then its `featurereclamate`, then its `featureburnt`, each when the key is present, and each appended to the table when no feature of that name (ignoring case) is in it yet.

This is the order of `kit:docs/schedule.md`, "The load", steps 6, 7 and 10. For a saved game the names of the saved game's own table that the table above lacks come after step 4, in the saved game's order, each with the links of 4; they are not in the kit (Unrecorded).

Evidence: on The Pass (map names `RockMetal3`, `Tree1`, `Tree2`, `Tree3`, `Tree4`, `Tree6`, `Tree5`, indices 0 to 6) the scorch mark `Smudge01` is index 231 and `Tree5Dead` index 240 with the unit type table of all the FBI files in `units/` sorted by `unitname` ignoring case, and the pictures of all 14 lists of `reference-traces-v80` agree with that table in every frame (Examples, E-1 to E-3). On other maps `reference-traces-v80` stores no picture (lists of the `view-*` scenarios are on four, 7.U.B), and the table is checked by the view: in the 108 recordings of `reference-traces-v80` that name a map, and in `frontend-skirmish` and `frontend-endgame` (`Coast To Coast`), every row of `features` of the first two views and of every 40th view after them has an index below the table's length; a `drawn` row has `model` 1 exactly when its definition has the key `object`, and that row, and only it, has a spot of kind `VIEW_SPOT_NONE`; and the kind of a sprite feature's spot has its `seqname<K>` key (4.B.5). Step 2 names features in 10 of them (Hundred Isles in 4, King of the Hill, Painted Desert, Yerrot Mountains, Lava Run, and the missions Ice Base Baryn and Kaki Island Assault), and with the schema above every row of the first view at a cell the schema's features name has that feature's name (Ice Base Baryn only with the `Easy` schema, its `difficulty` being 0, and Yerrot Mountains only with `Network 2`, for its 6 players). In the 13 recordings of game type 1 the first view's `drawn` rows agree with the table built with the schema `PresentationLoad.difficulty` chooses, which places features in `mission-build-unit` and `mission-capture` only. The use-only list of step 3 changes the table in all 13 game type 1 recordings: with every type allowed, the Core wrecks of `mission-defeat-all-units`, `mission-kill-of-type` and `mission-timer` are rows with `model` 0 where the table says `object`.

A feature **record** is the section `[<name>]` of the first file of `features/**/*.tdf` that holds it (names are unique across the files of the stock data except `carscar05`, which no scenario uses). The keys this chapter reads, all case-insensitive:

| Key | Use |
| --- | --- |
| `object` | present: the feature is a **model feature** (drawn as a model, 4.B.8). Absent: a **sprite feature** |
| `filename` | the GAF file of a sprite feature: `anims/<filename>.gaf` |
| `seqname`, `seqnameshad` | the entries of the file that give the picture and the shadow of a standing sprite feature |
| `seqnameburn`, `seqnameburnshad` | the entries of a burning spot |
| `seqnamedie`, `seqnamedieshad` | the entries of a dying spot (the feature is destroyed) |
| `seqnamereclamate`, `seqnamereclamateshad` | the entries of a reclaimed spot (a builder reclaims it) |
| `footprintx`, `footprintz` | the footprint in cells; each is kept in a signed 16-bit field |
| `height` | the feature's height; kept in an **unsigned 8-bit** field (B-Q1) |
| `animating`, `animtrans`, `shadtrans` | three flags, each kept in **one bit**: a value is reduced to its lowest bit (B-Q2) |
| `featuredead`, `featurereclamate`, `featureburnt` | the table's links (step 4 above) |

A key that is absent is 0 (for the three flags, `animating`, `animtrans` and `shadtrans`, as for `height` and the footprint). A `seq*` key that is absent, or empty, or names no entry of the file, gives no picture. `nodrawundergray` is read by the view (`kit:docs/view.md`, "Features"), not here.

**The GAF fields this chapter reads.** `anims/<filename>.gaf` is read through the files service. Its layout, for the fields B needs, all little-endian: a header of three 32-bit words (the second is the number `n` of entries), then `n` 32-bit offsets of entry records from the file's start (from byte 12). An entry record: a 16-bit frame count at byte 0, a **kind** byte at byte 2 (the low byte of the 16-bit word there; 1 loops, 0 plays once), the entry's name at byte 8 (32 bytes, ended by 0), and from byte 40 the frame table, 8 bytes a frame: a 32-bit offset of the frame's record, then a 32-bit **duration** of which the low 16 bits are used, unsigned. An entry is found by name ignoring case, the first one in the file's order. The name in a picture name is the entry's name as the file spells it (`Conifboom` for a key that says `conifboom`). A picture's size, its offsets and its layers are not needed to name it, since the host finds them from the name.

A picture of an entry is named `anims/<filename lower-cased>.gaf:<entry name>:<frame>` (`kit:docs/display-log.md`, "Names"), with `<frame>` the frame's index from 0. A frame index not below the entry's frame count gives no picture.

### 4.B.3 Which features are drawn, and in what order

**The window.** A frame draws only the features whose anchor cell is in a window of the map. With `W` and `Hm` the view's `mapWidth` and `mapHeight`, and the C integer division (truncating toward 0) throughout:

1. `vx = scrollX / 16`, `vy = scrollY / 16`.
2. `y0 = vy - 16`, `h = 58` (`HR` at another size). When `y0 < 0`: `skip = -y0`, `h = h - skip`, `y0 = 0`; otherwise `skip = 0`. When `h + y0 > Hm - 1`: `h = Hm - y0 - 1`.
3. `x0 = vx - 10`, `w = 44` (`WS` at another size). When `x0 < 0`: `w = w + x0`, `x0 = 0`. When `w + x0 > W - 1`: `w = W - x0 - 1`.

The window is the cells with `x0 <= x < x0 + w` and `y0 <= y < y0 + h`. (58 and 44 are the view's height in cells plus 32, and its width in cells plus 12: `VH / 16 + 32` and `VW / 16 + 12` at any size, 4.A.10. `skip` is the number of the 58 sort rows of the units that lie above the map.)

**Which features.** A `ViewFeature` row is a candidate when its (`cellX`, `cellZ`) is in the window and its `drawn` is 1. A row with `drawn` 0 makes no item. No other test is made: in particular a feature under black fog is still asked for (B-Q4), and `ViewFeature` has one row for the anchor cell of each feature only, so a feature with a footprint of several cells is drawn once.

**The passes.** With `Hf` the feature's definition `height` as an unsigned 8-bit value (B-Q1):

- Hf below 10: its items are in stage `B.F1`.
- Hf 10 or more: its items are in stage `B.F2(cellZ)`.

`B.F1` is every pass-1 feature of the window in row order, `cellZ` rising, and inside a row `cellX` rising (which is the order of `ViewFeature` rows). `B.F2(r)` is the pass-2 features of row `r` in `cellX` order. Rows outside `y0 .. y0 + h - 1` have no `B.F2`. A feature makes the same items in both stages.

The row of a ground unit that A places between the stages is the unit's sort row `(zw - scrollY) / 16 + 16`, where `zw` is the whole part of its `z` (`ViewUnit.z >> 16`, a signed 16-bit value) and `/` is the C division; a unit whose sort row is outside 0 to 57 (`HR - 1` at another size) is not drawn. The ground units of sort row `i + skip` are drawn before `B.F2(y0 + i)`. (The order of the units inside a row is A's: in every stored scenario it is the order of `ViewUnit` rows.)

### 4.B.4 The items of a feature

Let (`cx`, `cz`) be the anchor cell, `d` the definition, `fx` and `fz` its `footprintx` and `footprintz`. All arithmetic is in 32-bit signed integers.

**The position.** `H(x, z)` is the map's height byte of cell (`x`, `z`) (4.B.9). With the linear cell number `c = cz * W + cx`:

- `sum = H[c] + H[c + 1] + H[c + W] + H[c + W + 1]`, each an unsigned byte of the map's height grid read by the linear number (B-Q6);
- `shade = sum >> 3`;
- `x = fx * 8 + (cx + 8) * 16 - scrollX`;
- `y = fz * 8 - shade + (cz + 2) * 16 - scrollY`.

(every read is inside the grid: a feature in the window has `cx` at most `W - 2` and `cz` at most `Hm - 2` (4.B.3), so `c + W + 1` is at most the last cell. The views of 6 stored recordings have rows in the last row or the last column, which are outside the window and make no item.)

**The shadow switch.** A feature's shadow is drawn only when the option **feature shadows** is on. It is on at the start of a run, no match start turns it back on (4.C.9), and the console line `+fshadow` toggles it (the chat and console area owns the line; this chapter reads the option: `B-Opt-1`). The options menu sets it too, and the console line `Shadow`, of the structures' shadow pictures, leaves it as it is (4.C.9, "The three shadow options"). Checked: `view-shadow-again` frames 36 to 41, with the options menu's shadows switch turned off, hold none of the 7 shadow items of features that frames 35 and 42 hold.

**A feature without a spot** (the row's `spot` has `VIEW_SPOT_PRESENT` clear, so `spot` is 0 and `model` is 0). Its items, in this order:

| # | Item | When |
| --- | --- | --- |
| 1 | the shadow: `SpriteBlend` when `shadtrans` is 1, else `Sprite`, of picture (`filename`, `seqnameshad`, frame `Fs`) at `x y` | `seqnameshad` names an entry, and the option of feature shadows is on |
| 2 | the picture: `SpriteBlend` when `animtrans` is 1, else `Sprite`, of picture (`filename`, `seqname`, frame `F`) at `x y` | `seqname` names an entry |

The display log names the two kinds `sprite_blend` (`SpriteBlend`) and `sprite` (`Sprite`). A flag that is 1 asks for `sprite_blend` for its own item only: `shadtrans` for item 1, `animtrans` for item 2, each independently (a tree whose shadow blends and whose picture does not makes a `sprite_blend` then a `sprite`). A feature whose definition has no `seqnameshad` entry, or whose `seqnameshad` names none, makes the one item 2 and nothing for a shadow, whatever the option and `shadtrans` say; one whose `seqname` names no entry makes only item 1 (or nothing). The picture is named `<filename>:<entry>:<frame>`, as in 4.B.2.

`F` and `Fs` are 0 when `animating` is 0. When `animating` is 1 they are the frames of the two sequences of the feature's type at the frame's tick (4.B.10). The type has one pair of sequences for the whole map, not one for each feature, so every feature of a type shows the same frame.

**A feature with a spot that burns, dies or is reclaimed** (a sprite feature: `VIEW_SPOT_PRESENT` set in `spot`, and `model` 0; its `frame` and `shadowFrame` are the frames of a sequence, `kit:docs/view.md`, "Features"). With `K` the kind of the spot (4.B.5: `burn`, `die` or `reclamate`), `A_K` the entry named by `seqname<K>` and `S_K` the entry named by `seqname<K>shad`:

| # | Item | When |
| --- | --- | --- |
| 1 | `Sprite` (never `SpriteBlend`, whatever `shadtrans` says) of (`filename`, `S_K`, frame `shadowFrame`) at `x y` | `S_K` names an entry, and the option of feature shadows is on |
| 2 | `Sprite` of (`filename`, `A_K`, frame `frame`) at `x y` | `A_K` names an entry |

**A model feature** is 4.B.8.

A picture with layers is one item named as a whole (`kit:docs/display-log.md`, "Names"). A draw whose area is empty may be made or left out (`kit:docs/display-log.md`, "Draws that change no pixel"). Nothing in this stage needs the picture's size.

### 4.B.5 Spots

A feature has a **spot** while it burns, dies or is reclaimed (a sprite feature) and for its whole life when it is a model feature. The view says so in `ViewFeature.spot`, a 16-bit value:

- `spot & VIEW_SPOT_PRESENT` (0x800) is set when the feature has a spot, and then `spot & VIEW_SPOT_NUMBER_MASK` (0x7ff) is the spot's number (0 to 2047; a spot numbered 0 is `0x800` plus its kind) and `(spot >> VIEW_SPOT_KIND_SHIFT) & 3` is its `ViewSpotKind`: `VIEW_SPOT_BURN`, `VIEW_SPOT_DIE` or `VIEW_SPOT_RECLAMATE` for a sprite feature, `VIEW_SPOT_NONE` for a model feature;
- `spot` is 0 for a feature without a spot, and for every row with `drawn` 0.

A sprite feature with a spot has `model` 0 and the kind `K` of its spot, `burn`, `die` or `reclamate`; its definition has the key `seqname<K>`, which names an entry of its file. Its `frame` and `shadowFrame` are the current frame of the spot's sequence and of its shadow sequence (the entries `seqname<K>` and `seqname<K>shad`), already stepped by the simulation: the module steps nothing for them. A new spot has `frame` 0, and its sequence steps once for each later tick, whether or not its row is `drawn` (E-4, 4.B.10); when its definition has the entry `seqname<K>shad`, `shadowFrame` starts at 0 and steps with it. Without that entry `shadowFrame` means nothing (it is not always 0) and the module does not read it.

When a spot's sequence ends (every one of the three plays once) the feature is replaced by the table entry its definition names: `burn` by `featureburnt`, `die` by `featuredead`, `reclamate` by `featurereclamate`, as an ordinary feature without a spot (the view then has another `featureIndex` and `spot` 0 for the cell); when the definition has no such key the cell has no feature afterwards and the view has no row for it. A feature destroyed or reclaimed whose definition has no `seqnamedie` or `seqnamereclamate` entry is replaced at once, with no spot, and has no row with a spot. In the 110 recordings of `reference-traces-v80` 23 have such endings, and every one of the 2875 (535 `die`, 2007 `burn`, 333 `reclamate`) is followed, at the same cell, by a row with the index of that link, or by no row when the definition has no such key.

Kinds in the recordings of `reference-traces-v80`: `die` in 19, `burn` in 9 and `reclamate` in 5 (every kind in `long-great-divide-2p` and `long-greenhaven-8p`), and `VIEW_SPOT_NONE` (model features) in 18. Its 14 lists hold the items of the kind `die` only (E-4); lists of the `view-*` scenarios have burns, a reclaim and model features on screen (7.U.B).

### 4.B.6 The fog of war

**What is drawn.** Over the whole view, in one pass of `NX * NY` tiles of 32 by 32 pixels, row by row (`j` from 0 to `NY - 1`, then `i` from 0 to `NX - 1` inside each row), the fog of the view's sight. `NX = VW / 32 + 2` when `VW` is a multiple of 32 and `VW / 32 + 3` when it is not, and `NY` the same from `VH` (each division in integers). At 640 by 480 (`VW` 512, `VH` 416) `NX` is 18 and `NY` is 15; at 1024 by 768 (896 by 704) they are 30 and 24; at 1600 by 1200 (1472 by 1136, and 1136 is not a multiple of 32) they are 48 and 38 (800 by 600 would give 23 by 19). Everything below that says 18 or 15 says `NX` or `NY`, and the stored fog items of the five recordings at the other two sizes (frame 4 holds 1458 fog fills at 1600 by 1200 and 410 at 1024 by 768, all in colour 0; at scroll y 0 the rows 36 and 37 of the 1600 grid lie below the view and show no item) are made by these counts.

**The tile's place.** With `rX = scrollX % 32` and `rY = scrollY % 32` (the C remainder):

- `fx = -16 - rX` when `rX < 16`, else `16 - rX`; `fy` the same with `rY`;
- tile (`i`, `j`) has its top left corner at `l = 128 + fx + 32 * i`, `t = 32 + fy + 32 * j`, and covers `l .. l + 32`, `t .. t + 32` (end not included).

**The four corners of a tile.** Tile (`i`, `j`) lies on the corner shared by four cells of the sight grid. With `gx0 = scrollX / 32 - 1` when `rX < 16` and `scrollX / 32` otherwise, and `gy0` the same from `scrollY` (C division; the `-1` makes `gx0` or `gy0` negative at the map's left and top edge), the four cells are:

| Bit | Cell | Where in the tile |
| --- | --- | --- |
| 1 | (`gx0 + i`, `gy0 + j`) | top left |
| 2 | (`gx0 + i + 1`, `gy0 + j`) | top right |
| 4 | (`gx0 + i`, `gy0 + j + 1`) | bottom left |
| 8 | (`gx0 + i + 1`, `gy0 + j + 1`) | bottom right |

A cell is **outside** when its column is negative or at least `gridWidth`, or its row is negative or at least `gridHeight`. An outside cell sets no bit.

**The tile's two masks.** Each tile has a black mask `lo` and a gray mask `hi`, each 0 to 15, built from the view's `sight` (`sight[row * gridWidth + column]`, whose `ViewSight` is under `VIEW_SIGHT_STATE_MASK`) and `sightOptions`:

1. both masks are 0;
2. for every cell (`gx`, `gy`) of the `NX * NY` cells from (`gx0`, `gy0`), the cell not outside: with `s` its `ViewSight`,
   - when `sightOptions` has bit 0x2 (line of sight on) and `s` is not `VIEW_SIGHT_IN_SIGHT`: the cell's bit is set in `hi` of each of the (up to four) tiles it is a corner of: the tile (`gx - gx0`, `gy - gy0`) gets bit 1, the tile (`gx - gx0 - 1`, `gy - gy0`) bit 2, the tile (`gx - gx0`, `gy - gy0 - 1`) bit 4 and the tile (`gx - gx0 - 1`, `gy - gy0 - 1`) bit 8, each only if that tile is among the `NX` by `NY`;
   - when `s` is `VIEW_SIGHT_HIDDEN`: the same in `lo`;
3. the four **edge copies**, each applied to `lo` and, when `sightOptions` has bit 0x2, to `hi`, with the tiles' bits as they are after step 2 and, within one copy, in the order given:
   - when `gy0 < 0`: for each tile of row 0, bit 4 set sets bit 1, then bit 8 set sets bit 2;
   - when `gy0 + NY > mapHeight / 2`: for each tile of row `NY - 2` (the second last row, 13 at 640 by 480), bit 1 set sets bit 4, then bit 2 set sets bit 8;
   - when `gx0 < 0`: for each tile of column 0, bit 8 set sets bit 4, then bit 2 set sets bit 1;
   - when `gx0 + NX > mapWidth / 2`: for each tile of column `NX - 2` (the second last column, 16 at 640 by 480), bit 4 set sets bit 8, then bit 1 set sets bit 2;
   the four copies in the order top, bottom, left, right.

(The copies make the tiles at the map's edge continue the fog of the cells just inside it. The 14 lists of `reference-traces-v80` reach only the top copy, in `commander-death` at frames 189 to 192 where `scrollY` is 14 to 15, and without it that frame differs; `view-fog-edges` reaches all four, and each decides items there.)

**The items of a tile**, in order, with `q = (scrollX + 16) / 32 + (scrollY + 16) / 32` (C division), `parity = (scrollX + scrollY) & 1`, and `v = (q + i + j) & 3`:

| # | Item | When |
| --- | --- | --- |
| 1 | `Fill` of `l t l+32 t+32` in colour 0 | `lo` is 15; then the tile makes no other item |
| 2 | with the option **dithered fog** off: `SpriteGray` of `anims/fog.gaf:Gray<v+1>:<hi-1>` at `l t`. With the option on: `SpriteErase` of the same picture at `l t` with `parity` | `hi` is 1 to 14 |
| 3 | with the option off: `Gray` of `l t l+32 t+32`. With the option on: `Dither` of `l t l+32 t+32` with `parity` | `hi` is 15 |
| 4 | `Sprite` of `anims/fog.gaf:Black<v+1>:<lo-1>` at `l t` | `lo` is 1 to 14 |

Items 2 and 3 never both occur. The entries `Black1` to `Black4` and `Gray1` to `Gray4` of `anims/fog.gaf` each have 14 frames, a frame for each mask 1 to 14: the frame is `mask - 1`. The picture name is `anims/fog.gaf:<entry name>:<frame>`, the entry spelled `Gray1` and `Black1`. The picture is placed by its own offset at `l t` (a frame is a corner piece, a strip or a whole tile, and `SpriteGray` darkens only what is under its opaque pixels, `kit:docs/display-log.md`, "Kinds").

**Items with an empty area.** Every tile asks for all its items, whether it lies in the view or not: this section skips none. An item that can change no pixel of the view is then absent from the display list (`kit:docs/display-log.md`, "Draws that change no pixel"): a `Fill`, `Gray` or `Dither` whose square lies wholly outside the view, and a picture whose own rectangle (its frame's width and height, placed by the frame's offsets at `l t`) lies wholly outside it, even where the tile's square is partly inside. In `view-victory` frame 4, the `SpriteGray` of `anims/fog.gaf:Gray2:0` at `(192, 16)`, 18 by 18 with no offsets, is in the list with the area `192 32 210 34`; the `Sprite` of `Black2:0` at the same place, 16 by 16 with no offsets, covers rows 16 to 31, all above the view's top row 32, and is not, nor are the black pictures of the tiles at `(544, 16)`, `(288, 432)` and `(448, 432)`. With masks made from the frame's own view, 11427 of the 11428 battle frames of the 30 lists hold the fog pictures these rules give, in their order and no other, and every square item they give; the other is `view-victory` frame 33 ("When the masks are taken").

The option **dithered fog** (`B-Opt-2`) is off at the start of every stored run. It is a setting the player's machine stores, which a match start does not turn back **[S]**; the console line `+dither` toggles it. (The chat and console area owns the line.) The Undo Changes of the visuals page of the in-game options (4.C.9) and the options panel's Cancel put it back to what it was when the options panel was last opened; that page's Restore Defaults leaves it as it is in a match **[S]**. It is read at the frame's draw.

**When the masks are taken.** The items of the tiles are asked for again in every frame that draws the fog, and **the places of the tiles, `fx`, `fy`, `q`, `v` and `parity` are always those of the frame's own `scrollX scrollY`** (the `terrain` item's). The masks `lo` and `hi` are not made in every such frame: the module keeps them. A frame **takes the masks anew**, by steps 1 to 3 above from its own view and its own scroll (`gx0`, `gy0` and the edge copies included), when any of the following holds. Otherwise it draws the masks as the last frame that took them left them, which are those of **that frame's** `gx0`, `gy0` and edge copies. "Since then" is since the last frame that drew the fog.

1. It is the first frame of the match that draws the fog (a loaded saved game's too).
2. Its view's `sightOptions`, or the `ViewSight` of a cell of its `sight`, is not that of the last frame that drew the fog (the one exception is B-Q7). A change of `VIEW_SIGHT_CONTROLLER_EYE` alone takes nothing: 3.1c takes the masks for a change of the viewer's own sight, not of the controller's **[S]**.
   **A change of the viewer is not such a change.** A frame whose `viewer` is not that of the last frame that drew the fog takes nothing by 2, 5 or 6 for that: it draws the masks it has, and its `sight`, its `sightOptions` and the unit numbers of its viewer (rule 6) become what the next frame compares with, so that no unit of the new viewer is new in it and the masks are taken anew only for a change of the new viewer's own cells after that frame. The console's `view N` and `control N` change nothing but which player is the viewer (and, for `control`, the controller): 3.1c takes its masks for a change of the sight of the player who is the viewer at that moment (7.U.B 14 says which work on it counts), never for a change of who that is, and the sight of another player, which it works out all the time, takes nothing while that player is not the viewer. The rules 1, 3 and 4 hold in that frame as in any other, and rule 5 reads the events of the frame as written. Three corners of that frame are not shown by any recording **[S]**: work on the new viewer's sight in a tick after the switch (a unit that moves) takes the masks in 3.1c, where the module, which sees only the frame's `sight`, takes nothing for it; and a death of a unit of the new viewer's in a tick before the switch leaves no watching point in 3.1c, where rule 5 would take the masks; and a watching point belongs to the viewer it was made for, so its end takes nothing while another player is the viewer, and takes the masks if that player is the viewer when it ends.
3. Since then one of these operations of the camera has run: `Place`, `Restore`, a centring on the mouse, a frame of a mouse-scroll after the one that started it, `Focus` or `FocusPoint` (4.E.6, 4.E.7). It counts also when it leaves `scroll` as it was, as `Focus` and `FocusPoint` do.
4. In a tick run since then the camera's step (4.E.4) had a follow position `P` (step 1), or found `scroll` different from the target on an axis (step 3, before the approach). The shake of step 4 and the clamp of step 5 do not count.
5. With `sightOptions` bit 0x2: a unit of the viewer's died, or a **death's watching point** ended. A death of a unit of the viewer's is a `SIM_EVENT_REMOVE_UNIT_SPEECH` among the frame's events whose unit number is one of the viewer's (from `firstUnit` to `firstUnit + unitSlots - 1` of the viewer's `ViewPlayer`). 3.1c leaves a watching point at the dead unit's place, which can leave `sight` as it was; it ends in the 61st tick after the death's, and the frame that runs that tick takes the masks anew too. At most 20 such points live at once: a death while 20 live leaves none **[S]**. (No stored frame shows the end of one deciding an item, **[S]**.)
6. With `sightOptions` bit 0x2: `units` holds a unit of the viewer's (`owner` the viewer) whose number no unit of the viewer's had in the view of the last frame that drew the fog: 3.1c starts its watching **[S]**.

So the masks kept and the masks of the frame's own scroll can show only in a frame whose camera moved with none of 2 to 6: in effect **the first tick of a shake that moves a camera resting on its target** (or such a tick of a later request that finds the camera on its target again, or step 5 of 4.E.4 alone moving it **[S]**). Such a frame draws the masks of the scroll before the shake, placed by the shaken scroll, so that the fog can lie a whole cell off the sight grid. A displaced camera is off its target at the next tick's step (4.E.4, step 3: the approach never brings it back by itself, since it leaves 1 pixel at `d` = 1 or -1), so the next tick takes the masks anew unless the shake or the clamp has itself put the camera back on its target. The end of a match plays no part.

Evidence. In `view-victory` frame 33 (tick 30; the shake comes from the death of the other side's commander, unit 251) the camera rests at `304 32` in frame 32 and is shaken to `301 23`, `sight` is unchanged, and the stored list's 100 fog items are exactly the masks of `304 32` placed by `301 23` (E-7); masks of `301 23` make 76 items the list does not hold and miss 80 of its. In `view-defeat` frame 33 and `commander-death` frame 185 the same kind of frame is the death of the viewer's own commander, `sight` is also unchanged, and the lists hold the masks of the new scroll (rule 5). Every other frame of the 24 stored lists of `reference-traces-v83` equals the masks of its own scroll. The frames of the 122 recordings of `reference-traces-v83` in which a shake moves a camera at rest and the two sets of masks make different items are those three and eight without a list: `endgame-army` frame 33, `console-units` 153, `mission-timer` 183, `edges-targeting-lead` 1236, `features-forest-fire` 6803, `ai-antinuke-intercept` 5929, `ai-antinuke-pair` 5929 (no unit of the viewer's dies in these seven: the masks of the scroll before) and `orders-tier2-vader` frame 135 (one does: the masks of the new scroll). Those eight runs were made again with that frame listed, each with scope digests equal to the stored ones in every frame, and each list holds the fog items these rules give. The change of the viewer (rule 2) is in `ui-view-place` frame 23 (tick 20, the console's `view 1`; the stored list has the same 64 fog items in frames 21 to 24, the viewer's `sight` of that frame being another player's) and in `console-economy` (tick 90 `control 1`, tick 110 `view 0`, tick 120 `control 0`; the stored `battle` count of frame 93 is 99, that of frame 92 100): a module that takes the masks anew for that change draws a count of 239 for each against the stored 99, one that does not draws 99. No stored list holds the other frames of `console-economy`, so the later switches are known only by their digests.

What 3.1c takes the masks for and the view does not show is in 7.U.B, 14.

The fog is drawn only on a frame that draws the world's objects, which is every frame of a run of the gate.

### 4.B.7 The sight test of the world's draws (`B-Sight`)

**The test.** A point of the world has 16.16 fixed-point coordinates `x`, `y` (the height) and `z`. Its whole parts are the signed 16-bit values `xw = x >> 16`, `yw = y >> 16`, `zw = z >> 16`. The point's cell of the sight grid is column `c = xw >> 5` and row `r = (zw - (yw >> 1)) >> 5`, in 32-bit signed arithmetic with arithmetic shifts (`zw - (yw >> 1)` is not wrapped to 16 bits). The point is **in sight** when:

1. `0 <= c < gridWidth` and `0 <= r < gridHeight` (an out-of-grid point is never in sight), and
2. the cell's `ViewSight`, `sight[r * gridWidth + c] & VIEW_SIGHT_STATE_MASK`, is `VIEW_SIGHT_IN_SIGHT` when `sightOptions` has bit 0x2 (line of sight on), or is not `VIEW_SIGHT_HIDDEN` when bit 0x2 is clear (**line of sight off**: a cell once revealed counts).

That is `kit:docs/view.md`, "Words", "In sight". With line of sight on a cell counts as in sight when `sight` says `VIEW_SIGHT_IN_SIGHT`; the cell is the only input (a state in which a cell is both seen and hidden has no value of `sight`, and no stored view has one, Unrecorded).

**[V]** With line of sight off, the particle items of `view-los-off-shots` (line of sight off from frame 6 to its last frame, 202) are
those of this test, and without the test they differ from frame 148. Its views hold only hidden cells and cells in sight, so that a
revealed cell that is not in sight counts is **[S]**.

Of `sightOptions` only bit 0x2 is read, here and by the fog (4.B.6). Bit 0x4 (true line of sight, set in nearly every stored view) and bit 0x1 (mapping) have **no effect of their own on the battle view**: they only decide how the simulation fills in what the view gives (`sight`, a feature's `drawn`, the rows of `units` and `projectiles`), which the module takes as given. No tile, sight test or item of the battle view differs with bit 0x4.

**The draws that test it**, for the battle view:

| Draw | Tested by | Point(s) and rule |
| --- | --- | --- |
| Features of definitions with `nodrawundergray`, and of the definitions `DragonsTeeth`, `DragonsTeeth_Core`, `Fortification` and `Fortification_Core` whatever their key says (names ignoring case; the dragon's teeth and fortification walls of `kit:docs/view.md`, "Features"), whose cell is not the viewer's | the view: `ViewFeature.drawn` | two points, each with `yw` the cell's height byte: (`16*cellX`, height, `16*cellZ`) and (`16*(cellX+fx)`, height, `16*(cellZ+fz)`), each coordinate cut to 16 bits; drawn when either is in sight. Other features are always drawn |
| Units, with their selection boxes, health bars and group digits | the view: membership of `ViewUnit` rows without `VIEW_RELATION_UNSEEN` | `kit:docs/view.md`, "Units": the viewer's own, or a unit not cloaked, not under water unless sonar has it, with one of four corners of its model's box in sight |
| Projectiles | the view: membership of `PlayerView.projectiles` | the projectile's position is in sight, and `active` is 0 (`kit:docs/view.md`, "Projectiles") |
| Explosions, debris, exploded pieces | none | `kit:docs/view.md`, "Explosions and debris": drawn anywhere on screen; only the fog hides them |
| Particles: teleport, thrust, wake, nano, smoke | the draw | each particle's own position, with `xw` its column coordinate, `zw` its row coordinate and `yw` its height (16-bit whole parts), by the rule above; a particle out of sight makes no item |
| Timed sub-particles (a feature's plume) | none | always drawn |
| The fog | no test | it follows from `sight` directly (4.B.6) |

Area A and the particle area cite this table as `B-Sight`. The module reads `sight` and `sightOptions` of the frame's view for every test. The viewer is `PlayerView.viewer`.

### 4.B.8 Model features

A model feature is a sprite-less feature whose definition has the key `object`. It has a spot for its whole life: its `ViewFeature` row, when `drawn` is 1, has `model` 1, `spot` with `VIEW_SPOT_PRESENT` set and the kind `VIEW_SPOT_NONE`, and `x y z rotX rotY rotZ` of the spot. It makes one `Model` item, in the stage of its pass (4.B.3), the same as a unit's model item (area A, model drawing) with these values:

- `type`: the feature's name in lower case; `model`: the 3DO file named by the key `object`, without directory or extension, in lower case;
- `x y`: where the model's origin is on screen, as for a unit at the position `x y z` of the row (the model drawing's rule), `wx wy wz` the row's `x y z`;
- the key is `f<spot>` (`DISPLAY_MODEL_KEY_FEATURE`) with `<spot>` the row's `spot & VIEW_SPOT_NUMBER_MASK` in decimal (a model feature keeps its number while it lives, and no two have the same number in a view);
- the feature is drawn as a finished, not cloaked structure with no owner; 4.C.8 gives its `colour`, `build`, `cloak` and `draw` letters, the pose angles, the `cache` letter and the pieces.

The shadow switch of 4.B.4 does not apply to a model feature. 18 of the 110 recordings of `reference-traces-v80` have rows of model features in their views, and none of its 14 lists has one on screen (they hold no key `f<n>`); lists of the `view-*` scenarios check the item (7.U.B). The spot number and the pass are given by the view and the definition.

### 4.B.9 The map's height grid

The module reads the cell heights from the map file: `maps/<map name>.tnt`, with the match's map name of 4.B.2 (the name the `Terrain` item carries, ignoring case; for a campaign mission, the mission's file that 4.B.2 chooses in its place). Its first 32-bit word is the version. For version 0x2000, the 32-bit word at byte 16 is the offset of the attribute table, 4 bytes for each cell of the map, row by row, `mapWidth * mapHeight` of them, in each: byte 0 the cell's height (`H`), bytes 1 and 2 the feature the map places there (`0xffff` none, a number below the file's feature count the index of its name list), byte 3 unused. For version 0x1020 the offset is at the same word and an entry is 8 bytes with the height in byte 0. The word at byte 28 is the number of feature names and the word at byte 32 the offset of the name list, each 132 bytes with the name at byte 4 (a name of at most 127 characters ended by 0). Only version 0x2000 is checked (every map of the suite).

The heights never change during a match. The map file's height of a cell is the `H` of 4.B.4.

### 4.B.10 The GAF animation clock

The simulation steps every sequence that loops **once for each tick**, not once for each frame (`kit:docs/display-log.md`, "Frames"): a frame of `steps` ticks shows them `steps` steps on. Which sequences the battle view shows, and who steps them:

| Sequence | Stepped by | Frame the frame shows |
| --- | --- | --- |
| a spot's picture and shadow (a burn, a death, a reclaim) | the simulation | `ViewFeature.frame`, `shadowFrame` (4.B.4). Nothing for the module to step |
| the picture and shadow of a feature type with `animating` 1 | the simulation, not in the view | the module's clock below |
| an explosion's picture and shadow (a sprite of the sprite catalogue) | the simulation | the view's debris rows' `frame`, `shadowFrame` (area A's explosion chapter) |
| a model's animated texture (a texture entry of more than one frame, `kit:docs/view.md`, "Explosions and debris") | the simulation, once for each tick | it is not in any display item (a `Model` item names no texture frame): the host's rasteriser shows it |
| the terrain | nothing | the `Terrain` item holds no frame: the map's tiles do not animate |
| standing trees and rocks (`animating` 0) | nothing | frame 0 of the entry |

**The clock of a feature type.** A feature type with `animating` 1 and a `seqname` that names an entry shows that entry's frames in order, and one with a `seqnameshad` that names an entry shows that entry's frames the same way for its shadow; the two run apart, each on its own entry's durations. Frame `i` of an entry with duration `d_i` stays for `L_i = max(d_i, 1)` ticks. Before any tick of the match has run (N = 0 below) the entry shows frame 0. When the last frame's time is up, an entry whose kind byte is 1 starts again at frame 0, and an entry whose kind byte is 0 shows no picture from then on (its item is left out).

At a frame, `N` is the number of ticks run since the match loaded: the sum of `steps` of the frames from the one with `matchEvent` `PRESENTATION_MATCH_LOADED` on, that frame included; the frame shown is the one `N` ticks on from the first. For a new match `N` is `PlayerView.tick`. For a match loaded from a saved game (`PresentationLoad.fromSave` 1) the sequences start at the load, and `N` is `tick` minus the tick counter at the load, which is `tick - steps` of the frame that loads the match (900 for `load-midgame`, whose first view is at tick 901 with `steps` 1). In closed form, with `C_i = L_0 + ... + L_(i-1)` and `P = C_count` the period: a looping entry shows frame `i` with `C_i <= (N mod P) < C_(i+1)`; a once entry shows frame `i` with `C_i <= N < C_(i+1)` and nothing at `N >= P`. An entry of one frame that loops shows frame 0 always. The first frame with a view sees `N` equal to its `steps`.

A spot's sequence runs on the same durations and it is what the view's `frame` shows: a spot made in tick `k` has `index` 0 at the ends of ticks `k` and `k+1` and `index` 1 at the end of tick `k+2` for an entry of duration 3 (E-4).

The module keeps no sequence position of its own: its clock is the count `N` above.

Every animating feature type that a stored view shows (the views of the 110 recordings of `reference-traces-v80`, every 100th frame) is a vent of one frame (`GreenVent06`, `MetalVent01`, `Geothermal`, ...: entry kind 1, one frame, duration 5 or 10), so it shows frame 0 always and no stored frame depends on the clock; the stock acid plants are 20-frame entries of duration 3 or 4 and no map of those recordings has one. `view-acid-plants` shows them, and its list agrees with the clock.

#### 4.B.P Pointers of chapter 4.B

What this chapter needs from other areas:

- **A (frame order, units)**: the stages of 4.B.1 placed as given; the order of the ground units inside a sort row; the `Terrain` item, whose `sx sy` is the camera's `scrollX scrollY` of 4.B.1.
- **E (camera)**: `scrollX` and `scrollY` of the frame as they are drawn (with the shake): the fog's tiles are placed by them, whatever moved the camera. Which scroll the fog's masks are of depends on what moved it (4.B.6, "When the masks are taken"), so this chapter also needs to know of every camera operation of 4.E.6 and 4.E.7 and, for each tick's step of 4.E.4, whether there was a follow position or `scroll` differed from the target.
- **C (units)**: the unit type table's order (the `corpse` step of 4.B.2, step 3), and its restriction to the mission's unit list in game type 1 (B-Q10: `ViewUnit.unitDefIndex` indexes that table).
- **The console and chat area (#1288)**: the toggles `+fshadow` (`B-Opt-1`) and `+dither` (`B-Opt-2`), and their value when a frame is drawn; the line `+switchalt` is the interface spec's (its 4.7, "The swapped digits option"), which this chapter does not read. The console line is also a request to the core (`InterfaceCalls.Console`), specified there.
- **The in-game options menu (#1288)**: its shadows switch, the Undo Changes and Restore Defaults of the page with that switch, and its Cancel, which set `B-Opt-1` (4.C.9); that page's Undo Changes and the Cancel, which put `B-Opt-2` back (4.B.6).
- **Particles, projectiles, explosions**: the sight test `B-Sight` (4.B.7), the table of which draws test it, and the fog drawn over them.
- **D (the vents' plumes)** needs nothing of this chapter's table or items. The match load's events (tick 0, with the first frame after the load) hold one `SIM_EVENT_TIMED_SUB_PARTICLES` for each feature of the map whose definition has `geothermal` 1 (the vents and `Geothermal`); its position has the whole parts `16 * cellX + 8 * footprintx` for `x` and `16 * cellZ + 8 * footprintz` for `z` (the row's cell and the definition's footprint), so D reads the plume's place from the event and not from `features` (the count and the cells equal the `geothermal` rows of the first view in `duel-great-divide`: 1, `six-yerrot-mountains`: 7 and `eight-greenhaven`: 18). The vent itself is an animating sprite feature of this chapter (4.B.4, 4.B.10).

What this chapter provides: the stages `B.F1`, `B.F2(r)`, `B.Fog`; the sight test `B-Sight`; the fog's tiles; the feature table and its definitions; the GAF clock of 4.B.10.

### 4.C Chapter C: the units and their models

### 4.C.1 What this chapter covers

How the units of `PlayerView.units` become `model` and `cargo` items (`DisplayCalls.Model`, `DisplayCalls.Cargo`): which units
are drawn, in what order, with what values in each field of `DisplayModelItem` (`kit:interfaces/presentation.h`;
`kit:docs/display-log.md`, "The fields of a model"), and what the module reads of the game's data files to fill them. Also the
same item for a feature drawn as a model (a wreck), where it differs. `projectile`, `debris` and `shard` are area D's;
selection boxes and health bars are area A's; the features' stages are area B's (`4.B.3`, `4.B.8`).

A unit makes exactly one `model` item (and one `cargo` item for each unit it carries). That item stands for everything the
unit draws: the model, its shadow, the see-through blend of a cloaked unit, the build-up effect of a unit under
construction and the nano-lathe's effect. No other item (no sprite, no shadow, no line) is made for them. The items are on
the target `screen` while the clip is the battle view `128 32 640 448` (`128 32 W H-32` at another size, 4.A.10; area A sets it); that clip is each item's area.

Words defined here:

- **whole(v):** the high 16 bits of a 32-bit 16.16 value as a signed number, `v >> 16` (arithmetic shift). It is the pixel
  part of a position.
- **trunc(a / b):** integer division that truncates toward zero.
- **The scroll:** the camera's `scrollX scrollY`, in pixels of the map, at the frame's draw: the `sx sy` of the frame's
  `terrain` item (the camera is another area's).
- **Pose angles:** three signed 16-bit values the module keeps for each unit, the turn its model was last posed at: bank,
  heading, pitch (4.C.5). The item's `ax ay az` are these, not the unit's heading.
- **Kept picture:** the picture the game keeps of a unit's model from frame to frame (`kit:docs/display-log.md`, `cache`).
  The host never sees it; only the item's `cache` letter says whether it was there. Its state is the module's (4.C.6),
  and so is the memory the kept pictures share, in which one picture takes another's place (4.C.6a).
- **Shadow picture:** the picture of a structure's shadow, which the host draws under it (`specs/host-display.md`,
  "Drawing a `model` item", step 1) and which the game keeps in the same memory. No item shows it; the module needs only
  its size (4.C.6a).
- **Cached** and **shaded:** two states of each piece of a model, bits 2 and 4 of the piece's `flags`: the
  `VIEW_PIECE_CACHED` and `VIEW_PIECE_SHADED` bits of `ViewPiece.cacheFlags`.

### 4.C.2 The units drawn, and their order

Inputs: `PlayerView.units` (the view's order: the unit pool's, lowest id first), the scroll, `PlayerView.mapHeight`, and
the footprint and model height of each unit's definition (4.C.3). The view holds no unit the viewer may not see but the
controller's, which it marks `VIEW_RELATION_UNSEEN` (`kit:docs/view.md`, "Units"), and the visible list leaves those out
(4.A.2.1).

The units tested here are the **candidates**: the units of the visible list of 4.A.2.1, the box test made with the bounds of
each unit's model. The bounds are made as follows, from the footprint `fx fz` (cells) and the model height `H` (16.16) of the
unit's definition (4.C.3). The model's low and high corners, in 16.16, are

    lo = (-fx * 0x80000, 0, -fz * 0x80000)   hi = (fx * 0x80000, H, fz * 0x80000)   (x, y, z)

and what 4.A.2.1 calls `mx0 mx1 mz0 mz1 my0 my1 my1H` is the high 16 bits of each as a signed number (`s16(v >> 16)`):

    mx0 = -8*fx   mx1 = 8*fx   mz0 = -8*fz   mz1 = 8*fz   my0 = 0   my1 = my1H = s16(H >> 16)

(`my1H` is already that number: it is not shifted again. The footprints are small, so the products fit 32 bits.) The unit's
pose, its pieces and its script play no part in the bounds. A unit with `unitDefIndex` 0 has none and is not a candidate.

**The rows.** A candidate's row is `R = trunc((uz - scrollY) / 16) + 16`; a candidate with `R < 0` or `R >= 58` is drawn in
no pass. There are 58 rows (the view's 416 pixels over 16, plus 32) of 44 slots (the view's 512 pixels over 16, plus 12) at 640 by 480; at another size they are `HR` rows of `WS` slots (4.A.10; the highest row any unit of the five recordings reaches is 41).
The candidates go into their rows in the order of `PlayerView.units`, and what the passes below walk as a row are that row's
**entries** (4.A.2.1): the row's candidates in order, but for a row of more than 44, whose entries run on into the next
row's slots, so that a unit can be drawn twice or lose its place (checked there).

**The first pass** draws the entries with `ViewUnit.ground` 1, row by row from the top, in the stage area A places
after the tile pass's features (area B's `B.F2(r)` follow the ground units of each row, `4.B.1`). It takes only some rows:
let `vy = trunc(scrollY / 16)` and `y0 = vy - 16`; when `y0 < 0`, `skip = -y0`, `h = 58 - skip`, `y0 = 0`, otherwise
`skip = 0`, `h = 58` (`HR` for 58 at another size, 4.A.10); and when `h + y0 > mapHeight - 1`, `h = mapHeight - y0 - 1`. Rows `skip` to `skip + h - 1` are drawn,
so a ground unit in the bottom rows of the map is not drawn (C-Q3). **The second pass** (area A places it after the
projectiles and the explosions) draws the entries with `ground` 0, row 0 to 57 (`HR - 1` at another size, 4.A.10), whatever the map's size.

**Which candidates are drawn:** a candidate is skipped when `ViewUnit.carrier` is not 0 (a carried unit is drawn with its
carrier, 4.C.7) and when its type has no script, that is `scripts/<unitname>.cob` (the definition's `UnitName`, lower case) does not exist in the
files service (C-Q6). The test is the file's existence, not `ViewUnit.pieceCount`: a script that names no piece still draws
its unit, whose pieces then all have no row (4.C.3a). Every definition of the stock data has a script (7.U.A, A-U2), so every unit of the
stored recordings has one and the two readings agree on stored data. Every other candidate asks for its `model` item, then its `cargo` items. When it is selected, area A first draws
its selection box (an item before the unit's `model` item). The frame always draws objects.

### 4.C.3 The fields of a model item

For a unit `u` of `PlayerView.units` the module calls `Model` with:

| Field | Value |
|---|---|
| `type` | the unit definition's `UnitName` key, lower case |
| `model` | the 3DO file's name without directory or extension, lower case: the unit's `ObjectName` key, or `UnitName` when the key is absent |
| `x`, `y` | `x = whole(u.x - (scrollX << 16)) + 128`, `y = whole(u.z - (scrollY << 16)) - (whole(u.y) >> 1) + 32`; the subtractions are 32-bit wrapping subtractions of 16.16 values |
| `wx wy wz` | `u.x`, `u.y`, `u.z` |
| `ax ay az` | the unit's pose angles (4.C.5): bank, heading, pitch |
| `colour` | `PlayerView.players[u.owner].color` |
| `build` | the 32-bit pattern of the single `u.buildLeft`, as one unsigned number written as 8 lower-case hexadecimal digits, the most significant first (sign bit, exponent, fraction): `00000000` for 0.0, `3f800000` for 1.0, `3f63454c` for 0.88777614 (`combat-deaths` frame 100, unit 2). It is not the bytes in memory order (those would read `4c45633f`) |
| `cloak` | 1 when bit 0x4 of `u.activateFlags` is set or the debug overlay's mode (4.C.9) is not 0, else 0 |
| `light` | the singles `-0.8f`, `1.0f`, `0.25f` (bits `bf4ccccd`, `3f800000`, `3e800000`) until a console line changes them (4.C.9) |
| `keyKind`, `keyNumber` | `DISPLAY_MODEL_KEY_UNIT`, `u.id` |
| `cache` | 4.C.6: `DISPLAY_MODEL_CACHE_FRESH` (`n`), `_KEPT` (`k`) or `_NONE` (`-`) |
| `draw` | 4.C.4 |
| `pieceCount`, `pieces` | 4.C.5's pose list, 4.C.3a |

**From `unitDefIndex` to the definition.** `ViewUnit.unitDefIndex` indexes the unit definitions sorted by name, 0 being
none. The module builds the table when a match loads, from the files service (`kit:docs/files-gate.md`):

1. List `units/*.fbi` (each name once, archives and disk). Read each as a TDF (keys are found without regard to case, the
   first of equal names wins) and take its `UNITINFO` section.
2. A file is a **definition** when: it has the section; its `Version` key read as an `atof` double `v` gives
   `major = floor(v)` and `minor = floor((v - major) * 10)` with `major < 3`, or `major == 3` and `minor <= 1` (a missing
   key reads 0); its `Copyright` key (default `Run to the Village!  Warn your brother!`), with the four bytes at offset 10
   replaced by `0000`, equals `Copyright 0000 Humongous Entertainment. All rights reserved.`; and the file is read from
   an archive, not from the disk.
3. Sort the definitions by their `UnitName` key, the capital letters folded to lower case for the compare (byte by byte). The definition at position `i`,
   counting from 1, is `unitDefIndex = i` (the stored lines confirm 34 `armcom`, 68 `armlab`, 95 `armpw`, 112 `armsolar`,
   144 `corak`, 167 `corcom`).
4. In game type 1 (`PlayerView.gameType`) only the types the mission allows are definitions (4.B.2, step 3, which gives the list and when every type is allowed): the others are left out before the positions of step 3 are counted.

**The keys the draw reads** of the unit's FBI: `ObjectName`, and `ZBuffer`, `NoShadow`, `Digger`, `CanHover`, `Floater`,
each the key's text as a decimal integer (`atoi`; the files service's TDF reading, its `integer`) and then that
integer's lowest bit, absent being 0; and for the box, `FootprintX`, `FootprintZ` and `MovementClass`. The footprint is
that of the class `MovementClass` names, when one of that name (without regard to case; the first of equal names) is in
the sections `CLASS0` to `CLASS31` of `gamedata/moveinfo.tdf` (the class's `Name`, `FootPrintX`, `FootPrintZ`), else the
FBI's own two keys; absent is 0.

**The model height `H`** (16.16): the file `objects3d/<ObjectName>.3do`, read with the files service's 3DO reading. `H` is
the greatest, over every vertex of every piece of the tree, of `vertex.y` plus the `offset.y` of the vertex's piece and
of each ancestor of that piece, and 0 when none is greater (32-bit integers as the file holds them).

### 4.C.3a The pieces of an item

The item holds one piece for each piece of the unit's 3DO model, in the **pose list** order:

1. Take the model's pieces in the order of a walk of the 3DO tree that visits a piece, then its children (each child's
   later siblings after the child's own subtree), then the piece's later siblings. (The 3DO reading's list of the first
   piece and its siblings, each followed by its `children` read the same way.)
2. Take the `pieces` names of the unit's COB script (`scripts/<unitname>.cob`), in order. For each name, number `i` from
   0: find, from position `i` to the end of the list, the first piece whose 3DO `name` equals the name without regard to
   case; if it is at position `j`, the pieces at `i` and `j` change places. A name no piece from `i` on carries leaves the
   list as it is. (By position, not a sort: C-Q8.)

`PlayerView.pieces[u.firstPiece + q]`, for `q < u.pieceCount`, is the pose of the pose list's piece `q`; `pieceCount` is the
COB's piece count (0 when the view has none), so the pieces the script does not name, which are last, have no row. The
item's piece `q` is `name,flags,tx,ty,tz,mx,my,mz`:

| Part | Value |
|---|---|
| `name` | the piece's 3DO `name` as the file spells it |
| `flags` | bit 1 shown, bit 2 cached, bit 4 shaded |
| `tx ty tz` | `tx = rotX`, `ty = rotY`, `tz = rotZ` of the `ViewPiece` (the turn about each axis, signed 16-bit, written as signed decimals) |
| `mx my mz` | `mx = x`, `my = y`, `mz = z` of the `ViewPiece` (the move, 16.16, signed decimals) |

A piece with no row has `tx ty tz mx my mz` 0, bits 2 and 4 set, and bit 1 set when its `vertices` count is 3 or more; a
piece with a row has bit 1 = `ViewPiece.shown` and bits 2 and 4 = `ViewPiece.cacheFlags` (`VIEW_PIECE_CACHED`,
`VIEW_PIECE_SHADED`). `DisplayModelItem.pieces` is in the order above (the interface's comment "the last first" is how the host
writes the line: the list shows the first piece first, as here).

### 4.C.4 The draw letters

`draw` is the set of `DisplayModelDraw` bits `1 2 4 8 16 32 64 128 256 512`, which the host writes as the letters
`s m t z u n h v r p` in that order (`-` for none):

| Letter | Set when |
|---|---|
| `s` | `u.immobile` is 1 (a structure) |
| `m` | a structure: bit 0x1 of `u.activateFlags` is set; any other unit: `u.moved` is 1 |
| `t` | bit 0x200 of `u.flags` is set (sonar has the unit), or `u.owner == PlayerView.viewer`, the `viewer` field of the `PlayerView` the frame is given |
| `z` | the definition's `ZBuffer` is 1 |
| `u` | always (a unit's definition index is never 0) |
| `n` | a `model` item: 3.1c draws it with no shadow, that is, one of (a) the definition's `NoShadow` is 1; (b) the option **shadows** is off (4.C.9); (c) the option **unit shadows** is off and the item takes its shadow by that option: it has neither `s` nor `h`, or it has `h` and its picture has no depth plane (an item with `h` whose picture has one draws its shadow without that option). A `cargo` item: (a) alone |
| `h` | the definition's `Digger` is 1 |
| `v` | the definition's `CanHover` is 1 or its `Floater` is 1 |
| `r` | all of: the item is a `model` item (a `cargo` item never has `r`); its `cache` is `k` (so no item with `cache` `n` or `-` has it); its unit or feature is one that has a shadow picture (4.C.6a, "Which units and features have a shadow picture": the option shadows is on, `s`, neither `n` nor `h` in `draw`, and `u` or `whole(wy) >= PlayerView.seaLevel`); and it holds no shadow picture at this item, so that one is made from this item's pose (4.C.6a, "When pictures are made", step 2), which it keeps for its later items |
| `p` | all of: the item has `r`; and placing the item's new shadow picture takes the room of the kept picture of its own unit or feature, which 3.1c then makes again from this item's pose (4.C.6a, "Placing it, and losing it") |

For a unit neither the viewer's nor the controller's, `ViewUnit.flags` holds only bits 0 and 1 (the unit's mode: 1 on the
ground, 2 in the air), 0x200 and 0x10000000 (`kit:docs/view.md`, "Units"); `t` reads 0x200.

**The depth plane** of (c) above. A picture has one when it was made with `z` in `draw` or with `build` other than
`00000000`: at this item when its `cache` is `n`, and otherwise at the last earlier `model` item of the key whose
`cache` is `n` or that has `p`. An item with `p` reads the picture it had before it made it again: the key's later items
read the new one, made at this item. A `cargo` item makes no picture of its own: a cargo unit's kept picture is the full one its
carrier's `model` item gives it (4.C.6, "A carrier's full picture"), and whether that picture has a depth plane is Unrecorded. A structure with no `h` never has (c). (c) is **[S]** (`kit:docs/display-log.md`, "Kinds",
`model`): no stored list has the option **unit shadows** off with the option **shadows** on. (b) is checked in
`view-shadow-again` frames 36 to 41 (the three `model` items), `view-shadows-off` frames 36 to 58 and `view-picture-again`
frames 36 to 41 (every `model` item): each has `n`, and in no other frame of those lists does an item have it for
(b). The commander, a unit that is not a structure, has no `n` in the frames before 36, which shows the option
**unit shadows** on at the start of a run.

`r` and `p` depend on what the module keeps: they are decided item by item, in the order of the frame's `model`
items, from the picture memory as the earlier items have left it (4.C.6a). A unit or feature holds no shadow picture at a `k`
item when a later picture or shadow picture has taken its stretch, or when its kept picture was made while the option shadows
was off and no item since has made it a shadow picture.

### 4.C.5 The pose angles

The module keeps three signed 16-bit values for each unit, the **pose angles** `P` (bank, heading, pitch), 0 0 0 in its clear
memory (State). Two things set them.

**The poses.** At the start of a frame, before any item of it, for each entry `pose` of `PresentationFrameInput.poses`, in
the order the frame gives them (tick, then unit): `P` of the unit whose number is `pose.unit` becomes
`(pose.bank, pose.heading, pose.pitch)`, and when `pose.dropped` is not 0 that unit's draw count becomes 0 (4.C.6). The
unit's number is its `ViewUnit.id`: `pose.unit` is that number (the unit's place in the pool, which `ViewUnit.id` also
holds), never the position of a row in `PlayerView.units`. Of the 146,606 poses of the 110 recordings of `reference-traces-v80`, 93,391 name the `id`
of a row of the frame's view; the other 53,215 name units that have no row (the viewer cannot see them). An entry names its
unit whether or not the frame's view has a row for it, and what it sets stays until the unit is drawn. The frame's
`SIM_EVENT_REMOVE_UNIT_SPEECH` events are applied among the entries in tick order, a tick's events before its entries (State). A frame with `steps` 0 has no entries. A unit that no entry names keeps its `P` until it
is drawn.

**The draw.** In each frame that draws the unit, before its item: when any of

    |s16(P.bank - u.bank)| >= 8     |s16(P.heading - u.heading)| >= 8     |s16(P.pitch - u.pitch)| >= 8

holds, with `s16` the low 16 bits as a signed number, `P` becomes `(u.bank, u.heading, u.pitch)` and the unit is **turned**
in this frame (4.C.6 step 2 reads it). The item's `ax ay az` are `P` after that. So a unit whose heading moves by less than
8 from the turn it was last posed at keeps drawing that heading (C-Q1; Examples, E3, E5). Nothing else steps `P` in a frame
that does not draw the unit.

### 4.C.6 The kept picture and the `cache` letter

The module keeps for each unit (State) a **draw count** (the number of `model` items asked for the unit since the count was last
0: it is 0 in a clear memory and again whenever a pose of the unit has `dropped`; only whether it is 0 is ever read), whether a
**kept picture** exists and whether it is **full** (made while the definition's `ZBuffer` is 1 or `u.buildLeft` is not 0) or
**plain** (otherwise), and the unit as of the last frame that drew it: every piece's turn, move, shown, cached and shaded, and
`u.buildLeft`. A frame that draws the unit as a `model` or as a `cargo` does this, in order, before it asks for the item:

1. **Changes since the last draw.** The kept picture is lost when
   - any piece's bit 2 or bit 4 differs from the last drawn pose, or
   - the last drawn `u.buildLeft` is not 0 and `u.buildLeft` is now 0 (the build finished since the unit was last drawn;
     the test is of the view's single against 0.0 in each frame, not of each tick, and it holds for every unit, structure or
     not, drawn as `model` or as `cargo`).

   (A unit never drawn has no last pose: nothing happens. The draw count is not read or changed here: poses with `dropped`
   have already cleared it (4.C.5), and a lost picture leaves it as it is.)
2. **The turn.** When the unit was turned (4.C.5) and the model's root piece has bit 2 set, the draw count becomes 0. The
   root piece is the first piece of the 3DO file, the one that is no piece's child: the piece the walk of 4.C.3a step 1
   visits first, before step 2 moves any piece. It is the entry of the pose list that carries that piece's name, not the
   entry at position 0: for `armcom` it is `ground`, the entry 14, and it is the entry 0 for only some types.
3. **The letter.** The item's `cache` is `n` when any of these holds; else `k` when a kept picture exists; else `-`:
   - the draw count is 0;
   - the unit is a structure and has no kept picture;
   - the definition's `ZBuffer` is 1 and the unit has no kept picture;
   - the unit is a structure, `u.buildLeft` is not 0, bit 0x2000 of `u.flags` is set, and the kept picture is plain
     (`u.flags` holds bit 0x2000 for the viewer's and the controller's units only: G4).

After a `model` item (not after a `cargo` item): when the letter was `n`, the unit's picture is made, full when `ZBuffer` is 1 or
`u.buildLeft` is not 0, else plain, and the unit has it as its kept picture (it takes its place in the picture memory,
4.C.6a); and the draw count rises by 1 after every `model` item, whatever its letter (a rise on `n`
only would give the same letters, since only whether the count is 0 is read). A `cargo` item itself steps neither the draw
count nor the kept picture of its unit.

**A carrier's full picture.** When the carrier of a `model` item has a full kept picture after the paragraph above (the one an
`n` of this frame made, or the one it had, with the letter `k`), a full picture is made of every unit that got a `cargo` item
behind that `model` item in this frame (4.C.7), in the order of those items, whatever that unit's own `ZBuffer` and
`buildLeft` and whether or not it has a kept picture; the unit has it as its kept picture. This happens in every frame that
draws the carrier so. The unit's draw count does not change, and its `cargo` item of this frame keeps the letter it was
given: the picture counts from the unit's next draw, where step 1 and step 3 read it like any other. A carrier with a plain
picture or with none gives its cargo no picture, and a cargo with no item (bit 0x20000) gets none. **[S]** for a letter that
comes from a picture so given (7.U.C, U15); the room these pictures take in the memory shows in stored letters (4.C.6a). So a
unit that has only ever been carried has draw count 0, and its letter is `n` in every frame (C-Q2).

What else takes kept pictures away: another picture or a shadow picture taking its place in the picture memory (4.C.6a); the
console lines and options switches of 4.C.9 (all units' at once); the unit's death (its memory is clear again, State); a
script's `cache`, `dont-cache`, `shade` or `dont-shade` of a piece whose bit it leaves as it was (C-Q9: unrecorded).

### 4.C.6a The picture memory

The kept pictures of all units, and of all features drawn as models (4.C.8), and the **shadow pictures** of the structures
among them (below) lie in one memory of M bytes. The memory is made again while each match loads, from the size `W` by `H` pixels
the match is then shown at (the display size set for matches, already in force when the memory is made, not the 640 by 480
of the loading screen): `trunc(W * H * 2 * 1.3)` bytes, times a factor that grows with the machine's physical memory and is
5 with 80 MB or more, as in every reference run, rounded up to a multiple of 4096. At 640 by 480, the size of every
recording and of this spec, `trunc(640 * 480 * 2 * 1.3)` = 798,720 and **M = 3,993,600**; logged runs of 3.1c set to 800 by
600 and to 1024 by 768 made 6,242,304 and 10,223,616 bytes. The five recordings at 1024 by 768 and 1600 by 1200 (4.A.10) are the only ones larger: **[S]** for the items of a match
shown larger. No item of those five depends on M: the cache letters of every model item there are `n` and `k` only, with at most 5 units in a recording, and no picture is evicted. Only where each picture lies matters to the items.

**What is kept.** The memory is a row of **stretches** that cover its M bytes, each with a length and holding either one
picture (a kept picture or a shadow picture) or none, and a **position** `c` at which a stretch starts. At a match start it
is one stretch of M bytes holding none, and `c` is 0. A unit or feature has a kept picture, and a shadow picture, exactly
while a stretch holds it.

**The size of a kept picture** is `w * h + 32` bytes for a plain picture and `2 * w * h + 32` for a full one. `w` and `h`
come from the item the picture is made for (the unit's or feature's `model` item, or the unit's `cargo` item for a picture a
carrier gives):

- Take every piece whose item `flags` have bit 1 (shown), whether cached or not, and every vertex of that piece of the 3DO
  file (all of the piece's vertices, whether a face uses them or not). Each starts as `p = (-x, y, -z)` of the file's three
  numbers (A-Q1).
- Then, for the piece itself, then its parent in the 3DO tree, and so on up to the first piece of the file:
  `p = Turn3(p, (bank, heading, pitch)) + d` (5.A; the three sums of `+ d` wrap in 32 bits). From that piece's entry in the
  item, `bank = tz`, `heading = ty`, `pitch = tx`; for the first piece of the file `bank = tz + ax`, `heading = ty + ay`,
  `pitch = tx + az`, with the item's `ax ay az`, each sum in 16 bits. `d = (mx - ox, my + oy, mz - oz)`, where `(ox, oy, oz)`
  is the piece's `offset` as the file holds it. A piece above a shown piece turns and moves its vertices whether or not it is
  shown itself.
- The vertex's point is `(whole(p.x), whole(-p.z) - (whole(p.y) >> 1))`, with `-p.z` taken in 32 bits before `whole`, and
  both shifts arithmetic.
- `w` is the greatest of 0 and every point's first number, less the least of 0 and every point's first number, plus 4; `h`
  the same of the second numbers.

**Making a picture** of `N` bytes (its size):

1. When the unit already has a kept picture and the stretch that holds it is at least `N` bytes long, the new picture lies in
   that stretch, which keeps its length. Nothing else changes.
2. Otherwise the stretch that held the unit's kept picture, if it had one, holds none from now on. When `c + N > M`, every
   picture, kept or shadow, in the stretches from `c` to the end of the memory is lost, and `s` = 0; otherwise `s` = `c`.
3. The stretches from `s` on are taken in order until their lengths add up to `T >= N`, and every picture in them, kept or
   shadow, is lost.
   When `T - N > 8` they become a stretch of `N` bytes that holds the new picture and a stretch of `T - N` bytes that holds
   none, and `c` = `s + N`. Otherwise they become one stretch of `T` bytes that holds the new picture, and `c` = `s + T`, or 0
   when `s + T` = M.

A unit whose picture is lost has no kept picture (4.C.6). A kept picture that goes in any other way (4.C.6 step 1, a script
(C-Q9), the unit's death, a feature's memory being dropped) leaves its stretch where it is, as long as it was, holding none:
the unit's next picture is placed by steps 2 and 3. A draw count of 0 alone leaves the kept picture where it is, so the picture
the next `n` makes can lie in the same stretch (step 1). The console lines and switches of 4.C.9 leave one stretch of M bytes
holding none, and `c` = 0.

**When pictures are made.** In the order of the frame's `model` items, units' and features' alike (the two passes and the
stages of 4.C.2). For each `model` item, after the letters of it and of its `cargo` items are decided (4.C.6 steps 1 to 3 for
each of those units):

1. when the item's letter is `n`, the picture of its unit or feature is made (a feature's is full, 4.C.8);
2. then, when that unit or feature is one that has a shadow picture (below), has a kept picture at this item and has no
   shadow picture, its shadow picture is made, and when the item's letter is `k` the item has `r` in its `draw` (4.C.4);
3. then, when that unit has a full kept picture, a full picture of each of its cargo is made, in the order of the `cargo`
   items, each with the size its `cargo` item gives.

A unit drawn twice in a frame (C-Q4) goes through this at each of its items. A picture can so be lost between two items of one
frame, also the carrier's own to one of its cargo's.

**Which units and features have a shadow picture.** While the option **shadows** (4.C.9) is off no shadow picture is made, and every `model` item has `n` in its `draw` (4.C.4)
(checked by frames 36 to 41 of `view-shadow-again` and of `view-picture-again`, frames 36 to 58 of `view-shadows-off` and the
`r` of frame 42 of the first two, below); it is on in every other stored frame.
With it on, the units and features that have one are those whose `model` item has `s` in its `draw`, neither `n` nor `h`,
and `u` or `whole(wy) >= PlayerView.seaLevel` (4.C.4, 4.C.8). That is a unit that is a structure (`ViewUnit.immobile` 1)
whose definition has `NoShadow` and `Digger` 0, wherever it stands, and a feature drawn as a model whose `whole(y)` is at
least `PlayerView.seaLevel`. No other unit or feature has one: the other shadows the host draws take no room in the
memory.

**Its size** is `32 + L` bytes. Its pixels are the **shadow picture** of `specs/host-display.md` ("Drawing a `model` item",
step 1), `w_s` by `h_s` of its shadow measure, each of them the key or not: made from the pieces and the pose of the item it
is made at, and cut by the unit's kept picture as it is at that item, which has the pixels of the item that made it
(`specs/host-display.md`, "The picture of a model"). `L` is the number of bytes those pixels take compressed row by row, the
sum over the `h_s` rows of:

- 2 bytes for every row;
- and, for a row with at least one pixel that is not the key, for each longest run of pixels of one kind (key, or not key) in
  it, from the row's first pixel to its last (the key pixels before the first and after the last other pixel are runs too,
  and no run goes on into the next row): for a run of `m` pixels that are not the key, `2 * ((m + 63) / 64)` bytes; for a run
  of `m` key pixels, `2 * (m / 128)` bytes, and 1 more when `m % 128` is not 0 (integer divisions).

So a row of key pixels only takes 2 bytes, and a row of 200 key pixels, 3 others and 70 key pixels takes
2 + (2 * 1 + 1) + 2 + 1 = 8. Only `L` matters to the items: no item shows a shadow picture.

**Placing it, and losing it.** A shadow picture is placed by steps 2 and 3 of "Making a picture" with `N` its size, in
stretches of its own: step 1 does not apply, and the unit's kept picture stays where it is unless step 2 or 3 takes it. It
loses the pictures it is laid over, kept and shadow alike, as a kept picture does. **When it takes the kept picture of its
own unit or feature,** that picture is made again at once, from the same item (by the steps above; the unit has none, so
steps 2 and 3), before the cargo's pictures. The shadow picture stays (unless that new picture takes its stretch in turn),
and the item's letter and the draw count are as without this, and so is its `draw` but for the `p` it has after its `r`
(4.C.4). The shadow picture of that item is cut by the kept picture as it was before the item made it again, which is the
picture the item reads; the unit's or feature's later items read the new one, made from this item's pose. At an item that
reads `n` the making again shows in no letter.

A unit or feature has its shadow picture until one of these:

- a `model` item of its own reads `n`: the picture that item makes has no shadow picture yet, wherever it lies, and step 2
  of "When pictures are made" makes one anew. (A structure or feature whose kept picture has been lost or dropped reads `n`
  at its next `model` item, 4.C.6. 3.1c never carries a structure, a unit whose `ViewUnit.immobile` is 1, so no
  carrier gives one a picture.) A `cargo`
  item does not end a shadow picture, and the making again of the paragraph above is not such a case;
- a later picture or shadow picture takes its stretch;
- the unit dies, the feature's memory is dropped, or the memory is emptied (4.C.9).

At an `n` item, a death or a dropped feature memory its stretch stays where it is, as long as it was, holding none. A shadow
picture made again because it was lost, or made for the first time at a `k` item because the kept picture was made while the
option shadows was off, is made from the pose of the item that makes it and cut by the kept picture the unit or feature has
then; where that item reads `k`, it has `r` (4.C.4).

**Evidence.** 4.C.6 with this memory, replayed with the kept pictures' sizes taken from the items and the shadow pictures'
pixels made from the items and the game's files, gives every `cache` letter of every `model` and `cargo` item of the 24
stored lists of `reference-traces-v83`. Only `view-fleet` reaches the end of the memory: the replay makes 16,149 kept
pictures there, 13,894 of them in the unit's own stretch (step 1), and 8 shadow pictures (five of the `armgate` that is unit
20, 511 bytes each, in frames 5, 103, 124, 145 and 174, and three of the model feature of spot 0, 437 bytes each, in frames
128, 150 and 181; 3,866 bytes in all). The position goes back to the start at step 2 in frames 99, 123, 142 and 168, and 91
kept pictures and 6 shadow pictures are lost to later ones. 57 unit items and 2 feature items of its frames 103 to 287 read
`n` only because of that: a memory eight times as large gives those 59 as `k` and every other letter the same.

**The letters `n`, `r` and `p`** (`view-shadow-again`, `view-shadows-off` and `view-picture-again`, `reference-traces-v89`).
In `view-shadow-again` an `armrad`, unit 2, and an `armsolar`, unit 3, stand beside the viewer's commander. The game's menus
hold frames 25 to 51 at tick 21. The options menu's shadows switch, turned off in frame 36, empties the memory: every
`model` item of that frame reads `n`, no shadow picture is made for the two structures, and the three items have `n` in
`draw` too (4.C.4, (b)). In frames 37 to 41 the items read `k` without `r` and keep `n` in `draw`. The Undo Changes of the
menu's page with that switch, in frame 42, turns the options on again and leaves the memory as it is: the items of the two
structures read `k` with `smtzur` in `draw`, make their shadow pictures there, and the commander's reads `tzu`. Frames 43 to 51
read `k` without `r`, and no item has `n` in `draw`. Replayed with the memory, the rules above give the `cache` letter and the
`r` of all 154 `model` items of the list; its `n` of `draw` is that of 4.C.4 (b). `view-shadows-off` is the same switch with
the menu closed and no Undo Changes: its six `model` items (the viewer's commander, an `armrad`, an `armsolar` and three
mobile units) have `n` in `draw` in every frame from 36 to 58, and none has `r`.

`view-picture-again` is 156 `model` items, the first of them (in the drawing order) a `coravp`, unit 2, with 155 other units
and structures on screen. The switch in frame 36 gives every item `n` in `cache` and `draw`, frames 37 to 41 give `k`, and
the Undo Changes of frame 42 turns the options on. In frame 42 the first item reads `k` and has `stzurp` in `draw`, and the
other 155 read `n` (42 of them also have `n` in `draw`, their definitions having `NoShadow`). No other item of the 37 stored
lists has `p`, and that item is the only one of its list with `r`; of the other 36 lists only `view-shadow-again`, with two,
holds an `r`. What the rule says of it: the plant's kept picture is the first of the memory, the plant's new shadow picture
does not fit after the position `c` (step 2 of "Making a picture") and is placed from the start, where it takes that
picture's stretch; the picture is made again, and each later item's picture was lost to the pictures made before it. The
sizes of this list were not replayed against the 3DO files, so no replay here reproduced its stored letters: what is checked is
only that they are the ones the rule expects, item by item. The stored `battle` scope digests
of the 132 recordings of `reference-traces-v88` are those of v89, but for `view-shadow-again` frames 36 to 41.

**Against 3.1c's own memory.** All 122 recordings of `reference-traces-v83` were run again with every allocation in this
memory logged and every frame listed, each run's recording and display digests equal to the stored ones. 120 of them draw
models (`allied-victory` and `load-camera` draw none). Replayed over their views and lists, the rule makes the same 234,268
kept pictures and 2,328 shadow pictures (2,293 of units and 35 of model features, in 59 runs; 1,131,770 bytes, the 32 of
each included) as 3.1c, in the same order, each of the same length at the same place, and every shadow picture has the
measure and the pixels of 3.1c's own; and it gives the `cache` letter of every one of the 2,229,989 `model` items (8,056 of
them features') and 107,564 `cargo` items. The memory's end is reached in two runs: `view-fleet`, four times, and
`long-great-divide-2p`, once (489 shadow pictures, two kept pictures lost). Without shadow pictures two letters of all
these differ, both in `long-great-divide-2p`: the `model` items of unit 2 (`armmex`) in frame 48007 and of unit 3
(`armwin`) in frame 53650 read `n`, and a memory without shadow pictures would give `k`.

**The two letters are judged**, so a module cannot leave the shadow pictures, or their lengths, out of its memory. Both
items are `model` items on `screen` under the battle view's clip (their area is `128 32 640 448`; the `armmex`'s origin,
`317 31`, is a pixel above the view, and the item is in the scope all the same), and the gate compares the `battle`
count and digests of every frame of every recording, those of `long-great-divide-2p` among them although it has no display
list (`kit:docs/presentation-gate.md`, "The four scopes"; `kit:docs/presentation-recordings.md`, "The rule"). That run was made
again with each of the two frames listed, its scope digests equal to the stored ones in every frame up to the listed one.
The listed items inside the view are the stored `battle` count and ordered digest: 183 and `27fe8b65b463ea82` in frame
48007, 177 and `ccb6fcda6485856b` in frame 53650. With the item's `n` written as `k` the digest is another
(`fb3a6463a94d3982` and `f5ae03da6485856b`).

**What `view-fleet` shows of it** (the number of letters that differ from its stored list when the replay is changed so):
M less 4096, 13; 36 or 40 bytes in place of the 32 of every picture, 6; a rest of up to 64 bytes left with the picture, 2;
no picture placed in the unit's own stretch (step 1 left out), 554; the shadow pictures kept uncompressed (`w_s * h_s` in
place of `L`), 12; the cargo pictures taking no room, 12 (from frame 256); a cargo picture taking room without being its
unit's kept picture afterwards, 118 (from frame 100); the features' pictures, kept and shadow, taking no room, 12 (from
frame 150); and in the sizes of the kept pictures: the vertices' and the pieces' offsets' `x` as the file holds them, 63
(from frame 108); the vertices' `x` alone, 66 (from frame 103); hidden pieces counted too, 69; the item's `ax ay az` left
out, 59; `-p.z` replaced by `-whole(p.z)`, 2; 2 or 5 in place of the 4 added to `w` and `h`, 95 and 96. What it does not
show is in 7.U.C, U17.

### 4.C.7 Cargo

After a unit's `model` item the module calls `Cargo` (same fields as `Model`) for each unit `c` of `PlayerView.units` with
`c.carrier == u.id + 1`, except those with bit 0x20000 of `c.flags` set (carried with no piece; the view keeps that bit
for the viewer's and the controller's units only, so a third player's cargo reads as not set: G4). Each cargo item follows 4.C.3 to 4.C.6 for
`c`, from `c`'s own row, definition and pieces. The pose-angle step and steps 1 and 2 of 4.C.6 for the carrier and for each
cargo come before the carrier's item (in the order carrier, then its cargo).

**The order of the cargo** is the carrier's chain. `PlayerView.unitsMore[i]` belongs to `PlayerView.units[i]`, and its
`nextCargo` of a carried unit is the `id` plus one of the next unit of the chain, 0 for the last. (Of a unit that is not
carried the field links the units of a square of the map instead, `kit:docs/view.md`, "More of a unit": it may be other than 0
whether or not the unit carries anything, it may name a unit with no row, and it is no part of a cargo chain.) The chain starts at the unit `c` of the
carrier's cargo that no other unit of its cargo names in its `nextCargo`, and each unit is followed by the unit whose `id`
it names (the unit last carried is first). A name with no row in `units` ends the chain (U4).

A cargo unit with `VIEW_RELATION_UNSEEN` is a cargo like any other: 3.1c draws the whole chain of a carrier it draws, asking
no sight of the cargo **[S]**. The view gives such a unit no pieces (`pieceCount` 0), so the module makes its `cargo` item
with every piece one with no row (4.C.3a), where 3.1c's item has the pose the unit's script holds (Gap, U19).

### 4.C.8 Features drawn as models

A `ViewFeature` with `model` 1 and `drawn` 1 makes one `model` item in the stage of its pass (`4.B.3`, `4.B.8`). Values that
differ from a unit's (`4.B.8` has the rest):

| Field | Value |
|---|---|
| `type` | the feature definition's name, lower case; `model`: the 3DO file its `object` key names |
| `x y wx wy wz` | as 4.C.3 from the row's `x y z` |
| `ax ay az` | pose angles (4.C.5) of `bank = rotZ`, `heading = rotY`, `pitch = rotX` of the row |
| `colour` | `PlayerView.players[0].color` |
| `build`, `cloak` | `00000000`, and 0 unless the debug overlay's mode is not 0 |
| `keyKind`, `keyNumber` | `DISPLAY_MODEL_KEY_FEATURE`, the feature's spot number: `ViewFeature.spot & VIEW_SPOT_NUMBER_MASK` (the host writes the key `f<number>`) |
| `draw` | `stz` (never `m`, `u`, `h`, `v`); `n` while the option shadows is off (4.C.4, (b); Unrecorded for a feature: no stored list has a model feature on screen while it is off); and `r` and `p` under the conditions of 4.C.4, which for a feature ask for `whole(wy) >= PlayerView.seaLevel` (Unrecorded for a feature: no stored item of a model feature has `r`) |
| pieces | the 3DO's pieces in the walk order of 4.C.3a step 1 only (no script), each with bit 1 as for a piece with no row, bits 2 and 4 set, no turn or move |

`cache`, the pose angles, the kept picture and the shadow picture follow 4.C.5, 4.C.6 and 4.C.6a for a structure with
`ZBuffer` 1 and no cargo, with a memory for each feature spot; no pose names a feature, so the pose angles step only in the
draw.

### 4.C.9 The debug overlay's mode, the light and the options

- **The debug overlay's mode** is 4.A.4's map overlay mode, one integer 0 to 4: the character `m` (code 0x6d) adds 1 (4
  wraps to 0) while debug mode is on, and the F11 `key down` that turns debug mode off sets it to 0; releasing F11 does
  nothing. While it is not 0 every `model` and `cargo` item has `cloak` 1. The keys are area A's and are taken one a frame
  from the key queue (4.E.6); the mode counts a key from the items of the frame that takes it, as a rule the frame after the
  one that lists it (`display-debug-overlay`: F11 down in frame 13, the character `m` in the inputs of frames 23 and 25,
  `cloak` 0 in frame 23 and 1 in frames 24 to 33). So when the next frame handles the inputs of frame `F` (4.E.6), and `F` lists the F11 `key down` that turns
  debug mode on and then an `m`, debug mode is on from frame `F + 1` and the mode is 1 from the items of frame `F + 2`; an `m`
  listed before that F11 is taken first, finds debug mode off and does nothing. With the F11 that turns debug mode off, an `m`
  listed before it adds 1 for the one frame that takes it, and the F11, a frame later, sets 0; an `m` listed after it does
  nothing (Unrecorded E-U23).
- **The light.** The console line `light a b c` (integers) sets the item's three `light` singles to `(float)a * 0.01f`,
  `(float)b * 0.01f`, `(float)c * 0.01f` (single precision), and drops every kept picture.
- **The kept pictures** of all units and features are dropped by the console lines `Shading`, `AntiAlias`, `Shadow` and
  `RCache`, by a console line `Logo` that gives a player a colour, and by the options panel's switches for shading,
  anti-aliasing and shadows while the panel is open. The picture memory is then as at a match start (4.C.6a).
- **The three shadow options.** The option **shadows** (the shadow pictures of structures and model features, 4.C.6a, and so
  `r` and `p`; while it is off every `model` item has `n`, 4.C.4), the option **unit shadows** (whether an item takes its
  shadow by it: an item with neither `s` nor `h`, or with `h` and a picture with no depth plane, 4.C.4, (c)) and the option **feature shadows** (`B-Opt-1`, the shadows of sprite features, 4.B.4) are
  settings of the player's. All three are on at the start of a run (3.1c reads them from the player's stored settings, which
  no view or call gives; every stored run begins with all three on), and the module keeps them from match to match: a match
  start does not turn them back on (**[S]**: no stored run starts a second match after a change). The console line `Shadow`
  toggles the first, `TShadow` the second and `FShadow` the third; of the three only `Shadow` drops the kept pictures (above)
  **[S]**. The options menu's shadows switch (#1288) sets all three to the switch's state. The Undo Changes of the menu's
  visuals page, the one with that switch, and the options panel's Cancel put the three back to what they were when the options
  panel was last opened (the backup is taken anew each time the in-game menu's button opens it, also after an OK in the same
  menu), and that page's Restore Defaults sets all three on; the Undo Changes and Restore Defaults of the other pages leave
  them as they are. None of those three drops a kept picture or empties the memory, whatever options it changes back. A change
  acts on the battle frame of the frame that handles its input (4.E.6). Checked for the switch in `view-shadow-again`,
  `view-picture-again` and `view-shadows-off` (the `mouse left up` listed in frame 36: that frame's `model` items all read `n`
  in `cache` and in `draw`, and in `view-shadow-again` the shadow items of the features are gone from it to frame 41), for
  the options staying off when the menu closes with no Undo Changes in `view-shadows-off` (`n` in `draw` to frame 58), and
  for Undo Changes in the first two (the one listed in frame 42 of `view-shadow-again`: the shadow items of the features are
  back, no item has `n` in `draw` but those whose definition has `NoShadow`, and two have `r`; frame 42 of `view-picture-again`
  has one `r`, with `p`). That Cancel drops no kept picture is checked in `ui-score-panel` (the `mouse left up` listed
  in frame 294, on the panel's CANCEL button, no switch having been changed: the four `model` items of frames 294 to 298
  stay `k`). That Cancel puts the three shadow options back, the visuals page's Restore Defaults and the console lines are
  **[S]**.

#### 4.C.P Pointers of chapter 4.C

Needed from other areas:

- **The frame's poses** (`PresentationFrameInput.poses`, `kit:docs/presentation-recordings.md`, "The poses"): read in 4.C.5.
- **The console and chat area** and **the in-game options menu** (both #1288): the console lines `Shadow` and `TShadow`, the
  shadows switch, the Undo Changes and Restore Defaults of its page and the menu's Cancel, which set the options shadows and
  unit shadows (4.C.9).
- **The camera** (area E): `scrollX scrollY` at the frame's draw; and from
  area A the clip `128 32 640 448` (`128 32 W H-32` at another size) set before the items, the stage order (first pass, second pass, `B.F1`, `B.F2(r)`),
  the selection box before each selected unit, the keys of the debug overlay's mode (4.C.9) and that objects are drawn.
- **Area B:** the height grid (`4.B.9`) for the non-ground box; which features are models and their stage (`4.B.3`,
  `4.B.8`). Where `4.B.8` says "`s` and `t` (with `z` when the model's depth rule gives it)", 4.C.8 says `z` always and
  gives `u`, `h`, `v` as never set, and `n` as set only while the option shadows is off.
- **Files** (`kit:docs/files-gate.md`): `units/*.fbi` (`UNITINFO`: `UnitName`, `ObjectName`, `Version`, `Copyright`,
  `FootprintX`, `FootprintZ`, `MovementClass`, `ZBuffer`, `NoShadow`, `Digger`, `CanHover`, `Floater`),
  `gamedata/moveinfo.tdf`, `objects3d/<ObjectName>.3do` (the piece tree, `name`, `vertices`, `offset`) and the 3DO file of a
  model feature's `object` (4.C.8), and `scripts/<unitname>.cob` (`pieces`; whether it exists). For the sizes of the shadow
  pictures (4.C.6a) also the faces of those 3DO files, `textures/*.gaf` and the palette tables `palettes/PALETTE.SHD` and
  `palettes/PALETTE.ALP`, all read as `specs/host-display.md` reads them.

Provided to other areas: the unit definition table (4.C.3) and the pose list (names and order, 4.C.3a) of a model, which
area D's debris and shards name their pieces from.

### 4.D Chapter D: the sim events, the particles and the things that fly

This chapter has eight parts. 4.D.1 to 4.D.3 give the rules that order everything: what happens inside a tick, the view random
stream and what each sim event does. 4.D.4 is the particle systems and their draws, 4.D.5 the projectiles, 4.D.6 the explosions,
the debris and the exploded pieces, and 4.D.7 the screen shake. 4.D.8 says what area A needs of the order. The frame order of the
lists is area A's; the sight test is area B's `B-Sight`; the camera is area E's.

Marks: **[V]** the rule was reproduced against the stored data by a script ("Examples" names the script and the data);
**[S]** the rule is 3.1c's behaviour and none of the 110 recordings and 14 lists of `reference-traces-v80` reaches it (or reaches it only through a
draw count); 7.U.D says which of these the lists of the `view-*` scenarios reach.

### 4.D.1 Inputs, time and the order inside a tick

What this area reads:

- of `PlayerView`: `windX`, `windZ`, `gravity`, `seaLevel`, `sightOptions`, `gridWidth`, `gridHeight`, `sight`, `mapWidth`, `mapHeight`,
  `projectiles`, `debris`, `explodedPieces`, `debrisVertices`, `debrisFaces`, `debrisIndices`, `textures`, `players[].color`;
- of the frame input: `events` (each with its tick), `steps`, `tick`; of `PresentationLoad`: `viewSeed`, `crtSeed`, `width`, `height`, `map`,
  `fromSave`;
- the camera's scroll `scrollX`, `scrollY` (area E; it is the `sx sy` of the frame's `terrain` item);
- the game data: the weapon definitions (the TDF records of `weapons/*.tdf`, found by their `ID` key), `anims/fx.gaf`, the
  animation files the weapons name, the 3DO model a weapon names, the map's `.ota` file (key `lavaworld`) and the map's cell heights
  (4.B.9, for the wakes).

`events` holds every sim event of the frame that reaches the viewer, of every kind of `kit:docs/sim-events.md`, each with its tick, in the
order the ticks raised them. An event of more than six arguments is two records, the second with flag bit 15 (0x8000) set and carrying
arguments 6 to 11: the module reads the two records as one event, at the place of the first. In the stored recordings the ticks of
`events` never decrease, and in a frame that has ticks every event's tick is one of those ticks or `frame.tick - steps`, the tick
before the first (an event raised outside a tick, step 0 below).

A frame covers `steps` ticks (`kit:docs/display-log.md`, "Frames"). The module does, for each frame, in this order:

0. **The events from before the frame's ticks.** Every event of `events` whose tick is below `frame.tick - steps + 1` is acted
   on first, before anything else of the frame, in the order the frame gives them (they stand ahead of the ticks' events), each at
   its own tick. In a frame with ticks these are the events raised outside a tick (`kit:docs/presentation-interface.md`, "Events raised
   between two frames": while the game handled input, and in a loaded saved game also after the saved tick was restored and before
   the first tick), and their tick is `frame.tick - steps`. In the load's frame they are the load's events (tick 0), and in the
   frame that holds the removal of a match's units they are the removal's ("The match's end", below). The rule is
   the same for every kind, and no frame is special to it, a loaded game's first frame with a view included (its radar event: 4.E.14):
   - every kind does here what it does at an event of a tick (4.D.3; the other areas' kinds as those areas say), before every
     event of the same frame's ticks;
   - a `SIM_EVENT_UNIT_SPEECH` line is queued before the speech step of step 1, so it can play in the very frame that holds it.
     The sound spec's queueing rules apply with the event's tick as the tick counter. The unit is the row of the view of the latest
     earlier frame with a view; when there is no such frame, or that view has no row for the unit, the row of this frame's view
     **[S]**;
   - a `SIM_EVENT_REMOVE_UNIT_SPEECH` removes its unit's queued lines before the speech step (and clears chapter C's memory before
     every pose of the frame, 3.C);
   - the draw of a `SIM_EVENT_FORCES_DESTROYED` or `SIM_EVENT_PLAYER_LEFT`, and the draws of the systems made here, come before the
     speech step's draw **[S]**;
   - a system made here has the creation tick `frame.tick - steps`, stands in its list after the systems the frames before made, and
     is first stepped by the particle step of the frame's first tick **[S]**;
   - a `SIM_EVENT_SCREEN_SHAKE` accumulates before the shake step of the frame's first tick; no step is made for the event's own
     tick **[S]**.

   **[V]** for the speech lines, through the draw counts: `ui-keys` frame 96 (a line of tick 92, kind 23, unit 1: the count of tick
   93 is 7, and 6 if the line were queued with the tick's events), `ui-build-menu` frame 66 (a line of tick 62, kind 4, unit 2:
   the count of tick 63 is 4, not 3), `load-midgame`, `load-targets` and `load-camera` frame 4 (lines of ticks 900, 150 and 100:
   the counts of ticks 901, 151 and 101 are 1, not 0). Besides the loads' and the removals' events, the stored recordings hold
   events of step 0 in these five frames only, of the kinds
   `SIM_EVENT_UNIT_SPEECH`, `SIM_EVENT_SELECTION_ORDERS_DIRTY`, `SIM_EVENT_BUILD_MENU_UPDATE` and `SIM_EVENT_RADAR_UNITS`; the
   other kinds are **[S]**.
1. The speech part of the module (`specs/presentation-sound.md`, 4.1 "The order within a frame", step 1, and 4.6 "Unit speech", which
   say which queued line plays, and which draw of the view stream it makes) plays at most one line, from the queue as the frames
   before left it, before anything else of the frame. A line that plays draws one number from the same view stream: that draw comes
   before every draw of this area in the frame, and is in the count of the first tick the frame steps (4.D.2) **[V]** (`combat-deaths`,
   frame 864: the line queued by the event of tick 860 draws before the events of tick 861). The counts of `InterfaceCalls.View` and
   every particle value therefore depend on that queue: a module without it cannot reproduce them from the first line that plays
   (`combat-deaths` plays 16 lines). What the counts depend on in it:
   - A line that an event of one of the frame's ticks queues plays in a later frame, because the frame's speech step comes before
     those events. A line of step 0 may play in this one. For the events of step 0 this order holds instead of
     `specs/presentation-sound.md` 4.1: their requests come before the speech step's **[S]**, and a line they queue may play in
     their own frame. A line
     the interface queues from a frame's input (the sound spec's 4.7: a click that selects one unit, a toggle click that selects a
     unit not selected, or a rectangle that leaves exactly one unit selected, counting units already selected under a toggle; which
     inputs select is #1288's) also plays in a later frame. **[V]** (`ui-antinuke-range`: the left release of
     frame 3611, tick 3608, is handled in frame 3612, which queues the line; the speech step of frame 3613 draws, and the count goes
     from 1 to 2 at tick 3610.)
   - A line queued onto a full queue of 8 lines plays the queue's last line there and then (4.6, "Queueing a line", step 3): one draw,
     at the place of the event or input that queues **[S]**.
   - An event with flag bit 0 queues only when its unit is not drawn on the screen. "Drawn on the screen" is membership of the visible
     list (4.A.2.1) of the latest frame with a view before the frame that holds the event, made from that frame's view and scroll;
     before the first frame with a view the list is empty. **[V]** for the list's test (`combat-deaths`: the event of tick 964, unit 1,
     line kind 2, flag bit 0, queues nothing, unit 1 being in the list; a line queued for it makes the count of tick 965 one too high);
     **[S]** for its being the earlier frame's list and not the frame's own. This is what holds where
     `specs/presentation-sound.md` 4.6 says "in the frame being made" or "in the latest frame": the list of the frame being made is
     not read.
   - The unit of a speech event, for the sound spec's tests of 4.6 (a unit of the viewer that is alive) and for its definition, is
     the row with the event's unit number. For an event of one of the frame's ticks it is taken in this frame's view **[V]**
     (`orders-tier2-spider`: unit 2 of the speech event of tick 10 has a row in frame 13's view and none in frame 12's, and without
     its line the count of tick 11 is 1, not 2); with no row there nothing is queued, whatever the earlier view holds **[S]** (no
     stored tick event tells). For an event of step 0 it is taken as step 0 says, in the earlier frame's view first and then in this
     frame's, which holds instead of the sound spec's "Unit identity".
   - A line that plays sets its kind's cooldown only when the unit's sound category has files of the kind, and the cooldown decides
     whether later lines are queued. The files of a kind are `<name>`, when the record has that key, and `<name>1`, `<name>2`, ... up
     to the first number that is missing: a record without `<name>` still has its numbered files (as the sound spec's 4.10 says; its 4.6 list is read so) **[V]** (`long-great-divide-2p`:
     counting no file in such a record queues a line that the cooldown drops, and the count of tick 7203 is one too high). The unit's
     definition is the one `ViewUnit.unitDefIndex` names in the unit type table, which in game type 1 holds only the mission's unit
     types (4.B.2, step 3) **[V]** (`mission-passes-z`: `unitDefIndex` 22 is the commander in the mission's table, whose `arrived`
     line of tick 135 sets that cooldown; read in the table of all types, the unit has no such file and the count of tick 188 is one
     too high). A line of a kind with no file sets no cooldown **[V]** (`long-great-divide-2p`: the line of kind 3 that plays at
     tick 22831 is of `armap`, whose category has no file of that kind, and the line of kind 3 queued at tick 22861 draws in the
     count of tick 22862; `long-greenhaven-8p`: the same with kind 8 of `armck`, ticks 42033 and 42034, count of tick 42035. A
     cooldown set by the first line makes either count one too low).
2. For each tick `t` of the frame, from `frame.tick - steps + 1` to `frame.tick`:
   1. every event of tick `t`, in the order the frame gives them, is acted on (4.D.3). All the events of a tick come before that
      tick's camera and particle steps, and a system or a record made by an event is made with the tick `t`;
   2. the camera follows its target (area E) and the shake steps (4.D.7): it draws two numbers from the view stream when the shake
      is running and adds its offset to the scroll;
   3. the particle lists step (4.D.4.2): lists 0 to 9 in order, the systems of a list in the order they were added;
   4. the tick's `View` record (4.D.2).
3. The frame's own drawing (when the frame has a view): it makes the creations of 4.D.6.3 and then draws the lists, the
   projectiles and the explosions in the order of area A. Every screen position of this area's items (particles, projectiles, explosions,
   debris, exploded pieces) is taken with the scroll of the frame: the scroll after the camera followed and the shake stepped in the
   frame's last tick (the `sx sy` of the frame's `terrain` item; for a frame of 0 steps the scroll the frame has). The tick steps of 2 read no scroll: a particle's stored
   position is the world's, and the scroll enters only when an item is drawn. A system made by the frame's own drawing is drawn in that
   same frame with that same scroll **[V]** (E5: `644 - 304 + 128`).

The events with tick 0 (the match load's) come in the first frame after the load (frame 2 of a recording of a scenario that
begins in a match). That frame has `steps` 0 and no view: the module acts on its events in order (each at the tick 0, step 0),
makes no step and draws nothing of this area.

So a system made by an event of tick `t` is stepped once by the particle step of tick `t`, before the frame after tick `t`
draws it **[V]** (E3). What the frame's own drawing makes (the trails of the exploded pieces, 4.D.6.3) is made after the last
step, with the creation tick `T` equal to the frame's `tick` (the last tick the frame stepped; the same `tick` in a frame of 0 steps), so that a deadline `T + lifetime`
and an end tick `T + n` are counted from it: it is first stepped by the next tick **[V]** (E4, E5: `tick` 858 for the frame of tick 858).

What a frame draws can make particles and draw numbers: the exploded pieces' trails (4.D.6.3) and the lightning of a projectile
(4.D.5) do, in every frame drawn, whether or not a tick ran in it. In the 128 recordings a frame with a view has `steps` 1
except 60 frames of `ui-dialogs` (5 at tick 11, 23 at tick 21, 32 at tick 61), 5 of `view-overlays` (frames 214 to 218), 5 of `view-pause-pieces` (frames 170 to 174) and 27 of `view-shadow-again` (frames 25 to 51, tick 21), which have 0 (as do frames 15 to 86 of `ui-exit-to-menu`, tick 11, a recording outside these 128), and the frames of `view-steps` and `view-steps-pieces`, which have 3 (of the recordings `reference-traces-v86` adds, `ui-message-keys` frames 125 to 147 and `ui-score-panel` frames 275 to 297 have 0 too). Frames 1 to 3 of every one of them have `steps` 0 and no view, and `tick` 0 but for the three loaded saved games (`load-midgame`, `load-targets` and `load-camera`, whose frames 2 and 3 carry the saved tick); in a scenario that begins in a match, frame 2
holds the load's events (tick 0; `frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse` start at the menus: their load's events come with frame 274 (832 in `frontend-menu-settings`, 161 in `frontend-endmission`), and their frames 1 to 3 have none; the frames of `frontend-endgame` after 305, the match's last, have no view and no steps, and of them only 306 has events, the removal's), and the menu frames of `ui-dialogs` have `steps` 0 and no view.

**A frame of several steps** (`view-steps` and `view-steps-pieces`, three ticks a drawn frame). The module steps by `steps` **[V]** (the particle items
and the `view` counts) and makes the creations of the frame's own drawing once, not once for each step **[V]** (`view-steps-pieces`, with exploded pieces from frame 56: made at every step, the particle items differ from that frame); the wind of every one of those steps is the `windX`, `windZ` and `gravity` of the frame's view, the
last tick's **[S]** (Gap, 7.U.D: 3.1c's step reads each tick's own wind; that of each of the two is the same in all its frames). The shake and the
view stream step once for each tick as in 2. A frame of 0 steps after the first tick holds no events, but for the one with the
removal of a match's units (below) (`kit:docs/presentation-recordings.md`, "The sim events"): no tick step runs, and the frame's own drawing is made as in 3, so
exploded pieces make their trails again **[V]** (`view-pause-pieces` frames 170 to 174, of tick 166, each with 34 pieces that have both trail bits: the particle items and `view` counts agree, and without those frames' trails the items differ from frame 170).

**The match's end.** The frame with `matchEvent` `PRESENTATION_MATCH_ENDED` holds the view of the tick that ended the match and is
done like any other (a leave that the module asked for with `LeaveMatch` has no such frame: the frontend spec's 4.F.1, "Leaving a match early", says what its frames draw, which is the main menu's opening and nothing of the battle): step 0, the speech step, its ticks with their events and `View` records, and its own drawing with the
creations of 4.D.6.3. After that frame 3.1c removes every unit of the match, and the removal raises sim events. They are among
the `events` of the first frame drawn after they are raised, each with the tick that ended the match
(`kit:docs/presentation-interface.md`, section 2, "The match's end"). That frame has no view and `steps` 0 (after a leave, the frames of the menus' state hold the held view of the last tick and the module ignores it: the frontend spec's 4.F.1, "The leave state and the scope"). In a match of game type
1 or 2 it is the frame after the ended one; in game type 3 it can be a later one **[S]**. The module takes the whole of the removal from these events (after a leave it asks for the removal's sounds itself and takes none from them: the frontend spec's 4.F.1, "The sounds, by frame"; the sounds of a leave in another match are Unrecorded there):
it makes no announcement, no emptying of the speech queue and no other effect of its own from the ended frame's view. Which
events come depends on the game type and the commander-death setting (the same section), and the module has no rule of its own
for that (a leave is the one case the module sounds without events: the frontend spec's 4.F.1).

The removal's events are events of step 0 (their tick is `frame.tick - steps`), and what step 0 says holds for them, in the
order of `events`:

- every kind does what it does at an event of a tick, by this chapter and the specs of the other parts: a
  `SIM_EVENT_REMOVE_UNIT_SPEECH` removes its unit's queued lines; a `SIM_EVENT_FORCES_DESTROYED` or `SIM_EVENT_PLAYER_LEFT`
  makes its draw, its announcement (4.A.7) and its request (`specs/presentation-sound.md`, 4.4) under that kind's conditions; a
  `SIM_EVENT_SOUND_AT` makes its request (the sound spec's 4.5);
- what such an event reads of a view it reads of the ended frame's, the latest there is **[S]**, and the camera scroll that
  places a sound is the one the ended frame left, the offset of its last shake step included **[S]**;
- the systems the events make are made, with the draws of their creation, in the lists as the ended frame left them, whose
  systems count against the caps **[S]**. After the events of this frame every system of the match is dropped (all ten lists,
  and the number alive), and no tick ever steps one of them nor a frame draws it.

Nothing else of this area steps or draws after the ended frame until a match is loaded again. The shake is zero again at that
match's start. The view stream and its count of draws are the session's and are not reset (the menus go on drawing from them,
#1289), and the draws of the removal's events are first counted by a later match (4.D.2.1) (Unrecorded).

**[V]** for a match of game type 2, in two recordings. `frontend-endgame`: in frame 305, of tick 30, the `view` count is 869,
with a system alive and the shake running; frame 306, with no view, holds three events, `SIM_EVENT_REMOVE_UNIT_SPEECH` of unit
1, `SIM_EVENT_FORCES_DESTROYED` of slot 0 (the viewer) and `SIM_EVENT_POP_TO_GAME_LAYOUT`, and three requests in the `sound` scope,
the music part's `music_stop` and `music_category 4` of the match's end (`specs/presentation-music.md`, 4.6), then the "MessageArrived" of the second; frames 307 to 431 hold no event. (The two lines
`30 play MessageArrived -585 - - -` of `kit:reference/sounds/frontend-endgame.txt` are frame 305's, for the event of slot 1 among
its tick's, and frame 306's, in that order.) `endgame-army` (the console's `+iwin` at tick 30, the viewer holding four `armpw`
besides its commander): frame 33 ends the match and frame 34 holds 87 events, among them a speech line for each `armpw`, the
removals of the units' speech, the shake, sound and smoke events of the four `armpw`'s explosions and, last, the viewer's
`SIM_EVENT_FORCES_DESTROYED`; the `sound` scope of frame 34 holds the music part's `music_stop` and `music_category 4` of the match's end (`specs/presentation-music.md`, 4.6), then the four explosions' requests, of volume -585 (on screen), and
then one "MessageArrived". The removal in a match of game type 1 or 3 is **[S]**.

A run without `after_end` ends at the tick that ends the match and draws neither the ended frame nor the removal's: the module
gets neither that tick's events nor the removal's. 3.1c removes the units in the same
way when a match is left from the exit menu, restarted or replaced by a loaded game; the exit menu's main-menu
`Yes` asks for the leave with the interface call `LeaveMatch` (since 1.16; the interface spec's 4.8.4), and a restart or a loaded game
has no call; the battle part does nothing of its own there: it acts on the events its frames hold (a leave's frames hold none; the sounds the module plays itself there are the frontend spec's 4.F.1, "The sounds, by frame", and in another match than the recorded one they are the module's choice, Unrecorded).

### 4.D.2 The view random stream

`PresentationLoad.viewSeed` seeds one generator for the session:

- the state is an unsigned 32-bit number, set to `viewSeed` at load and never set again;
- a draw sets `state = state * 214013 + 2531011` (modulo 2^32) and gives `(state >> 16) & 0x7fff`, 0 to 32767;
- `scale(n)` is a draw `r` taken to `0 .. n - 1` as `trunc(r * n / 32768)`, the product in 64 bits and the division truncating
  toward zero (`n` may be negative). `scale(n) + k` adds `k` to that.

**[V]** The generator, the scalings and the order of the draws of this chapter, with the speech queue of 4.D.1, reproduce the stored
`view` count of every tick of all 110 recordings of `reference-traces-v80`, and the positions, frames and colours of the smoke, flame and nano items of every
frame of its 14 display lists (the later lists: 7.U.D). They reproduce the `view` counts of `view-bars-builds`, `view-los-off-shots`, `view-pause-pieces`, `view-speed` and `view-steps-pieces` (`reference-traces-v84`) too. For these checks the clicks that select were taken from the UI logs. In the two recordings
that start at the menus and were checked this way, `frontend-skirmish` and `frontend-endgame`, the frontend's own draws are not this chapter's
(`kit:docs/presentation-gate.md`, "The view stream of `frontend-skirmish`") and were taken as given: the menus' draws before the first
frame with a view, 942 and 862, to which the one speech line played by then adds the draw that makes the counts of tick 1, 943 and
863; and the music's two, counted at tick 2 (945 and 865). Every later draw of the two runs is made by this chapter's rules and the
speech queue (`frontend-skirmish`: none to tick 299; `frontend-endgame`: the count of tick 30 is 869, the draw of its smoke plume,
the draw of its `SIM_EVENT_FORCES_DESTROYED` and the shake step's two).

The module keeps the number of draws made since the start of the run. `InterfaceCalls.View(tick, draws)` is made, with the count at
the end of a tick, for each tick where that count differs from the count of the last `View` call, taken as 0 before the first call
(in all 128 recordings the count is above 0 at the match's first tick, so that tick has a call).
The count of a tick contains the draws of its events, the shake step and the particle step; the draws a frame's drawing makes,
those of the events from before a frame's ticks (4.D.1, step 0) and the draw of the speech part at the start of a frame are not in
the tick before that frame: they are in the count of the next tick that is stepped **[V]** (E4). The draws made before tick 1 (the match load's events, the loading frames) are in the count of
tick 1.

The last `view` record of a stored UI log can be stamped after the tick of the recording's last frame: no frame steps that tick,
so the module makes no `View` call for it, and the gate cuts the stored log there (`kit:docs/presentation-gate.md`, "Known gaps of
the recording", "UI records after the last frame"). **[V]** In 74 of the 128 recordings the log's last `view` record is such a
one, stamped one tick after the last frame's tick; `view-steps` ends in three, of ticks 118 to 120, after its last frame's tick 117, and `view-steps-pieces` in three, of ticks 259 to 261, after 258; every other stored `view` record belongs to a tick a frame steps.

#### 4.D.2.1 Every place that draws

Every draw counts, and a draw's value depends on every draw before it, so one draw too many or too few anywhere changes the
timers, frames and positions of every particle after it. The draws of this area are in the sections that follow; the draws other
areas make are listed so that the order is complete.

| Draw | When | Numbers | Specified in |
| --- | --- | --- | --- |
| a unit's speech line that plays | at the start of a frame, after the events from before its ticks and before its first tick's events (4.D.1, step 1) | 1, `scale(lines of the voice slot)` | #1290 |
| a speech line queued onto a full queue | at the place of the event or input that queues it (4.D.1, step 1) | 1, as above, for the line that leaves the queue | #1290 |
| a music pick (interface 1.18) | at the match's load, in the frame after its first frame with a view, and at a track's end in a match (`specs/presentation-music.md`, 4.4, 4.6 and 4.9) | as `specs/presentation-music.md`, section 5, counts them: 1 for a pick that reaches the walk (the player's order 4, or the category 2 or 3, whatever the order); 1 for a pick with order 2 when `Playing()` answers 0; else 0, a pick that stops first included (2 at the load of a match the menus start with order 4, as recorded); 0 in a session that starts in a match | `specs/presentation-music.md` |
| smoke record: creation (frame limit) | at each emission (4.D.4.3) | 1 | D |
| smoke record: timer reset | each tick, per record whose timer reaches 0 (4.D.4.3) | 1 | D |
| timed plume record | as smoke (4.D.4.4) | 1 each | D |
| nano beam | each emission, 2 per beam (4.D.4.5) | 30 each | D |
| teleport spark | each emission (4.D.4.6) | 1 | D |
| wake and bubble | each emission, 2 per system (4.D.4.8) | 3 each | D |
| flame of an exploded piece | each frame drawn, per piece with the `VIEW_TRAIL_FIRE` bit (4.D.6.3) | 4 | D |
| smoke puff of an exploded piece | each frame drawn, per piece with the `VIEW_TRAIL_SMOKE` bit (4.D.6.3) | 1 | D |
| lightning shot | each frame drawn, per such shot (4.D.5) | 6 per segment | D |
| the `G` of the debug overlay's pathfinding cell | for each `G` drawn, before the frame's other draws of its drawing | 1 | not judged: the module makes no `G` and no draw (4.A.4); no stored frame draws one |
| screen shake step | each tick the shake runs, after the tick's events (4.D.7) | 2 | D |
| `SIM_EVENT_FORCES_DESTROYED` | at the event, in the order of the events, once | 1, the raw draw, unscaled (the text is its value mod 3) | D names it; the text is #1288's |
| `SIM_EVENT_PLAYER_LEFT` | at the event, in the order of the events, once, unless the controller's player was rejected (reject reason 1) or the player is not found | 1, the raw draw, unscaled (the text is its value and 7) | D names it; the text is #1288's |
| the main menu's stars, the briefing's wind | menus only | | #1289 |

**The draws of one tick's count, in order.** From the count of the tick stepped before it to the count of a stepped tick `t` (for
the first tick stepped, from the stream's start), the stream makes these draws, in this order:

1. when `t` is the first tick that its frame `F` steps, those of the frames before `F` that no earlier count holds, in frame
   order: first the drawing of the frame that stepped the tick before `t`, when there is one (the lightning's, row by row of
   `projectiles` (4.D.5), then, row by row of `explodedPieces`, the smoke puff's 1 and then the flame's 4 (4.D.6.3)); then, for
   each later frame before `F`, which steps no tick: those of its events (only a load's frame and the frame with the removal of a
   match's units have any, 4.D.1), then its
   speech step's, when a line plays (4.D.1, step 1), then its drawing, as above. (For the first tick stepped these are the frames
   from the session's start, the load's frame among them; the menus' own draws of a session that starts there are #1289's. For
   the first tick of a later match they include the removal's frame of the match before (Unrecorded).)
2. when `t` is the first tick that `F` steps: those of `F`'s events from before its ticks, in their order (4.D.1, step 0), then
   those of `F`'s speech step, when a line plays;
3. those of the events of tick `t`, in the order of `events`: the emissions of the systems they make (4.D.3), the one draw of a
   `SIM_EVENT_FORCES_DESTROYED` or `SIM_EVENT_PLAYER_LEFT` where it stands among them, a full speech queue's draw;
4. the shake step's `r1`, then `r2`, when it draws (4.D.7): after every draw of 1 to 3, wherever the tick's shake events stand
   among its other events;
5. those of the particle step: lists 0 to 9, the systems of a list in order; within a system the timer resets of its records, in
   record order, before its emission (4.D.4).

A line the interface queues onto a full queue draws when the input is handled, outside the ticks **[S]**. **[V]** for 4 after 1
to 3 and before 5: the 50 recordings of `reference-traces-v80` with a shake event hold 875 shake steps that draw, 725 of them with draws of 1 to 3 in the same
tick, and with `r1` and `r2` taken exactly there the camera of chapter E gives every stored `scroll` record of a tick a frame
steps. **[V]** for 3: in `commander-death` tick 182 draws 1 (the plume's creation), 1 (`SIM_EVENT_FORCES_DESTROYED`, which
follows the smoke event) and 2 (the shake step); in `commander-respawn` tick 194 the `SIM_EVENT_PLAYER_LEFT` draw comes between
the smoke's creation and the shake step.

### 4.D.3 What each sim event does

The events are those of `kit:docs/sim-events.md`. `P(a)` is the position made of arguments `a`, `a + 1`, `a + 2` (signed 32-bit,
16.16 fixed point, y the height). "List n" is a list of 4.D.4.1; the event's list argument is a number 0 to 9. Every kind of the table
is in `PresentationFrameInput.events` and is acted on whether or not its position is in sight (the sight test is the draw's, 4.D.4.9).

| Kind | Effect |
| --- | --- |
| `SIM_EVENT_NANO_PARTICLES` (3) | a nano beam (4.D.4.5) from the point `P(0)` to the box with low corner `P(3)` and high corner `P(6)`; list argument 9 (6) |
| `SIM_EVENT_REVERSE_NANO_PARTICLES` (4) | a nano beam from the box with low corner `P(0)` and high corner `P(3)` to the point `P(6)`; list argument 9 (6) |
| `SIM_EVENT_TELEPORT_PARTICLES` (5) | a teleport system (4.D.4.6) from `P(0)` to `P(3)`, lifetime argument 6; list argument 7 (5) |
| `SIM_EVENT_THRUST_PARTICLES` (6) | a thrust system (4.D.4.7) from `P(0)` to `P(3)`, period argument 6, lifetime argument 7; list argument 8 (7) |
| `SIM_EVENT_WAKE_PARTICLES` (7) | a wake (4.D.4.8, colours ascending) from `P(0)` to `P(3)`, period argument 6; list argument 7 (2) |
| `SIM_EVENT_BUBBLES` (8) | bubbles (4.D.4.8, colours descending) from `P(0)` to `P(3)`, period argument 6; list argument 7 (7) |
| `SIM_EVENT_WEAPON_SMOKE` (9) | a smoke system (4.D.4.3) at `P(0)`: `L` = 3, `E` = 1, `h` = 30, `Lt` = 0, animation `smoke 1`; list argument 3 (9) |
| `SIM_EVENT_TIMED_SUB_PARTICLES` (10) | a timed plume (4.D.4.4) at `P(0)`; list argument 3 (4) |
| `SIM_EVENT_SCREEN_SHAKE` (11) | the shake accumulates arguments 0, 1, 2 as signed integers (4.D.7) |
| `SIM_EVENT_FORCES_DESTROYED` (13) | one draw, unscaled (its value mod 3 picks the text) |
| `SIM_EVENT_PLAYER_LEFT` (22) | one draw, unscaled, under the conditions of 4.D.2.1 (its value and 7 picks the text) |
| `SIM_EVENT_SMOKE` (27) | a smoke system at `P(0)`: `L` = 0, `E` = argument 3, `h` = 0, `Lt` = argument 4, animation `smoke 1`; list argument 5 (9) |
| `SIM_EVENT_WHITE_SMOKE` (28) | a smoke system at `P(0)`: `L` = 0, `E` = 1, `h` = 0, `Lt` = 0, animation `smoke 1`; list argument 3 (9, or 5 for a burning feature) |
| `SIM_EVENT_BLACK_SMOKE` (29) | as white smoke with animation `smoke 2`; list argument 3 (9) |

`L`, `E`, `h` and `Lt` are the four values of a smoke system's creation (4.D.4.3). The values in brackets are the ones the stored
recordings hold. **[V]** The rows that draw numbers (nano, reverse nano, wake, bubbles, the four smokes, the plume, the shake and the
two single draws) reproduce, with the arguments above, the stored `view` counts (4.D.2). The particle items of the 14 stored display
lists come from three sources only, and are reproduced in every frame: the nano beams of `SIM_EVENT_NANO_PARTICLES`
(`combat-deaths` 78077 `fill` items, `orders-factory` 152448, `ui-scroll-groups` 26242), the systems of `SIM_EVENT_SMOKE`
(`combat-deaths` 505 `smoke 1` sprites, `commander-death` 96) and the trails of the exploded pieces (`combat-deaths`: 2793 `smoke 1`
and 894 `flamestream` sprites). The 14 lists of `reference-traces-v80` hold no item of a weapon smoke, a white smoke, a black smoke, a timed plume, a
thrust, a wake, bubbles or a reverse nano beam, and none of its 110 recordings holds a teleport event; the lists of the
`view-*` scenarios hold items of all of these and of the teleport system, as these rules give them **[V]** (7.U.D).

Of the other kinds: `SIM_EVENT_UNIT_SPEECH`, `SIM_EVENT_REMOVE_UNIT_SPEECH`, `SIM_EVENT_SOUND`, `SIM_EVENT_SOUND_AT`,
`SIM_EVENT_SOUND_AT_NAME` and `SIM_EVENT_BUILD_QUEUE_SOUND` ask for sounds (#1290; a speech line also draws, 4.D.2.1);
`SIM_EVENT_CD_ACTIVITY`, `SIM_EVENT_SCORE_FLASH`, `SIM_EVENT_PLAYER_TOOK_LEAD` and `SIM_EVENT_MESSAGE`
write the message log or the score panel (#1288); the selection, build-menu, screen, focus, layout, watch and radar kinds are the
interface's (#1288; the radar picture is area C's). An event of a kind not listed does nothing in this area.

**The load's events.** The events the match load records come with tick 0 in the first frame after the load (4.D.1). The ones that
reach this area are the timed plumes of the geothermal vents: one `SIM_EVENT_TIMED_SUB_PARTICLES` for each vent, in the order the
frame gives them, each a plume of 4.D.4.4 made at tick 0 (one draw each). Every `SIM_EVENT_TIMED_SUB_PARTICLES` of the 110
recordings is such an event (493 in 25 scenarios, all with tick 0); `view-fog-edges` also holds one raised in play, of tick 22
(frame 25), for a vent made at the console, which the table of 4.D.3 handles like any other. The count of tick 1 contains the
load's draws **[V]** (`commander-respawn`: the stored count
at tick 1 is 2, the plume's draw and the speech line of frame 4).

### 4.D.4 The particle systems



#### 4.D.4.1 Lists and systems

The module keeps ten lists, 0 to 9, each an ordered collection of **systems**. A match start makes them empty and a match end
drops them (4.D.1, "The match's end", says when). A system has a kind (smoke, timed plume, nano, teleport, thrust, wake), a **deadline** (a tick) and its records. A system is
added at the end of its list; when the list already holds more than 400 systems its first system is dropped first, so a list
holds at most 401. At most 1000 systems are alive at once over all the lists together: an event or a drawing that would make a 1001st
makes no system and none of the draws that making would make **[S]**.

| List | Holds | Items it draws |
| --- | --- | --- |
| 0, 1, 3, 8 | nothing: no event and no drawing adds to them | none |
| 2 | wakes | `fill` (4.D.4.8) |
| 4 | timed plumes | `sprite_blend` of `smoke 1` (4.D.4.4) |
| 5 | teleport sparks; the white smoke of a burning feature | `sprite_blend` of `flamestream`; of `smoke 1` |
| 6 | nano beams | `fill` (4.D.4.5) |
| 7 | thrust flames; bubbles | `sprite_blend` of `flamestream`; `fill` |
| 9 | the smoke systems of 4.D.3 with list 9, and the trails of the exploded pieces (4.D.6.3) | `sprite_blend` of `smoke 1`, `smoke 2` and `flamestream` |

A list is drawn by drawing its systems in order, a system by drawing its records in the order they were added (removing a record
keeps the order of the others). Lists 6, 7 and 9, the projectiles and the explosions are drawn by a frame that draws the whole
battle (every frame of every stored scenario); the frame order of area A places them.

#### 4.D.4.2 The step

The step of one tick takes the lists 0 to 9 in order and the systems of a list in order. For each system: if it is
**finished** it is removed and not stepped; otherwise it is **updated** as its kind says. A smoke system is finished when it holds
no record and its deadline is before the tick; a timed plume never is; the other kinds are finished when they hold no record.

#### 4.D.4.3 Smoke systems

Used for white, black, weapon, wreck and explosion smoke and for the puffs of exploded pieces. A smoke system has: `time`, the
tick of its next emission; the emit period `E`; the hold period `H`; the frame-limit bound `M`; the animation; a position; records.

*Creation* at tick `T`, from four values that 4.D.3 and 4.D.6.3 give by these letters: the frame-limit argument `L`, the emit period
`E`, the hold argument `h` and the lifetime `Lt`:

- the deadline is `T + Lt`;
- the emit period is `E`;
- `M` = (the frames of the animation) - 1, which is 11 for `smoke 1` and 15 for `smoke 2`; when `L` is not 0, `M = min(L, M)`;
- `H = h` when `h` is not 0, else 7;
- one emission.

So a weapon smoke (`L` 3, `E` 1, `h` 30, `Lt` 0) has `M` 3, `H` 30 and one record, whose limit is `scale(1) + 2` = 2 and whose first
frame change is at its 30th update.

*Emission* at tick `T`: a record is added, at the system's position, with timer `H`, hold `H`, frame 0 and frame limit
`lim = scale(M - 2) + 2` (one draw); `time = T + E`.

*Update* at tick `T`, in this order:

1. for each record in order: `x += windX * 8`, `y += gravity * 4`, `z += windZ * 8` (32-bit wrapping, the tick's wind and
   gravity); the timer drops by 1 and, when it is then 0, the frame increases by 1, `half = H / 2` (integer division) and the
   timer becomes `scale(half) + half` (one draw); when the frame is then `lim` or more the record is removed;
2. when `time <= deadline` and `time <= T`: one emission.

A record's first timer reset is at its `H`-th update. A record made by an event of tick `T` is updated at `T` already
(4.D.1), so its first frame change is at `T + H - 1` (E3: made at 182, frame 1 at 188).

*Draw*, for each record in order, when its position is in sight (4.D.4.9): `sprite_blend anims/fx.gaf:<entry>:<frame>` (`<entry>`
is `smoke 1` or `smoke 2`, as the file spells it, the space passed as `%20`) at

    x = s16(whole(pos.x) - s16(scrollX) + 128)
    y = s16(whole(pos.z) - (whole(pos.y) >> 1) - s16(scrollY) + 32)

with `whole(v)` the signed 16-bit value `v >> 16` and `s16` the wrap to a signed 16-bit value **[V]** (E3).

The systems 4.D.3 makes: a *wreck plume* (emit period 15, lifetime 900) emits a record every 15 ticks for 900 ticks; an
*explosion plume* (7, 15) emits at its creation tick and 7 and 14 ticks after **[V]**; a *puff* (white, black and trail smoke:
emit period 1, lifetime 0) emits once and ends when its record has gone.

#### 4.D.4.4 Timed plumes

A timed plume is a smoke system with these differences: `E = 5`, `H = 7`, `M = 11`, animation `smoke 1`; a record's `y` moves
by `gravity * 16`; an emission is due whenever `time <= T` (no deadline is tested, so a plume emits every 5 ticks for the whole
match); it is never finished; its records are drawn with no sight test. **[V]** through the draw counts: a vent's plume of `commander-respawn` (made at tick 0 by the load) keeps emitting every 5 ticks through tick 360, though a lifetime of 150 ticks is in its definition, and the stored counts of 25 scenarios with plumes follow only that rule. The plume records' positions are checked by `view-fog-edges` from frame 25 **[V]**.

#### 4.D.4.5 Nano beams

A beam made at tick `T` from a source box `(a1, b1)` to a destination box `(a2, b2)` (a point `O` is the box `(O, O)`) has deadline
`T + 1`. For each end the module computes, for x, y, z separately, with `d = b - a`, the products and quotients in 32-bit
integers and the quotient truncating toward zero:

    start  = a + d * 4 / 11
    extent = (a + d * 7 / 11) - start

(only the middle part of a box is used, from 4/11 to 7/11 of each side).

An **emission** at tick `T` makes five particles, `i` = 0 to 4. Each draws six numbers in this order: its position's x, y, z,
then its target's x, y, z, each `scale(extent) + start` of its end's segment (position from the source, target from the
destination). Then, with `vel = target - position` (32-bit):

- `len` = the length of `vel`: x, y, z converted to single-precision floats (rounded to nearest), then their squares, their sum
  and the square root in double precision, truncated to an integer. **[V]** In `skirmish4-long`, frame 22212 (tick 22209), the
  fourth particle (`i` 3) of the first emission of the first beam made at tick 22206 has `vel` `(-1404297, 9151668, 4922000)`: the sum of
  its squares is exactly 109951161246433 and its square root 10485759.9, so `len` is 10485759 and `s` is 39. In single precision
  the same sum would be 10485760 squared, `len` 10485760 and `s` 40, and the particle's `fill` would be one row higher than
  stored. It is the one of the 630 nano `fill` items of that frame that the two rules separate (they differ in `len` by 1 for 95
  of the 630);
- `s`: take the 64-bit product `len * 65536`, divide it by 0x40000 (262144), truncating, keep the low 32 bits of the quotient (which is `len / 4`
  truncated) and read its high 16 bits as a signed 16-bit number. For every `len` below 2^31 that is `floor(len / 262144)`, 0 to 8191, with no
  wrap (the product is not taken in 32 bits: `len` 3694268 gives `s` 14, E7); it is the number of ticks the particle takes at 4 world units a tick;
- when `s` is 0 the particle is not made (its six numbers were drawn all the same);
- otherwise `vel` is divided by `s` component by component, the particle's end tick is `T + s`, and its colour value is
  `0xa1 + (i mod 7)` (`i` counts the particles not made too).

A beam emits at its creation tick and at the next tick (`time = T + 1` after each emission, due while `time <= deadline` and
`time <= T`): 60 draws in all.

*Update* at tick `T`: each particle in order moves by `vel`; its colour value `v` steps: with `n = (v & 15) + 1`, and `n` replaced by
1 when it is 8 or more, the low four bits of `v` become `n` (the high bits stay, so the values run 161, 162, ..., 167, 161); and the
particle is removed when `T` is above its end tick. Then the emission when due. The beam is finished when it has no particle.

*Draw*, per particle in sight (4.D.4.9), the `fill` on `screen`

    x0 = s16(whole(pos.x) - s16(scrollX)) + 128
    y0 = s16(whole(pos.z) - s16(scrollY)) - (whole(pos.y) >> 1) + 32
    fill x0 y0 x0+2 y0+2 <colour value>

The colour value is 161 to 167. **[V]** every 2 by 2 `fill` with a colour of 161 to 167 of the 14 lists of `reference-traces-v80` (only `combat-deaths`,
`orders-factory` and `ui-scroll-groups` hold any) is reproduced in position and colour, each frame's items in order, from the events
(a `fill` whose 2 by 2 area is outside the view is no item; no particle of those lists separates the double-precision length from a
single-precision one, so they hold under either); the reverse beam (kind 4) occurs in 9 of the 110 recordings of `reference-traces-v80`, none with a list in it,
so there only its draw counts are checked; `view-fleet` and `view-acid-plants` check its items.
In `orders-factory` a builder starts a beam at tick 53: the stored `view` count rises by 30 at tick 53 (one emission) and by 60 at each
tick from 54 to 75 (the second emission of the beam before and the first of the new one); the list's frame of tick 53 holds
exactly 5 such fills with the colours 162 to 166 (the colours 161 to 165 of the first emission, stepped once by the
tick that made them) and each later frame holds 10 more (ticks 54 to 66), as the 2 emissions of 5 that each tick adds.

#### 4.D.4.6 Teleport sparks

Made at tick `T` from `A` to `B` with lifetime 30 (the event's argument 6): deadline `T + 30`; `dir = B - A` (32-bit); `dist` the
length of `dir` as in 4.D.4.5; `step` as `s` of 4.D.4.5 with 327680 in place of 0x40000 (`floor(dist / 327680)`, the ticks at 5 world units a
tick); `dir` is divided by `step` component by component, truncating toward zero. A `step` of 0 (a destination less than 5 world units from `A`) is not
defined by the stored data: no stored teleport has one. The module must not fault: it makes no system for such an event, draws no number and no item for it. The system
emits at creation and then every 10 ticks while `time <= deadline` (`time = T + 10`).

An emission adds a spark at `A`, end tick `T + step`, frame `scale(19)` (one draw). The 19 here and in 4.D.4.7 is one less than the
frame count of the entry `flamestream`, 20 in the stock `anims/fx.gaf`: sparks and flames never show its last frame. Each tick a spark moves by `dir`, its frame
becomes `(frame + 1) mod 19`, and it is removed when `T` is above its end tick. Draw, in sight:
`sprite_blend anims/fx.gaf:flamestream:<frame>` at

    x = s16(whole(pos.x) - s16(scrollX) + 128)
    y = s16(whole(pos.z) - (whole(pos.y) >> 1) - s16(scrollY) + 32)

**[S]**

#### 4.D.4.7 Thrust flames

Made at tick `T` from `A` to `B` with period `p` and lifetime `l`: deadline `T + l`; `step` is `B - A` with each component
`(c * g) >> 16` (64-bit product, arithmetic shift) for `g = floor(2^32 / (l * 65536))`; one emission at creation and one at each
tick through the deadline (`time = T + 1` after each, due while `time <= deadline` and `time <= T`).

An emission adds a particle at `A`, frame 0, tick counter 0, end tick = the deadline. Each tick a particle moves by `step`, its
counter becomes `(counter + 1) mod p` and when that is 0 its frame becomes `(frame + 1) mod 19`; it is removed when `T` is above its end tick.
Draw, in sight: `sprite_blend anims/fx.gaf:flamestream:<frame>` at the position of 4.D.4.6. List 7 (events) or 9 (trails).

The flame of an exploded piece (4.D.6.3) is a thrust system from a point to itself (so `step` is 0), period 1, lifetime
`scale(3) + 1`. A flame made by a frame's drawing is drawn in that frame with its first particle at frame 0, and after the next
tick with two particles, the older at frame 1 and the newer at frame 0, at one position **[V]** (E5).

#### 4.D.4.8 Wakes and bubbles

Made at tick `T` from `A` to `B` with period `p`, lifetime 1 (deadline `T + 1`): `dir = B - A`; `n = (length(dir) * 0x20000) >> 16`
with the length from double-precision squares truncated (the product in 64 bits, so `n` is twice the length); `dir` components become `(c * g) >> 16`
(64-bit) for `g = floor(2^32 / n)`, kept as a 32-bit number. An `n` of 0 (the truncated length of the 16.16 difference of `A` and `B` is 0) is not defined by the stored data: the module makes no system for such an event and draws nothing for it; two emissions as for a beam (at `T` and `T + 1`).

An emission adds a particle at `A` with the whole part (the high 16 bits) of x, then y, then z changed by `scale(7) - 3`
(three draws in that order, wrapping in 16 bits), end tick `T + 6 * p`, counter 0, and a colour value: a wake starts at 0x61
and steps +1, bubbles start at 0x67 and step -1. Each tick a particle moves by `dir`; its counter becomes `(counter + 1) mod p`;
when that is 0 its value changes by its step, from above 0x67 to 0x61 and from below 0x61 to 0x67. It is removed when `T` is
above its end tick, or when the ground height at its position is not below `seaLevel`. The ground height at `(px, pz)` (the high
16 bits of the position's x and z) is the map's: with `cx = px >> 4`, `cz = pz >> 4`, `xf = px & 15`, `zf = pz & 15`, the four
cell heights `a, b` (row `cz`, columns `cx`, `cx + 1`) and `e, f` (row `cz + 1`), `r1 = a + xf * (b - a) / 16`,
`height = r1 + zf * ((e + xf * (f - e) / 16) - r1) / 16`, every division truncating toward zero, and -1 when `cx`, `cx + 1`, `cz`
or `cz + 1` is outside the map (`mapWidth`, `mapHeight`); the cell heights are the height bytes of the map file (4.B.9). A wake system
whose particles were all removed by the step of its creation tick has none at the next tick and so makes no second emission. Draw, in sight:
`fill x0 y0 x0+2 y0+2 <value>` as 4.D.4.5. List 2 (wakes) or 7 (bubbles). **[V]** through the draw counts: in `units-transport` 16 wakes are made at tick 3449 (32 records of the events), the ground under each is not below `seaLevel`, and the stored count at
tick 3450 holds none of their second emissions (48 numbers fewer than without the map), and `mission-radius` and `mission-capture` hold wakes and bubbles; the items
(positions and colours) are checked by `view-fleet` **[V]**.

#### 4.D.4.9 Sight

A record or particle that tests sight is drawn only when its position is in sight (`B-Sight`) with the cell taken on the whole parts of
its coordinates: column `whole(x) >> 5`, row: `whole(z) - (whole(y) >> 1)` divided by 32 and rounded down, and a cell outside the grid is not in sight. The
draws that apply it: smoke records, nano particles, teleport sparks, thrust particles, wake and bubble particles. The draws that
do not: timed plume records; projectiles (the view's `projectiles` already holds only the shots in sight); explosions, debris and
exploded pieces (only the fog over their cell hides them, areas A and B).

The sight test is no test of the view: a record in sight and outside it asks for its draw like any other, and a draw whose picture
lies outside the clip rectangle is no item (`kit:docs/display-log.md`, "Draws that change no pixel") **[S]**. A system's draws of the
view stream do not depend on either: in `frontend-endgame` frame 305 the one smoke record (list 9, at the world position 400 86
1264, the scroll being 2520 5) is out of sight and far outside the view, so it adds no item, and its creation's draw is in the
count of tick 30 **[V]** (the count; and a list of that run whose digests equal `kit:reference/display/frontend-endgame.txt` has no
`smoke 1` item in frame 305).

### 4.D.5 Projectiles

`PlayerView.projectiles` holds the shots in sight whose burst has begun (`kit:docs/view.md`, "Projectiles"). The module draws every
row, in the order of the rows, after list 6 and before the explosions (the frame order of area A), and tests no sight of its own.
A row is drawn whether or not its position is inside the camera's rectangle: what is outside draws no pixel, and an item whose
area is the clip rectangle (`projectile`) is in the list all the same **[V]** (E2: a missile 2400 pixels left of the view).

For each row the module reads the weapon definition whose `ID` key is `weaponIndex` (a record of `weapons/*.tdf`; no two stock
records share an `ID`): `rendertype` (integer, 0 if absent: the
**shot kind**), `color`, `color2`, `model`, `propeller`, `weapontimer`; the lifetime in ticks is `trunc(weapontimer * 30)` as
an unsigned 16-bit number. From the row: `x y z`, `startX startY startZ`, `rotX rotY rotZ`, `propellerSpin`, `groundY` (read as
unsigned 16-bit), `spawnTick`, `time`. **`time` is the tick at which the shot's flight ends, an absolute tick, not an age** (a shot
fired at tick 114 with a 31-tick flight has `time` 145) **[V]**. With `scrollX`, `scrollY` the camera's:

    off.x = x - (scrollX << 16)     off.y = y     off.z = z - (scrollY << 16)        (32-bit wrapping)
    sx = whole(off.x) + 128         sy = whole(off.z) - (whole(y) >> 1) + 32
    shadow_sy = whole(off.z) - (groundY >> 1) + 32

`shadow` is frame 0 of the entry `shadow` of `anims/fx.gaf` (the picture `anims/fx.gaf:shadow:0`). The shot kinds the 128
recordings of `reference-traces-v85` reach are 0, 1 and 3 to 7 (rows: 7526 of kind 0 in 27 scenarios, 22929 of kind 1 in 17,
324 of kind 3 in 8, 53932 of kind 4 in 13, 2475 of kind 5 in 3, 1608 of kind 6 in 2, 42 of kind 7 in 2); a shot kind above 7
draws nothing. The row's `owner` and `attackerOwner` are not read by this area (the minimap's, area E).

Every `Projectile` call below passes `hasTurn` 1.

| Shot kind | Items, in order |
| --- | --- |
| 0 (a beam) | `c1 = UiColour[color]` and `c2 = UiColour[color2]`, `UiColour` the table of area A (4.A, "UiColour") taken over all 256 entries: entry `n` is the palette index nearest to entry `n` of `palettes/guipal.pal` by the same rule (`color` and `color2` are read as unsigned bytes; the stock beams' pairs 232 and 234, 208 and 0, 96 and 98, 209 and 211 give 212 and 180, 179, 250 and 250, 179 and 21). The ends are `(x1, y1) = (whole(x) - s16(scrollX) + 128, whole(z) - (whole(y) >> 1) - s16(scrollY) + 32)` and `(x2, y2)` the same from `startX startY startZ`. With `color2` 0: one `line x1 y1 x2 y2 c1`. Otherwise, if the horizontal span `|x1 - x2|` exceeds the vertical span `|y1 - y2|`: when `x1 > x2` the two ends swap, then `line x1 y1-1 x2 y2-1 c2`, then `line x1 y1 x2 y2 c1`; else: when `y1 > y2` the ends swap, then `line x1-1 y1 x2+1 y2 c2`, then `line x1 y1 x2 y2 c1`. **[V]** (every branch, `view-acid-plants` from frame 40) |
| 1 (a missile) | `sprite_blend anims/fx.gaf:shadow:0` at `(sx, shadow_sy)`; a `projectile` item for the root object of the 3DO model `model` (piece name `<model>:<name of the file's root object>`), offset `off.x off.y off.z`, angles `(rotZ, rotY + 0x8000, rotX + 0x8000)` each as a signed 16-bit number; then, when the root object has a child object and `time > frame.tick`, a second `projectile` item for its first child, the one object the root's child offset in the file names (named `<model>:<child's name>`; no item is made for that child's later siblings, for its own children or for the root's siblings: of `prop1` and `prop2` of the stock model `advtorpedo` only `prop1` is drawn **[S]**), the same offset, the same angles but with `propellerSpin` as the first angle when `propeller` is 1. **[V]** (E2) |
| 2 (a lens) | the point `(whole(x) - s16(scrollX) + 128, whole(z) - (whole(y) >> 1) - s16(scrollY) + 32)`; when it is not in the view (4.D.6) **no further row of the frame is drawn**; else a `lens` item of the game's lens picture at that point. **[S]** No match of the stock data uses one. |
| 3 | `sprite_blend anims/fx.gaf:shadow:0` at `(sx, shadow_sy)`, then a `projectile` item for the root object with offset `off` and `ax`, `ay`, `az` 0 (3.1c never sets this shot's turn; the stored lists hold `0 0 0`, `kit:docs/display-log.md`). **[V]** (`view-mars-burn`) |
| 4 (a shell) | nothing when `color` is 255 or more. Else `sprite_blend anims/fx.gaf:shadow:0` at `(sx, shadow_sy)`; then, when `color` is 0 to 4, the entry `cannonshell`, `plasmasm`, `plasmamd`, `ultrashell` or `plasmasm` of `anims/fx.gaf` (a larger `color` picks none): a `sprite` of its frame `(frame.tick - spawnTick) mod n` (`n` the entry's frame count) at `(sx, whole(off.z) - (whole(y) >> 1) + 32)`. **[V]** colours 0 and 2 (`view-fleet` frames 32 and 70) and 1 (`view-los-off-shots` from frame 50), the others **[S]** |
| 5 (a flame) | `n` = the frame count of the entry `flamestream` of `anims/fx.gaf`, 20 in the stock file (all 20 can show here, unlike the sparks of 4.D.4.6); `fr = n - ((time - frame.tick) * n) / lifetime` (integer division toward zero; a lifetime of 0 is not defined by the stored data: the module draws no item for that row). When `0 <= fr < n`: `sprite_blend anims/fx.gaf:flamestream:<fr>` at `(whole(x) - s16(scrollX) + 128, whole(z) - (whole(y) >> 1) - s16(scrollY) + 32)`. **[V]** (`view-mars-burn` from frame 17; no stored row has `fr >= n` or a lifetime of 0, **[S]**) |
| 6 (a bomb) | `sprite_blend anims/fx.gaf:shadow:0` at `(sx, shadow_sy)`, then a `projectile` item for the root object, offset `off`, angles `(rotZ, rotY, rotX)`. **[V]** (`view-fleet` from frame 305) |
| 7 (lightning) | below. **[V]** (`view-fleet` from frame 39; a bolt whose `seg` is 0, **[S]**) |

*Lightning (shot kind 7).* `c = UiColour[color]` as for kind 0. `d = (x, y, z) - (startX, startY, startZ)` (32-bit);
`len` is the length of `d` (double-precision squares, truncated); `seg = len * 65536 / 0x50000` as a 32-bit number, and
`n = seg >> 16` read as signed 16-bit. When `seg` is 0 nothing is drawn and nothing drawn from the stream. Otherwise each
component of `d` becomes `d * 65536 / seg` (64-bit, truncating toward zero), and the bolt is drawn **twice**: in each pass, for each of `n` segments: point `k` (k = 1 .. n) is the start point plus `k * d`, then three draws are added to the whole parts of its x, y, z (`scale(11) - 5` each, in that order, wrapping in 16 bits); segment `k` is the line from the jittered point `k - 1` (point 0 is the start point, unjittered) to the jittered point `k`, with the ends at `(whole(a.x) - s16(scrollX) + 128, whole(a.z) - (whole(a.y) >> 1) - s16(scrollY) + 32)` and the same for `b`, of colour `c`. That is `2 * n` lines and `6 * n` draws for each such row in each frame drawn.

The draws of a frame are made in the order of the rows and of the items above.

### 4.D.6 Explosions, debris and exploded pieces

`debris` and `explodedPieces` are drawn by one pass after the projectiles (frame order of area A). For a record at `(px, py, pz)`
(16.16 fixed point) and the camera `(scrollX, scrollY)`:

    off.x = px - (scrollX << 16)     off.y = py     off.z = pz - (scrollY << 16)        (32-bit wrapping)
    x = whole(off.x) + 128           y = whole(off.z) - (whole(py) >> 1) + 32

"The point is in the view" means `128 <= x <= width - 1` and `32 <= y <= height - 33` (both ends included; `width`, `height` of `PresentationLoad`: 639 and 447 for the
640 by 480 display) **[V]** for the top and right edges (exploded pieces of `view-acid-plants`, frames 149 and 160) and for
the bottom edge to within two pixels (pieces of `view-overlays` are listed down to `y` 446, frame 198, and left out from 449,
frame 199; of `view-acid-plants` down to 445 and from 451), **[S]** for the left edge, the bottom edge's exact pixel and
explosion records (7.U.D). The pass is, in this order:

1. the exploded pieces, in the order of `explodedPieces` (4.D.6.3);
2. for each `debris` row in order, when its point is in the view and `shadowSprite` is not 0xffff: one `sprite_shadow` of the
   shadow picture `(shadowSprite, shadowFrame)` (4.D.6.4) at `(x, y)` **[V]**;
3. for each `debris` row in order, when its point is in the view: when `vertexCount` is not 0 a `shard` item (4.D.6.2), then
   when `sprite` is not 0xffff a `sprite` of the explosion picture (4.D.6.1) at `(x, y)` **[V]**.

**[V]** `combat-deaths`, every frame of its stored list: every `debris`, `sprite_shadow`, `shard` and
explosion `sprite` of the pass, in order ; `commander-death`, 250 frames: the sprites and
shadows (the shadow pictures drawn from the `crtSeed` of the load: 1402 and 1434).

#### 4.D.6.1 Explosion records

`ViewDebris.sprite` is an index of the sprite catalogue of `kit:docs/view.md`. The picture is `<file>:<entry>:<frame>` with `frame` =
`ViewDebris.frame` and the entry spelled as the GAF file spells it:

| Index | File and entry |
| --- | --- |
| 0 | `anims/fx.gaf`, `H2oBoom2` |
| 1 | `anims/fx.gaf`, `lavasplash` |
| 2 | `anims/fx.gaf`, `flamestream` |
| 3 | `anims/fx.gaf`, `Explosion` |
| 4 to 7 | `anims/fx.gaf`, `Explode2`, `Explode3`, `Explode4`, `Explode5` |
| 8 | `anims/fx.gaf`, `Nuke1` |
| `9 + 2w` | the splash of weapon `w`: with the map's `.ota` key `lavaworld` not 0 the file `anims/<lavaexplosiongaf>.gaf`, the entry `lavaexplosionart`; else `anims/<waterexplosiongaf>.gaf`, the entry `waterexplosionart` (keys of the weapon's TDF record) |
| `10 + 2w` | the explosion of weapon `w`: the file `anims/<explosiongaf>.gaf`, the entry `explosionart` |

An entry is found by name without regard to case, and written as the file spells it (`CommBoom` for the key `commboom`). `w` is
`(index - 9) / 2` rounded down, and is a weapon `ID`, the numbering of `ViewProjectile.weaponIndex` (4.D.5); of several weapons
with one animation the view names one, and each gives the same picture. The item is a `sprite` (not blended). **[V]** indices 3 to 7 (`combat-deaths`) and 254 (`commander-death`: weapon 122,
file `anims/commboom.gaf`, entry `CommBoom`); the indices 0, 15 and 462 occur in other recordings and in none of the 30 lists, nor in the 18 recordings that `reference-traces-v81` to `v85` add; index 25 is checked by `view-fleet`
(`anims/fx.gaf`, `h2oboom1`). Indices 1, 2 and 8 occur in none.

#### 4.D.6.2 Debris with a model: `shard`

A `debris` row with a model (`vertexCount` not 0) is a broken-off face of a unit's model, made into a box: its `vertexCount` is
8 **[V]** (all 290374 such rows of the views of the recordings of `reference-traces-v80`, a row counted in every frame that holds it). Its `shard` item has: the face field; `ox oy oz` =
`off.x`, `py`, `off.z`; the angles `rotX rotY rotZ` of the row in that order; the eight vertices
`debrisVertices[firstVertex .. firstVertex + 8)`, each written `x,y,z` as stored (the module does no rotation).

The face field: the faces `debrisFaces[firstFace + k]` for `k = 0 .. faceCount - 1` in order; the first face that is of kind `VIEW_FACE_FILLED` or `VIEW_FACE_TEXTURED` decides: a filled face gives `#<colour>`, a textured face gives the picture
`<file>:<name>:<frame>`, with `<name>` the name of `textures[face.texture]`, `<frame>` the face's `frame` and `<file>` the path
(`textures/<file>.gaf`) of the GAF file that holds that entry, found as a model's texture is; a face of kind `VIEW_FACE_NONE` is
skipped. **[V]** all 616 shards of `combat-deaths`.

In the `Shard` call the offset and angle arguments are the item's six fields, and `corners` is the 24 integers `x y z` of the eight
vertices in order. A textured face: `picture` the name above and `colour` 0, which the item does not hold. A filled face: `picture` null
(address 0) and `colour` the face's `colour` **[S]** (in each of those 290374 rows of `reference-traces-v80` a textured face with a texture decides). A row
with neither a filled face nor a textured face with a texture has no face field to give: 3.1c lists such a shard with the face
`-`, which `Shard` cannot express, and the module makes no `Shard` for it (a gap, [GAP-D12]; no stored row is one).

#### 4.D.6.3 Exploded pieces

These are made at stage 11 of 4.A.2, in the pass of 4.D.6: after particle layer 6 and after all the projectiles (so after every
lightning draw of the frame), and before particle layer 7. A row's smoke, flame and `debris` item come before the next row's; all
pieces come before the `debris` rows. With "draw the objects" 0 none is made.

Each frame drawn does, for each `explodedPieces` row in order:

1. when `trail` has the bit `VIEW_TRAIL_SMOKE` (1): a smoke system at the piece's position `(x, y, z)` with frame limit 0, emit period 1, hold 0 (7), lifetime
   0, animation `smoke 1`, in list 9 (4.D.4.3): one draw;
2. when `trail` has the bit `VIEW_TRAIL_FIRE` (2), after 1: a flame in list 9. Its point is a copy of the piece's position in which
   x, then y, then z each have `scale(3) - 1` added to the high 16 bits (three draws in that order, wrapping in 16 bits); the low 16
   bits of each stay as the piece's (the flame does not move and its draw reads only the high 16 bits, so no item depends on them).
   The flame is a thrust system from that point to itself, period 1, lifetime `scale(3) + 1` (a fourth draw) (4.D.4.7). A piece with
   both bits draws both (every stored piece with a trail has `trail` 3); a piece with `trail` 0 makes neither **[V]**
   (the 165594 stored piece rows of `reference-traces-v80` have `trail` 0 in 37883 and 3 in 127711, the single bits are **[S]**);
3. when the piece's point is in the view: a `debris` item: the piece name `<model>:<piece>`, `colour` = `players[owner].color`, `ox oy oz` = `off.x`, `py`, `off.z`,
   angles `(rotZ, rotY, rotX)`. `<model>` is the model name (the `model` field of 4.C.3) of the definition that the row's `unitDefIndex` names in the unit
definition table, built from the game's files as 4.C.3 says ("From `unitDefIndex` to the definition", the same numbering as
`ViewUnit.unitDefIndex`), and `<piece>` the 3DO name of the
   piece number `piece`, from 0, of that definition's pose list (4.C.3a), written as a piece name is in a `projectile` item (a space is `%20`). `unitDefIndex`
   is the definition of the unit the piece broke off, for as long as the row lasts, whatever has become of that unit or of its number since (`kit:docs/view.md`,
   "Explosions and debris"); no piece of a match has 0 (none of the 165594 stored rows of `reference-traces-v80` does), and the module reads no row of `PlayerView.units` to name the piece. **[V]** (all 143 `debris` items of
   the 14 lists of `reference-traces-v80`, every field: `combat-deaths`, `armsolar:dish1` to `armsolar:dish4`; no other of those lists holds one.
   `view-acid-plants`, `view-follow-structure` and `view-overlays` hold 1886 more: 7.U.D).

The creations (1, 2) are made whether or not the piece is in the view. The piece's own faces are drawn by the rasteriser (no
other item). The systems made are drawn by list 9 in the same frame, so the first frame shows the smoke at the piece's position,
undrifted **[V]**.

#### 4.D.6.4 The shadow pictures of the explosions

`ViewDebris.shadowSprite` is 0, 1 or 2 (the shadow catalogue of `kit:docs/view.md`) and `shadowFrame` the frame. The three animations
are pictures the module makes once, at the match's set up, from a second number generator, the one of 4.D.2 (the same state update and the same output `(state >> 16) & 0x7fff`)
but seeded with `PresentationLoad.crtSeed`: its first draw is the first draw of this construction, and the draws of 4.D.6.4's pictures
are the first 391606 draws of it, in the order below (the generator is used by nothing else of this chapter). They are made frame by frame, animation 0 first:

| Animation | Frames | Size of frame `i` |
| --- | --- | --- |
| 0 | 12 | `64 - 4 * i` |
| 1 | 15 | `128 - 7 * i` |
| 2 | 15 | `200 - 11 * i` |

A frame of size `S` is a square picture, origin offset `(S / 2, S / 2)` (integer division), transparent index 255, made row by
row (`y` = 0 to `S - 1`), column by column (`x` = 0 to `S - 1`):

    half = S / 2                          (integer division, then a double)
    dy = half - y;   dy2 = 1.33 * (dy * dy)              (doubles)
    dx = half - x
    n  = scale(10)                        (one draw, for every pixel, in this order)
    d  = sqrt(dy2 + (dx * dx)) + (double)n
    v  = trunc(32.0 * (d / half)) & 0xff
    c  = (32 - v) & 0xff
    pixel = 255 when c >= 0x22;  0x6e when c >= 0x20;  else (c + 0x4f) & 0xff

The module gives the host each of these pictures with `Picture(name, S, S, S / 2, S / 2, 255, pixels)`, before the first item that
names it, and `name` is the whole name the list spells, `@ExplosionFrame:<S>x<S>:<hash>`; `SpriteShadow` takes that same string. The
hash is `HB` of the `S * S` pixels, row by row (`kit:docs/display-log.md`, "Names"; `HB` is the hash of `kit:docs/trace-format.md`, section 3, applied once to the bytes: 8-byte little-endian words with the word step while at least 8 bytes remain, then the byte step for the rest). The item is `sprite_shadow`. **[V]** every `sprite_shadow` of
`combat-deaths` (`crtSeed` 1402) and `commander-death` (1434): names, hashes and positions.

### 4.D.7 Screen shake

State, all zero at a match start: `running` (a flag), `strength`, `counter`, `sumX`, `sumY` (signed 32-bit). The **shake
switch** turns this part off: with it off an event changes nothing. Only events read it: a shake that is running when it
is turned off runs out as before, with its draws and its offsets. It is on at the start of every stored run. The console
line `NoShake` (typed in the chat dialog, #1288) turns it over, without the debug keys; no control of an options screen
changes it, and a match start does not set it. 3.1c also sets it on whenever it reads its settings, at its start and again
from the menus, as when Skirmish is chosen on the single player menu (#1289), and sets the selection boxes on with it
(3.A) **[S]** (no stored run types `NoShake`).

*A `SIM_EVENT_SCREEN_SHAKE` event* (a kind of `events`; the recordings of `reference-traces-v80` hold 9614 of them) with arguments `(ax, ay, av)` as signed integers:

1. when `running` is false: `sumX = 0`, `sumY = 0`;
2. `strength = (strength + av) / 2`: the old `strength` and `av` are added first, and the sum is halved, truncating toward zero (it is
   not half of the old `strength` with `av` added to it);
3. `counter = strength` (the new value);
4. `sumX += ax`, `sumY += ay`;
5. when `strength > 0`: `running` becomes true.

So two events `(32, 32, 60)` on a `strength` of 0 give `strength` 30 and then `(30 + 60) / 2` = 45, with `counter` 45 and the sums
`(64, 64)`; an event `(0, 0, 0)` after them gives `strength` and `counter` 22 and leaves the sums while the shake runs.

*The step* of a tick, after the camera follows (4.D.1): when `running`: if `counter > 0`, `dx = sumX * counter / strength` and
`dy = sumY * counter / strength` (32-bit products, division toward zero), two draws `r1` then `r2` (their place among the tick's
other draws: 4.D.2.1), `rx = (r1 * dx) / 32768 -
dx / 2` and `ry = (r2 * dy) / 32768 - dy / 2` (64-bit products, divisions toward zero), `scrollX += rx`, `scrollY += ry`,
`counter` drops by 1; otherwise `running` becomes false (`strength`, `sumX` and `sumY` keep their values: the next event halves
that `strength` together with its own `av`, and clears the sums by step 1).

The offset goes into the camera's scroll, which area E clamps; nothing takes it out but the camera's approach to its target.
**[V]** the draws: `commander-death`, ticks 182 to 211: an event with `av` 60 makes `strength` 30, so 30 ticks of 2 draws, and the
positions of the smoke over those ticks include the shake in the scroll (E3). The scroll values themselves are area E's.

### 4.D.8 What area A needs of the order

The items of this chapter come in this order in a frame (area A has the exact placement and the layers): lists 0, 1 and 2, then
the features of the first pass, then lists 3 and 4, then the units that draw first (`ViewUnit.ground` 1) with the features
that draw over them, then list 5, then (in a whole-battle frame) list 6, the projectiles (4.D.5), the explosions (4.D.6, with the
creation of the exploded pieces' smoke and flames), list 7, the units that draw over the projectiles, list 8, the group digits and
health bars, list 9, and the fog. The relations that matter to a number: a frame's own creations (4.D.6.3) are made before list
9 is drawn in the same frame, and list 9 is drawn after every unit.

#### 4.D.P Pointers of chapter 4.D

- **Area A:** the frame order of lists 0 to 9, the projectiles and the explosions (4.D.4.1, 4.D.8); whole-battle frames; the
  `terrain` item's scroll as the camera; the visible list (4.A.2.1), which says whether a unit that speaks is on the screen (4.D.1).
- **Area B (`B-Sight`):** the sight test of every particle draw named in 4.D.4.9 (the cell: whole parts, column `>> 5`, row
  `whole(z) - (whole(y) >> 1)` divided by 32 and rounded down, a cell outside the grid is not in sight); this area applies it to smoke, nano, teleport, thrust and wake
  records and not to timed plumes; the fog over an explosion is A's and B's.
- **Area E:** the scroll the shake changes (4.D.7); the shake step follows the camera's approach in the same tick; the wind
  values come from the view; the shake offset is part of the scroll area E publishes.
- **#1290:** the sounds of the events of 4.D.3, and the draws of a speech line (4.D.2.1): the first draws of a frame, before its first tick's events; the
  draws of `SIM_EVENT_FORCES_DESTROYED` and `SIM_EVENT_PLAYER_LEFT` are made at their place among the events (this area's order).
- **#1288:** the console line `NoShake`; the message-log lines of the events named at the end of 4.D.3; the `Console` and selection kinds.
- **#1289:** the menus' draws.
- **Provides:** the draw count to `InterfaceCalls.View`; the shake state (through the scroll) to E; the picture `@ExplosionFrame`
  (4.D.6.4) to any frame that draws explosions.

### 4.E Chapter E: the camera and the minimap

What the area draws or records:

- **The camera** has no item of its own. Its two numbers, `scrollX` and `scrollY`, are the `sx sy` of the `terrain` item and the
  origin of every world item (`battle` scope), the origin of the minimap's view rectangle (`interface`), and the values of the
  UI log's `scroll` record (`Scroll`, `interface` calls). A camera that is wrong by one pixel moves every world item.
- **The minimap's picture** is the items on the targets `RADAR PICTURE`, `RADAR MAPPED` and `RADAR FINAL` and the two items on
  `screen` at `0 36 126 89` (`interface` scope): none is in the `battle` scope, and all are specified here because the issue wants
  the picture exact. They are checked below against the 14 lists of `reference-traces-v80`, frame by frame.

Words used below, defined once (the first four are area A's, repeated so that this chapter reads alone):

- **`>>`** is an arithmetic shift of a 32-bit signed value, **`/`** truncates toward zero, **`s16(v)`** is the low 16 bits of `v` read as a
  signed number, **`whole(v)`** is `s16(v >> 16)`, the whole part of a 16.16 value (area A's definitions).
- **View rectangle**: the battle view `128 32 640 448`, `VW = 512` wide and `VH = 416` high. **Half view**: `HX = VW / 2 = 256`,
  `HY = VH / 2 = 208`. At 1024 by 768 and 1600 by 1200 `VW` and `VH` are `W - 128` and `H - 64`, and the camera's `HX` and `HY` are their plain halves, `VW / 2` and `VH / 2` (not rounded to cells as the positional sound's are, 4.A.10's sounds bullet): 448 and 352 at 1024 by 768, 736 and 568 at 1600 by 1200 (the camera at another size is Unrecorded: no stored scenario of the five shows a camera that depends on `HY`).
- **`MW`, `MH`**: `PlayerView.mapWidth` and `mapHeight`, the map in cells of 16 pixels. **`MapW = PlayerView.playWidth`** and
  **`MapH = PlayerView.playHeight`** are the camera's world in pixels, taken from each frame's view: `16 MW - 32` and
  `16 MH - 128` as a match starts (the map less its unplayable edge), until the console's `+edge` command sets them.
  `MapW` and `MapH` are what the camera clamps to and what the minimap scales: every scroll limit of the stored data at 640 by 480
  is `MapW - 512` (3040 on The Pass, `MW` 224) and `MapH - 416` (1088, `MH` 102). In every stored first view `baseWidth` is `16 MW` and `baseHeight` `16 MH` (3584 and 1632 on The Pass, in pixels); `+edge` with two numbers sets
  `playWidth` and `playHeight` to `baseWidth` and `baseHeight` less them (`view-fog-edges`, `+edge 0 0`).
- **`UiColour[n]`**: area A's table of 16 palette indices (`0, 4, 2, 6, 213, 5, 203, 85, 90, 9, 233, 32, 211, 253, 194, 255`).
- **`blink(t)`**: the minimap's blink phase of tick `t`, defined in 4.E.12.
- **Radar event**, **snapshot**: 4.E.9.
- **Tick**, **step**: the game ticks run since the frame before are the frame's `steps` (`kit:docs/display-log.md`, "Frames"). Every
  stored frame that has a view has `steps` 1 except the 60 paused frames of `ui-dialogs`, frames 214 to 218 of `view-overlays`,
  170 to 174 of `view-pause-pieces` and 25 to 51 of `view-shadow-again` (`steps` 0), and the 39 of `view-steps` and 86 of `view-steps-pieces` (`steps` 3); the rules are stated
  for any `steps`. For the camera nothing stored checks several steps: neither of the two has a `scroll` record after its first (E-U25).

### 4.E.1 The camera: state and the world to screen mapping

State (kept by the module, see "State" below): `scroll = (scrollX, scrollY)`, the **target** `(targetX, targetY)` the camera moves to,
the **follow** state (4.E.4), the **shake** state (4.E.5), four **saved positions** (4.E.6), and the drag flags (4.E.6). All are
32-bit signed integers (the follow position holds 16.16 values). `scroll` and the target are in pixels of the map: the world
point whose whole coordinates are `(scrollX, scrollY)` is at the top left corner `(128, 32)` of the view rectangle.

The mapping of a world point `(wx, wy, wz)` (16.16 values, `wy` the height) to the screen, which every world item of the frame
uses and which the `terrain` item states:

    SX(wx)     = whole(wx) - scrollX + 128
    SY(wy, wz) = whole(wz) - (whole(wy) >> 1) - scrollY + 32

and the ground under a screen point `(a, b)` is, in the same axes, `x = a - 128 + scrollX`, `s = b - 32 + scrollY`, where
`s = whole(z) - (whole(y) >> 1)` is the "projected row" of a point of height `y` (4.E.8 turns it into `z` and the height).
Checked on all 53138 `model` items of the 30 lists: `x y` of each equals `SX(wx) SY(wy, wz)` with the `sx sy` of the same frame's
`terrain` item. The `terrain` item of a frame carries `(scrollX, scrollY)` as they are when the frame is drawn (4.E.7 says when
that is).

### 4.E.2 Clamping

`Clamp(x, y)` is: `x` is 0 when `x < 0`, else `MapW - VW` when `x > MapW - VW`; and `y` likewise with `MapH - VH`. The test is in
that order, so a map smaller than the view would give a negative limit (no stored view is: the smallest stored `MapW` is 1584 and `MapH` 532,
in `console-edge` after `+edge`).
Every place that sets the scroll clamps it, and the target is clamped wherever it is set from a position (4.E.4).

### 4.E.3 The start camera

The camera starts at the match's first tick (tick 1; for a match loaded from a saved game, the tick after the saved one). For a match from scratch the value that tick's step sees is the **start position** `(px, pz)`, in pixels, turned into
`Clamp(px - HX, pz - HY)`, with the target equal to the scroll; for a match loaded from a saved game it is `Clamp(cameraX, cameraZ)` (the table's first row). Which position is the start position depends on
`PlayerView.gameType`, read in the first frame that has a view (the match's first tick; in `view-steps` and `view-steps-pieces`, three ticks a frame,
that view is of tick 3, in frame 4, its commander has not moved, and the first `scroll` record agrees):

| `gameType` | `(px, pz)` |
|---|---|
| any, when `PresentationLoad.fromSave` is 1 | none: `scroll = Clamp(cameraX, cameraZ)`, the saved game's scroll clamped as it stands (no half view is taken off it), the target equal to the scroll and no follow state (`Place`, 4.E.7, with the saved scroll); the rows below are for a match from scratch. |
| 2 (skirmish) | `(whole(x), whole(z))` of the viewer's unit with the lowest `id` in the first view (its commander, at its start position; `y` is not used). |
| 1 (campaign mission) | the map's start position 0 (below), which is the viewer's whatever the slot. |
| 3 (multiplayer rules) | when the viewer's `ViewPlayer.unitsCreated` is 0 in the first view (the viewer only watches: such a player is given no commander): `scroll = (HX, HY)`, the target equal to it. Otherwise the position of the player `s`, the **last** slot (highest slot number) with `ViewPlayer.active` 1, `ViewPlayer.type` 1 and `unitsCreated` not 0: `(whole(x), whole(z))` of the unit of owner `s` with the lowest `id` in the first view when the view holds a unit of `s`, else the map's start position with number `s` (below). `ViewPlayer.watching`, the lobby's watch setting, is not read. With one human on this machine `s` is the viewer's own slot; **with several** (every human of a test-mode run is type 1) it is the last of them, not the viewer's (E-Q3). The view does not hold the start number the lobby gave a slot; it is `s` in every stored match (E-U18). |

The map's start positions are in the mission file `maps/<map name>.ota` (the map name and the file of 4.B.2: for a campaign mission the mission's own file, found from the menus' choice when the module started the match, whose start position 0 is the one `scroll 973 2224` of `frontend-endmission` comes from, and found by the name when the run began in the match), a TDF whose
record `GlobalHeader` holds the `[Schema <k>]` sections of 4.B.2, each with a `[specials]` list of `[special<j>]` records with `specialwhat`, `XPos`, `ZPos`. A record
whose `specialwhat` begins with `StartPos` (any case) is a start position with `(XPos, ZPos)` in pixels; its number is the
integer after `StartPos` minus 1, or, when no digit follows, 1, 2, ... in order of appearance among such bare records (counted
from the schema's first), minus 1. The section to use is the **one schema of the match**, the same that gives the mission's features (4.B.2, step 2):

- `gameType` 1: the types are tried in the order of the difficulty: difficulty 0 `Easy, Medium, Hard`; 1 `Medium, Easy, Hard`;
  2 `Hard, Medium, Easy` (the schema's key `type`, any case). The section is the **first** schema, in file order, of the first type
  of that order that any schema has. No player count enters. The difficulty is `PresentationLoad.difficulty`, or, for a match
  the module started from the menus, the `difficulty` of the `PresentationMatch` of its own `StartMatch`. (The 13 stored
  campaign scenarios have 0, twelve of them, and 2, `mission-victory`; start position 0 is the same in the three schemas of
  every stored mission, so their cameras do not tell the schemas apart.)
- `gameType` 3: with `players` one more than the index of the last `ViewPlayer` row with `active` 1 **and** `type` not 0 (the
  `p` of 4.B.2: an open slot has a row with `active` 1 and `type` 0), the schemas are taken in the order of the types
  `Network 1`, `Network 2`, `Network 3`, `Network 4`, in file order within a type, and a schema without a start position is
  passed over. The section is the **last**, in that order, whose count of start positions is `players`; when none has that
  count, the **first**, in that order, of those with the most. (`allied-victory`: `players` 4, the counts of `Metal Heck` are
  10, 3, 5 and 7, none is 4, so the schema with 10.)

(A skirmish takes its commander from the view, so it needs no schema for the camera; its schema, which 4.B.2 needs, is the one
the `gameType` 3 rule picks with `players` counted the same way.)

Checked on the first `scroll` record of the 125 scenarios that start a match from scratch, the two that start it from the
menus (`1 scroll 2512 0` on `Coast To Coast`) and the 13 campaign missions included: all equal. The two missions whose names are not their files' (4.B.2) agree too: in `mission-cc-skeeters` start position 0 of `EXP1CC01.ota` is `(464, 400)` in all three schemas, the map 480 by 480 cells (`MapW` 7648, `MapH` 7552), and the record is `1 scroll 208 192` (`464 - 256`, `400 - 208`), the same as in `frontend-cc-mission`, which starts that mission from the menus; in `mission-core-tanks` start position 0 of `CC01.ota` is `(703, 1358)`, the map 96 by 100 cells (`MapW` 1504, `MapH` 1472), and the record is `1 scroll 447 1056` (`703 - 256`, and `1358 - 208` = 1150 clamped to `1472 - 416`). A module that looks for `maps/<map name>.ota` finds no file for either, so no start position, and stays at `1 scroll 0 0`. Of the 7 scenarios of game
type 3, `s` is the viewer's slot in 5; in `allied-victory` (`s` 3) and `commander-respawn` (`s` 1) the first view holds no
unit of `s`, and the start position gives the record. (`ui-held-timers`, of `reference-traces-v87`, agrees too: game type 3,
`s` the viewer's slot 0, `1 scroll 2992 128`.) `load-midgame`,
`load-targets` and `load-camera` start from a saved game (`fromSave` 1): `cameraX cameraZ` 304 32, 304 32 and 2563 1088, equal to their first `scroll` records (`901 scroll 304 32`, `151 scroll 304 32`, `101 scroll 2563 1088`); all lie within the limits, so the clamp changes none of them (7.U.E).

The start camera is the *value after the first tick's step*, i.e. it still passes through 4.E.4 (a shake request of that tick would move it).

### 4.E.4 The per-tick step of the camera

Once for each tick of the frame, in tick order, after the tick's events have been taken (4.E.5: every shake request of the tick is
accumulated first) and before the tick's particles step (area D: the shake's two draws come before the particles' draws of
the same tick; the events of the tick draw before the shake, `view` count 7 to 11 at tick 182 of `commander-death`: two
draws of the explosion's events, then the shake's two), the camera steps:

1. **Follow position.** A *follow position* `P = (px, py, pz)` (16.16) is chosen:
   - **a held place or a followed shot first**: when the view says the camera holds the place a followed shot ended at, or follows a
     shot (`PlayerView.followHold`, `followShot`, `followX`, `followY`, `followZ`, view 3.2, `kit:docs/view.md`, "The world"), `P` is that
     point, by the rules 1 to 3 of `specs/presentation-interface.md` 4.10 (the held place of this tick's view; the held place of the tick
     before when its `followHold` was 1; the shot's position). The module keeps no pinned count, no pinned position and no weapon's hold time (E-U3);
   - else while a **followed unit** is set: when the unit is in `PlayerView.units` with flag `0x10000000` (alive) set, `P` is its
     `(x, y, z)`, a row with `VIEW_RELATION_UNSEEN` included (3.1c follows a unit while it lives, seen or not **[S]**); otherwise the followed unit is cleared and there is no `P` (Gap: the console's `control` can leave a living followed unit with no row, E-U27);
   - else there is no `P`.
2. When there is a `P`, the target becomes
   `Clamp(s16(px >> 16) - HX, s16((pz - (py >> 1)) >> 16) - HY)`: the 32-bit value `pz - (py >> 1)` (a 16.16 value; the height is
   halved *before* the whole part is taken, unlike `SY`), whole part, 16-bit signed.
3. Then, for the x axis and then the y axis independently: when `scroll` differs from the target on that axis, the scroll becomes `Approach(scroll, target)`:

       d = scroll - target
       d > 320   : scroll - 320
       d < -320  : scroll + 320
       otherwise : scroll - d / 2          (/ truncates toward zero: d = 1 or -1 leaves the scroll 1 pixel off)

4. **Shake** (4.E.5), which adds its offset to `scroll`.
5. `Clamp(scrollX, scrollY)` (the target is not touched).

The steps 2 to 5 are the same for a `P` of a held place or a shot as for one of a unit (`specs/presentation-interface.md` 4.10 and its example 7.20 work
`view-follow-held-shot`); with no followed unit, no shot and no hold the step is steps 3 to 5 only,
and while `scroll` equals the target and no shake runs it changes nothing.

The step runs for every tick, whether or not input moved the camera that frame (a frame of several steps: E-U25).

A match's end changes nothing in the camera: the frame with `matchEvent` `PRESENTATION_MATCH_ENDED` is stepped and drawn like
any other, and the frames after it have `steps` 0 and no view, so no tick steps the camera and they have no `terrain` item and
no `Scroll` record (checked on `frontend-endgame`: frame 305, of tick 30, draws the terrain at `2520 5` after a shake request of
that tick, with the record `30 scroll 2520 5`; frames 306 to 431 have no view).

### 4.E.5 Screen shake

A **shake request** `(ax, ay, av)` (three 32-bit signed integers) is each `SIM_EVENT_SCREEN_SHAKE` event of `PresentationFrameInput.events` (`kit:docs/sim-events.md`): `ax`, `ay` and `av` are its arguments 0, 1 and 2 as signed integers (`av` is
the weapon's shake duration in ticks, already converted; a detonation with no shake still makes an event, with 0, 0, 0). Requests of one tick are applied in the
order of their events, all before that tick's camera step (one that carries the tick before the frame's first, `tick - steps`,
raised between two frames, with the first tick's and ahead of them); 4.D.7 states the same machine from the event's side.

State: `running` (0 or 1), `strength`, `counter`, `sumX`, `sumY` (32-bit signed integers), all 0 at the match's start. A
request, when the shake switch is on (4.D.7: on at the start of every stored run, turned over by the console line
`NoShake`), does (also for a request of 0, 0, 0):

1. when `running` is 0: `sumX = 0` and `sumY = 0`;
2. `strength = (strength + av) / 2`: the old `strength` and `av` are added first, and **the sum** is halved, truncating toward zero;
3. `counter = strength` (the new value);
4. `sumX = sumX + ax`, `sumY = sumY + ay`;
5. when `strength > 0`: `running = 1`.

The shake in the camera step (4.E.4, step 4), when `running` is 1:

- when `counter > 0`: with `dx = sumX * counter / strength` and `dy = sumY * counter / strength` (32-bit products, `/` truncating),
  draw two numbers `r1`, then `r2`, from the view stream (`kit:docs/presentation-interface.md`, "the view stream is drawn from
  `viewSeed`"; a draw is `state = state * 214013 + 2531011` mod 2^32, the value `(state >> 16) & 0x7fff`, `state` starting at
  `viewSeed`; their place among the tick's other draws: 4.D.2.1), `r1` for x, and add
  `rx = (r1 * dx) / 32768 - dx / 2` to `scrollX` and `ry = (r2 * dy) / 32768 - dy / 2` to `scrollY` (`r1 * dx` and `r2 * dy` as
  64-bit products, every `/` truncating toward zero); then `counter = counter - 1`;
- otherwise (`counter` is 0 or less): `running = 0`, no draw. `strength`, `sumX` and `sumY` keep their values.

So with `strength` 0 before it, one request of `av` shakes `av / 2` ticks, the first with the full sums and each next with
`counter / strength` of them, and the tick after the last of them draws nothing. `strength` is **not** cleared when a shake ends
(only the sums restart, at the next request): that next request halves the old value together with its own `av`. Several
requests in one tick are applied one after another, each on the `strength` the one before left: two of `av` 60 on a `strength` of
0 leave `strength` 30, then `(30 + 60) / 2 = 45`, with `counter` 45, and their `ax`, `ay` add up. The offset goes into
`scroll` itself: it is not a separate offset, and the next tick's `Approach` (target unchanged) pulls the scroll back by halves
(E-Q5, E-Q6).

### 4.E.6 Input: what moves the camera

**Which frame handles an input.** An event of `PresentationFrameInput.inputs` listed in frame `F` is **handled by frame
`F + 1`**, except: every event listed in a frame of `steps` 0 is handled by it; and when the frame before `F` has a view and
`steps` 0, the events of `F`'s list made while the ticks were still stopped are handled by `F` too. Those made at `F`'s own
tick are handled by `F + 1`, as in a running match **[S]**. (Gap, E-U21) The frame input does not say which these are: the
module handles all of `F`'s events in `F`. No stored run tells the module's rule from 3.1c's: the events of such a list that
were made at `F`'s own tick change nothing, and in `ui-message-keys` frame 148 and `ui-score-panel` frame 298 the `mouse
left up` of the stop closes the menu in the frame that lists it. The frame that handles an event takes mouse input in at its start, before it reads its mouse
event (below) and before its first tick step, and acts on a key after its last tick step, at most one key a frame ("The key queue" below); a frame with no tick handles
its input all the same. When one frame handles events of two lists, those of the earlier list come first. Stored: a
`mouse move` listed at tick 152 moves the scroll in the record of tick 153; a `char n` listed at tick 210 sets the target after
tick 211's step, and the first approach is the record of tick 212; in `ui-dialogs` the `key down` of the Pause key listed in
frame 19 (no tick) and the `mouse left up` listed in frame 53 (a tick again, after a frame without) act in the listing frame
(area A's "input timing" shows both in the pictures).

**The interface type** is `PresentationLoad.interfaceType` (0 left click, 1 right click) from the start and is set to `a` by each `PRESENTATION_INPUT_INTERFACE_TYPE` input event (a host event, not mouse or key input; the stored ones have `a` 0 or 1 and are in frame 4, the first frame with a view, but for one of `view-fog-edges`, in frame 38). The mouse event that the listing frame reads comes before the change, the key events it handles after its tick come after it. Checked: `ui-scroll-groups` (frame 4 lists `a` = 1) drags with the type 1 at tick 151.

**The mouse events.** A mouse event has a kind (`move`, `left down`, `left up`, `right down`, `right up`), a position, and a **held state**: which of the left button, the right button, Ctrl and Shift are held at that input, going by the inputs in their listed order up to and including it (a `down` holds its button or key, an `up` releases it; Ctrl and Shift are the key codes 17 and 16; nothing is held at the run's start). The module keeps two things:

- the **current mouse event**: at the run's start no kind, at `0 0`, nothing held. Each mouse **move** input replaces it whole. A button input leaves it as it is, its position included, and so does putting the cursor somewhere (the mouse-scroll, below; but see "A run that started in the menus"). A match load does not set it, and neither does the loading of a match that the menus start: in a run that starts in the menus, its value at the match's first frame with a view is the menus' last mouse move ("A run that started in the menus" below; a run whose menus made no mouse move is Unrecorded). So in a run that starts in a match, every frame before the first mouse input reads this start value, and its pointer is `(0, 0)`, not the `320 240` at which the cursor starts ("The cursor's position" below): `display-debug-overlay` has no mouse input, and its cursor cross (4.A.4) lies at the view's top left corner, `128 32`.
- the **button queue**: each button input (`down` or `up`, left or right) appends its event. At most 19 events wait; one that arrives while 19 wait is lost.

**The frame's mouse event `E`.** Every frame of the run, with a view or without, reads one mouse event, after taking in its input: the oldest event of the queue, which leaves the queue, or, with the queue empty, the current event (which stays). So a press or a release is read by one frame; button events that arrive together are read by successive frames in their order; a move that arrives with them, listed before them or after, is read only by a frame that finds the queue empty; and a frame with an empty queue and no new input reads the last move again, with that move's position and held state, not those of a button event read since.

**What the panels and dialogs take first** (#1288). Before a frame reads its event, the screen on top may take the oldest
waiting event, which then waits no longer: it does when that event lies in the screen's rectangle (their test) or has
nothing held (so every release with no other button, Ctrl or Shift held). It never takes the current event. When it takes
nothing, `E` is as above. When it takes an event `t`, let `n` be the oldest event still waiting, or the current event with
none waiting:

- `n` of `t`'s kind: `E` is `n`, which waits no longer;
- else, `t` a release: `E` is `t`, and a waiting `n` still waits;
- else (`t` a press): `E` is `n`, and a waiting `n` still waits.

So with at most one event queued, a release is read by the camera whether or not a panel takes it, and a press that a panel takes is not: that frame's `E` is the current event.

**The camera's rules.** The **drag** is a flag of the camera; its rules, in this order, for the frame's `E` (kind, position and held state):

1. When the drag is on: with interface type 0 the drag ends when `E` is a
   `right up`, with type 1 when it is a `left up`; the frame does nothing else. Otherwise (the drag goes on) the camera **centres on
   the mouse** (below).
2. Else when the mouse-scroll is on (rule below): that scroll steps.
3. Else when `E` is a `right down`: the order mode is #1288's; when it is 1 (no order mode) and the interface type
   is 0 and the position of `E` is over the minimap rectangle and not in the view rectangle (#1288 owns both tests; the minimap test is false while a box is in progress, 4.E.8; the minimap rectangle
   is the picture's own, `x` from `posX` to `posX + rw - 1` and `y` from `posY` to `posY + rh - 1`, both ends included, with
   `posX posY rw rh` of 4.E.9: `0 36` to `125 88` on The Pass), the drag starts: it is on from the next frame, and no centring is done
   in this one. With order mode 1 and interface type 0, the position of `E` in the view rectangle and Ctrl held in `E`'s held state starts the mouse-scroll instead.
4. Else when `E` is a `left down` with order mode 1 (selection, #1288's), no box in progress, interface
   type 1 and the position of `E` over the minimap rectangle: the drag starts, from the next frame, with no centring in this one.

(All other presses are #1288's: orders, boxes, selections.) A drag starts only with the order mode at 1; the cursor shown while
it is on is #1288's. A press whose tests fail in the frame that reads it starts nothing later (apart from the second reading above).

**Centre on the mouse** `(mx, my)` (the position of the frame's `E`, window pixels) when the drag is on: with `posX`, `posY`, `rw`, `rh` the
minimap's geometry (4.E.9),

    x = MapW * (mx - posX) / rw  -  HX            y = MapH * (my - posY) / rh  -  HY

(`/` truncating toward zero, 32-bit), then `scroll = Clamp(x, y)`, `target = scroll` and the follow state cleared (the followed unit
and the hold, as `StopFollow` clears them, 4.E.7). The same position every frame gives the same scroll: the drag follows the mouse and does nothing
more. A frame of the drag that finds the queue empty centres on the last move's position, also when that move came before the press that started the drag. Checked on `ui-scroll-groups`: `left down 40 40` at tick 151 (no effect), then `mouse move 60 50` (tick 152), `80 70`, `100 90`
move the scroll at the records of ticks 153, 154, 155 to `(1435, 189)`, `(1999, 756)`, `(2563, 1088)`: the last is clamped from
`(2563, 1324)`; `left up`, listed at tick 155 (frame 158), is the `E` of frame 159 and ends the drag there.

**The mouse-scroll** (a right press with Ctrl held, in the view, with interface type 0; `view-fog-edges` does it, with scroll records at ticks 10 to 17). The frame
that starts it (rule 3) clears the follow state, keeps `saved = (scrollX / 16, scrollY / 16)` (truncating), keeps the position of its `E` as `start`
and `C = (320, 240)` as the centre, and puts the cursor at `C`; it does not scroll. In each later frame while it is on (rule 2), with `(mx, my)` the position of that frame's `E`:
`scroll = Clamp((((mx - 320) / 4) + savedX) * 16, (((my - 240) / 4) + savedY) * 16)`, `target = scroll` (the follow state is left
alone here: only the starting frame clears it, and a follow set since then still steers the ticks' camera step),
`saved = (scrollX / 16, scrollY / 16)` again, and the cursor is put at `C`; then, when `E`'s held state lacks the right button (a `right up`, or any other event made without it), the mouse-scroll ends and the cursor is put at `start`. Putting the cursor makes no input and changes neither the current mouse event nor the queue. So while no mouse input arrives each frame scrolls again by the same offset from `C`, and when the first frame after the start that finds the queue empty reads a move made before the press (no move has come since), it scrolls once by that move's position and ends the scroll.

**The cursor's position**, which the `Cursor` call of #1288 shows: `320 240` at the run's start; each mouse input, move or button, puts it at its position in the frame that lists it; the mouse-scroll's puts move it in the frame that makes them, after the inputs that frame itself handles and before those it lists for the next frame. Checked on the cursor lines of the 11377 frames of the 29 lists that have a view: each is at the position of the last mouse input listed up to that frame, but 27 of `view-fog-edges` (frames 13 to 42, in and after its mouse-scroll, whose puts moved the cursor).

**A run that started in the menus** (`PresentationLoad.map` empty; E-U19): the current mouse event of the match's first frame with a view is the last mouse move that the menus took, with its position and its held state (the frontend spec's 4.A, "Frame 276 and after", gives what the menus hand over, and its 7.A.10 the frames). `frontend-still-mouse` checks it: its menus' last move is to 385 155 (frame 275) and the match has no mouse input; the first frame with a view (frame 276, tick 1) reads that event, so the hover unit is the commander at 385 155 (`cursorselect 385 155` in the cursor lines of frames 277 to 287; the kit holds only this scenario's digests, and the commands log is what the kit shows of it) and the `]` of tick 10, handled in frame 286, sends `UNITS_FORGET_ATTACKER` for unit 1 stamped 12; `frontend-skirmish` and `frontend-endgame` have no mouse input in a frame with a view and the menus' last move at 550 445. Unrecorded: in such a run the current mouse event also takes the cursor's position, its kind and held state unchanged, at the end of every frame, after the cursor's moves of that frame. So a frame of a mouse-scroll after the one that started it, when it takes in no mouse input and finds the queue empty, reads the current event at `C`, with the kind and the held state of the last move: its offset is 0, so the scroll goes to `Clamp(16 savedX, 16 savedY)`, and the mouse-scroll ends if that held state lacks the right button.

**Keys.** A scenario's key names (`kit:docs/ui-log.md`, "Scripted input") reach the module as the codes of `PresentationFrameInput.inputs` (`kit:docs/presentation-recordings.md`, "The input events"): a `key down`/`key up` event (`PRESENTATION_INPUT_KEY_DOWN`, `_KEY_UP`) carries the virtual-key code in `a`, a `char` event (`PRESENTATION_INPUT_CHAR`) the character code in `a`. The codes this chapter reads:

| Name | Event | `a` |
|---|---|---|
| `ctrl`, `shift`, `alt` | `key down`, `key up` | 17, 16, 18 |
| `f3`, `f5` to `f8`, `f12` | `key down` | `0x72`, `0x74` to `0x77`, `0x7b` (the `fN` key is `0x6f + N`) |
| arrows left, up, right, down | `key down`, `key up` | 37, 38, 39, 40 |
| the letter key `c` (with Ctrl held: Ctrl+C) | `key down` | 67 (`0x43`, the upper case letter, whatever the case typed) |
| the characters `n`, `t`, `T` | `char` | 110, 116, 84 |
| the characters `-`, `_`, `+`, `=` | `char` | 45, 95, 43, 61 |
| the characters `!`, `#`, `*`, `` ` `` | `char` | 33, 35, 42, 96 |
| Enter | `char` | 13 |

(Stored in `ui-scroll-groups`: `key down` 17 then `key down` 116 at ticks 170 and 171 (Ctrl+F5, a save), `key down` 116 at tick 200 (F5, a restore), `char` 110 at tick 210, `char` 116 at ticks 220, 240 and 260, `key down` 17 then 67 at ticks 280 and 281 (Ctrl+C). In `ui-message-keys`, of `reference-traces-v86`: `key down` 114 (F3) at ticks 80, 88, 95 and 110, and `key down` 123 (F12) at tick 100.) The Ctrl state is the last `key down` 17 not followed by `key up` 17:

| Key | Does |
|---|---|
| F5 to F8 (`0x74` to `0x77`) `key down` with Ctrl held | `Save(slot)`, slot 0 to 3: the slot holds the **current scroll** `(scrollX, scrollY)` (shaken or not). |
| F5 to F8 `key down`, Ctrl not held | `Restore(slot)`: the follow state is cleared, `scroll = Clamp(saved[slot])`, `target = scroll`. A slot never saved holds `(0, 0)`: it is restored too (E-Q4). |
| the characters `n`, `t`, `T`, and Ctrl+C | the focus and follow keys, "The focus and follow keys" below. |
| F3 (`0x72`) `key down` without Ctrl | `FocusPoint` (4.E.7) on the unit of a message, "The message key" below. |
| F12 (`0x7b`) `key down` without Ctrl | empties the message log: `head` and `tail` become 0 (4.A.7), and the message marks stay. It needs no debug keys, and acts as every key here, after the frame's last tick step and before its draw. Checked: `ui-message-keys`, F12 listed in frame 103 (tick 100): the log shows nothing from frame 104. |
| the characters `-` and `_`, `+` and `=` | the game speed one down or one up (4.A.8, "The game speed's keys and line"; `view-speed` lists `char` 61, 43 and 45 in frames 33, 43 and 53). |
| any of the characters `!`, `#`, `*` and `` ` `` | the view option "damage bars" is turned over (4.A.8), in watch mode and in debug mode too **[S]**. As every key here it acts after the frame's last tick step and before its draw, so the items of the frame that takes it follow the new value (`view-bars-builds` and `view-overlays` list `` ` `` in frame 17, and the first bar items of both are in frame 18). |
| Enter (13) | opens the chat dialog, "The chat dialog" below. |
| the arrow keys | scroll, see "Edge and arrow scrolling". |

**The key queue.** A key of the table above or of 4.A.4 is taken from a queue. The inputs a frame handles join it in their
order: a `char` appends its character; a `key down` appends a key when it is a function key (F1 to F12; with Ctrl held it
is another key than without), an arrow, Insert, Delete, Home, End, Page Up, Page Down or Pause, or when Ctrl or Alt (17,
18) is held at it and it is a digit, a letter or a punctuation key (with Alt and no Ctrl a letter appends its lower-case
character and so acts as that `char`). Every other `key down`, and every `key up`, appends nothing (it still changes what
is held). At most 29 keys wait; one that arrives then is lost. In each frame the screen on top may first take keys as its
own: the oldest one waiting (a button's hot key), or, while a text line is open, every one waiting, up to and including an
Escape **[S]** (`display-chat-dither` types `t` into the chat line; "The chat dialog" below; #1288). Then, unless the
in-game options menu is open (#1288), the frame takes the oldest key still waiting, **one a frame**, after its last tick
step, and the rules of this section and of 4.A.4 act on it. So two keys listed in one frame act in two successive frames,
in their order, unless the queue is emptied between, and a frame with no new input still takes a waiting key. The queue is
emptied when a match is set up, and where the panels of #1288 and the screens of #1289 empty it. One such is #1288's unit
panel: whenever it loads a page (a builder's build page, or the general orders page of any other selection), the keys
still waiting are lost, and each such load, a turn of a page included, comes after that frame's key has been taken
**[S]**; what loads a page is #1288's. The keys `,` and `.` (`char` 44 and 46) are among the keys the frame takes and that the battle view does nothing for: 3.1c steps the unit panel's build page back and on with them, which is #1288's state like every turn of a page by the arrows' clicks, and they change nothing the battle view keeps (the panel's pictures, which a turned page changes, are the interface part's items, and the sound the keys ask for is the sound part's). (Unrecorded E-U23: no stored recording has a frame that would handle two keys.)

**The message key.** Each of the 30 slots of the message log (4.A.7) has a **message mark**, clear at the run's start. F3
goes through the log's entries from the oldest to the newest and takes the first that names a unit (a unit id other than 0),
whose slot has no mark, and whose unit the frame's view has a row of (one with `VIEW_RELATION_UNSEEN` included). It marks that slot and makes `FocusPoint(whole(x),
whole(z))` on that unit's row. When no entry is taken, it clears the marks of all 30 slots and goes through the log once
more; when none is taken then either, nothing happens. A slot keeps its mark when a later message is put in it, and the
module clears the marks at no other time, a match start included, which empties the log **[S]**. Checked: `ui-message-keys`,
F3 at tick 80 with two lines of the commander in the log: from the `scroll` record of tick 82 the scroll eases back to the
commander. Its later F3s show nothing of the marks or of the emptied log: both lines are the commander's, so that of tick 88
has the same target while the scroll still eases, and at those of ticks 95 and 110 the scroll has come to rest at `305 33`,
a pixel from the target on each axis (the last `scroll` record is of tick 93). F12's emptying shows by itself, as the empty
log from frame 104. No stored run shows the marks being clear at the run's start, a slot keeping its mark under a later
message, that nothing else clears the marks (a match start included), the order from the oldest, an entry passed over for
naming no unit or for having no row, a marked slot passed over, the clearing of all marks and the second pass, a press that
takes nothing (one on an empty log included) or F12 leaving the marks (Unrecorded A-U14) **[S]**. 3.1c asks whether the unit number holds a live unit, seen
or not. The view's rows answer the same for a unit of the viewer's or of the controller's, so after one console `view` the
lines of the former viewer's units, which are the controller's, still centre **[S]**. A line whose unit is by now neither the
viewer's nor the controller's (which takes a second `view`, or `control`) and that the viewer does not see has no row: 3.1c
centres on that unit, and the module passes the line over (Gap, A-U14) **[S]**.

**The character `~`** (126) turns no bars over here. With the debug keys enabled, as 4.A.4 assumes, 3.1c takes a `~` that
is the oldest waiting key when a frame begins out of the queue before the screen on top, an open text line and the rules
of this section see it, and switches the game between the whole screen and a window, which changes nothing in the battle
view. A `~` that becomes the oldest only later in that frame, after the screen on top or an earlier `~` took a key,
reaches the rules like the four characters of the table: it turns the bars over, or goes into an open text line **[S]**.
With the debug keys not enabled it turns the bars over as the four of the table do. (Unrecorded A-U26.)

**The chat dialog.** An Enter, the character 13, that these rules take from the queue opens the chat dialog, after the
frame's last tick step, and the frame that takes it draws the dialog. It does not open for a player in watch mode (4.A.8,
"The banners"; A-U19) **[S]**; what else keeps the interface from opening it, and its editing, are #1288's. While it is
open its text line takes the keys, as said above, so a character typed into the line reaches none of the rules of this
page: a `+` asks for no speed, and a `` ` `` turns no bars over. The line takes a frame's waiting keys together, and an
Enter sends only when it is the last of them: one with further keys waiting behind it does nothing **[S]**. The Enter that
sends the line closes the dialog, also when the line is empty and nothing is sent; an Escape (the character 27) closes it
and sends nothing **[S]**. Stored: in `display-chat-dither` the Enter listed in frame 13 opens it (its items are in the
list from frame 14), a `+` listed in frame 15 goes into the line, and the sending Enter listed in frame 29 has closed it
in frame 30. `view-overlays` opens it with the Enters listed in frames 25, 34 and 48 (drawn from frames 26, 35 and 49),
lists a `+` in frames 26 and 35, and closes it with the Enters listed in frames 32, 46 and 54 (closed in frames 33, 47 and
55). `ui-share-chat` opens it with the Enter listed in frame 53; it is still open in frame 58, the list's last, and the
sending Enter is listed in frame 61. No UI log of the three runs has a `speed` record, and every view of them keeps both
speeds at 10 (Unrecorded A-U26).

**The focus and follow keys.** Let `C` be `PlayerView.controller`, and the **units of `C`** the rows of `units` whose `owner` is
`C`, in any state (under construction, carried, not selectable), those with `VIEW_RELATION_UNSEEN` included. The module keeps a **visit mark** for each unit number
(`ViewUnit.id`), all clear at the match's start. The mark belongs to the number: a death leaves it, and a later unit with that
number starts with it.

- **`n`**: take the unit of `C` of lowest `id` whose mark is clear. When there is none, clear the marks of all numbers and take
  the unit of `C` of lowest `id`; with no unit of `C` nothing more happens. Make `Focus` (4.E.7) on the `(x, y, z)` of the unit
  taken, then set the mark of every unit of `C` in this frame's visible list (4.A.2.1, with the scroll as it stands: `Focus` does
  not move it) and the mark of the unit taken. The follow state is left.
- **`t` and `T`**: with `f` the `firstUnit` of the `ViewPlayer` row of `C` and `l = f + unitSlots - 1`, let `s` be the followed
  unit's `id` when a unit is followed and `f <= id <= l`, else `f`. `t` tries the numbers `s + 1` up to `l`, then `f` up to `s`;
  `T` tries `s - 1` down to `f`, then `l` down to `s`. The first that is a selected unit (#1288's selection, as it is at the key)
  becomes the followed unit; when none is, no unit is followed. A shot followed and a hold are left. (With no unit followed `t` therefore
  takes the lowest selected number above `f`, and `f` itself only when no other is selected; `T` takes the highest.)
- **Ctrl+C**: besides the selection it makes (#1288), the followed unit becomes the unit of `C` of **highest** `id` whose type's
  FBI file has the word `commander` in its key `Category` (`UNITINFO`; in the value's first 99 characters, words separated by
  white space, compared ignoring case; in the stock data only the two commanders' types have it); with no such unit the
  followed unit is left. A shot followed and a hold are left.

The marks are one set, which these also write:

- a click of #1288 that replaces the selection with the unit under the pointer (a unit of `C` with `VIEW_RELATION_SELECTABLE`;
  without Shift): every mark is cleared, then set for every unit of `C` in the visible list of the frame before;
- the release of a selection box that #1288 does not take as a click, with or without Shift: the same; and when after it no unit
  of `C` is selected, every mark is cleared;
- each action of #1288 that deselects everything (Escape, a deselecting click), its select-all-on-screen key (Ctrl+S), a
  `SIM_EVENT_FOCUS_COMMANDER` whose argument 0 is not 0 and that finds the commander (4.E.7), and the console's cycling of
  E-U14 when it drops a selection: every mark is cleared.

Nothing else writes a mark: not a squad key, another Ctrl key (Ctrl+C among them), a Shift click, `t` or `T`. Checked on
`ui-scroll-groups`: the click of tick 32 selects unit 1 and marks units 1 and 2; `n` at tick 210 takes unit 3; `t` at ticks 220,
240 and 260 follows unit 1, the only selected one (`f` 1, 250 slots); Ctrl+C at tick 281 follows unit 1. The `scroll` records of
ticks 212 to 330 follow from these.

**Edge and arrow scrolling.** The game scrolls by `min(speed * dt, 128)` pixels a frame (`dt` the frame time in clock units of 1/30 second since the previous frame: the frame call's `frameTime` (presentation 1.15), which a live host gives as 1 a pass (`specs/engine-play.md`, 4.11) and a `CORE play` run as 0; `speed` the scroll-speed setting, 32 by default; nothing happens when the product is 0) while an arrow key is held (virtual keys 37 to 40, not while a talk dialog is
open) or the current mouse event's position is on the window's edge (`x` 0, `x` 639, `y` 0, `y` 479, the left and top edges only above the panel's
bottom, `y < 480`, `x < 640`; at another size these edges are the module's choice, Unrecorded, 4.A.10), left (arrow or edge) before right, up before down; when the scroll
moved, `target = scroll` and the follow state is cleared. **A test-mode frame has no frame time (`dt` 0), so the product is 0 and the whole rule does
nothing**: `ui-scroll-groups` holds `mouse move 639 300` (tick 60), `key down 0x28` (down, ticks 90 to 110) and `key down 0x25` (left,
ticks 120 to 135) and `key down 0x27` (right, ticks 180 to 195), and the camera does not move for any of them. The module takes `dt` from the frame's `frameTime`, which is 0 in every test-mode frame, so it never scrolls by these in a run; a live session's frames carry a `frameTime` of 1 (`specs/engine-play.md`, 4.11). **Two frames scroll by 0 whatever `frameTime` holds**: the first battle frame of each match (the first frame with a view, 4.A.1; a loaded saved game's included), so the time that ran up before it, the load's included, moves no camera, and the frame after each screenshot the module takes, so the screenshot's time moves none either. The module's music clock still counts the `frameTime` of both frames (`specs/presentation-music.md`, 4.8). The kit states both (`kit:docs/presentation-interface.md`, section 2, the `frameTime` row; `kit:docs/presentation-interface.md`, section 4, "`interface`"). The module takes no screenshot in any stored run: it writes no picture for Ctrl+F9 (the interface spec's 4.8.2), a console line reaches the core and no input tells the module of a picture command, and the film capture of code 215 is Unrecorded (the interface spec's 4.7); a module that takes screenshots of its own scrolls by 0 at the frame after each. (Unrecorded: every test-mode frame has `frameTime` 0, so no stored run judges either frame.)

### 4.E.7 The camera's operations, and what calls them

Other chapters call these (the triggers are theirs); each leaves `scroll` and `target` as stated:

- **`Place(x, y)`**: `scroll = Clamp(x, y)`, `target = scroll`. Called by the start (4.E.3, with the start position's `x, y`),
  `Restore` (4.E.6) and the centre-on-mouse (which also clears the follow state).
- **Commander focus**, at each `SIM_EVENT_FOCUS_COMMANDER` event, in the event order of its tick, before that tick's camera step: when the viewer (`PlayerView.viewer`) has a unit, the first in `PlayerView.units` order with `owner` the viewer, `VIEW_RELATION_SELECTABLE` set and `unitDefIndex` naming the commander of the viewer's side (the key `commander` of the section `[SIDE<ViewPlayer.side>]` of `gamedata/sidedata.tdf`, compared exactly, case-sensitively, with the definition's unit name), the follow state is cleared and `Focus(P)` is made with that unit's `(x, y, z)`; with no such unit nothing happens. (The event's argument 0, always 1, also makes #1288 clear the selection, select that unit and close the open screens, and clears every visit mark, 4.E.6.) Checked on `commander-respawn`: the event of tick 360 (the new commander `(615, 51, 3607)`, unit 1) gives the target `(359, 3373)` and the records `360 scroll 3231 3382`, `361 scroll 2911 3378`, ... to the target, all 599 ticks of the scenario equal with the shake of its first blast.
- **`Focus(P)`**, `P = (px, py, pz)` 16.16: `target = Clamp(s16(px >> 16) - HX, s16((pz - (py >> 1)) >> 16) - HY)`, scroll unchanged:
  the camera moves there at the rate of the step (4.E.4). Used by the `n` key (4.E.6 chooses the unit) and by the commander focus. The follow state is **not** cleared by it.
- **`FocusPoint(xw, zw)`**: `target = Clamp(xw - HX, zw - HY)` (whole coordinates, the height is not used), scroll
  unchanged. Used by the message key (F3, 4.E.6, "The message key") with the unit's whole `x` and `z`.
- **`Follow(unit id)`** sets the followed unit and leaves the shot and the hold as the view shows them; **`StopFollow()`** clears the followed unit, a followed shot and the hold (`specs/presentation-interface.md` 4.10 for the hold). `Follow` is called
  by `t`, `T` and Ctrl+C (4.E.6 chooses the unit; `t` and `T` may leave no unit followed). A match begins with no unit
  followed (3.E): in `ui-scroll-groups` the commander walks from `(560, 240)` at tick 32 to `(547, 232)` at tick 59, and no `scroll`
  record lies between that of tick 1 (`304 32`) and that of tick 153 **[V]**. `StopFollow` is called by the
  centre-on-mouse, `Restore`, the start of a mouse-scroll and the commander focus.

Outside the step, `scroll` is set by `Place` (the start and the centre-on-mouse), by `Restore` and by each frame of a
mouse-scroll after the one that started it (4.E.6: it sets `scroll` and the target and leaves the follow state), and by the edge
and arrow scrolling, which the module never does. `Focus`, `FocusPoint` and the follow move `scroll` only at a later tick's step,
and the shake only within the step. Checked on `ui-scroll-groups`: `n` at tick 210 was `Focus` on unit 3 (the Peewee under
construction, `(608.0024, 1.4, 300.4645)`: target `(608 - 256, 299 - 208) = (352, 91)`): scroll `(2563, 1088)` goes to
`(2243, 768)`, `(1923, 448)`, `(1603, 128)` (each 320 closer), then `(1283, 110)` (`d = 37` in y: `128 - 18`), `(963, 101)`, `(643, 96)`,
`(498, 94)`, `(425, 93)`, `(389, 92)`, `(371, 92)` (records of ticks 212 to 221); `t` at tick 220 was `Follow(unit 1)`, whose position at tick 222
(`x 464, y 1.0, z 385.6`) gives the target `(208, 177)` and the record `(290, 134)` (`371 - 163 / 2`, `92 + 85 / 2`), then `(249, 155)`, `(228, 166)`, ... following
the commander to `(182, 190)` at tick 249.

### 4.E.8 The ground under the pointer

The cursor's world point `(cx, cz, ch)` (area A's cursor cross, #1288's orders, the ground cursor). It is made once a frame, before the rules of 4.E.6 and the frame's ticks, with the scroll and #1288's box as the frame before left them. With the pointer `(mx, my)`
(the position of the frame's mouse event `E`, 4.E.6, window pixels; `0 0` before any mouse input, but in a run that started in the menus the cursor's position, 4.E.6):

1. When the pointer is over the minimap rectangle (4.E.9: `x` from `posX` to `posX + rw - 1`, `y` from `posY` to
   `posY + rh - 1`, both ends included) and no selection box is being dragged (#1288's box in progress; while one is, the pointer
   over the minimap is taken as in the second case, E-U7): `px = MapW * (mx - posX) / rw`, `ps = MapH * (my - posY) / rh` (`/` truncating, 32-bit, `posX posY rw rh` of 4.E.9).
   Otherwise: `px = scrollX + min(max(mx, 128), 639) - 128` and `ps = scrollY + min(max(my, 32), 447) - 32` (`W - 1` and `H - 33` for 639 and 447 at another size, 4.A.10).
2. The point on the terrain: `x = min(max(px, 0), 16 MW - 1)`, `y = min(max(ps, 0), 16 MH - 1)` (the whole map, edges included,
   not `MapW`/`MapH`). With `G(x, z)` area A's ground height and `sea` = `PlayerView.seaLevel`, `h(z) = max(G(x, z), sea)`,
   and `t = y & ~15`: for `i` from `0x80` down to 0 in steps of 16, `z = t + i`, `s1 = z - (h(z) >> 1)`; the first `i` (largest `z`)
   with `s1 <= y` stops the search with that `z`, and when none does the result is the `z` of the last try (`i = 0`) with its
   height. After a stop: `z2 = z + 16`, `s2 = z2 - (h(z2) >> 1)`; when `(s1 < s2 and y >= s1) or y <= s2`, `z` becomes the 16.16 value
   `(z << 16) + trunc(((y - s1) * 1048576) / (s2 - s1))` (32-bit; when `s2 = s1`, which with the stop's `s1 <= y` means `y = s1`, the fraction is a division by zero and a run that comes to it ends in a processor exception, so there is no behaviour to match: the module takes the fraction as 0, so `z` stays `z << 16`: Unrecorded E-U8) and the height is
   `max(G(x, whole(z)), sea)` at the new `z`. The result is `cx = x`, `cz = z` (whole part of the 16.16 `z`), `ch` the height.

The point never leaves the map; `ch` is `sea` over water and for the point outside the cell table (`G` returns -1 there).

### 4.E.9 The minimap: events, snapshots, geometry and targets

The minimap draws from the **radar events** of `PresentationFrameInput.events`: `SIM_EVENT_RADAR_UNITS` (34) and `SIM_EVENT_RADAR_MAPPED` (35),
in the order of `events`, each with its tick (the load's have tick 0, 4.E.14). Argument 0 of a radar event is the index of its snapshot in
`PresentationFrameInput.radar` (a `PresentationRadar`: `tick`, `kind`, `size`, `bytes`; the snapshot's bytes are the record of
`kit:docs/sim-events.md`). The minimap reads nothing of the view's `blips`, `sight` and `projectiles`: what a snapshot holds is what the
module draws, and a snapshot is taken inside the tick, so it differs from the view at the end of the tick (E-Q2). Per tick, in the
recordings of `reference-traces-v80` (counted on every frame that has a view and a tick), the radar events are: one `RADAR_UNITS` event, 392846 times;
`RADAR_UNITS` then `RADAR_MAPPED`, 5338 times (the ticks whose number is a multiple of 30 at which the explored cells changed, and the
ticks after a line-of-sight recalculation); and rarely `RADAR_MAPPED, RADAR_UNITS, RADAR_UNITS` (8 ticks, `console-sight`, `ai-squads`)
and `RADAR_UNITS, RADAR_MAPPED, RADAR_UNITS` (1, `commander-respawn` tick 360). The first frame with a view of `load-midgame` and
`load-targets` also holds, ahead of its tick's events, one `RADAR_UNITS` event of the saved tick (4.E.14). The module handles each
event by itself, in order, whatever the sequence (E-Q11); no frame that has a view and no tick (`steps` 0) has a radar event.

A **units snapshot** is a head of two 32-bit unsigned numbers, the unit count and the projectile count, then as many unit records of 48 bytes as the unit count, then
as many projectile records of 12 bytes as the projectile count (all little-endian):

| Unit record | Offset | Type | Meaning |
|---|---|---|---|
| `slot` | 0 | u16 | the unit's index in the unit table |
| `id` | 2 | u16 | the unit's id (`ViewUnit.id`); in every stored snapshot `slot` equals `id` |
| `x` | 4 | i16 | the whole part of the unit's x |
| `y` | 8 | i32 | `whole(z) - (whole(y) >> 1)` of the unit |
| `color` | 12 | u8 | the owner's colour (`ViewPlayer.color`) |
| `flags` | 13 | u8 | mask 1: recently damaged; mask 2: shows its ranges; mask 4: has interceptor weapons |
| `radar`, `sonar`, `radarJam`, `sonarJam` | 14, 16, 18, 20 | i16 each | the definition's distances, 0 for none |
| weapon `w` = 0, 1, 2 | 24 + 8 w | 8 bytes | `coverage` i32, `interceptor` u8, `stocked` u8, two reserved bytes; all 0 unless `flags` bit 4 |

| Projectile record | Offset | Type | Meaning |
|---|---|---|---|
| `x` | 0 | i32 | the whole part of x |
| `y` | 4 | i32 | `whole(z) - (whole(y) >> 1)` |
| `kind` | 8 | u8 | 1 an ordinary shot, 2 a nuclear one |
| `color` | 9 | u8 | the owner's colour for kind 2, else 0 |

A **mapped snapshot** is a head of three 32-bit unsigned numbers, `W`, `H` (the map's width and height in cells of 16 pixels) and
`cells` (`(W / 2) * (H / 2)`), then `cells` bytes: 0 hidden, 1 in sight, 2 mapped (explored, out of sight; 4.E.11).

`MapW` and `MapH` are those defined at the top. With a view `MW` and `MH` are its `mapWidth` and
`mapHeight`; before the first view (the load's frame, 4.E.14) `MapW = 16 MW - 32` and `MapH = 16 MH - 128`, `MW` and `MH`
being the head's `W` and `H` of the match's first mapped snapshot, which equal them (the first radar event of every stored match is a mapped one): on The Pass the head holds `224 102`,
so `MapW = 16 * 224 - 32 = 3552` and `MapH = 16 * 102 - 128 = 1504`. The minimap's picture is `rw` by `rh`:

- when `MapW >= MapH`: `rw = 126`, `rh = MapH * 126 / MapW`, `posX = 0`, `posY = (126 - rh) / 2`;
- otherwise: `rw = MapW * 126 / MapH`, `rh = 126`, `posX = (126 - rw) / 2`, `posY = 0`.

All `/` truncate; the products are 32-bit. The Pass (`MapW x MapH` = `3552 x 1504`) gives `126 x 53` at `(0, 36)`; Metal Heck (`4160 x 4064`) gives `126 x 123` at `(0, 1)`. The minimap
rectangle of the pointer tests (4.E.6, 4.E.8) is `posX posY` to `posX + rw - 1, posY + rh - 1`, inclusive. The geometry is made once, when the first radar
event of the match comes, and kept to the match's end, whatever `+edge` then sets (`view-fog-edges`).

The module makes three targets of `rw x rh` pixels with that geometry, before the first item that draws on them (the load's frame, 4.E.14):
`TargetCreate("RADAR%20PICTURE", rw, rh)`, `"RADAR%20MAPPED"`, `"RADAR%20FINAL"`. They are freed with the match (`TargetFree`, #1289's end of match). This chapter calls them `RADAR PICTURE`, `RADAR MAPPED` and `RADAR FINAL`; every call that names one passes the
spelled string (section 2). The module also keeps, in its own memory, the three surfaces of `rw x rh` palette indices that these targets stand for (4.E.10, 4.E.11, 4.E.14).

### 4.E.10 The radar picture (`RADAR PICTURE`)

Made once when the match's first radar event comes, `rw x rh` bytes of palette indices, never changed after. It comes from the map's minimap picture:
the `.tnt` file of the map (`maps/<map name>.tnt` in lower case, `<map name>` being `PresentationLoad.map`, or for a match started from the menus the
map the module's `StartMatch` names; in either case the map file that 4.B.2 chooses, which for a campaign mission is the mission's own, chosen in a run that begins in a match from the name alone, since this picture is made in the load's frame, before the first view; little-endian). Its header is 16 32-bit words; word 0 is the version, word 10 the
offset of the minimap block, word 11 the minimap flag. Every map of the stored scenarios has version `0x2000`, flag 1 and a minimap
block of `W` and `H` (32-bit words, `W = 252`, `H` 252 or, for `lava run`, 256) followed by `W * H` palette indices, row by row. For
row `r` from 0 to `rh - 1` and column `c` from 0 to `rw - 1`, with the block's pixels `m` and `ALP` the 65536 bytes of
`palettes/palette.alp` (`ALP[256 * a + b]`, the blend of two palette indices):

    p1 = ALP[ m[2 r W + 2 c] << 8 | m[2 r W + 2 c + 1] ]
    p2 = ALP[ m[(2 r + 1) W + 2 c] << 8 | m[(2 r + 1) W + 2 c + 1] ]
    pixel(r, c) = ALP[ p1 << 8 | p2 ]

(a 2 by 2 block of the minimap block's top left `2 rw` by `2 rh` pixels, halved by two blends of pairs; `W` is the block's width, the
row stride; the block is **not** scaled to the map, E-Q7). Verified byte for byte against the stored `RADAR PICTURE` picture of the 14 lists of `reference-traces-v80` (all on `The Pass`). A map whose `.tnt` has the minimap flag clear (none stored, Unrecorded E-U9) is drawn from its tiles instead.

### 4.E.11 The mapped picture (`RADAR MAPPED`)

A second `rw x rh` surface, blank (index 0) at the start. Each **`RADAR_MAPPED` event** rewrites it in full from its snapshot (`W`, `H`, the cell bytes `cell[k]`). With
`cw = W / 2` and `ch = H / 2` (the cell grid's width and height), for each row `i` of the surface and column `j`:

    k     = ((i * ch) / rh) * cw  +  (j * cw) / rw
    pixel = 0                          when cell[k] is 0
          = picture(i, j)              when cell[k] is 1
          = GRAY[ picture(i, j) ]      when cell[k] is 2

where `picture` is `RADAR PICTURE`, the pixel of a hidden cell is `UiColour[0]` = 0, and `GRAY` is the **gray table**: 256 bytes, made once from the game's palette and kept. The palette is the file `palettes/palette.pal`, read through the files service (`files.OpenRead` and `files.Read`, or `files.ReadAt`): its first 1024 bytes, 256 entries of 4 bytes `r g b 0`; no other file or table gives it. `GRAY` is indexed by a pixel of `RADAR PICTURE`, which can be any of the 256 indices, so every entry of the palette is needed (as a source of `GRAY[i]` and as a candidate), and the table is used for every cell of value 2.

Entry `i` of the palette is `(R_i, G_i, B_i)`, `sum_i = R_i + G_i + B_i`, `m_i = sum_i / 3` (integer division) and `S_i = 3 m_i`. The **candidates** of `i` are the entries `k` with `S_i - 40 <= sum_k <= S_i + 40`. For a candidate, `d_k = (R_k - m_i)^2 + (G_k - m_i)^2 + (B_k - m_i)^2`. `GRAY[i]` is the candidate with the smallest `d_k`; when several have the smallest `d_k`, the one with the smallest `sum_k`; and when several of those have the same sum, the one that stands first when the 256 entries are ordered by ascending sum with equal sums in the order that this pass leaves them: for `k` from 0 to 255, and inside it `j` from `k + 1` to 255, swap entries `k` and `j` (of the sums and of the indices together) when the sum at `k` is larger than the sum at `j`. Every entry has at least one candidate (itself). With the game's palette that last tie only arises between entries of one colour: entries `7` and `248` (both `128 128 128`) give `248` (so `GRAY[7] = GRAY[103] = GRAY[149] = GRAY[179] = GRAY[198] = GRAY[210] = GRAY[233] = GRAY[248] = 0xf8`), and the 13 black entries (`0`, `10` to `15`, `240` to `245`) give `0`. The table has `GRAY[0xa8] = 0x5c` and `GRAY[0xa9] = 0x5d`, as the stored pictures show, and the hash `HB` of its 256 bytes is `b4065c488fa60db9`.

**The item.** An event that is not the load's (4.E.14) makes, when the recomputed surface differs from the surface before the event: `Target("RADAR%20MAPPED")`, `Picture("RADAR%20MAPPED",
w, h, 0, 0, 0, pixels)` for the bounding rectangle `x0 y0 x1 y1` (`x1`, `y1` excluded) of the pixels that changed, `w = x1 - x0`, `h = y1 - y0`, the `pixels` of the *new* surface in that rectangle, row by row, and
`Pixels(x0, y0, "RADAR%20MAPPED")` (`Picture` and `Pixels` take the target's name and not an `@` name, here and for the other radar pictures: the host spells a
`pixels` item's `@` name itself, from the target and the pixels, unlike the names of 4.D.6.4): the list shows `pixels RADAR%20MAPPED x0 y0 x1 y1 @RADAR%20MAPPED:<w>x<h>:<hash>`, where `<hash>` is `HB` of the `w * h` pixel bytes, row by row without padding, as 16 hexadecimal digits (`kit:docs/display-log.md`, "Names"). `HB` is the hash of `kit:docs/trace-format.md`, section 3, applied once to that run of bytes: it is **not** plain FNV-1a over bytes. It starts from the offset basis `0xcbf29ce484222325`, takes the bytes in groups of 8 as little-endian 64-bit words while at least 8 remain (`h = (h xor word) * 0x100000001b3` mod 2^64), then each remaining byte on its own (`h = (h xor byte) * 0x100000001b3`); the digits are the 64-bit `h`, high word first. (Checked: the `RADAR PICTURE` of `ui-scroll-groups`, 126 by 53 bytes, has `70beeb2f346f3b79`.) The same hash names the `RADAR PICTURE` and `RADAR FINAL` pictures of 4.E.14. No item when no pixel
changed. The surface is rewritten at the event, so the unit items of the units events before it in the frame were drawn over the old surface (E-Q1, E-Q2). The load's events make no item of their own (4.E.14).
All 30 update items of the 14 lists of `reference-traces-v80` are reproduced exactly, in rectangle and pixels, from the snapshots, and no frame holds one that the rule does not make.

### 4.E.12 The unit and projectile items (`RADAR FINAL`)

Each **`RADAR_UNITS` event** that is neither one of the load frame's nor the saved tick's one of a loaded game (4.E.14), with its tick `t`, makes, in the order of `events`, on the target `RADAR FINAL`
(`Target("RADAR%20FINAL")`; the target's clip is its whole surface):

1. `Blit("RADAR%20MAPPED", 0, 0)` (the whole mapped surface copied to the final one);
2. for each **unit record** of the snapshot, in order, with `bx = x * rw / MapW` and `by = y * rh / MapH` (`x` and `y` the record's, `/` truncating, 32-bit; the `Sprite` call's `x y`
   are `bx by` themselves; the picture's own offset puts its top left corner one pixel up and left of that point, which is what the item's area shows): (a) a `Sprite` of `anims/fx.gaf:radlogo:<color>`
   at `(bx, by)` unless the record is damaged (`flags` bit 1) and `blink(t)` is 0; (b) when the record's `id` equals the id of the hovered unit (#1288: compared as 16-bit numbers), a `Sprite` of
   `anims/fx.gaf:radlogohigh:0` at `(bx, by)`; (c) when the unit is selected (#1288's selection; the unit of the table index `slot`) the **range rings** below; and the unit's hot spot is recorded (4.E.13);
3. for each **projectile record**, in order, with `px = x * rw / MapW` and `py = y * rh / MapH`: kind 1, `Pixel(px, py, UiColour[14])` (194); kind 2, `Sprite("anims/fx.gaf:nuclogo:<color>", px, py)`.

The pictures of `anims/fx.gaf`, all with the transparent index 9: `radlogo`, one frame a colour, 4 by 4 with the origin offset
1 1; `radlogohigh`, one frame, 6 by 6 with the origin offset 2 2 (at `(bx, by)` it covers `bx - 2, by - 2` to `bx + 4, by + 4`, the
end excluded, cut to the target); `nuclogo`, one frame a colour, 7 by 7 with the origin offset 3 3. The `Sprite` call passes only
the name and `(bx, by)`; the sizes show in the items' areas.

A damaged unit's hover and rings are not left out with its picture (they follow its `id` and the selection). The unit items come first in the frame, in the order of the events, before the frame's `terrain` (area A orders the rest).

- **`blink(t)`**: with `t0` the tick before the match's first tick (`tick - steps` of the first frame that has a view: 0 for a match from scratch, the saved tick count for a loaded game), `blink(t) = ((t - t0 - 1) / 8) & 1`, for
  the tick `t` of the event (off for ticks `t0 + 1` to `t0 + 8`, on for the next 8, and so on; an event of the load has `blink` 0). Checked: `orders-air-fights` leaves out the damaged unit `252`
  at ticks 129 to 136 and 145 to 152 and draws it at 124 to 128, 137 to 144, 153 to 160 and so on. A loaded game counts from the saved tick the same way: the digest frames of 4.E.13 in `load-targets` (`t0` 150) include ticks 153 to 158 and 167 to 174, with its damaged unit left out, and 159, 165 and 166, with it drawn.

The **range rings** of a selected unit, whoever its owner (3.1c asks only whether the unit is selected, and a controller that
is not the viewer selects its own units **[S]**; the record's `flags` and distances decide), each drawn on `RADAR FINAL` right after the unit's sprites, centred on `(bx, by)`:

1. when `flags` bit 2 (shows ranges) is set: `Circle(bx, by, r, colour)` with `r = rw * D / MapW` (`/` truncating) for each **non-zero** distance `D` of the record in this order: `radar`, `sonar` with
   `UiColour[10]` (233), then `radarJam`, `sonarJam` with `UiColour[12]` (211);
2. when `flags` bit 4 (has interceptors) is set, for each weapon record `w` = 0, 1, 2 in order whose `interceptor` is 1: `r = rw * (coverage - 512) / MapW` (the 512 is a constant at every screen size, not the view's width; no stored run reaches another screen size);
   `CircleDashed(bx, by, r, UiColour[15], 32, blink(t))` when `stocked` is 1, else `Circle(bx, by, r, UiColour[15])`. This part does not depend on bit 2.

The `ui-click-select` commander (`radar` 400, `sonar` 400, bit 2 set) draws two circles of radius 14 at its blip (`126 * 400 / 3552`);
`ui-antinuke-range`'s anti-nuke (`coverage` 2000, `stocked` 1 from tick 3605) draws `circle_dashed ... 21 10 52 255 32 1` at ticks 3609 and 3610 (`blink` 1).
`ui-view-place` draws both circles of its commander at ticks 20 to 30, selected before `+view 1` and from tick 20 a row with
`VIEW_RELATION_UNSEEN` of the controller's; the units snapshot of tick 31 holds no record of it, and no ring is drawn from then **[V]**.

The stored sprite draws, items of `RADAR FINAL`, have the order `blit`, per unit (`sprite`, `sprite radlogohigh`, `circle`s, `circle_dashed`), `pixel`s,
and a `pixels RADAR MAPPED` item at the place of its event, as in "Examples". 72 pixel items, 20270 sprite items (the hover ones included), 834 circles and 2 dashed circles of the 14 lists of `reference-traces-v80` are
reproduced exactly (no list holds a nuclear shot; the `nuclogo` sprites of kind 2 are in 154 of the digest frames of 4.E.13, in `ai-antinuke-intercept` and `ai-antinuke-pair`).

### 4.E.13 The items on the screen: the picture and the view rectangle

In every frame that has a view and holds a radar event of either kind (the stored frames with `steps >= 1`; **not** a frame with `steps` 0, E-Q8) the interface's panel pass makes, on `screen`, in this order, right after the panel's bottom
picture `PANELBOT` (the order of the whole frame is area A's and #1288's; the neighbouring lines of a frame are in Example E1):

1. `Blit("RADAR%20FINAL", posX, posY)`: the list line is `blit screen 0 36 126 89 RADAR%20FINAL 0 36` on The Pass;
2. `Outline(r0, r1, r2, r3, UiColour[14])`: the view's rectangle on the minimap, with

       r0 = rw * scrollX / MapW + posX                    r1 = rh * scrollY / MapH + posY
       r2 = rw * (32 * 16) / MapW + r0 - 1                r3 = rh * (26 * 16) / MapH + r1 - 1

   (`/` truncating, 32-bit; `32 * 16` and `26 * 16` are the view's size, 512 and 416, in pixels at 640 by 480, `VW` and `VH` of 4.A.10 at another size), using the **scroll as the frame draws it**
   (after the keys of 4.E.6 are handled); the list line `outline screen r0 r1 r2+1 r3+1 r0 r1 r2 r3 194`.
   Checked on the 8240 frames of the 14 lists of `reference-traces-v80`: `blit` and `outline` are on every frame that has a view and a radar event, with the stored values, and on no other frame but three of `ui-dialogs`, below.

Beyond the lists, the stored `interface` digests (`scopes.txt`) check this chapter's items on other maps: 190571 frames with
a view, in 93 recordings of `reference-traces-v80` on 32 maps (23 different minimap rectangles), whose stored `interface` count is the number of items
4.E.11 to 4.E.13 make there and which hold no ring and no radar `pixel`, have as their ordered `interface` digest that of
the frame line, those items and the cursor line. 624 of them hold a `pixels RADAR MAPPED` item (27 maps), and the menus
run `frontend-skirmish` on `Coast To Coast` is among the recordings. The only frames of this kind that differ when the edges are taken as
`16 MW - 32` and `16 MH - 128` are in `console-edge` and `console-units`; with `MapW` and `MapH` from the view, the 487 frames of the
first and 163 of the second in which `+edge` has set other edges, and which hold no ring and no radar `pixel`, agree.

An open dialog that redraws the screen may make the `Blit` and the `Outline` again in a frame with no tick (`ui-dialogs` frames 34 to 36, #1288's).

**The hot spots.** For the minimap's picking by the pointer (#1288), the module keeps, for each unit record of the last `RADAR_UNITS` event in order,
`(id, posX + bx, posY + by)`, and their count (damaged and hidden units included). (Replaced by every `RADAR_UNITS` event, the load's included.)

### 4.E.14 The load's events: the frame before the first view

The events raised while the tick counter is 0 (the match load's) come with tick 0 in the first frame drawn after the load, which has no view (`view` null,
`matchEvent` `PRESENTATION_MATCH_NONE`; frame 2 of every stored scenario that begins in a match, frame 274 of `frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse`, 832 of `frontend-menu-settings` and 161 of `frontend-endmission`, which start at the menus, and the same for a match
loaded from a saved game). Its radar events are, in the 128 recordings, `RADAR_MAPPED, RADAR_UNITS, RADAR_UNITS` (111 scenarios, the three loaded saved games among them) and the same followed by a `RADAR_MAPPED` (17: the 13 missions, `hailstorm-los-off`, `los-off-mapped-ai`, `sensors-floating-teeth-los-off` and `ui-right-click`). The first units snapshot of a load holds no unit in 16 recordings (the 13 missions and the three loaded saved games); the second holds units in all 128. The geometry, the targets, the picture and the mapped surface are made at the first of them (4.E.9 to 4.E.11) and the events are handled in order as above, with two differences: their draws on `RADAR MAPPED` and `RADAR FINAL` are not display items (the load's events make no `blit`, `sprite` or `pixels RADAR MAPPED` item), and a units event draws no hover and no rings (no stored load has a hovered or selected unit, and `blink` is 0, so a damaged unit's picture is left out; rings otherwise follow 4.E.12). The two surfaces still hold the results, as pixel indices: after a mapped event, `RADAR MAPPED` is the surface of 4.E.11; after a units event, `RADAR FINAL` is that moment's `RADAR MAPPED` with, over it, the pixels of each undamaged unit's picture `anims/fx.gaf:radlogo:<color>` (4 by 4, origin offset 1 1, transparent index 9; its top left at `(bx - 1, by - 1)`, a pixel outside the surface dropped) in record order, then the projectiles' pixels and sprites in record order. Each units event builds the final surface anew from the mapped surface as it is at that event, so only the last one shows.

After the last radar event of the frame the module makes, in this order, for each of `RADAR MAPPED`, `RADAR PICTURE`, `RADAR FINAL` (its `name` below is the spelled string, `RADAR%20MAPPED` and so on; the surface in memory: the mapped surface after the last event, the picture of 4.E.10, the final surface after the last units event),
when it has a pixel that is not 0: `Target(name)`, `Picture(name, w, h, 0, 0, 0, pixels)` for the bounding rectangle `x0 y0 x1 y1` of the pixels that are not 0 and `Pixels(x0, y0, name)`. The items of the stored frame 2 of each of the 14 lists of `reference-traces-v80` (after its `picture` definition lines) are, in this order (`ui-scroll-groups`):

1. `pixels RADAR%20MAPPED 11 0 30 16 ...` (this chapter);
2. `pixels bitmaps\loadgame2bg.PCX 0 0 ...`, the loading screen's backdrop (#1289);
3. `pixels RADAR%20PICTURE 0 0 126 53 ...` (this chapter);
4. `pixels RADAR%20FINAL 11 0 30 16 ...` (this chapter);
5. `pixels ARMMAIN2.GUI 0 0 ...` (`CORMAIN2.GUI` for a Core viewer; before the first view, the viewer's side is `PresentationLoad.side` in a session that starts in a match, and the side of the module's own `StartMatch` record in one that starts at the menus), the panel's picture, then `clear screen ...` (#1289), and the cursor line.

So #1289's backdrop comes between the mapped surface's three calls and the picture's, and everything else of #1289 after the final surface's. All 14 lists of `reference-traces-v80` reproduce the three radar pictures from the load's snapshots (the picture by 4.E.10, the other two by the rules above).
The hot spots of the last units event are kept (4.E.13).

**A loaded saved game.** The second units event of its load frame is the one more of `kit:docs/presentation-interface.md`,
section 2: taken after the saved game is loaded, with tick 0, it holds the saved game's units (3 in `load-midgame`, 4 in
`load-targets`), where the first holds none. The rules above take it as they stand: it builds `RADAR FINAL` anew, its blink is 0,
and the hot spots kept are its units'. In all three stored saved games every cell of the mapped snapshot is 0, so `RADAR MAPPED` has no pixel
to picture and `RADAR FINAL` holds the units' pictures alone: `pixels RADAR%20FINAL 6 5 22 14 @RADAR%20FINAL:16x9:adf5f61246131105`
(`load-midgame`) and `pixels RADAR%20FINAL 18 7 117 52 @RADAR%20FINAL:99x45:d7fd18fcaa9a45c3` (`load-targets`, its one damaged
unit left out). With the other items of `ui-scroll-groups`' frame 2 but the `RADAR MAPPED` one, these give the stored
whole-frame digest of frame 2 of both.

**The saved tick's units event.** A loaded saved game also raises a `RADAR_UNITS` event with the saved tick `t0` (4.E.12; 900 in
`load-midgame`, 150 in `load-targets`, 100 in `load-camera`), which comes in the first frame with a view, ahead of that frame's tick; in all three
its snapshot is byte for byte that of the load frame's second one. It makes no item either, no hover and no
rings, and the final surface and the hot spots it leaves are replaced by the first tick's units event. (That frame of `load-midgame` and of
`load-targets` has 9 `interface` items in `scopes.txt`, too few to hold items of this event beside the tick's.)

### 4.E.15 The interface records

`Scroll(tick, x, z)` and `View(tick, draws)` (`kit:docs/presentation-interface.md`; the log lines are `<tick> scroll <x> <z>` and `<tick> view <n>`,
`kit:docs/ui-log.md`, "The scroll snapshot" and "The view stream"):

- **`Scroll`**: at the **end of each tick's camera step** (4.E.4, with the frame's mouse event of 4.E.6 already acted on and the key events *not yet*), for
  the **match's first tick** always (tick 1 for a match from scratch; for one loaded from a saved game the tick after the saved
  one: 901 in `load-midgame`, 151 in `load-targets`) and for any later tick of the frame where `(scrollX, scrollY)` differs from the value of the last `Scroll` call. Checked
  on the `scroll` records of the 110 recordings of `reference-traces-v80`, with the units of `n`, `t` and Ctrl+C as 4.E.6 chooses them and each shake's two
  draws made where 4.D.2.1 puts them: 107 recordings are reproduced record for
  record. `console-ilose`, `console-iwin` and `meteors-earthquake` each end in one record of a tick after that of their last
  frame (30 after 29 in the first two, 170 after 169): no frame covers that tick, so a module cannot make the record, the gate
  leaves it out (`kit:docs/presentation-gate.md`, "Known gaps of the recording", "UI records after the last frame"), and every other
  record of the three is reproduced.
- **`View`**: at the end of each tick, after the camera step and the particles' step, with the **total** number of draws from the view stream made so far
  in the run (counted from the stream's start, before the first tick as well), for any tick where it differs from the count of the last
  `View` call, taken as 0 before the first call (in all 128 recordings it is above 0 at the match's first tick, so that tick has
  a call). Draws are counted in the order of the tick's own calls: the events' draws, then the shake's two, then the particles'. A draw made between
  two steps counts into the next tick. (The count of draws is area D's; this chapter adds the shake's two draws a tick.)

- **`Speed`** (4.A.8): made for a speed key as the frame takes it, after the frame's last tick step; the host writes the
  log line `<tick> speed <n>` with the frame's tick (`kit:docs/ui-log.md`). Checked: `view-speed`'s `31 speed 11`, `41 speed
  12` and `51 speed 11`, of frames 34, 44 and 54. The `21 speed 10` of `ui-dialogs` is the options menu's slider's
  (#1288).

A frame with `steps` 0 makes no `Scroll` or `View` call (no tick has run): a scroll made in it (a drag) is recorded at the next tick that runs.

#### 4.E.P Pointers of chapter 4.E

- **To D:** the shake requests are the `SIM_EVENT_SCREEN_SHAKE` events (4.E.5, 4.D.7: one machine, kept once); the order of draws inside a tick: events' draws, then 2 for the shake (when `running` is 1 and `counter > 0`), then the particles'.
  E needs the view stream's draws and, for the `View` record, the total count of draws.
- **To A:** `scrollX`, `scrollY` of each frame (the value after 4.E.6's mouse event and keys of that frame), the cursor world point `(cx, cz, ch)` (4.E.8), `SX`, `SY`.
  A provides: the view stream, `UiColour`, `G(x, z)`.
- **To #1288:** the interface type, the order mode, the pointer's regions (over the minimap, in the view), selection,
  hover, Shift and Ctrl state, the box-in-progress flag; E needs them. E provides: `Place`, `Focus`, `FocusPoint`,
  `Follow`, `StopFollow`, `Save`, `Restore`, the drag and mouse-scroll flags, the cursor position of the mouse-scroll, the
  hot spots (4.E.13), the key queue and the visit marks (4.E.6), `blink(t)`, the minimap geometry `posX posY rw rh`, and
  `MapW`, `MapH`. Also to it: the console line `NoShake` (4.D.7) and the dialogs that redraw the minimap in a tick-less
  frame (4.E.13).
- **To #1289:** `TargetFree` of the three radar targets at the end of a match.
- **From the files service:** `maps/<map>.ota`, `maps/<map>.tnt` (for a campaign match the menus started, the mission's files of 4.B.2 in their place), `palettes/palette.pal`, `palettes/palette.alp`, `anims/fx.gaf` (`radlogo`, `radlogohigh`, `nuclogo`) and `gamedata/sidedata.tdf` (`commander`).

## 5. Exactness

### 5.A Exactness of chapter 4.A

- **ScaleSin(a, s)**, **ScaleCos(a, s)**: `T[i] = round(8192 sin(2 pi i / 512))` for `i` in 0..511 (round half to even; exact against the
  game's table). `ScaleSin(a, s) = (T[((s16(a) + 32) >> 7) & 511] * s + 4096) >> 13` with the product and sum in 64 bits and the
  result's low 32 bits; `ScaleCos(a, s)` the same with `u16(a) + 0x4020` in place of `s16(a) + 32` (`>> 7`, `& 511`).
- **Turn2(a, (x, y))**: nothing when `s16(a) == 0`. Else `th = s16(a) * 9.587379924285e-05` (a double), and
  `x' = x*cos(th) - y*sin(th)`, `y' = y*cos(th) + x*sin(th)`, evaluated in the x87's extended precision (products and the
  sum in 80 bits) and each rounded to the nearest integer, ties to even. Double precision gives the same integers on every
  sample of this chapter.
- **Turn3(p, (bank, heading, pitch))**: `(x1, y1) = Turn2(bank, (p.x, p.y))`; `(y2, z2) = Turn2(pitch, (y1, p.z))`;
  `(x3, z3) = Turn2(heading, (x1, z2))`; the result is `(x3, y2, z3)`.
- Fixed point: all world values are 32-bit two's complement 16.16; a product by a fraction is `(a * f) >> 16` in 64 bits.
- **G(x, z)**, the ground height of the world point whose whole parts are `xw`, `zw`: `xc = xw >> 4`, `zc = zw >> 4`,
  `xf = xw & 15`, `zf = zw & 15`; -1 when `xc < 0`, `xc + 1 >= MW`, `zc < 0` or `zc + 1 >= MH`; else with `a, b, e, f` the height bytes of the cells
  `(xc, zc)`, `(xc + 1, zc)`, `(xc, zc + 1)`, `(xc + 1, zc + 1)`: `r1 = a + xf * (b - a) / 16`, result
  `r1 + zf * ((e + xf * (f - e) / 16) - r1) / 16`, every `/` truncating toward zero.
- Outline areas: `Outline(l, t, r, b)` has the box `l t r + 1 b + 1`; `Fill` has its right and bottom edges excluded; a rectangle the
  source draws as an inclusive `{left, top, right, bottom}` is `Fill(left, top, right + 1, bottom + 1)`.

### 5.B Exactness of chapter 4.B

- `scrollX`, `scrollY`, `x`, `y`, `l`, `t`, `q`, `parity`: 32-bit signed integers; `/` and `%` the C operators (truncating); `>>` on non-negative values except in 4.B.7 where it is the arithmetic shift of a signed value.
- `fx * 8`, `fz * 8` use the definition's 16-bit signed footprint.
- `shade` is `(H0 + H1 + H2 + H3) >> 3`: the sum of four unsigned bytes, at most 1020.
- The view's 16.16 coordinates: `x >> 16` is an arithmetic shift of a 32-bit signed value, then taken as a 16-bit signed value.
- `ViewFeature.spot`, `frame`, `shadowFrame`, `cellX`, `cellZ` and `featureIndex` are unsigned 16-bit values; the spot's kind is `(spot >> 12) & 3` and its number `spot & 0x7ff`. `N` of 4.B.10 is a 32-bit signed count of ticks.
- No floating point and no random draw is made by anything in this chapter.

### 5.C Exactness of chapter 4.C

- Positions are signed 32-bit 16.16; `whole` is the arithmetic shift by 16 and gives a signed 16-bit value used as an
  `int`. `scrollX << 16` wraps as a 32-bit `int`.
- `ax ay az`, `tx ty tz` and the angles of 4.C.5 are signed 16-bit and print as decimal integers; `mx my mz` are 32-bit.
- The row's division truncates toward zero (`scrollY` below 0 never occurs in the stored data); `vy = trunc(scrollY / 16)`.
- `build` is never converted: the four bytes of the view's single. The light's products are single precision with `0.01f`
  the nearest single to 0.01.
- `pose.bank`, `pose.heading` and `pose.pitch` and `u.bank`, `u.heading`, `u.pitch` are signed 16-bit; `pose.tick` and
  `pose.unit` are 32-bit; the differences of 4.C.5 are taken in 16 bits.
- The footprint box is exact in integers (`8*fx` pixels each side). The model height `H` is a sum of 32-bit values, and
  the box test uses `whole(H)`.
- The unit table's name compare is by ASCII byte with `A`-`Z` folded to lower case.
- The shadow pictures' sizes (4.C.6a) need the kept picture's key pixels and the shadow's exactly as `specs/host-display.md`
  gives them ("The picture of a model" and step 1 of "Drawing a `model` item"), its single precision rules and its fill
  rules included; `L` is integer arithmetic.
- The kept pictures' sizes (4.C.6a): one `Turn3` (5.A) for each piece on the way up, each rounding to integers before the
  next offset is added; the file's negations, the sums of offsets and moves and `-p.z` wrap in 32 bits. Double precision
  gives all 16,149 sizes of `view-fleet`.
- Every integer printed by the host is signed decimal; the item passes `int`s.

### 5.D Exactness of chapter 4.D

| Quantity | Width and rule |
| --- | --- |
| positions of records, particles, projectiles, debris | signed 32-bit, 16.16 fixed point, additions wrap |
| `whole(v)` | `v >> 16` arithmetic, read as signed 16-bit |
| screen coordinates of particles | computed in `int` from whole parts and the scroll, then wrapped to signed 16-bit as marked `s16` (all values of the stored data are small) |
| `scale(n)` | `trunc(r * n / 32768)`, 64-bit product, truncation toward zero |
| divisions of signed values | truncate toward zero; `>>` of signed values is arithmetic |
| the wind's step | `windX * 8`, `windZ * 8` (x and z), `gravity * 4` (smoke) or `* 16` (timed plume) for y, 32-bit products |
| lengths (beams, sparks) | x, y, z to single-precision floats, then squares, sum and `sqrt` in double precision, truncated toward zero (nano beams **[V]**, 4.D.4.5; the teleport's sparks the same **[S]**); wake and lightning lengths: x, y, z converted straight to double precision (no single-precision step), then the same |
| beam velocity | `vel / s`, three 32-bit divisions toward zero; thrust and wake step vectors: `(c * g) >> 16` with a 64-bit product |
| the explosion shadow noise | the arithmetic of 4.D.6.4 in double precision: the constant 1.33 (the double nearest to it), the square root, the `32.0` product and the truncation to an integer then a byte |
| the nano beam width `s` | the product `len * 65536` in 64 bits, truncating quotient by 0x40000, the high 16 bits of its low 32 bits as a signed 16-bit number (= `floor(len / 262144)`); teleport: the same with 327680 |
| angle fields of items | signed 16-bit; the sums `rotY + 0x8000`, `rotX + 0x8000` wrap in 16 bits |

### 5.E Exactness of chapter 4.E

- Integer widths: positions, scroll and target are 32-bit signed. `MapW * (mx - posX)` fits (a map of 32768 pixels at most). `rw`, `rh`, `posX`, `posY`
  are 16-bit in the game (126 at most). A unit record's `x` is a 16-bit signed number, its `y` and a projectile's `x`, `y` 32-bit signed; `bx = x * rw / MapW` is a 32-bit product, truncated.
- Rounding: every `/` truncates toward zero (C), including for negative numerators (the centre on the mouse with the pointer above or left of the
  picture, the shake's offsets `dx / 2`); `>>` is arithmetic; the follow position takes the whole part of `pz - (py >> 1)` as a 16.16 subtraction, the
  units' snapshot records and the screen mapping take `whole(z) - (whole(y) >> 1)`: the two differ by one when `y` has an odd whole part.
- No floating point in this chapter.
- The gray table's candidates, ties and the blink phase are exact as written; `GRAY` is built from `palettes/palette.pal` of the files service (4.E.11), which the kit does not hold. The shake's `sumX * counter` and `sumY * counter` are 32-bit products, `r1 * dx` and
  `r2 * dy` 64-bit.

## 6. Quirks

### 6.A Quirks of chapter 4.A

- **A-Q1** The game's model data has every x and every z negated against the `.3do` file: a vertex, and a piece's offset,
  `(x, y, z)` in the file is `(-x, y, -z)`. The selection box of the Arm lab shows the z (it is 1 pixel lower with the file's
  z); no stored selection box is of a unit whose first piece reaches differently far to its two sides in x, and the x shows
  in the sizes of the pictures of 4.C.6a (`view-fleet`).
- **A-Q2** A hit point bar whose `width` is 0 still fills one column; `health > 0` only.
- **A-Q3** The frame of a hit point bar is 35 by 5 pixels and its coloured bar 3 rows high, from `X - 16`, `Y + 9`.
- **A-Q4** The group digit is made only with the damage-bars option; there is no digit without the bars.
- **A-Q5** The message log of 30 slots drops its oldest message on an add only while `head < textLines`; with `head` from `textLines` to 29 it grows to 29 messages and the next add empties it (4.A.7, the table).
- **A-Q6** The cursor cross of overlay mode 2 is at the cursor's world position, not at the world origin.
- **A-Q7** The unit rows are bucketed by `(z - scrollY) / 16 + 16` with the division toward zero, so units up to 15 pixels above the
  view fall in row 16, as units below it do (both `z - scrollY` in `-15 .. 15`).
- **A-Q8** `FRATE` counts frames drawn (33 ms each, whatever the ticks), not ticks.
- **A-Q9** A selected unit that is none of the followed, the unit-index and the hovered unit gets the marker of a move order but
  not its path trail.
- **A-Q10** A key's held state (Shift) is seen by the frame the event is listed in, a key press and a mouse press one frame later
  while ticks run.
- **A-Q11** `igpaused` appears one frame after the key while ticks run.
- **A-Q12** A ground unit (`ViewUnit.ground` 1) whose unit row is below `skip` or at `skip + h` or above (a unit above the first map row,
  or beyond the last row of the feature window) is not drawn at all, though a unit with `ground` 0 in the same row is.
- **A-Q13** With "show ranges" on, the `"weapon3 range"` circle is made when slot **0**'s flag bit is set, with slot 2's range;
  and a slot without a weapon key has the weapon of `ID` 0, so a unit with one weapon draws a third circle of radius 16. The
  `mincloak` circle is drawn whether or not the unit is cloaked.

### 6.B Quirks of chapter 4.B

- **B-Q1.** The `height` key is kept in an unsigned byte: `height=260` is 4, so such a feature draws in pass 1. In the stock data 27 definitions have a `height` above 255 (`FogStrata05` is 260, giving 4, and so is drawn in `B.F1`; `Building01` is 460, giving 204). The pass is decided by that byte, not by the sprite's size.
- **B-Q2.** `animating`, `animtrans` and `shadtrans` are one-bit fields: a value is reduced to its lowest bit (2 reads as 0). No stock file has a value other than 0 or 1.
- **B-Q3.** `animtrans` and `shadtrans` decide `SpriteBlend` against `Sprite` only for a feature without a spot. A spot's picture and shadow are always `Sprite`, even when the picture's layers blend.
- **B-Q4** (named `ui.map-features-ignore-los` in #1). A feature is drawn whatever the viewer has seen, under the fog: black fog covers it, gray fog does not. Only a feature with `nodrawundergray` follows the sight test.
- **B-Q5.** The pass is decided by `height` in the feature's definition and not by a sprite: a rock of height 4 is drawn before every unit of the frame, a tree of height 40 in the row loop with the ground units.
- **B-Q6.** The window of 4.B.3 stops one cell short of the map's last row and last column: a feature there is never drawn, whatever the camera shows, and the four heights of 4.B.4, at linear numbers `c`, `c+1`, `c+W`, `c+W+1`, are always cells of the grid.
- **B-Q7.** Another player's shared map (`LOS_RADAR_SHARE_MAP`) makes cells seen in the viewer's `sight` without making 3.1c take its fog masks anew: those cells keep their black until a change of the viewer's own seen cells, or rule 3, 4, 5 or 6 of 4.B.6 ("When the masks are taken"), makes it take them. A module that follows rule 2 takes them anew at once and so shows those cells otherwise on those frames: that is the one case in which a change of `sight` does not take the masks anew in 3.1c. No stored scenario shares a map with its viewer and has a stored display list, so this is not recorded (Unrecorded).
- **B-Q8.** A tile whose gray mask is 15 but whose black mask is not draws the whole gray rectangle and then, if the black mask is not 0, the black frame over it (item 3 then item 4), which is not the same as the `Fill` of a black mask 15.
- **B-Q9.** The picture variant of a tile, `v = (q + i + j) & 3`, depends on the scroll through `q`, so the fog's picture of a tile changes as the camera moves by 32 pixels, even when the fog's shape does not.
- **B-Q10.** In game type 1 the unit type table that step 3 of 4.B.2 walks holds only the units of the mission's use-only list, so the corpse features, and every index after the map's and the mission's, differ from a skirmish's on the same map.

### 6.C Quirks of chapter 4.C

- **C-Q1** (the pose angles lag): `ax ay az` are the angles the model was last posed with: they follow the unit only
  when a component differs by 8 or more from the turn the poses or the last draw left (4.C.5).
- **C-Q2** (cargo): a unit that has only ever been carried draws `n` in every frame.
- **C-Q3** (the bottom rows): the first pass stops at `mapHeight - 1 - y0`, so a ground unit in the last map row is not
  drawn at all; a non-ground unit is drawn in any row 0 to 57 (`HR - 1` at another size, 4.A.10).
- **C-Q4** (row overflow): a row has 44 slots (`WS` at another size); the units past the 44th of a row are written over the next row's slots, where
  that row's own units overwrite them or are overwritten, and each row draws its own count of slots (4.A.2.1): some units
  are drawn twice in a frame and some not at all.
- **C-Q5** (cloak in debug mode): every item says `cloak` 1 while the debug overlay's mode is not 0, cloaked or not.
- **C-Q6** (no script, no unit): a unit whose type has no COB file is never drawn.
- **C-Q7** (what `m` means for a structure): it is the activation bit, whatever the structure does.
- **C-Q8** (the piece order): the pose list's second step swaps by position: the piece that stood at `i` moves to `j`.
- **C-Q9** (what a tick hides): a script's `cache`, `dont-cache`, `shade` or `dont-shade` of a piece takes the unit's kept
  picture away even when the piece's bit has the value it is set to.
- **C-Q11** (the picture memory): a unit's kept picture or shadow picture goes when a later one is laid over it, however
  lately it was drawn, and a picture that has grown by a few bytes moves on and leaves its old stretch unused until the
  position comes by (4.C.6a; `view-fleet` frames 99 to 103, E7). A shadow picture, which no item shows, takes room as any
  other picture does, so it changes where later new pictures lie, and it can take the kept picture of its own unit as it is
  placed.
- **C-Q10** (a finished build takes the kept picture): a unit whose `buildLeft` was not 0 when it was last drawn and is 0
  now has no kept picture (4.C.6 step 1), though nothing else in its view changed and no pose names it. `orders-factory`
  frame 732 is the one stored frame this decides: the `armlab` (unit 2) draws `n` where its kept picture would give `k`
  (E6); the two other stored finishes, of `armpw` in `orders-factory` frame 1279 and `ui-scroll-groups` frame 573, are of
  units that had only been drawn as `cargo` until then (`cargo` in the frame before, `model` in that frame), so their draw count is 0
  and they draw `n` (C-Q2). The activation bit rising in `ui-scroll-groups` frame 26 and
  `ui-build-menu` frame 26 (no build in progress there) has `k`.

### 6.D Quirks of chapter 4.D

- **D-Q1** What a frame draws makes particles and draws numbers: every frame with exploded pieces (also the 0-step frames of a
  pause) adds one smoke puff for each piece with the smoke bit and one flame system for each piece with the fire bit. The draws belong to the next tick's count, and the
  new systems are first stepped by the next tick. **[V]** (E4, E5)
- **D-Q2** A system made by an event of tick `t` is stepped at `t` already, so its first record's first frame change is
  `H - 1` ticks after the event, one tick sooner than for a record a frame made. **[V]** (E3)
- **D-Q3** A zero shake `(0, 0, 0)` still halves the strength and resets the counter to the halved value; the shake offset is
  added to the scroll and kept (a random walk), not applied to a drawing offset.
- **D-Q4** A timed plume ignores its deadline and never ends, and is drawn whatever the sight. **[S]**
- **D-Q5** A list holds 401 systems at most (the oldest is dropped when it holds more than 400), 1000 systems exist at most; a
  system not made makes no draws. **[S]**
- **D-Q6** A nano particle whose flight is under one tick (`s` 0) is not made, but its six numbers are drawn and its index still
  counts for the colour. **[S]**
- **D-Q7** A projectile item is made for a shot far outside the camera's rectangle; the shadow sprite of the same shot is then
  empty and is not an item. **[V]** `ViewProjectile.time` is an absolute end tick, not an age.
- **D-Q8** A shot of kind 2 whose point is outside the battle view stops the drawing of every later shot of the frame. **[S]**
- **D-Q9** A shot of kind 3 has a turn that 3.1c never sets (the stored lists hold zeros); a shot of kind 1 gets `0x8000` added to its heading and pitch.
- **D-Q10** A piece with both trail bits draws both, the smoke puff first, and a piece with neither draws nothing.
- **D-Q11** A smoke record is removed in the update in which its frame reaches its limit: the last frame of its animation
  is never drawn (the frames drawn are 0 to `lim - 1`). **[V]**
- **D-Q12** A wake or bubble is removed when the ground under it is not below the sea level, and the ground height is -1
  outside the map, so a wake outside the map is not removed by this. **[S]**
- **D-Q14** A wake whose particles are all removed by the step of its creation tick makes no second emission, so the map's heights
  change the draw count. **[V]**
- **D-Q15** The draw of `SIM_EVENT_FORCES_DESTROYED` and of `SIM_EVENT_PLAYER_LEFT` is made where the event stands in the tick's order, before the
  shake step and after the smoke events that precede it. **[V]**
- **D-Q13** `forces destroyed` draws one number to choose its text. The nano beam draws 60 numbers over two ticks. A lightning
  shot draws every frame, not every tick.

### 6.E Quirks of chapter 4.E

- **E-Q1 The mapped picture is stale between mapped events.** The picture the minimap shows follows the `RADAR_MAPPED` snapshots only (at ticks that are multiples of
  30 where the explored cells changed, and after a line-of-sight recalculation); between them the view's sight grid moves and the picture does not. A module that redraws it from the view every tick has 41 `pixels` items where the
  lists have 30, and different pixels.
- **E-Q2 The units of a 30-tick update are those before the update.** At `tick % 30 == 0` the units snapshot is taken before that tick's sensor update
  and the view's `blips` hold the state after it: an enemy that the update reveals is drawn one tick late and one that it hides one tick late (`orders-air-fights`: the snapshot of tick 30 holds 2 units, that of tick 31 seven).
- **E-Q3 A multiplayer match centres on its last human's start.** With several human slots on the machine the camera starts at the highest one's start
  position (`allied-victory`: slot 3's `(3824, 1520)`, scroll `(3568, 1312)`), not the viewer's `(1264, 272)`.
- **E-Q4 Restoring a never saved camera slot jumps to the map's top left.** The slot's "valid" test is always true, and the slots are 0.
- **E-Q5 The approach never closes a 1 pixel gap.** `d / 2` truncates, so `d = 1` or `-1` stays: after a shake the scroll can rest one pixel off the target
  (`commander-death` ends at `(303, 31)` with the target `(304, 32)`).
- **E-Q6 The shake moves the scroll itself.** There is no separate offset: a shaken scroll is a real scroll that the next approach pulls back by halves,
  so the shake persists as the return, and the follow's target is the unshaken one. The clamp is applied after it.
- **E-Q7 The picture is the minimap block's top left corner.** The map's minimap block (252 wide) is not scaled to `rw x rh`: only its first `2 rw` by
  `2 rh` pixels are used, so the picture shows the map cropped on the right and bottom when the block's content is larger.
- **E-Q8 No minimap items in a frame with no tick.** The panel's `blit` and `outline` appear only in a frame that holds a radar event.
- **E-Q9 Keys act one tick later than the mouse.** While ticks run, a key listed in frame `F` changes the target after frame `F + 1`'s last step; the same event as a
  mouse event would have acted before that step. A restore (`Place`) made by a key is drawn in frame `F + 1` but recorded by `Scroll` at the tick
  of frame `F + 2` (this last part follows from the order of the frame's stages; the restore of `ui-scroll-groups` tick 200 restores the position it saved and changes nothing; `view-fog-edges` restores a
  slot never saved).
- **E-Q10 The arrows and the edge do nothing in a test-mode run.** The frame time is 0 there.
- **E-Q11 Every radar event draws.** A tick with two units events (`console-sight`, `ai-squads`) makes the unit items of both, each starting with the blit of the mapped surface; the hot spots are the last one's. (The load's events make no item, 4.E.14.)
- **E-Q12 A press is seen once, and then the last move comes back.** Button events queue and moves do not (4.E.6): after a press or a release is read, a frame with nothing queued reads the last move again, with that move's position and held state, even when the button event was elsewhere.

## 7. Examples

### 7.A Examples of chapter 4.A

Each is recomputed from the rules above and equals the stored line.

1. **Terrain** (`ui-scroll-groups` frame 46, tick 43): `terrain screen 128 32 640 448 The%20Pass 304 32`, from `Terrain("The%20Pass", 304, 32,
   128, 32, 640, 448)` (`PresentationLoad.map` is `The Pass`). The frame's order, from the list: 5 radar items (interface), `terrain`, 16 interface items, 7 feature sprites, the 4
   selection lines of unit 1, `model armcom`, 5 feature sprites, `model armlab`, 2 feature sprites, `sprite_blend cursormove`, 4
   `sprite pathicon`, the fog (stages 1, 4, 7, 9, 14, 17).
2. **Selection box** (`ui-scroll-groups` frame 46): unit 1 (`ARMCOM`), `x = 36699196`, `y = 65536`, `z = 15718857`, `heading = 1044`,
   `pitch = 0`, `bank = 0`; scroll `304 32`; root piece vertices give `lo = (-1048576, 0, -1048576)`, `hi = (1048576, 0, 1048576)`. Offset
   `(36699196 - 19922944, ·, 15718857 - 2097152) = (16776252, 65536, 13621705)`. Corner 0 `(-1048576, 0, -1048576)` rotates by 1044 to
   `(sx, sz) = (-938549, -1148107)`: `xx = (-938549 + 16776252) >> 16 = 241`, `zz = (13621705 + 1148107) >> 16 = 225`, `yy = 1`, point
   `(241 + 128, 225 - 0 + 32) = (369, 257)`. The four points `(369,257) (401,254) (398,222) (366,225)` give
   `line screen 369 254 402 258 369 257 401 254 233`, `line screen 398 222 402 255 401 254 398 222 233`,
   `line screen 366 222 399 226 398 222 366 225 233`, `line screen 366 225 370 258 366 225 369 257 233`.
3. **Drag box** (`ui-click-select`, mouse down listed in frame 14 at 384 240): frame 15 has
   `outline screen 384 240 385 241 384 240 384 240 255`.
4. **Frame rate** (`display-debug-overlay`): frame 14 `text screen 131 32 176 46 comix 255 254 254 131 32 FRATE:%200%0A`,
   `text screen 188 32 233 46 comix 255 254 254 188 32 [Release]`, `text screen 494 32 604 46 comix 255 254 254 494 32 MODE%20DEBUG%20INFO%20OFF`;
   frame 32 `FRATE:%2019%0A`: `clock = 33 * 13 = 429` at the first call (frame 14, `read` 0), `accum` 429 after it, `+ 33` a frame, `1023 > 1000` at
   frame 32 (the 19th call): `rate = 19`, `accum = 23`.
5. **Debug overlay** (`display-debug-overlay` frame 26, scroll `304 32`, `sea` 0): `cx0 = 19`, `cy0 = 2`, cell `(19, 2)` has height 1:
   `p0 = (16 * 27 - 304, 16 * 4 - 0 - 32) = (128, 32)`, `p1 = (144, 32)`, `p3 = (128, 48)`: `line screen 128 32 145 33 128 32 144 32 255`,
   `line screen 128 32 129 49 128 32 128 48 255`. The 1666 `Line` items of the frame minus the cross and its 19 `Polygon` items are reproduced exactly (the commander's cell `(34, 14)`, whose `cells` entry is 1 and height 0, gives `p0 = (368, 224)` and `polygon screen 368 224 385 241 1 368,224 384,224 384,240 368,240`), the cross is `line screen 128 32 131 33 126 32 130 32 255` and `line screen 128 32 129 35 128 30 128 34 255`.
6. **Order overlays** (`ui-scroll-groups` frame 46, tick 43, Shift held, unit 1 with one order of kind 26 at
   `(31195136, 65536, 23592960)` created at tick 42): the marker `anim` 14, `nn = (43 / 16) % 8 = 2`:
   `sprite_blend screen 285 345 316 376 anims/cursors.gaf:cursormove:2 300 360`; `t = 1`, `p = 1 * 0x300000 / 30 = 104857`;
   the four `pathicon` sprites at `(383, 241)`, `(355, 280)`, `(328, 319)`, `(300, 359)` (items `sprite screen 378 236 389 247
   anims/cursors.gaf:pathicon:0 383 241` and so on). Frame 49 holds two orders: both markers and 3 + 2 pathicons.
7. **Message** (`combat-deaths` frame 704): the log holds `Solar Collector: five` (key 1, unit the solar's id, last 10). `y = 52`, `x = 138`; `S` is
   frame 83 (width 8, y offset 11, `hI` = 12): `sprite screen 138 53 146 65 anims/hattfont12.gaf:Haettenschweiler%20(120):83:0,-1 138 52`; `o`
   (frame 111, width 7, y offset 9): `sprite screen 146 55 153 65 ...:111:0,-3 146 52`. Frame 880 shows nine lines at `y = 52, 66, ... 164`.
8. **Message with a logo** (`commander-death` frame 190): `quad screen 138 136 150 148 textures/logos.gaf:32xlogos:0 138,136 149,136
   149,147 138,147 0,0,32,0,32,32,0,32`, then the glyphs of `Arm forces have gone to a better place` from `x = 154`, `y = 136`.
9. **Placement box** (`view-overlays`, `ARMSOLAR`, footprint 5 by 5, scroll `304 32`, `sea` 0, line of sight on). The mouse
   move to `440 300` listed in frame 65 is the pointer of frame 66: the cursor's world point is `cx` 616, `cz` 300, the cell
   `s16((616 * 65536 - 5 * 524288 + 524288) >> 20)` = 36 and, likewise, 16. The footprint's ground level is 1. The site is
   not valid: unit 4 stands in cells of the footprint, the first of them `(36, 18)`. `x = 16 * 36 - 304 + 128 = 400`,
   `y = 16 * 16 - (1 >> 1) - 32 + 32 = 256`, and the far corner is `400 + 80`, `256 + 80`:
   `outline screen 400 256 481 337 400 256 480 336 213` and
   `outline screen 401 257 480 336 401 257 479 335 213`. The cells and boxes of the later pointers, all valid and with
   height 1: frames 72 to 77, cell `(38, 16)`, `432 256 512 336`; frames 78 to 87 and 94 to 107, `(38, 18)`,
   `432 288 512 368`; frames 88 to 93, `(34, 21)`, `368 336 448 416`; colour 233, as in
   `outline screen 432 256 513 337 432 256 512 336 233`.

### 7.B Examples of chapter 4.B

Each was recomputed from the text of this chapter and compared with the stored list. Scenario lists are `kit:reference/displaylists/<scenario>.txt.xz`.

**E-1. A tree with a shade, a pass-2 feature** (`ui-scroll-groups`, frame 156, tick 153, `scrollX` 1435, `scrollY` 189; map 224 by 102). The anchor cell (112, 22) is feature 4, `Tree4` (`filename=trees`, `seqname=tree1`, `seqnameshad=treeshad`, `footprintx=footprintz=1`, `height=40`, `animtrans=0`, `shadtrans=1`). The window is `x0` 79, `y0` 0, `w` 44, `h` 53, `skip` 5. The map's heights of the four cells are 53, 87, 70, 93: `sum` 303, `shade` 37. `x = 1*8 + (112+8)*16 - 1435 = 493`; `y = 1*8 - 37 + (22+2)*16 - 189 = 166`. The height key is 40, so the items are in `B.F2(22)`. The stored items:

    sprite_blend screen 490 138 544 172 anims/trees.gaf:treeshad:0 493 166
    sprite screen 480 103 508 167 anims/trees.gaf:tree1:0 493 166

The other two features of that frame that the script lists, (118, 23) and (119, 25), have shades 77 and 88 and positions (589, 142) and (605, 163).

**E-2. A pass-1 rock and the row order** (`ui-click-select`, frame 5, tick 2, steps 1, `scrollX` 304, `scrollY` 32; window `x0` 9, `y0` 0, `w` 44, `h` 44, `skip` 14). The anchor cell (33, 19) is `RockMetal3` (footprint 3 by 3, `height=4`, so pass 1): `x = 3*8 + (33+8)*16 - 304 = 376`, `y = 3*8 - 0 + (19+2)*16 - 32 = 328` (the four heights are 1, so `shade` is 0). The list holds, in this order and all on `screen`:

    sprite screen 349 298 408 364 anims/rocks.gaf:rockmetal3:0 376 328      (B.F1)
    sprite_blend ... treeshad2:0 568 88 / sprite ... tree2:0 568 88          (B.F2(5))
    ... leafshad:0 632 88 / leaf2:0 632 88                                    (B.F2(5), cell 50,5)
    ... leafshad:0 632 168 / leaf3:0 632 168                                  (B.F2(10))
    ... leafshad:0 520 232 / leaf1:0 520 232                                  (B.F2(14))
    model screen 128 32 640 448 armcom armcom 384 240 ...                    (the ground unit 1)
    sprite_blend ... leafshad:0 88 264                                       (B.F2(16))
    model ... armpw armpw 444 280 ... / model ... armpw armpw 324 300 ...     (the ground units 2 and 3)
    ... leafshad:0 584 296 / leaf3:0 584 296                                  (B.F2(18))
    ... leafshad:0 584 376 / leaf2:0 584 376                                  (B.F2(23))

(The first tree of the list, (46, 5), has the pictures `treeshad2:0` and `tree2:0`.) The ground unit 1 has `ViewUnit.z` 15728640, `zw` 240, sort row `(240 - 32) / 16 + 16 = 29`, and `i = 29 - skip = 15`, so it comes after `B.F2(14)` and before `B.F2(15)`; its next feature row is 16. Units 2 and 3 have `zw` 280 and 300, sort rows 31 and 32, `i` 17 and 18: after `B.F2(16)`, before `B.F2(17)` and `B.F2(18)` respectively (the feature of row 18 is at cell (47, 18)). The cell (16, 16) is on screen as `leafshad:0 88 264` with area `128 218 133 265`, and its tree picture `leaf3:0 88 264` has an empty area (it lies left of the view), so only the shadow is in the list. The interleave is checked against the list in every frame of `ui-click-select`, `display-chat-dither`, `combat-deaths`, `orders-air-fights`, `orders-factory`, `ui-scroll-groups` and `ui-antinuke-range`, with the drawn units' own order (A) taken from the list.

**E-3. The fog** (`ui-click-select`, frame 5, same scroll; `gridWidth` 112, `gridHeight` 51, `sightOptions` 7, `mapWidth` 224, `mapHeight` 102). `rX` is 16, so `fx = 16 - 16 = 0`; `rY` is 0, so `fy = -16 - 0 = -16`; `gx0 = 304/32 = 9` (since `rX >= 16`), `gy0 = 32/32 - 1 = 0`; `q = (32+16)/32 + (304+16)/32 = 1 + 10 = 11`; `parity = 336 & 1 = 0`. The tile (0, 0) has corner cells (9,0), (10,0), (9,1), (10,1), all `VIEW_SIGHT_HIDDEN` (0): `lo` 15, `hi` 15: `Fill 128 32 160 48 0` (`l = 128`, `t = 32 - 16 = 16`, clipped by the host). The tile (1, 0): cells (10,0), (11,0), (10,1) hidden and (11,1) in sight (2): `lo` = 1+2+4 = 7, `hi` = 7, `v = (1+0+11) & 3 = 0`: `SpriteGray anims/fog.gaf:Gray1:6 160 16` then `Sprite anims/fog.gaf:Black1:6 160 16`. The tile (2, 0): cells (11,0) hidden and (12,0), (11,1), (12,1) in sight: `lo` 1, `hi` 1, `v = 1`: the frames are `Gray2:0` and `Black2:0` at `192 16`. The stored items for these three tiles (the host's areas included):

    fill screen 128 32 160 48 0
    sprite_gray screen 160 32 192 48 anims/fog.gaf:Gray1:6 160 16
    sprite screen 160 32 192 48 anims/fog.gaf:Black1:6 160 16
    sprite_gray screen 192 32 210 34 anims/fog.gaf:Gray2:0 192 16

The tile (2, 0)'s `Black2:0` is at origin `192 16` and its picture lies above row 32, so its area is empty and it is not in the list. The frame's 270 tiles make 23 items, and the list holds the same 23.

**E-4. A dying tree** (`commander-death`, frames 184 to 190; the commander's wreck destroys the trees near it). At the anchor cell (50, 1), feature 6 (`Tree5`, `seqnamedie=conifboom`, `seqname=tree2`, `seqnameshad=treeshad2`; the entry `Conifboom` has 23 frames of duration 3, kind 1 in the file and then once), the row's `spot` is 0 at frame 184 (tick 181, standing: items `treeshad2:0` and `tree2:0`) and `0x2800` from frame 185 (tick 182) to frame 192 and after (`VIEW_SPOT_PRESENT` and kind `VIEW_SPOT_DIE`, number 0); its `frame` is 0 at frames 185 and 186 (tick 183), 1 at 187 (tick 184), 1 at 188, 2 at 190 (tick 187), and its `shadowFrame` 0 throughout. The items from frame 185 are those of the `die` entry:

    frame 185  scroll 296 22   sprite screen 608 32 640 40 anims/trees.gaf:Conifboom:0 640 34
    frame 186  scroll 288 27   sprite screen 616 32 640 35 anims/trees.gaf:Conifboom:0 648 29
    frame 187  scroll 283 16   sprite screen 615 32 640 47 anims/trees.gaf:Conifboom:1 653 40
    frame 190  scroll 308 25   sprite screen 581 32 640 40 anims/trees.gaf:Conifboom:2 628 31

(`x = 8 + 58*16 - 296 = 640` and `y = 8 - 0 + 3*16 - 22 = 34` at frame 185; no shadow because `seqnamedieshad` is absent. The camera shakes, 4.B.1.) Frames 185 and 186 are a dying tree whose `frame` is 0, as a standing tree's is: the row's `spot` tells them apart. Each of the 29 spots of `commander-death` that end in the recording is followed, at its cell, by a row with the index of its definition's `featuredead`.

**E-5. The dithered fog** (`display-chat-dither`, frame 30, tick 27; the line `+dither` has been sent at an earlier tick; frame 29 is not dithered). `scrollX` 304, `scrollY` 32, `parity` 0. The tile (1, 0) has `hi` 15 and is now `dither screen 160 32 192 48 0`, then `sprite screen 160 32 192 48 anims/fog.gaf:Black1:6 160 16`; the tile (2, 0) has `hi` 7: `sprite_erase screen 192 32 224 48 anims/fog.gaf:Gray2:6 192 16 0`. Frame 30 is the only dithered frame of the list: its 36 `sprite_erase` items and its `dither` items equal what the draw makes (E-3's rules with option B-Opt-2 on), and frame 29 equals the undithered draw.

**E-6. The fog's top edge** (`commander-death`, frame 189, tick 186, `scrollX` 294, `scrollY` 14): `gy0 = 14/32 - 1`: C division gives 0, minus 1 is -1 (`rY` is 14, below 16). The first row of tiles stands on sight row -1 (outside), and the top copy gives row 0 its bits 1 and 2 from bits 4 and 8: the stored tiles are `(lo, hi)` (15,15) (15,15) (15,15) (5,5) (0,0) ... for row 0 and (15,15) (15,15) (7,7) (1,1) (0,0) ... for row 1. The same tiles without the top copy do not equal the list.

**E-7. A shake of a resting camera: the fog of one scroll placed by another** (`view-victory`, frames 32 and 33; `gridWidth` 112, `sightOptions` 7). Frame 32 draws the terrain at `304 32`, where the camera rests: its masks have `gx0 = 9`, `gy0 = 0`. Tick 30 kills the other side's commander (unit 251, the viewer's units being 1 to 250) and its blast's shake request `(32, 32, 60)` moves the scroll of frame 33 to `301 23`. `sight` is that of frame 32 and no rule of 4.B.6 takes the masks anew, so frame 33 keeps those of frame 32 and places them by `301 23`: `rX = 13`, `rY = 23`, `fx = -29`, `fy = -7`, `q = 1 + 9 = 10`. The tile (0, 0) at `99 25` keeps `lo` 15; the tile (1, 0) keeps `lo` 7 and `hi` 7, with `v = 3`; the tile (2, 0) keeps 1 and 1, with `v = 0`. The stored list's first fog items:

    fill screen 128 32 131 57 0
    sprite_gray screen 131 32 163 57 anims/fog.gaf:Gray4:6 131 25
    sprite screen 131 32 163 57 anims/fog.gaf:Black4:6 131 25
    sprite_gray screen 163 32 182 44 anims/fog.gaf:Gray1:0 163 25
    sprite screen 163 32 179 41 anims/fog.gaf:Black1:0 163 25

The 270 tiles make 100 items, the list's, in order. Masks taken from `301 23` (`gx0 = 8`, `gy0 = 0`: the tile (1, 0) then has 15 and the tile (2, 0) 7) make 96 items, of which 76 are not in the list, which holds 80 that they do not make; the masks and the placing of `304 32` both make 84 items, none of them in the list.

**What the recomputation establishes.** Over every frame with a view and a `terrain` item of the 14 lists of `reference-traces-v80` (8197 frames) the module's items for the features, from the rules of this chapter and the view alone (the spot's kind from `spot`, the clock from `N`), equal the list's, as a sequence including order and areas, and with the ground units of the frame between them as 4.B.3 places them (`commander-death` has the `die` spots of E-4; none of the 14 lists has a burn, a reclaim or a model feature on screen); in those frames, and in the 2343 frames with a `terrain` item of the 10 lists that `reference-traces-v83` adds (10540 frames of 24 lists), the list's fog items equal masks taken afresh from each frame's own view and scroll, in every frame but `view-victory` frame 33 (E-7), as 4.B.6 ("When the masks are taken") gives it. (The statement on the features was made of the 14 lists and is not recomputed over the 10; what those add is in 7.U.B.)

### 7.C Examples of chapter 4.C

Frames are numbered as in the stored lists; `scroll` is the `terrain` item's `sx sy`. Each was recomputed from the
recording's view, poses and the files by following the text above; the recomputed lines equal the stored ones.

**E1: the numbers of a unit.** `combat-deaths` frame 120, scroll `304 32`. `PlayerView.mapWidth 224`, `mapHeight 102`. View
unit 2: `unitDefIndex 112` (`armsolar`; FBI `ObjectName=ARMSOLAR`, `ZBuffer=1`, `FootprintX=5`), `owner 0` (the viewer),
`immobile 1`, `activateFlags 0`, `x 42467328`, `y 65536`, `z 17301504`, `heading -31398`, `pitch 0`,
`buildLeft 0.8076162` (`3f4ebff0`), `pieceCount 5`. `x = whole(42467328 - 304*65536) + 128 = whole(22544384) + 128 = 344 + 128 = 472`;
`y = whole(17301504 - 32*65536) - (whole(65536) >> 1) + 32 = whole(15204352) - (1 >> 1) + 32 = 232 - 0 + 32 = 264`. `draw`: `s`, no `m` (bit 0x1 of
`activateFlags` is 0), `t`, `z`, `u`. The recorded line:

    model screen 128 32 640 448 armsolar armsolar 472 264 42467328 65536 17301504 0 -31398 0 0 3f4ebff0 0 bf4ccccd,3f800000,3e800000 2 k stzu base,7,0,0,0,0,0,0 dish1,7,0,0,0,0,0,0 dish2,7,0,0,0,0,0,0 dish3,7,0,0,0,0,0,0 dish4,7,0,0,0,0,0,0

The same frame's unit 1, `armcom` (`unitDefIndex 34`, mobile, `x 38341685`, `y 65536`, `z 16019809`, `heading -26558`):
`x = whole(38341685 - 19922944) + 128 = 281 + 128 = 409`, `y = whole(16019809 - 2097152) - (1 >> 1) + 32 = 212 + 32 = 244`,
`ay = -26558`, `draw` `tzu` (`moved 0`), `cache` `k`. Its pose list has 15 pieces: the
tree's walk is `ground pelvis lthigh lleg rthigh rleg torso ruparm biggun rbigflash luparm nanolath lfirept nanospray head`;
the COB names `torso ruparm luparm rbigflash nanospray pelvis lfirept head lthigh rthigh nanolath biggun rleg lleg` swap each
to its position (`torso` to 0, `ruparm` to 1, `luparm` to 2, ...), leaving `ground` last; the view has 14 rows for them
(`pieceCount 14`), `ground` has none (`ground,7,0,0,0,0,0,0`: 4 vertices). The line begins
`model screen 128 32 640 448 armcom armcom 409 244 38341685 65536 16019809 0 -26558 0 0 00000000 0 bf4ccccd,3f800000,3e800000 1 k tzu torso,7,0,6944,0,0,0,0 ruparm,7,-1599,0,0,0,0,0`
(`torso`'s row has `rotY 6944`; `rbigflash` and `nanospray` have `shown 0` and flags `6`) and ends
`lleg,7,0,0,0,0,0,0 ground,7,0,0,0,0,0,0`.

**E2: a structure with its cargo, and two rows.** `orders-factory` frame 900, scroll `304 32`, `mapHeight 102`. Three view
rows: unit 1 `armcom` (`z 15229552`, `uz 232`), unit 2 `armlab` (`z 16777216`, `uz 256`; `activateFlags 9`; footprint 6, so
the box is 48 pixels wide), unit 3 `armpw` with `carrier 3` (unit 2's id plus 1) and `buildLeft 0.7830558`. All
candidates pass the box test. `R(armcom) = trunc((232 - 32)/16) + 16 = 28`, `R(armlab) = trunc((256 - 32)/16) + 16 = 30`;
unit 3 is carried and is skipped. First pass: `vy = trunc(32/16) = 2`, `y0 = -14`, `skip = 14`, `h = 44`, `y0 = 0`: rows
14 to 57. Items in order: `model armcom`, `model armlab`, `cargo armpw`. The armlab's `draw` is `smtzu` (`s`; `m` because
bit 0x1 of 9 is set; `t`; `z`; `u`), its `cache` `k`, and it starts
`base,7,0,0,0,0,0,0 pad,1,0,18928,0,0,0,0 beam1,0,0,0,0,0,0,0 beam2,0,0,0,0,0,0,0 door4A,1,0,0,0,0,0,-1572864`: `pad`'s row has
`shown 1`, `rotY 18928`; `beam1`'s has `shown 0`; their `cacheFlags` are 0. Unit 3's `nextCargo` is 0, so the chain
has one unit. The cargo line:

    cargo screen 128 32 640 448 armpw armpw 463 252 41933514 91750 16545708 0 -11931 0 0 3f487658 0 bf4ccccd,3f800000,3e800000 3 n tzu torso,7,0,0,0,0,0,0 ruparm,7,0,0,0,0,0,0 luparm,7,0,0,0,0,0,0 rfire,6,0,0,0,0,0,0 lfire,6,0,0,0,0,0,0 rloarm,7,16384,0,0,0,0,0 lloarm,7,16384,0,0,0,0,0 pelvis,7,0,0,0,0,0,0 rthigh,7,0,0,0,0,0,0 lthigh,7,0,0,0,0,0,0 lleg,7,0,0,0,0,0,0 rleg,7,0,0,0,0,0,0 rfoot,7,0,0,0,0,0,0 lfoot,7,0,0,0,0,0,0 ground,7,0,0,0,0,0,0

`x = whole(41933514 - 19922944) + 128 = whole(22010570) + 128 = 335 + 128 = 463`;
`y = whole(16545708 - 2097152) - (whole(91750) >> 1) + 32 = whole(14448556) - (1 >> 1) + 32 = 220 - 0 + 32 = 252`. `cache` `n`:
the unit has never been drawn alone, draw count 0. `draw` `tzu`: it has not moved.

**E3: pose angles and the `cache` letter.** `combat-deaths`, unit 1 (`armcom`; the root piece `ground` has bit 2). Columns:
frame; the view's `heading`; the heading of the frame's pose entries of unit 1, all with `dropped` 1 (none: `-`); the pose
angles' heading before the draw (after the poses) and after it; turned; the draw count when the letter is chosen (after the
resets); the item's `cache`.

    frame  heading     poses  before  after  turned  count  cache
        4        0         -       0      0    no       0     n    (the first frame with a view)
        5        0         -       0      0    no       1     k
        7        0         -       0      0    no       3     k
        8    -1044         -       0  -1044   yes       0     n    (turned: the root has bit 2)
       10    -3132     -2088   -2088  -3132   yes       0     n
       38   -26558    -26558  -26558 -26558    no       0     n    (heading stopped; the pose dropped the count)
       39   -26558         -  -26558 -26558    no       1     k    (still `m`: `moved` is 1, no rule above cares)
      309   -31778    -30734  -30734 -31778   yes       0     n
      310   -31930    -31778  -31778 -31930   yes       0     n
      311   -31929    -31930  -31930 -31930    no       0     n    (heading differs by 1: the item says -31930)
      315   -31924    -31930  -31930 -31930    no       0     n    (by 6)
      316   -31922    -31930  -31930 -31922   yes       0     n    (by 8: the pose angles become -31922)
      317   -31921    -31922  -31922 -31922    no       0     n

**E4: the box test.** `ui-scroll-groups`, unit 1 (`armcom`, footprint 2, `whole(H) = 39`). Frame 221, scroll `498 94`, unit
`x 30645073` (`ux = 467`), `y 65536` (`uy = 1`), `z 25064486` (`uz = 382`): `x1 = 467 - 16 - 498 = -47`, `x2 = -15`,
`z1 = 382 - 16 - 94 = 272`, `z2 = 304`, `y2 = 1 + 39 = 40`, `y1 = 1`; `left = 81`, `right = 113`, `top = 272 - 20 + 32 =
284`, `bottom = 304 - 0 + 32 = 336`. `right >= 128` fails: no item (the stored frame has none for unit 1). Frame 222, scroll
`425 93`, `x 30586158` (`ux = 466`), `z 25116585` (`uz = 383`): `left = 153`, `right = 185`, `top = 286`, `bottom = 338`: a
candidate, row `R = trunc((383 - 93)/16) + 16 = 34`; it is drawn, with `cache` `n` (its pose angles hold the heading 25058
of its last draw, 1060 from its heading 23998: it is turned, and its draw count becomes 0).

**E5: the poses and the kept picture.** `ui-dialogs`, units 1 (the commander, `armcom`) and 252 (`corak`, the enemy), in
the frames 72 to 79 and 89 to 93 (`steps` 1 in each, except frame 93). In frame 73 (tick 42) and after, each frame
has an entry for unit 1 with bank 0 and pitch 0, and for unit 252 `(252, 0, 0, 0)`. The heading of an entry of unit 1 is
the view's heading of the same frame (in the frames before 73 it is the heading of the frame before), so the draw finds it
posed at the heading it has and does not turn it. `dropped` is 1 in unit 1's entries of the frames 74, 76, 78, 80, 81,
82, 85, 87, 89 and 91, and 0 in those of the other frames from 73 to 92; unit 252's entry has `dropped` 1 in every frame
from 73 to 90. Columns: frame; the view's heading of unit 1; its entry's heading and `dropped`; the draw count when its
letter is chosen; the `cache` of unit 1 and of unit 252.

    frame  heading     entry  dropped  count  cache(1)   cache(252)
       72   -10440    -9396        1       0     n          k
       73   -11484   -11484        0       1     k          n
       74   -12528   -12528        1       0     n          n
       75   -13572   -13572        0       1     k          n
       76   -14616   -14616        1       0     n          n
       77   -15660   -15660        0       1     k          n
       78   -16704   -16704        1       0     n          n
       79   -17748   -17748        0       1     k          n
       89   -27747   -27747        1       0     n          n
       90   -27713   -27713        0       1     k          n
       91   -27680   -27680        1       0     n          k
       92   -26636   -26636        0       1     k          k
       93   -26636        -        -       2     k          k

Frame 93 has `steps` 0 and no entries: unit 1's draw count rises to 2 and both letters are `k`.

**E6: a finished build.** `orders-factory`, unit 2 (`armlab`, a structure with `ZBuffer` 1, `flags` 0x30242321), frames 731 to
734 (ticks 728 to 731, `steps` 1 each; no frame has a pose entry for unit 2). The view's `buildLeft`, its `activateFlags` and
the item's `build` and `cache`:

    frame  buildLeft        build     activateFlags  cache  draw
      731  6.601233508e-06  36dd802a  0              k      stzu
      732  0.0              00000000  1              n      smtzu
      733  0.0              00000000  1              k      smtzu
      734  0.0              00000000  1              n      smtzu

Frame 732 has `buildLeft` 0 and the last draw (frame 731) had 6.6e-6: the kept picture is lost (step 1), and the unit is a
structure with none: `n`. The draw makes a full picture again (the count is already above 0); frame 733 is `k`. Frame 734's
`n` is the other rule of step 1: the `cacheFlags` of the unit's 16 pieces went from `6222222222222222` (the first has 6, the
others 2) to `6000000000000000` (bit 2 of pieces 1 to 15 is now clear). In `ui-scroll-groups` and `ui-build-menu` the same lab, built before the frames, has
`buildLeft` 0 throughout; its activation bit rises in frame 26 (`k`) and its pieces change in frame 28 (`n`).

**E7: the picture memory** (`view-fleet`; the places and lengths are 4.C.6a's, and 3.1c's own, logged in a run whose list
is the stored one). Frame 4 draws one model, the `armcom` (unit 1, `ax ay az` 0 0 0, `n`, `ZBuffer` 1). The points of its 12
shown pieces reach from -16 to 16 in the first number and from -23 to 16 in the second: `w h` = 36 43 and `N` =
`2 * 36 * 43 + 32` = 3128; it lies at 0, and `c` = 3128. In frame 5 the `armpeep` (unit 19, 6500 0 6370) is 35 by 40
(`N` = 2832, at 3128) and the `armfig` (unit 18, 8729 0 3869) 35 by 59 (`N` = 4162, at 5960). The `armgate` (unit 20,
0 32185 0, `draw` `stzu`) gets its picture, 63 by 80 (`N` = 10112, at 28012), and then, a structure with a shadow, the first
shadow picture of the match. The shadow measure of its pose is 63 by 74 with origin (32, 39), the kept picture's origin is
(32, 45), and after the cut 351 pixels of the shadow picture are not the key. Of its 74 rows 7 are all key (2 bytes each);
56 have one run of other pixels with key pixels on both sides (for example 40 key, 7 other, 16 key: 2 + 1 + 2 + 1 = 6);
10 have three such runs (24 key, 4, 6 key, 2, 2 key, 2, 23 key: 2 + 1 + 2 + 1 + 2 + 1 + 2 + 1 = 12); and one has two
(34 key, 2, 2 key, 2, 23 key: 9). `L` = `7 * 2 + 56 * 6 + 10 * 12 + 9` = 479 (482 without the cut) and `N` = 511: it lies at
38124, and the next picture of the frame at 38635. Later in the frame the `armsy`
(unit 5, 0 -32768 0, `draw` `stzun`: no shadow) gets 121 by 147 (points -62 to 55 and -72 to 71), `N` = 35606, at 135697.
Frame 99: the `armca` that is unit 85 (`n`, 0 -540 0) is 53 by 55, `N` = 5862; its stretch is 5650 bytes long and `c` is
3993255, and `3993255 + 5862` > 3993600: the pictures from `c` on are lost, the new one goes to 0 and `c` = 5862 (steps 2
and 3). Frame 102: the `armca` that is unit 53 (0 -810 0) has become 54 by 55, `N` = 5972, more than its stretch of 5862: it
is placed at `c` = 129384 and ends at 135356, short of the `armsy`'s picture. The `armca` that is unit 55, later in the
list and grown in the same way, is placed at 135356, and the stretches taken from there reach the `armsy`'s at 135697, whose
picture is lost, after its own item of that frame (`k`). Frame 103: the `armsy`'s item reads `n`, where a memory without end
would give `k`, and its 121 by 147 are placed anew, at 319083.

### 7.D Examples of chapter 4.D

All numbers were recomputed from the definitions above and the recordings; the "list" lines are lines of the stored lists
`kit:reference/displaylists/<scenario>.txt.xz`.

**E1. Explosion records and a shard** (`combat-deaths`, frame 861, tick 858, scroll `304 32`).
`debris[0]` has `sprite` 3, `frame` 1, `shadowSprite` 2, `shadowFrame` 1, `x` 42342683, `y` 336891, `z` 16334469. `off.x` =
42342683 - 304 * 65536 = 22419739, `whole` 342, so `x` = 470; `off.z` = 16334469 - 32 * 65536 = 14237317, `whole` 217, `whole(py)` = 5, so
`y` = 217 - 2 + 32 = 247. The stored lines are
`sprite_shadow screen 376 153 565 342 @ExplosionFrame:189x189:4238c49a9288804f 470 247` (animation 2, frame 1: size
`200 - 11` = 189, the hash of 4.D.6.4 with seed 1402) and `sprite screen 466 242 482 255 anims/fx.gaf:Explosion:1 470 247`.
`debris[4]` (`vertexCount` 8) is `x` 42225564, `y` 532345, `z` 17313526, `rotX` 1434, `rotY` 46, `rotZ` -1378; its item is
`shard screen 128 32 640 448 textures/armbldg.gaf:stone2:0 22302620 532345 15216374 1434 46 -1378 -256833,-119372,1281296 -129577,145187,1183741 ...`
with `22302620 = 42225564 - 304 * 65536`, `15216374 = 17313526 - 32 * 65536`, the face from `textures[0]` = `stone2` and the first face
(`VIEW_FACE_TEXTURED`, frame 0), the vertices the first of `debrisVertices` from index 0.
`explodedPieces[0]` (`owner` 0, `unitDefIndex` 112, `piece` 1, `x` 42244379, `y` 721952, `z` 18399611, `rotX` 742, `rotY` 2868, `rotZ` 5792) gives
`debris screen 128 32 640 448 armsolar:dish1 0 22321435 721952 16302459 5792 2868 742` (definition 112 is `armsolar`, whose
pose list is `base dish1 dish2 dish3 dish4`): `22321435 = 42244379 - 304 * 65536`,
`16302459 = 18399611 - 32 * 65536`, the angles in the order `rotZ rotY rotX`, the colour `players[0].color` = 0.

**E2. A missile** (`orders-air-fights`, frame 117, tick 114, scroll `3040 1088`). The row: `weaponIndex` 108
(TDF record `ARMVTOL_MISSILE`, `rendertype` 1, `model` `missile`, `weapontimer` 5), `x` 41013428, `y` 3427816, `z` 18835232, `rotX`
-3337, `rotY` -20038, `rotZ` 0, `time` 145. `off.x = 41013428 - 3040 * 65536 = -158216012`, `off.z = 18835232 - 1088 * 65536 =
-52467936`; the angles are `(0, -20038 + 32768, -3337 + 32768)` = `(0, 12730, 29431)`. `time` 145 is above 114, so both objects are drawn:
`projectile screen 128 32 640 448 missile:missile -158216012 3427816 -52467936 0 12730 29431` and
`projectile screen 128 32 640 448 missile:missile%20flare -158216012 3427816 -52467936 0 12730 29431`. The shadow sprite is far to the
left of the view: its area is empty and it is no item. All 85 `projectile` items of the list are reproduced (900 frames).

**E3. A smoke plume, the shake and the view counts** (`commander-death`, ticks 182 to 211). The stream
is seeded 2434 and 7 draws are made before tick 182 (the stored `view` line `181 view 7`: the speech part's one draw in each of the frames of ticks 1, 31, 61, ..., 181). The
events of tick 182, in order, are `SIM_EVENT_CD_ACTIVITY`, `SIM_EVENT_REMOVE_UNIT_SPEECH`, `SIM_EVENT_SCORE_FLASH`, `SIM_EVENT_SCREEN_SHAKE` `(32, 32, 60)`
(it gives `strength` 30 and `counter` 30), `SIM_EVENT_SOUND_AT`, `SIM_EVENT_SMOKE` `(36700160, 65536, 15728640, 7, 15, 9)`, `SIM_EVENT_FORCES_DESTROYED`,
`SIM_EVENT_POP_TO_GAME_LAYOUT` and `SIM_EVENT_RADAR_UNITS`. The smoke event makes one explosion plume at `debris[0]`'s position (emit period 7, lifetime 15, `M` = 11: one draw,
`lim = scale(9) + 2`), the forces-destroyed event makes one draw, and the shake step draws 2:
the count after tick 182 is 7 + 1 + 1 + 2 = 11, the stored `182 view 11`. Each later tick the shake draws 2 (13, 15, 17, 19, 21 at
ticks 183 to 187); at tick 188 the record's timer reaches 0 (its 7th update counted from tick 182) and one more draw is made (24);
at tick 189 the plume's second emission (`time` 182 + 7) draws one: 27. The simulation reproduces, for every tick 182 to 231, the
list's smoke sprites (position and frame) and the stored `view` count:

    tick 182  frame 185  draws 11  list: smoke%201:0 391 249
    tick 188  frame 191  draws 24  list: smoke%201:1 371 226
    tick 189  frame 192  draws 27  list: smoke%201:1 383 230 and smoke%201:0 384 237
    tick 196  frame 199  draws 45  list: smoke%201:3 385 216, :1 385 223, :0 386 230
    tick 211  frame 214  draws 83  list: smoke%201:4 384 222, :2 384 227

(the x, y of the first record jump from tick to tick, 391 249, 399 243, 404 253, because the scroll in the frame's `terrain` item
carries the shake; the sim uses it; the wind of these ticks is `windX` -186, `windZ` -5058, `gravity` 8155).

**E4. The view counts with exploded pieces** (`combat-deaths`; the stored `view` lines: after tick 856 48461, 857 48526, 858 48606,
863 49012, 864 49101, 865 49185). At tick 857 five explosion records appear (`debris` rows with `sprite` 3 to 7) and four exploded pieces
(`trail` 3). Tick 857 draws 60 (one nano beam each tick: 30 for the beam of the tick and 30 for the second emission of the
beam of tick 856) + 5 (five explosion plumes, one draw each) = 65. The frame after tick 857 draws the four pieces: 4 * (1 smoke +
4 flame) = 20, counted into tick 858: 60 + 20 = 80. Tick 863 is the 7th update of the five plumes made at 857: 60 + 20 + 5 = 85.
Tick 864: 60 + 20 + the 4 puffs the frame after tick 857 made (their 7th update) + the 5 plumes' second emission (857 + 7) = 89.
Tick 865: 60 + 20 + the 4 puffs of the frame after tick 858 = 84. Tick 861 is 60 + 20 + 1 = 81 (stored 48847 - 48766): the 1 is the speech draw at the start of frame 864, for the `SIM_EVENT_UNIT_SPEECH` of tick 860 (the speech part's, 4.D.1).

**E5. A trail made by a frame** (`combat-deaths`, frame 861, tick 858). `explodedPieces[1]` is at `x` 42270620, `y`
1257890, `z` 16210680: `whole(x)` 644, `whole(y)` 19, `whole(z)` 247. The smoke system the frame made is drawn before it has stepped:
`x = 644 - 304 + 128 = 468`, `y = 247 - (19 >> 1) - 32 + 32 = 238`, and the list holds
`sprite_blend screen 465 236 469 240 anims/fx.gaf:smoke%201:0 468 238`. The flames: the first frame with the pieces (860) holds four
`flamestream:0` (one for each piece); in frame 861 each flame system the frame before made has two particles at one position, the
older first: `sprite_blend ... flamestream:1 469 274` then `sprite_blend ... flamestream:0 469 274`.

**E6. The shadow pictures** (`combat-deaths`, `crtSeed` 1402): the frames of animation 2 are 200, 189, 178, ... pixels wide;
their hashes are `9490ceab36968823` (200, frame 0) and `4238c49a9288804f` (189, frame 1), the names in the list. With `crtSeed` 1434
(`commander-death`) animation 0, frame 0 (64 x 64) is `@ExplosionFrame:64x64:d108dcb141a1966b`.

**E7. A nano beam from its event** (`orders-factory`, frame 56, tick 53, `viewSeed` 2302, scroll `304 32`). The event is `SIM_EVENT_NANO_PARTICLES` with the records
`38322129 1459014 14725631 38797312 65536 13631488` and `45088768 1032191 19922944 6 0 0`: origin `P(0)`, low corner `P(3)` = `(38797312, 65536, 13631488)`,
high corner `P(6)` = `(45088768, 1032191, 19922944)`, list 6. The origin's segment is `start = (38322129, 1459014, 14725631)`, `extent = (0, 0, 0)`; the box's is
`start = (41085114, 417046, 15919290)`, `extent = (1715851, 263634, 1715851)` (`d * 4 / 11` and `d * 7 / 11` of 6291456, 966655, 6291456 added to the low corner). The stored count before tick 53 is 2 draws.
The first particle draws 20721, 18265, 28973 (the position, `scale(0)` each: nothing is added), then 7161, 29803, 11138: the target `(41460089, 656825, 16502515)`,
`vel = (3137960, -802189, 1776884)`, `len` 3694268, `s` 14, `vel / 14 = (224140, -57299, 126920)`, colour value 161. After the step of tick 53 its position is
`(38546269, 1401715, 14852551)` (`whole` 588, 21, 226) and its colour value 162, so the item is `fill screen 412 216 414 218 162` (`588 - 304 + 128`, `226 - 32 - (21 >> 1) + 32`), the first line of
the list's frame 56; the other four particles give the lines with 163 to 166.

**E8. The order of the draws of the events** (`commander-respawn`, tick 194, `viewSeed` 2436). The events of tick 194 are, in order, `SIM_EVENT_CD_ACTIVITY`, `SIM_EVENT_REMOVE_UNIT_SPEECH`, `SIM_EVENT_SCORE_FLASH`,
`SIM_EVENT_SCREEN_SHAKE` `(32, 32, 60)`, `SIM_EVENT_SOUND_AT`, `SIM_EVENT_SMOKE` `(23068672, 3670016, 24117248, 7, 15, 9)`,
`SIM_EVENT_PLAYER_LEFT`, `SIM_EVENT_POP_TO_GAME_LAYOUT` and `SIM_EVENT_RADAR_UNITS`: the plume's draw, then the player-left draw, then the shake step's 2: the player-left draw comes before the shake step
and after the smoke event. With the player-left draw made at the start of the frame instead, the stored counts from tick 225 on differ (the particles' draws then hold other values).

### 7.E Examples of chapter 4.E

Every line below is recomputed from the text of this chapter and equals the stored line.

**E1: the start camera and a frame (`ui-scroll-groups`, frame 4, tick 1).** `MW 224, MH 102`: `MapW = 3552`, `MapH = 1504`. The viewer's lowest unit is id 1 at
`x = 36700160 (560.0)`, `y = 65536 (1.0)`, `z = 15728640 (240.0)`; `gameType` 2: `start = (560, 240)`, `Clamp(560 - 256, 240 - 208) = (304, 32)`
(limits `3040`, `1088`). The stored lines of the frame: `terrain screen 128 32 640 448 The%20Pass 304 32`; the commander's model
`... armcom armcom 384 240 36700160 65536 15728640 ...` with `384 = 560 - 304 + 128`, `240 = 240 - (1 >> 1) - 32 + 32`; the minimap
`blit screen 0 36 126 89 RADAR%20FINAL 0 36` then `outline screen 10 37 28 51 10 37 27 50 194`, from `r0 = 126 * 304 / 3552 + 0 = 10`,
`r1 = 53 * 32 / 1504 + 36 = 37`, `r2 = 126 * 512 / 3552 + 10 - 1 = 27`, `r3 = 53 * 416 / 1504 + 37 - 1 = 50`. The UI log: `1 scroll 304 32`. The place of the
minimap in the frame (neighbouring lines of the stored frame, in order):

    sprite screen 129 448 640 480 anims/armint.gaf:PANELBOT:0 129 415
    blit screen 0 36 126 89 RADAR%20FINAL 0 36
    outline screen 10 37 28 51 10 37 27 50 194
    sprite screen 349 298 408 364 anims/rocks.gaf:rockmetal3:0 376 328

and at the frame's start, before `terrain`, the tick's unit items: `blit RADAR%20FINAL 0 0 126 53 RADAR%20MAPPED 0 0`, `sprite RADAR%20FINAL 18 7 22 11 anims/fx.gaf:radlogo:0 19 8`
(`bx = 560 * 126 / 3552 = 19`, `by = 240 * 53 / 1504 = 8`).

**E2: the minimap drag (`ui-scroll-groups`, ticks 151 to 156).** Interface type 1 (4.E.6). Frame 154 (tick 151) lists `mouse left down 40 40` (inside the minimap rectangle, `0 36` to `125 88`: the drag
starts in frame 155, which reads that press, with no centring); frame 155 (tick 152) lists `mouse move 60 50`. In frame 156 (tick 153) the drag is on, the queue is empty and `E` is that move: `x = 3552 * 60 / 126 - 256 = 1691 - 256 = 1435`, `y = 1504 * (50 - 36) / 53 - 208 = 397 - 208 = 189`:
`terrain ... The%20Pass 1435 189` and `153 scroll 1435 189`. Tick 154, mouse `80 70`: `x = 2255 - 256 = 1999`, `y = 964 - 208 = 756`.
Tick 155, mouse `100 90`: `x = 2819 - 256 = 2563`, `y = 1532 - 208 = 1324`, clamped to `1088`: `2563 1088`. Frame 158 (tick 155) lists `mouse left up`, which frame 159
reads: the drag ends there; the scroll stays.

**E3: focus and follow (`ui-scroll-groups`, ticks 210 to 222).** See 4.E.7: `212 scroll 2243 768`, `213 scroll 1923 448`, `214 scroll 1603 128`, `215 scroll 1283 110`,
..., `221 scroll 371 92`, `222 scroll 290 134`.

**E4: the screen shake (`commander-death`, ticks 182 to 184).** The view stream starts at `viewSeed 2434`; its draws 0 to 12 are
`7987 20476 19495 16126 14241 1201 14663 17954 26093 8423 6297 4238 16574`. At tick 181 the stream has made 7 draws; the commander's self-destruct blast
makes the event `SIM_EVENT_SCREEN_SHAKE` of tick 182 with arguments `(32, 32, 60)`, which gives at tick 182 (`strength` 0 before it): `strength = (0 + 60) / 2 = 30`, `counter = 30`, `sumX = sumY = 32`,
`running = 1`. Draws 7 and 8 belong to the tick's events; the shake's are draws 9 and 10: `dx = dy = 32 * 30 / 30 = 32`,
`rx = 8423 * 32 / 32768 - 16 = 8 - 16 = -8`, `ry = 6297 * 32 / 32768 - 16 = 6 - 16 = -10`: `scroll = (304 - 8, 32 - 10) = (296, 22)` (`182 scroll 296 22`).
Tick 183: `Approach(296, 304) = 296 + 4 = 300`, `Approach(22, 32) = 22 + 5 = 27`; `counter = 29`, `dx = dy = 32 * 29 / 30 = 30`; draws 11 and 12:
`rx = 4238 * 30 / 32768 - 15 = 3 - 15 = -12`, `ry = 16574 * 30 / 32768 - 15 = 15 - 15 = 0`: `(288, 27)` (`183 scroll 288 27`). The shake lasts 30 ticks (182 to 211,
`View` rises by 2 a tick plus the particles'), tick 212 draws nothing for the shake (`212 view 84` and no `scroll`); the last scroll record is `211 scroll 303 31` (`d = 1` stays, E-Q5).

**E5: a mapped update and the 30-tick blips (`ui-scroll-groups` frame 33, tick 30).** Frame 33 holds a `RADAR_UNITS` event and a `RADAR_MAPPED` event of tick 30, in that order. The units snapshot holds the commander `(560, 240)` and the lab `(608, 304)` (`flags` 2).
The mapped snapshot (head `224 102 5712`, 221 cells of value 1) rewrites the surface; it differs from the one before in the rectangle `20 10 30 17`: the stored `pixels RADAR%20MAPPED 20 10 30 17 @RADAR%20MAPPED:10x7:1fba3b6c847b652c` with the 70 pixels, a row of 10 each,
`a9a8a8a8a8a9a8a8a8a9 | a8a8a8a8a8a8a8a8a8a8 | a8a8a8a8a8a8a8a8a8a8 | a8a8a8a8a8a8a8a8a800 | a8a8a8a8a8a8a8a8a800 | a9a8a8a8a8a9a8000000 | a8a8a8a8a80000000000`
(the first pixel is `(20, 10)`: `k = ((10 * 51) / 53) * 112 + (20 * 112) / 126 = 9 * 112 + 17 = 1025`, `cell[1025]` 1, `picture` 0xa9). The frame's minimap lines, in order:

    blit RADAR%20FINAL 0 0 126 53 RADAR%20MAPPED 0 0
    sprite RADAR%20FINAL 18 7 22 11 anims/fx.gaf:radlogo:0 19 8
    sprite RADAR%20FINAL 20 9 24 13 anims/fx.gaf:radlogo:0 21 10
    sprite RADAR%20FINAL 19 8 25 14 anims/fx.gaf:radlogohigh:0 21 10
    pixels RADAR%20MAPPED 20 10 30 17 @RADAR%20MAPPED:10x7:1fba3b6c847b652c
    ...
    blit screen 0 36 126 89 RADAR%20FINAL 0 36
    outline screen 10 37 28 51 10 37 27 50 194

(the second sprite line is blip 2 at `608, 304`: `bx = 608 * 126 / 3552 = 21`, `by = (304 - 0) * 53 / 1504 = 10`; the `radlogohigh` is #1288's hover). The `pixels` item comes after the unit items because the mapped event comes after the units event.

**E6: the snapshot of a 30-tick update (`orders-air-fights`, viewer 1, ticks 29 to 31).** The units snapshots of ticks 29 and 30 hold the two units 251 and 252; that of tick 31 holds seven (the five enemy
units `1 .. 5` appear after the tick 30 sensor update). The stored frame of tick 30 draws only the two sprites
`radlogo:1 119 49` and `radlogo:1 27 11` (`251` at `(3376, 1408)`: `3376 * 126 / 3552 = 119`, `1408 * 53 / 1504 = 49`); tick 31 draws seven.

**E7: the blink (`orders-air-fights`, viewer 1).** Unit 252 (`color` 1, `flags` 3 = damaged and shows ranges, `x` 770, `y` 340: `bx = 770 * 126 / 3552 = 27`,
`by = 340 * 53 / 1504 = 11`; `t0` 0): `blink(137) = (136 / 8) & 1 = 17 & 1 = 1`, drawn: `sprite ... radlogo:1 27 11`; `blink(145) = 144 / 8 & 1 = 0`, left out.

**E8: a dashed ring (`ui-antinuke-range`, tick 3609).** The selected anti-nuke is unit 2 (snapshot `x` 608, `y` 304, `flags` 6): `bx = 608 * 126 / 3552 = 21`, `by = 304 * 53 / 1504 = 10`; its
weapon record 0 has `coverage` 2000, `interceptor` 1, `stocked` 1 from tick 3605 (0 at tick 3604, where the ring is a plain `circle`): `r = 126 * (2000 - 512) / 3552 = 52`, `blink(3609) = (3608 / 8) & 1 = 451 & 1 = 1`: `circle_dashed RADAR%20FINAL 0 0 74 53 21 10 52 255 32 1`.

**E9: the load's frame (`ui-scroll-groups`, frame 2).** The frame's events include, with tick 0, `RADAR_MAPPED` (snapshot head `224 102 5712`, 201 cells of value 1, the rest 0), then two `RADAR_UNITS`, each
holding the commander (`x` 560, `y` 240, `color` 0, `flags` 2, `radar` 400, `sonar` 400). `MapW = 16 * 224 - 32 = 3552`, `MapH = 16 * 102 - 128 = 1504`: `126 x 53` at `(0, 36)`. The mapped surface's non-zero pixels fill `11 0 30 16`; the final surface is that surface with the 4 by 4 `radlogo:0` pixels at `(18, 7)`, again inside `11 0 30 16`. The frame's three items:
`pixels RADAR%20MAPPED 11 0 30 16 @RADAR%20MAPPED:19x16:0022cee5747ede64`, `pixels RADAR%20PICTURE 0 0 126 53 @RADAR%20PICTURE:126x53:70beeb2f346f3b79`,
`pixels RADAR%20FINAL 11 0 30 16 @RADAR%20FINAL:19x16:1492a095e27341f7`.

**E10: a saved game and the commander focus.** `load-midgame` (`fromSave` 1, `cameraX 304`, `cameraZ 32`, interface type 0) starts with `scroll = target = (304, 32)` and its first record is `901 scroll 304 32`;
`commander-respawn` tick 360: see 4.E.7.

**E11: a projectile's `pixel` (`orders-air-fights`, frame 117, tick 114).** The units event of the tick has a snapshot of 7 units and 1 projectile, `x` 625, `y` 261, `kind` 1: `px = 625 * 126 / 3552 = 22`, `py = 261 * 53 / 1504 = 9`: `Pixel(22, 9, 194)`, after the seven units' sprites, the stored
`pixel RADAR%20FINAL 22 9 23 10 22 9 194`. (A hover's picture and its area are in E5: `radlogohigh` at `(21, 10)` covers `19 8 25 14`.)

**E12: the last move comes back (`ui-build-menu`, frames 43 to 67).** A line of the panels (#1288) describes the build button under their pointer, which is the queued event a panel takes, or, with the queue empty, the current mouse event. Frame 43 lists `mouse move 32 187`, over one button, and frame 44 shows `text screen 132 452 315 463 console 83 254 254 132 452 Construction%20KBot%20%20M:120%20E:2410`. Frames 53 and 54 list `mouse right down 96 187` and `mouse right up 96 187`, over another: frame 54 takes the queued press and shows `text screen 132 452 240 463 console 83 254 254 132 452 Peewee%20%20M:53%20E:697`; frame 55 takes the release; frame 56 finds the queue empty, its current event is still the move at `32 187`, and it shows the `Construction%20KBot` line again, while the cursor lines of frames 53 to 56 are at `96 187`. Frames 65 and 67 repeat it after the press and release listed in frames 64 and 65.

### 7.U Rules and slots no stored scenario reaches, and gaps

#### 7.U.A Chapter 4.A

- **A-U1** the battle frame with "draw the objects" 0 (screenshot, movie), and a second battle frame in one frame (game type 3 end).
- **A-U2** a unit whose definition has no script (4.C.2's file test fails): every one of the 278 definitions of the stock data has a non-empty script file.
- **A-U3** unit rows of more than 44 (`WS` at another size; 4.A.2.1): a shared slot that the next row's own unit wins, a unit drawn twice with a
  cargo or a selection box, two rows over 44 in one frame, a row of more than 57 units, and a row 57 over 44 (not specified, 4.A.2.1).
- **A-U4** the terrain's map name of a campaign match the module starts with `StartMatch`, other than the stored case: the record's `map` is the settings' map name, whatever the mission (the frontend spec's 4.B.9), and `frontend-endmission` stores one such match (`Canal%20Crossing`, with the mission's file read for the cells). The four other stored runs that call `StartMatch` (`frontend-skirmish`, `frontend-endgame`, `frontend-still-mouse`, `frontend-menu-settings`) start skirmishes on
  `Coast To Coast`; they have no display list, only the counts and digests of `scopes.txt`.
- **A-U5** whether the debug keys are enabled (cheat code, `debug_keys`); the module assumes yes.
- **A-U6** the map overlay modes (4.A.4):
  - reached by no stored list: the contour lines of the console command `contour`; the flag lines of mode 2 (no stored
    overlay frame has a cell with `VIEW_CELL_FLAG`); the void and border cells of mode 2; in mode 3, the values of a loaded
    saved game and of a map file of a version other than 0x2000, and two stamped footprints that overlap;
  - (Gap) in mode 2, which of several units in the air over one cell 3.1c's lines take (the module takes the lowest `id`),
    and the lines of a unit in the air that is not in `units`; no stored list has either;
  - not judged (`kit:docs/presentation-gate.md`): what mode 1 draws that the view does not carry, the diagonals for a selected
    unit with a movement class and the pathfinder's cell (its `G`, the lines of its arrow, the view-stream draw of its
    colour). `view-overlays` shows mode 1 in frames 414 to 423 and 464 to 485 while neither is there to draw, and no other
    stored display list holds them.

  The cursor cross and the items of mode 4 (`view-overlays` frames 444 to 453) agree with 4.A.4, as the other lines and
  polygons of modes 2 and 3 do.
- **A-U9** the marker of an order with a target unit (4.A.6.2): no stored list draws one, so the controller's test of the
  target, the last seen place and the place of a target the controller does not see are **[S]**. Of a target outside
  `PlayerView.units` the view holds no position: the target's `y` (and, with no last seen place, its `x` and `z`) is not
  specified; (Gap) while the controller is not the viewer, neither is whether the controller sees such a target.
- **A-U10** the range circles (4.A.6.2, 4.A.6.4): the set of the "show ranges" option off; with it on, the circles `radarjam`,
  `sonarjam`, `kamikazedistance`, `"weapon2 range"`, `weapon <i> - coverage` and `attack length`, a weapon circle of slot 1 or 2
  for an order, one for `anim` 2 or around a target unit, the `mincloak` radius of 80, a weapon key that names no record, the
  places of the labels `sight`, `radar`, `sonar` and `maneuver`, the lines of the `radar`, `sonar` and `maneuver` circles,
  which lie wholly outside the view in the stored frames (part of the `sight` circles' lines is stored), and a label placed at
  the last segment.
- **A-U12** the goal drawing of the debug masks.
- **A-U13** the status panel and the game speed (4.A.8): two speeds that differ, a speed below 10, the speed line
  `Game Speed Normal`, a speed key at a bound, in watch mode or in a frame of 0 steps, the panel after a
  request in a frame of 0 steps, a
  speed key's line beside other messages of its frame, the panel sliding down, and Space with a text field focused; (Gap)
  the tick and the place of the line of a speed the module did not ask for (no stored recording holds one). The hours and
  the minutes of the status panel's `Game Time` and of the clock other than `00`. The network statistics, the lag
  hourglass, the profile bars and a translation of `Game Time` other than the English words: in no stored list.
- **A-U15** the unit state probe and the builder probe (debug keys held with a hovered unit): text panels in the view, not specified.
- **A-U14** the message log's `head`, `tail` and `count` beyond 10 added messages (4.A.7, the rows 11 to 70 of the table: no
  stored display list shows more than 10 added), the `screenchat` 0 filter, mode 1 and 2 filters; the messages of
  `SIM_EVENT_PLAYER_TOOK_LEAD` and `SIM_EVENT_PLAYER_LEFT` (in 8 and 2 recordings, none with a list), and the slot a
  `SIM_EVENT_PLAYER_LEFT` network id names, and the local player's reject reason, which keeps the message from being made
  when it is 1 (the view holds neither; in the two recordings the id is the slot's index); the message key on a unit with `VIEW_RELATION_UNSEEN`, its marks and its choice among
  the entries (4.E.6, "The message key": the marks being clear at the run's start, a slot keeping its mark under a later
  message, nothing else clearing the marks, a match start included, the order, the entries and slots passed over, the
  second pass, a press that takes nothing and F12 leaving the marks, `ui-message-keys` showing only F3 aiming at the unit
  of a logged line and F12 emptying the log); (Gap) the message key on a line of a unit that is
  neither the viewer's nor the controller's and out of sight, after the console's `view` or `control` (4.E.6, "The message
  key").
- **A-U16** the order overlays other than those of kind 26 (`ui-scroll-groups` frames 46 to 49), the trail of kind 25
  (`view-overlays` frames 84 to 106), the marker of kind 46 (`view-overlays` frames 143 to 156), and the footprints of kinds 25 and 54
  and the trail of kind 54 (`view-bars-builds` frames 27 to 66).
- **A-U17** *Info* on (the text `MODE DEBUG INFO ON`): no stored run types `i` in debug mode.
- **A-U19** (Gap) watch mode in a match of game type 3 (4.A.8, 4.E.6: it hides the banners, stops the speed keys and keeps
  the chat dialog shut): whether a player is in watch mode (info flag 0x40) is not in the view; the module takes it as
  clear in the rules of this spec (the frontend spec's 4.D.4 decides the speed page with the flag that the watch-mode events set, recorded by `ui-watch-speed`). No stored recording ends a match of game type 3 or has a speed key in one.
- **A-U20** (Gap) a chat line received from another machine (game type 3): 3.1c adds it to the message log, and no event of the
  input carries it. No stored recording receives one.
- **A-U21** which digits drop an addressed chat line in a match of game type 3 (4.A.7).
- **A-U22** the trail after an order that sets no place (4.A.6, step 6). Two units of `orders-factory` have such an order
  before one of `mask` bit 0x2 (frames 603 to 1502), and no trail is made in those frames.
- **A-U23** the placement box (4.A.5) of a footprint off the map (height 0), during a drag, with the pointer outside the
  view, drawn with values an earlier frame made, in a frame with no tick, and over values never written (not specified).
  `view-overlays` (frames 66 to 107) and, of `reference-traces-v86`, `ui-build-place` and `ui-view-place` show the box, none
  in these cases.
- **A-U24** what the view 3.0 gives for a controller that is not the viewer and no stored list shows: `reference-traces-v88` shows, under a controller
  that is not the viewer, an unseen unit of the controller's left out of the battle view (4.A.2.1) and its range rings on the
  minimap (4.E.12), placement boxes refused on cells the viewer has never mapped, and one site taken where the controller has
  no eye (4.A.5). No stored list shows a valid box under such a controller (the list of `ui-view-place` ends before its taken
  site), a site where `S` is 1, an order overlay or a marker (Shift is held in none of the three recordings with such a
  controller), or a follow, a mark or a focus key that takes an unseen unit: those are **[S]**.
- **A-U26** the damage bars' and the chat dialog's keys (4.E.6): of the four characters that turn the bars over, the
  stored recordings type 96 alone, and none types a `~` or an Escape (27); no stored list shows the
  bar key in watch or debug mode, an Enter in watch mode, an Enter that sends an empty line, the bars' setting at a second
  match, or a group digit of a unit with a `health` of 0 or less (4.A.8).

#### 7.U.B Chapter 4.B

The lists of the `view-*` scenarios hold, as this chapter gives them: burns (`view-mars-burn` frames 32 to 122, with a shadow
entry of its own in frames 32 to 40; `view-acid-plants`), a die (`view-mars-burn` frames 124 to 152), a reclaim
(`view-acid-plants` frames 349 to 369), model features (`view-acid-plants` from frame 134, `view-fleet` from 128,
`view-overlays`, `view-follow-structure`, `view-fog-edges` from 368; in `view-fleet` frames 150 and 181 one of them reads `n`
because the picture memory has taken its picture, 4.C.6a), animating types of several frames (`view-acid-plants`), the four
edge copies of the fog (`view-fog-edges`: top from frame 20, right 47, bottom 82, left 117), and the fog with line of sight
off (`view-fog-edges` frames 148 to 257), with mapping off (259 to 367) and with both off (from 368).

Rules that no stored scenario reaches, each a scenario gap:

1. **Shadow entries of a die or a reclaim, and an acid plant's reclaim.** No feature definition of the stock data has
   `seqnamedieshad` or `seqnamereclamateshad`. The stock acid plants' definitions spell the key `featurereclamamate`, not
   `featurereclamate`, so a reclaimed acid plant is replaced by nothing, and the replacement that key names is in no stored
   datum.
2. **The restart of the animating features' clock at a saved-game load** (4.B.10) is stated, not seen: `load-midgame`,
   `load-targets` and `load-camera` show no animating type of more than one frame.
3. **The sight test of particles with line of sight off at a revealed cell that is not in sight** (4.B.7): no stored list has a
   particle record tested in such a cell (the views of `view-los-off-shots` hold no such value; `view-fog-edges` runs with line of sight
   off from frame 148, and its list holds no particle item that is tested in those frames).
4. **A cell both explored and hidden**, a state that 3.1c's tests treat differently from `sight` (4.B.7). No view has one.
5. **Maps.** The stored lists are on The Pass, Mounds of Mars, Gasplant Plain, Hundred Isles, Slated Fate and Lava Run (`ui-held-timers`). None of them
   shows a feature name that a match's schema gives and the map file does not (4.B.2, step 2): such names are checked only by
   the rows of the views (4.B.2, Evidence), not by a picture, and so is the whole feature table on any other map. The four runs on `Coast To Coast`
   (`frontend-skirmish`, `frontend-endgame`, `frontend-still-mouse`, `frontend-menu-settings`; no mission feature) have no list: in every frame with a view the item counts of
   `scopes.txt` are those of chapters A and B's rules plus the one `model` item of the commander, which checks no name or
   area (in `frontend-still-mouse` the count is 61 in frames 276 to 280 as in `frontend-skirmish`, the hover of the commander adding no item of the view; it is 64 in frames 281 to 286, the three debug texts that the F11 key brings with the debug mode on, as in frames 13 and 14 of `display-debug-overlay` (4.A.9), and 95 in frames 287 to 304, 31 more, which come in frame 287, the frame whose tick (12) is the stamp of the `]` key's command and the tick of its `MessageArrived` sound; 4.E.6, "A run that started in the menus"). A map file of a version other than 0x2000 is not recorded.
6. **A feature in the last row or the last column** of the map: the views of 6 of the 128 recordings have them (4.B.4); the window of
   4.B.3 leaves them out, which no list shows (none of the maps of the stored lists has one in its file).
7. **Loading a saved game** (the feature table's names that come from the saved game; the clock): the saved game's own table of feature names is not in the kit, and the table of 4.B.2 omits its step 2 and any name the saved table has that this load does not. The stored saves (`load-midgame`, `load-targets`, `load-camera`, The Pass) hold indices up to 6, which every table gives alike. A saved game of a map with mission features would show the difference.
8. **A feature whose `filename` is the same as an earlier feature's in its first 16 characters:** 3.1c shares the earlier feature's file and would take the wrong entries if the files differed; no stock name has 16 characters.
9. **An entry named by a once key (`seqnameburn`, `seqnamedie`, `seqnamereclamate` or their shadows) of a feature with a lower index and used as the looping `seqname` of an animating type**: 3.1c plays it once. Not in the stock data of the suite.
10. **Frames that draw no objects** (movie capture, the map screenshot): the gate has none.
11. **The difficulty's choice of schema** (4.B.2, step 2, game type 1): of the stored missions only Ice Base Baryn (`mission-build-unit`, difficulty 0) has schemas that differ in their features (Easy 3, Medium 1, Hard 0), so the Medium and Hard orders decide no stored feature table; `mission-victory` (difficulty 2) places no feature. `frontend-endmission` starts a campaign match with `StartMatch`, but its mission is not Ice Base Baryn and its difficulty is 1, so that run decides none of the differences above.
12. **The player count `p` against a map with several `Network` schemas** (4.B.2, step 2): no stored map has two schemas whose count of start positions is `p`, and no stored match on a map with mission features has an open or empty slot above its last player, so the choice of the last among equals and the leaving out of `type` 0 rows decide nothing stored. The first stored match of game type 3 on a map with mission features is `ui-held-timers`, of `reference-traces-v87` (Lava Run, ten players): `p` is 10, the schema `Network 1` alone has 10 start positions, and the 31 rows of its first view at cells where the map file places no feature are that schema's 31 features, by cell and name.
13. **A mission file with no schema chosen** (the game stops with an error) or whose schema has features that no feature file defines: not recorded.
14. **What takes the fog's masks anew** (4.B.6, "When the masks are taken"). Two things make 3.1c take them that the view does not show, and for them the module keeps the masks where 3.1c does not: a unit of the viewer whose watching moves (with true line of sight, to another cell of the sight grid or with its eye's
    height changed by more than 5; without it, to another cell or another step of its sight range) in a frame whose `sight`
    comes out as before; and a working out of the whole sight anew that leaves `sight` and `sightOptions` as they were (a console line of line of sight or mapping, a change of the players). What 3.1c does not take them for, and the module must not either, is a change of the viewer (4.B.6, rule 2). The two differ only when such a frame is also one in which a shake moves a resting camera; no frame of the 122 recordings of `reference-traces-v83` is known to be one (in the seven of 4.B.6's Evidence that keep their masks, no unit of the viewer is new, gone or in another cell than in the frame before). The end of a death's watching point (rule 5), the watching of a new unit (rule 6) and the limit of 20 points decide no stored frame **[S]**.

#### 7.U.C Chapter 4.C

The lists of the `view-*` scenarios hold, with `model` and `cargo` items that agree with this chapter: model features, units
with `ground` 0 (`view-fleet` from frame 7, `view-overlays` from 8; in `view-fleet` the cell-height lowering of the box
decides which are drawn), the letters `n`, `h` and `v` (`view-fleet` from frame 5) and `t` through sonar (an enemy submarine,
`view-fleet` from frame 33), a carrier with two cargo (`view-fleet` from frame 206), a cargo of the viewer's with bit
0x20000, which makes no item (from frame 159), `cloak` from `activateFlags` (`view-fleet` from frame 33), units that
leave the view and come back with their memory (`view-fog-edges` frames 18, 156 and 191, `view-fleet` frame 271), and the
options menu's shadows switch and Undo Changes with the letters `n`, `r` and `p` (`view-shadow-again` frames 36 and 42,
`view-shadows-off` frame 36 on, `view-picture-again` frames 36 and 42, 4.C.6a).

Rules that no stored list reaches (each is a scenario gap):

- **U4** a cargo unit, neither the viewer's nor the controller's, whose bit 0x20000 is set (3.1c draws no item for it; the view
  cannot say, G4),
  and a carrier's chain that names a unit with no row (4.C.7): no stored cargo names one.
- **U6** the fourth `n` condition of 4.C.6 (a structure with `buildLeft` not 0, bit 0x2000 and a plain picture): the
  view keeps bit 0x2000 for the viewer's and the controller's units only, so for a third player's structure it reads as not
  set (G4).
- **U9** a script's `cache`, `dont-cache`, `shade` or `dont-shade` of a piece whose bit it leaves as it was: 3.1c loses the
  kept picture, and nothing recorded says so (C-Q9).
- **U13** the root piece of 4.C.6 step 2: in each of the 48,329 `model` and `cargo` items of the 24 stored lists of `reference-traces-v83` the root piece
  and the entry 0 of the pose list have the same bit 2 (they are different pieces in 21,385 of them). Both have it set but in
  the 153 items of the `armsonar` of `view-fleet`, whose root is its entry 0. So no stored frame tells the first piece of the
  3DO file from the entry 0.
- **U14** the finished build of a unit that is neither a structure nor `ZBuffer` 1 and has been drawn as a `model` while
  unfinished (draw count above 0): its kept picture is lost, so 4.C.6 gives `-` in its first frame after the build, and `n`
  when the draw count is 0 in that frame (a pose of the unit with `dropped` since its last draw, or 4.C.6 step 2). No stored
  frame has one.
- **U15** the letter of a unit whose kept picture is one a carrier's full picture gave it (4.C.6): no stored letter comes
  from reading such a picture (the room these pictures take does show, 4.C.6a). A cargo whose draw count is 0 reads `n`
  either way, as the 1,032 `cargo` items of a carrier with a full picture on the 14 lists of `reference-traces-v80` do (an `armpw` in an
  `armlab`); of the 726 such items of `view-fleet` 725 read `n`, and the other (frame 137, an `armpw` drawn as a `model`
  before it was taken aboard) reads `k` from a picture of its own. A list would need a cargo with a draw count above 0 and no
  kept picture of its own.
- **U10** the footprint of a movement class: 13 definitions have a class footprint that differs from their FBI's (for
  example `armvader` 2 against 1). The one such unit on a stored list, `corsub` in `view-fleet`, gets the same items from
  either.
- **U11** a unit row `R` outside 0 to 57 (`HR - 1` at another size): in no stored list. Rows of more than 44 units are 4.A.2.1's (A-U3 lists what of
  them no list holds).
- **U12** the console lines `light`, `Shading`, `AntiAlias`, `Shadow`, `TShadow`, `FShadow`, `RCache` and `Logo`, the options menu's
  switches for shading and anti-aliasing, its Cancel after a change of a switch and the Restore Defaults of the page with
  those switches, with a model on the screen, and with them their emptying of the picture memory or their leaving it as it is (4.C.6a, 4.C.9).
  `ui-dialogs` opens the options panel and changes none of them; `view-shadow-again` and `view-picture-again` reach the
  shadows switch and Undo Changes, `view-shadows-off` the switch alone; `ui-score-panel` presses Cancel with no switch changed (4.C.9).
- **U16** the shadow pictures on stored letters: every `cache` letter of the 24 stored lists of `reference-traces-v83` is the same without them.
  Two stored letters need them, in `long-great-divide-2p`, a recording without a list, and the gate judges both through
  that recording's `battle` digests (4.C.6a, "Against 3.1c's own memory" and "The two letters are judged"). A shadow picture
  made at an item with the letter `k` shows as `r`, which `view-shadow-again` and `view-picture-again` judge in their frame 42, for shadows that were
  not made at the `n` items of frame 36 that made the kept pictures (4.C.6a); each of the 2,328 shadow pictures of that run of
  `reference-traces-v83` was made at the `n` item that made the kept picture. **[S]**, since no stored recording or logged run
  has any of these: a shadow picture lost to a later picture and made again at a `k` item (and so one cut by a kept picture
  made from an earlier item's other pose: in `view-shadow-again` no tick runs between the two frames); a shadow picture that
  takes the kept picture of its own unit at an item that reads `n` (and so that picture's making again, which shows in no
  letter; at a `k` item it shows as `p`, `view-picture-again` frame 42, 4.C.6a); a row of a shadow picture with a run of 128 or
  more key pixels, or of more than 64 others (the longest of that run are 119 and 30); and the shadow pictures of a match
  shown larger than 640 by 480. The stored frame of tick 25 of `view-shadow-again` (`kit:reference/frames/view-shadow-again/25.bin`, the
  picture of frame 55) is drawn after the `r` of frame 42, and the `armrad`'s items read `k` in every frame from 37 to 55;
  what the host draws under that item is the host's (`specs/host-display.md`).
- **U17** what of 4.C.6a no stored letter tells apart. `view-fleet`, the one list that reaches the end of the memory,
  keeps every letter when: 24 or 28 is added to a picture in place of 32; M is 4096 more; a rest of at most 0, or at most 9,
  bytes is left with the picture in place of at most 8; the pictures from `c` to the end are kept when the position goes back
  to the start (step 2); the stretch of a picture lost by 4.C.6 step 1 is given back to its unit by step 1 of "Making a
  picture"; the box of a kept picture does not take in the point `(0, 0)`; there are no shadow pictures, or they are not
  cut; or a picture made by an `n` keeps the shadow picture its unit had. The places 3.1c logs decide some of these: in
  `view-fleet` the 32 against 24 and 28, that a rest of 1 to 8 bytes stays with the picture, that there are shadow pictures
  and that they are cut; in `sensors-los-off` that a picture made by an `n` comes without a shadow picture, and that the
  stretch of a picture lost by 4.C.6 step 1 is not given back to it; and M is logged itself. No logged run decides a rest of
  at most 9 against at most 8, the pictures from `c` to the end at step 2, or the point `(0, 0)`. All of the 16,149 kept
  pictures of `view-fleet` are full, so no stored list shows a plain picture in a memory that has filled, nor a unit that is
  neither a structure nor `ZBuffer` 1 reading `-` because a later picture took its kept one; and no cargo picture takes the
  stretch of its own carrier's.
- **U18** a model feature that goes out of the viewer's sight and comes back (3.C): no stored run turns a model row to
  `drawn` 0, so no stored letter shows its memory, kept picture or shadow picture being kept meanwhile.
- **U19** (Gap) a cargo unit with `VIEW_RELATION_UNSEEN` (4.C.7): the view gives it no pieces, so its `cargo` item, and a
  picture made of it, lack the pose 3.1c draws it in; no recording draws such a cargo **[S]**.

Rules not fully specified:

- **G4: bits 0x2000 and 0x20000 of a third player's unit.** `ViewUnit.flags` holds only bits 0 and 1, 0x200 and 0x10000000 for a
  unit neither the viewer's nor the controller's (`kit:docs/view.md`, "Units"); 4.C.6's fourth condition and 4.C.7's cargo exception read the two bits.
- **G8: the pictures a script drops without a visible change** (U9): no stored frame shows one.

#### 7.U.D Chapter 4.D

**What the module cannot do from the recordings and the kit as they are (decisions for the spec writer):**

- **[GAP-D10]** the lens (shot kind 2) draws a picture the game makes (a 22 by 22 displacement picture); no stored list holds a `lens` item, and neither the
  picture's name nor its pixels are in the kit's pages (`kit:docs/display-log.md`: no stored list holds the kind, and a list does not
  hold a lens's displacement map).
- **[GAP-D12]** a shard with no filled face and no textured face with a texture (4.D.6.2): `Shard` has no form for the list's
  face `-`. No stored row is one.

**What the input does not give (Gap):**

- the wind of each tick of a frame of several steps (4.D.1): the view holds the last tick's, and the module uses it for every
  step; no stored list tells the two apart (`view-steps` and `view-steps-pieces`, the stored runs with such frames, each have one wind);

- an event raised while the ticks are stopped (a paused game, an open menu): 3.1c acts on it in the frame it is raised, the input
  holds it for the first frame drawn after the next tick, so the frames of the stop are drawn without its effect, and a line it
  queues plays, with its draw, later than in 3.1c.

**What the 14 lists of `reference-traces-v80` hold of this chapter.** Particle items: `combat-deaths` (nano beams, the systems of `SIM_EVENT_SMOKE`,
trail smoke and flames), `commander-death` (the systems of `SIM_EVENT_SMOKE`), `orders-factory` and `ui-scroll-groups` (nano beams).
Projectile items: `orders-air-fights` alone, of shot kind 1 (weapon 108); its rows of shot kind 0 (weapon 88, 29 rows in the listed
frames) lie outside the view and make no item. Explosion items: `combat-deaths` (exploded pieces, shards, the explosion sprites of
catalogue indices 3 to 7, shadows) and `commander-death` (index 254, shadows); the views of `orders-air-fights` hold debris rows and
exploded pieces, none in the view. The other nine lists hold no item of this chapter, only views whose draw counts it makes.

**What the lists of the `view-*` scenarios add.** On `view-mars-burn`, `view-acid-plants`, `view-fleet`, `view-fog-edges`,
`view-overlays`, `view-follow-structure`, `view-steps`, `view-victory`, `view-defeat` and `load-camera` the particle items,
the projectile items, the explosion items and the `view` draw counts follow this chapter. They hold, of what those 14
lists lack (the frame is one that shows it):

- the items of the weapon smoke (`view-overlays` 61), the white smoke (`view-steps` 13), the black smoke (`view-fleet` 186),
  the timed plume (`view-fog-edges` 25), the wake (`view-fleet` 13), the bubbles (`view-fleet` 8), the system of
  `SIM_EVENT_THRUST_PARTICLES` (`view-fleet` 10), the teleport (`view-fleet` 33) and the reverse nano beam
  (`view-acid-plants` 67);
- shot kinds 0 (`view-acid-plants` 40), 1 (`view-fleet` 56), 3 (`view-mars-burn` 112), 4 (`view-fleet` 32), 5
  (`view-steps` 8), 6 (`view-fleet` 305) and 7 (`view-fleet` 39), with the colours of beams and lightning;
- the cap of a list's systems (nano beams, `view-fleet`: a list first drops its oldest system in frame 285, and from frame
  289 the items would differ without the cap);
- explosion catalogue index 25 (`view-fleet` 57);
- frames of several steps (`view-steps`), and frames of 0 steps with exploded pieces that have no trail bit
  (`view-overlays` 214 to 218);
- exploded pieces at the view's top edge (`view-acid-plants` 149) and right edge (`view-acid-plants` 160);
- events of the load, before the first frame's ticks, that make timed plumes (`view-acid-plants`, through the draw count of
  tick 1);
- the items of a frame that ends a match (`view-defeat` 33).

The five scenarios of `reference-traces-v84` add a shell of colour 1 (`view-los-off-shots` 50), particles with line of sight off (the
same list), exploded pieces with trail bits in frames of several steps (`view-steps-pieces` 56) and in frames of 0 steps
(`view-pause-pieces` 170 to 174). Their particle items, shot sprites, lightning lines, the `debris` items of their exploded pieces and
their `view` draw counts follow this chapter (`view-speed` has no particle item); their other explosion items were not compared.

**Rules no stored list reaches** (marked [S]): shot kind 2 ([GAP-D10]: only the weapon `MINDGUN` has it, and no unit carries
that weapon); a shell of colour 3 or 4 (no weapon of shot kind 4 in the stock data has a colour other than 0, 1, 2 and 255) and a lightning bolt of `seg` 0; the cap of 1000 systems over all lists (not reached: the most alive at once in the `view-*` scenarios is 444;
that play cannot reach it is not shown); the shake switch off; a speech line queued onto a full queue; a trail bit alone (stored pieces
have both or none); explosion records of catalogue indices 0, 15 and 462 (water splashes and `hailstorm`'s explosion; in the
recordings, in no list) and of indices 1, 2 and 8 (in neither); the view's left edge and the exact pixel of its bottom edge for an
exploded piece, and every edge for an explosion record; an event from before a frame's ticks of another kind that makes particles, shakes or
draws (4.D.1, step 0); the dropping of the match's systems (`frontend-endgame` frame 305 checks the draw counts up to its
tick 30), and, of the removal of every unit after a match's end, the draws of its events (no stored count follows them), the
systems they make, the shake offset of the scroll that places its sounds, and the removal in a match of game type 1 or 3.

#### 7.U.E Chapter 4.E

- **E-U3 The camera follows a projectile: superseded by `specs/presentation-interface.md` 4.10** (and its example 7.20): the view says whether a shot is followed (`followShot`) and where (`followX`, `followY`, `followZ`), and the place held after it ends (`followHold`). The module therefore makes no search for the shot's row of `projectiles`, reads no weapon's `holdtime` and keeps no pinned count or pinned position. Of the stock weapons only `ARM_BERTHACANNON` and `CORE_INTIMIDATOR` have a hold time, both 1 second, which 4.10 takes as 30 ticks of hold. What remains of the camera's follow is 4.E.4's steps 2 to 5 with the follow position of step 1, and the followed unit (4.E.6, 4.E.7). `view-follow-structure` (a laser tower's shots, `followShot` 1 and never a hold) and `view-follow-held-shot` (a Big Bertha's shell and the hold after it) hold every `scroll` record that 4.10 reproduces. What 4.10 marks Unrecorded stays Unrecorded: a `StopFollow` while a shot is followed or held, a frame of several steps that follows a shot, a weapon with a hold of 1 tick, and a new shot fired in the tick that ends a hold.
- **E-U4 (Gap) The mouse-scroll's pointer** (4.E.6; `view-fog-edges` holds a mouse-scroll): the interface has no call that moves a
  live host's pointer (`Cursor` says only which picture is drawn and where): every position the rules read comes from the
  inputs, except those the mouse-scroll itself put (`C`, and `start` when it ends), which a run that started in the menus
  reads back (E-U19).
- **E-U5 The frame time.** The rate of the arrows and the edge (`min(speed * dt, 128)` a frame) needs the frame time in clock units of 1/30 second, which the frame call carries as `frameTime` (presentation 1.15). A test-mode frame has 0 and the stored scenarios are matched by not scrolling; a live host calls `Frame` 30 times a second, so it is 1 in a live pass, and the module owns the camera (`specs/engine-play.md`, 4.11); no stored scenario shows a live scroll, nor the two frames that scroll by 0 (4.E.6, "Edge and arrow scrolling": a match's first battle frame and the frame after a screenshot; `kit:docs/presentation-interface.md`, section 4, "`interface`").
- **E-U7 A selection box dragged over the minimap** (4.E.8, case 1): the pointer there then counts as outside the minimap; no
  stored frame has it.
- **E-U8 `s1 == s2` in 4.E.8** with `y = s1` (a division by zero that ends the run, so there is no behaviour to match; no stored frame reaches it; the module takes the fraction as 0).
- **E-U9 A map with no minimap.** When the minimap flag of the `.tnt` is clear the radar picture is built from the tiles: for each pixel `(i, j)` of a `2 rw` by `2 rh` image,
  `x = MapW * i' / (2 rw)`, `y = MapH * j' / (2 rh)` (`i'`, `j'` the column and row), tile index `value = mapValues[(y / 32) * (MW / 2) + x / 32]` (0 when
  not below the tile count), the pixel in row `y % 32`, column `x % 32` of tile `value`, then the same two-blend 2 by 2 reduction as 4.E.10 over this image. No stored map takes this path.
- **E-U14 The auto-follow of the console** (`bigbrother`, which cycles the selection every 90 ticks and follows it): no stored scenario. A player that comes to watch during a match is not marked in the view; the camera has no rule of its own for one.
- **E-U15 The saved cameras and the settings of a campaign** (the loads of the campaign's settings file) are outside the interface.
- **E-U16 The rows no list holds.** The lists hold ticks with three radar events, a mapped one and then two of units: the
  load frame of each of the 30 lists (frame 2; that of `load-camera` is a saved game's), `view-fog-edges` frames 148, 258,
  259 and 368, and `view-los-off-shots` frame 6 (tick 3). No list holds a tick whose mapped event comes between the two of
  units (`commander-respawn`), or a load's frame with a second mapped event after the units (the 17 scenarios of 4.E.14).
  The digest frames of 4.E.13 hold ticks 50, 60 and 90 of `console-sight` and the blink of a loaded game (4.E.12); the
  tick of `commander-respawn` and a load's second mapped event follow the rules of 4.E.11 to 4.E.14 unchecked.
- **E-U17 The selection of a saved game.** A unit record's `slot` is the index the selection is by; the module keeps its selection by `ViewUnit.id`, and every stored snapshot has `slot` equal to `id`. A saved game that restores selected units is not stored.
- **E-U18 The start camera of game type 3** (4.E.3) when the first view holds no unit of `s` and the start number the lobby
  gave `s` is not `s` (an empty or watching slot below it with fixed start positions, or random start positions; the view
  does not hold the number) or the map has no start position of that number; and a match whose viewer has `unitsCreated` above 0 while
  no slot of `type` 1 has (a viewer that is not a human). No stored match has any of these, and no stored viewer only watches.
- **E-U19 The current mouse event of a run that started in the menus** (4.E.6): its start value, the menus' last mouse move, is recorded by `frontend-still-mouse` (4.E.6, "A run that started in the menus"). The take-over of the cursor's position at the end of every frame, and the read-back of `C` by a mouse-scroll, are Unrecorded: none of the three such runs (`frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse`) has a mouse input in a frame with a view of its match.
- **E-U20 The button queue** (4.E.6): no stored frame lists two mouse inputs. Every stored press but three has a mouse input
  listed in the next frame. One of the three is the `left down` that `view-bars-builds` lists in frame 73: the next is listed
  in frame 75, and frame 75 reads the current event, a move with nothing held, with no drag of the camera and no mouse-scroll
  on. The other two, of `reference-traces-v86`, are presses on the options panel's game speed slider in stopped ticks
  (`ui-message-keys` frame 135, `ui-score-panel` frame 285), whose next mouse input is two frames on. So no stored scenario reaches two waiting
  events or the limit of 19, a move listed with a button event, a panel's taking with a second event waiting, or a drag centred on a
  move older than its press.
- **E-U21 The first frame after a stop** (4.E.6): of the events it lists, 3.1c handles in the next frame those that arrived during its own ticks. The input does not mark them, and the rule handles all of them in the listing frame. The stored events this takes a frame early are
  releases of the Pause key, listed in `ui-dialogs` frame 20, `view-overlays` frame 219 and `view-pause-pieces` frame 175, which change nothing.
- **E-U22 Double clicks** (4.E.6): 3.1c queues the second press of a quick pair as a double click, a button event of its own
  kind: none of the camera's rules takes it for a press or a release (a drag goes on through it, and it starts none).
  `PresentationInputKind` has no such kind.
- **E-U23 The keys** (4.E.6). No stored recording has a frame that would handle two keys, a full queue, or a queue that a
  panel or screen empties while keys wait. Of the focus and
  follow keys the stored scenarios reach an `n` that finds a clear mark after clicks, `t` with one selected unit and one
  Ctrl+C: not `T`, an `n` with every mark set, a `t` that moves between two selected units, an `n` after a box, or a focus
  key, a mark or a follow that takes a unit with `VIEW_RELATION_UNSEEN` **[S]**.
- **E-U24 What the focus keys lack (Gap).** A loaded saved game restores the visit marks it was saved with, and no input
  carries them: the module starts with all clear.
- **E-U25 The follow in a frame of several steps (Gap)** (4.E.4): the step of each tick reads the followed unit, shot or held place as that
  tick leaves it, and the view holds the last tick's alone; the module reads the frame's view at every step (`specs/presentation-interface.md` 4.10 states it for a shot and a hold, Unrecorded). No stored record
  decides it: neither `view-steps` nor `view-steps-pieces`, the stored runs with such frames, has a `scroll` record after its first.
- **E-U26 The clamp of a saved game's scroll** (4.E.3): the three stored saved games hold a scroll within the limits, so no stored record shows the clamp changing it **[S]**.
- **E-U27 The follow after `control` (Gap)** (4.E.4): the console's `control N` makes `N` both viewer and controller and leaves
  the follow state as it is. A followed unit of the former controller's that `N` does not see then has no row, and the module
  clears the follow where 3.1c keeps following it. While Shift is held and that unit's definition lists builds, 3.1c also draws
  the footprints of `N`'s units that would get no overlay otherwise (4.A.6, mask `0x01`, which asks nothing of the followed
  unit's owner), and the module, following nothing, does not **[S]**.
- **E-U28 Sizes (Gap)**: the spec bounds no count: the unit definitions, the feature records and table entries, the directory entries of a listing, the records of a particle list, the stretches of the picture memory, the pixels of a shadow picture and the cells of a map. 3.1c bounds them by its own tables, which no stored recording reaches, and the stored sets are far below any bound that a module's memory sets. A module that keeps a bound lists it in its notes, draws nothing for the excess and never lets a bound change what it draws within the sizes of the stored recordings; what lies beyond is not specified.

## 8. Kit version

Kit `interfaces-v180` and `reference-traces-v91`.

The music and the narration (the requests of `MusicCalls`, `kit:interfaces/presentation.h` 1.20, and the draws of its picks) are stated at `interfaces-v249` and `reference-traces-v119` in `specs/presentation-music.md`; where a passage of this spec points there, that spec's rule replaces what this one says. The two frames that scroll by 0 (4.E.6, "Edge and arrow scrolling", and E-U5) are stated at `interfaces-v249`. The pin above holds for the rest of this spec.

The NaNs rule of section 2 is stated at `interfaces-v237`, the first kit that has the canonical-NaN rule (ABI section
3.3). The pin above holds for the rest of this spec.

The camera's followed shot (4.E.4, step 1) reads the fields of `PlayerView` that view 3.2 adds (`interfaces-v186`, `reference-traces-v96`), later than the kit pair below: its rules are those of `specs/presentation-interface.md` 4.10, and the pair of this spec is not moved here.

The facts of this spec about the runs `frontend-menu-settings` and `frontend-endmission` (the load's and first view's frames, the campaign match's map and mission file) come from the kit of the frontend spec (`interfaces-v197`, `reference-traces-v101`), which holds those runs; the pair of this spec does not.

The facts of this spec about `mission-cc-skeeters`, `mission-core-tanks` and `frontend-cc-mission` (the mission found by its name, 4.B.2; their first `scroll` records, 4.E.3) come from the kit `interfaces-v249` with `reference-traces-v119`, which holds those runs; the pair of this spec does not.

This part makes none of the calls added after 1.11 (`LeaveMatch` of 1.16, `GraphicsRuntimeTooOld` of 1.17); its references to the leave point to the frontend spec's rules, which are written for the interface at 1.17 (`interfaces-v235`). The tallies of recordings below (the 128 of `reference-traces-v85` and the others) are those of this part's own kit and do not include `ui-exit-to-menu`, which this part names only for the exception of 4.D.1.

The kit is `interfaces-v180` with `reference-traces-v91`, and the interface is
`kit:interfaces/presentation.h` version 1.11 with `kit:interfaces/view.h` version 3.1 (`kit:docs/view.md`), which a manifest asks for as
`view` 3. `interfaces-v180` is the tag on the merge of #1657, which is also the commit of `reference-traces-v91`; `interfaces-v179`, the merge of #1653, lies between it and `interfaces-v178`. View 3.1 gives the `y` of a `Reclaim` or `VTOL_Reclaim` order, which version 3.0 gave as 0 (`kit:docs/view.md`, "Orders"), and `reference-traces-v91` hashes the height of every order in its traces. The kit exported from `interfaces-v180` is the one of `interfaces-v178` file for file but `kit:interfaces/view.h`, `kit:docs/view.md`, `kit:docs/trace-format.md`, `kit:docs/reference-traces.md` (which names `reference-traces-v91` as the current tag), `kit:docs/core-gate.md` (the path of the game directory in a core gate's machine), the manifest (its commit, tag and file list), the 134 traces, the 167 stored views and the 134 files `kit:reference/presentation/<scenario>/presentation.bin.xz`. The traces differ in their digests, `view` and `state` columns and commit line, since the reference now hashes every order's `pos.y`; the views and the recordings differ in the minor number of the views they hold (0 to 1) and, in five bytes, in the `y` of a `Reclaim` order (one in `orders-reclaim-feature`, four in `view-acid-plants`); every display list, display digest, sound log, UI log, event, command, scope digest and frame is the same. So nothing this chapter states changes: no item of any stored list depends on the `y` of those orders, and every rule and number below was made on the v178 kit and holds on this one. `interfaces-v177` is the tag on the commit of `reference-traces-v90`, and `interfaces-v178` the tag on the merge of
#1651, two merges later. `reference-traces-v90` keeps every digest, sound log, UI log, event, frame, view, save and presentation
recording of v89 (134 recordings, 132 of them beginning in a match, 37 lists) and adds, besides what `interfaces-v176` adds
(below), only vectors for the repository's own judgement of the host's drawing; the kit exported from `interfaces-v178` is the one of `interfaces-v176` file for file but six
new vectors of `kit:reference/core/raster-made` with their frames, the list `kit:reference/core/raster-made.json`, `kit:tools/rastermade.py`,
`kit:docs/core-gate.md`, `kit:docs/reference-traces.md` (which names `reference-traces-v90` as the current tag and describes it) and the
manifest (its commit, tag and file list): the presentation
interface, the manifest entry, `kit:docs/view.md`, `kit:docs/display-log.md`, `kit:docs/presentation-gate.md` and every file of
`kit:reference/presentation`, the display lists, the logs and the scope digests are the same, and what this spec cites of the
changed pages is the same in both. `interfaces-v175` is the tag on the commit of
`reference-traces-v89`, and `interfaces-v176` the tag on the merge of #1645, two merges later. What `interfaces-v176` adds to `interfaces-v175` is two re-recorded seam call recordings of other
subsystems, `kit:tests/replay/economy/console-economy.txt` and `kit:tests/replay/map/ui-build-place.txt`, and the count of
`UnitAccount` calls of `console-economy` (171 to 181) in `kit:docs/replay-format.md`; the kits exported from the two tags are the
same file for file but those three and the manifest's commit and tag, so the presentation interface, the manifest entry, the
documents and every file of `kit:reference/` are the same, and this spec cites none of the three. `interfaces-v174`, the tag on the
commit of `reference-traces-v88`, pairs with that traces tag: presentation 1.10 and view 3.0, without the draw bit
`DISPLAY_MODEL_DRAW_NEW_PICTURE` (the letter `p`, 4.C.4), without `view-picture-again` and `view-shadows-off`, and with
display lists that do not mark a surface made again in a frame under the name of one freed there (frame 42 of
`view-shadow-again`, 4.A.2) and that write no `n` for the shadow options (frames 36 to 41 of `view-shadow-again`, 4.C.4).
`interfaces-v173` and `interfaces-v172`, the second the tag on the commit of `reference-traces-v87`, pair with that
traces tag: presentation 1.10 and view 2.8, in which `units` holds no unit of the controller's that the viewer may not draw, a
cell of `sight` has no controller's eye, and a controller that is not the viewer has neither its units' own fields nor its
metal and energy; the display lists are those of `interfaces-v174`. The host of `interfaces-v172` counts a `Text` that a hosted
module makes under the clip `128 32 640 448` in the `interface` scope, not in `battle`, so that the debug text
(`display-debug-overlay` frame 14, `ui-debug-keys` frame 44) and a group digit (`view-overlays` frame 21) are missing from
the module's `battle` items there; and it draws and counts a string flush with the clip's right or bottom edge, which is no
item (`kit:docs/presentation-interface.md`, section 3). `interfaces-v170`, the tag on the commit of `reference-traces-v86`,
and `interfaces-v171` pair with that traces tag: the same two versions, without `ui-held-timers`. `interfaces-v168`, the tag
on the commit of `reference-traces-v85`, and `interfaces-v169` pair with that one: presentation 1.9, without
`DisplayCalls.PictureFromTarget` and `InterfaceCalls.RestoreSpeed`, view 2.6, without another player's mode bits in
`ViewUnit.flags` and the height of a build order, and without `ui-message-keys`, `ui-view-place`, `ui-score-panel` and
`ui-held-timers`. The two have the same presentation calls, records, manifest entry and recordings; the gate's verdict of the later kit also lists, for
each scope that differs, every differing scenario's first difference (`kit:docs/presentation-gate.md`, "Submitting a module").
`interfaces-v166`, the tag on the commit of `reference-traces-v84`, and `interfaces-v167` pair with that traces tag:
presentation 1.8, without the draw bit `DISPLAY_MODEL_DRAW_NEW_SHADOW` (the letter `r`, 4.C.4), and without
`view-shadow-again`.

(`interfaces-v160` to `interfaces-v165` pair with `reference-traces-v83`: presentation 1.7, without `InterfaceCalls.Speed`, and view 2.5,
without `gameSpeed` and `effectiveGameSpeed`. `interfaces-v157`, which pairs with `reference-traces-v81`, and `interfaces-v158` and
`interfaces-v159`, which pair with `reference-traces-v82`, have view 2.4, without `playWidth` and `playHeight`.) The counts of stored
runs, recordings and display lists that this spec gives are those of `reference-traces-v85` (128 recordings, 126 of them beginning in a
match, and 30 lists; kit v235 holds 163 runs that begin in a match, among them four loaded saved games, whose frame 2 and first view carry the saved tick, and six runs that start at the menus, so the statements of frames 1 to 4 here are for the 126), except where the text names `reference-traces-v80` (110 recordings, 108 runs beginning in a match, 14 lists),
`reference-traces-v83` (122 recordings, 120 of them beginning in a match, 24 lists) or `reference-traces-v84` (127 recordings, 125 of
them beginning in a match, 29 lists): those are measurements made on that tag and not made
again. What this spec says no stored list or recording holds was established on `reference-traces-v83`, and on what v84 to v90
add where the text names it. v81 adds `endgame-army`, which begins in a match (sections 1 and 4.D.1), and changes one recording of v80, in frame 306
of `frontend-endgame`; this spec cites nothing that `reference-traces-v82` brings. v83 adds `save-camera`, `load-camera` and nine
`view-*` scenarios, ten of the eleven with display lists, which this spec names where it uses them; it records every view in view 2.5,
and the display and scope digests of seven earlier runs differ from v81's by a D-gun item's turn, those of `load-midgame` and
`load-targets` by the map name in their `terrain` items. v84 adds `view-speed`, `view-bars-builds`, `view-los-off-shots`,
`view-steps-pieces` and `view-pause-pieces`, each with a display list; it records every view in view 2.6, and adds `21 speed 10` to the
UI log of `ui-dialogs`; the other UI logs, the sound logs, the display digests and the display lists of the 122 earlier runs are
unchanged (`kit:docs/reference-traces.md`). Of the five, `view-los-off-shots` and `view-speed` are held out: the kit holds their views and
display lists, and no stored frame (`kit:reference/frames`) of theirs. v85 adds `view-shadow-again` (4.C.6a), with a display list,
views and the stored frames of its ticks 20 and 25, not held out; of the 127 earlier recordings nothing stored changes but the
`commit` line of each trace. v86 adds `ui-message-keys`, `ui-view-place` and `ui-score-panel`, gives these three and
`ui-build-place` a display list, records every view in view 2.8, and changes `ui-build-place`'s UI log, sound log, display
digest and scope digests; v87 adds `ui-held-timers`, with a display list (`kit:docs/reference-traces.md`). v88 records every view in
view 3.0, so every recording and trace is new. It runs `ui-view-place` for 150 ticks instead of 130, with a Core solar
collector spawned at tick 116 and a build click on its site at tick 130, and changes that run's command log, events, sound log,
UI log, display and scope digests and views. In the other recordings the views differ in their version alone, but in frames 113 to 122
of `console-economy` (after its `+view`, up to the `+control 0` of tick 120) and frames 133 to 202 of `console-sight` (after its
`+view`), which also carry what view 3.0 adds. Every display list, and the
display and scope digests, sound logs and UI logs of the other runs, are those of v87. That makes 132 recordings, 130 of them
beginning in a match, and 35 lists. v89 adds `view-picture-again` (4.C.6a, the letter `p`) and `view-shadows-off` (4.C.4),
each with a display list and views, and presentation 1.11. It writes `n` on every `model` item drawn with no shadow, the
shadow options included, and names a surface made in a frame that freed one of its name after an item drew on it `<name>#<n>`
(`kit:docs/display-log.md`, "Names"). Of the 132 earlier recordings the display and scope digests and `scopes.txt` of
`ai-squads`, `frontend-endgame`, `frontend-skirmish`, `ui-click-select`, `ui-dialogs`, `ui-drag-select`, `ui-groups`,
`ui-score-panel`, `ui-scroll-groups`, `view-bars-builds`, `view-overlays` and `view-shadow-again` are new, and the display
lists of the seven of them that have one, by a `#n` name, and in `view-shadow-again` also by the `n` of frames 36 to 41. The
`battle` scope changes only there, in frames 36 to 41 of `view-shadow-again`; the others' items that change are on the
`interface` or `frontend` scope. Every other digest, sound log, UI log and presentation recording is that of v88. That makes
134 recordings, 132 of them beginning in a match, and 37 lists. v90 changes none of them (above).

`specs/presentation-sound.md`, section 8, names the kit it was written against (`interfaces-v148` with
`reference-traces-v76`, presentation 1.4), and the module of both parts is built against this one's. For the sound part
the `sound` calls of that kit are the same in this one, and so are its 109 sound logs but `ui-build-place`'s, which `reference-traces-v86` records anew with two more lines (ticks 72 and 81); the manifest entry differs only by `display.PictureFromTarget`, `interface.Speed`, `interface.RestoreSpeed` and the major 3 of `view`; what its implementer
must know besides is that an event raised between two frames now comes with the tick `tick - steps` of its frame
(`kit:docs/presentation-interface.md`, section 2), that the host refuses a sound name of more than 255 bytes or with a byte
outside 0x20 to 0x7e (section 4 of that page), and that the `sound` scope is judged on 23 more recordings, among them
`load-camera`, a third loaded saved game, `frontend-endgame`, a second session that starts at the menus, and four that
go on past a match's end (`frontend-endgame`, `endgame-army`, `view-victory`, `view-defeat`), where the events of the
removal of the match's units come in a frame with no view (4.D.1, "The match's end").
What the sound spec says of the stored recordings is said of its own kit's. Of this kit's, these at least differ:
`frontend-endgame` records another `Loop` of "BGM" when the menus open again after its match, the last request of its
sound log, which the sound spec calls unrecorded ("A return to the menus"); it also starts at the menus, with an empty
map and `loop BGM` as the first sound of its log (after the music part's `music_volume 32`), where the sound spec (sections 2, "Arguments", and 4.8) names
`frontend-skirmish` alone; `load-camera` is a third loaded saved game, whose frames 2 and 3 carry its loaded tick, 100,
where 4.8 names `load-midgame` and `load-targets`; `view-steps` and `view-steps-pieces` have frames of 3 steps, where the sound spec says every
stored frame has `steps` 0 or 1; this kit's gate leaves the tail out of the comparison for every scenario
(`kit:docs/presentation-gate.md`, "Known gaps of the recording"), where 4.10 says the gate compares it; and
`features-forest-fire` has eight scripted `qbuild` orders, each with an `ADDBUILD` line, which the list of such
scenarios in 4.7 does not name. The two scenarios of v89 hold the sound logs of `view-shadow-again`'s kind alone: a `stop_all`,
`play OPTIONS` for each click on the options menu and one `play PANEL`; no sound log of an earlier recording changes.
