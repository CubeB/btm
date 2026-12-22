# presentation-frontend

This is the part of the `presentation` module that runs the frontend: the loading screen, the main menu with its sparks, the
single player, campaign and skirmish screens, the map selector, the match setup that the menus hand the core, the options
screens and dialogs the frontend opens, the multiplayer menus (as screens), the end-of-game screens, and the generic message
dialogs of the frames with no battle view. It is one of the specs that fill in the one `presentation` module by section
(`kit:docs/presentation-interface.md`, section 1): the battle view is `specs/presentation-battle.md`, the in-game interface (the
widget kit, the panels, the minimap, selection, the in-game dialogs drawn over a battle) is `specs/presentation-interface.md`, and
what is heard is `specs/presentation-sound.md`. Where this spec says "the interface spec", "the battle spec" or "the sound spec"
it means those files; "the widget kit" is section 4.3 of the interface spec, whose words (layer, gadget, full draw, redraw,
backdrop, save-under, handler, selected, key commands, changed flag) this spec uses without defining them again.

The words "game type N" are those of `kit:docs/sim-events.md`, Terms (the game types 1 campaign, 2 skirmish and 3 multiplayer). The spec names a frontend screen by what it shows (the main menu, the briefing screen, the end mission screen) and has no frontend state numbers; "end state" is the one number of chapter 4.F.4.

A reference such as "4.C.5" is section 4.C.5 of this spec, whose chapters are lettered A to G, and "kit 4.3.7" is section 4.3.7 of
the interface spec. "(Unrecorded)" marks a rule that no stored scenario reaches: no gate judges it, and it is stated so that
the module behaves as 3.1c does all the same. The gate's `frontend` scope (`kit:docs/presentation-gate.md`, "The four scopes") holds
the items, the frame line and the cursor line of every frame with no view; the stored scenarios reach it in three places: the three
loading frames of every recording, the 275 frames of each of `frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse`, which play the main menu, the single player menu,
the skirmish screen, the map selector and the start of a match, and the frames that follow the end of a match in the recordings with
`after_end` (`frontend-endgame`: 126 frames, the end-of-game screens and the main menu; `endgame-army`, `view-victory` and `view-defeat`:
the frames after the end of a match that started with no menus, chapter 4.F). Everything else in this spec is Unrecorded, and says so.

## 1. Role

While no match is loaded the module is the frontend: from the first frame of a session that starts at the menus until the match
it starts, in the first three frames of a session that starts in a match (the loading screens, 4.A.6), and again from the frame after the one with `PRESENTATION_MATCH_ENDED` on, in a run that goes on after the end of a match. For each
frame it reads the raw input and the files service and keeps its
own state (the open screens, the settings the screens hold, the match setup, the sparks and the pictures it
draws), and gives:

- the display items of the frame, on the layers' targets and on `screen`, which the gate judges in its `frontend` scope, with the
  frame line's palette and the cursor line;
- the sounds its controls ask for, through the `sound` calls (the sound spec says in which frame each is counted);
- the match, through `StartMatch`, when the player starts one from the skirmish screen or from a mission briefing;
- the draws from the view stream that this part makes (section 5, "View stream"), which the `View` record counts;
- `Frame`'s result: 1 when the player leaves the game (4.A.1.6).

The frontend never writes the state block, never calls a slot of another subsystem, and sends one command only, the control dialog's `PLAYERS_SET_WATCHING` in a match (4.G.4.2): `Send` is otherwise the
in-game interface's. The multiplayer lobby's network side (what is sent and received) is not in this spec: its screens are
specified as screens.

## 2. Interface

### Slots (`kit:interfaces/presentation.h`, version 1.17)

| Slot | When the core calls it | This spec's part |
| --- | --- | --- |
| `Load` | once, before the first frame | the frontend's state is set as section 3 says, from the load record (below); the session is a menus session when `PresentationLoad.map` is empty (4.A); `Load` returns 0 (`kit:interfaces/presentation.h`: "returns 0 when it is ready"; `kit:docs/presentation-interface.md`; any other result fails the run) |
| `Frame` | once for each frame the run draws | section 4: the frames with no view (4.A.1) |
| `Shutdown` | once, after the last frame | nothing observable |

### The manifest entry

The kit's entry (`kit:wasm/modules.json`, the entry named `presentation`; `kit:docs/module-abi.md`, section 17) is the module's entry, and the frontend follows it exactly:

- **Name and interface**: `presentation`, `presentation`.
- **Majors**: `presentation` 1, `display` 1, `sound` 1, `interface` 1, `commands` 1, `files` 3, `view` 3.
- **`data_base` and `table_base`**: 688128 (0xA8000) and 528 (a window of 32768 bytes from `data_base`).
- **Data words**: none (`data` is empty); the entry has no fuel budget and no size budget (it is `blocked`).
- **Memory**: `memory_pages` 6426 and `presentation_memory` `[354025472, 67108864]` (`kit:docs/module-abi.md`, section 2.1): the
  64 MiB above the view region, which only this module reads and writes. It holds zeros at the start, and the module
  allocates in it. The host puts the load record and each frame's input with its arrays at the base of the scratch area,
  `[720896, 327680]` (`kit:docs/presentation-gate.md`, "Running a module"); a frame whose input does not fit ends the run, and the largest
  of the stored recordings takes 194016 bytes.
- **Imports of the entry**: the manifest's counts govern: 75 calls in all (`display` 41, `sound` 8, `interface` 12, `commands` 1, `files` 13). The lists below are the manifest's, and `kit:docs/module-abi.md`, section 17, gives the same counts. Since interface 1.18 the entry has a sixth group, `music` (5 calls, 80 in all; since 1.19 9 calls, 84 in all), whose calls the music part makes for the frontend's music page, its briefings and its glamour screen (`specs/presentation-music.md`, section 2).
- **Exports, in order**: `Load` (`[linear] -> int`), `Frame` (`[linear] -> int`), `Shutdown` (`[] -> void`). `linear` is a pointer to a record of the module's memory.
- **Imports**: `env.memory`, `env.__indirect_function_table` and five groups of calls and nothing else, 75 calls in all (41, 8, 12, 1 and 13); the host
  refuses a module that imports anything else before any code of it runs (`kit:docs/presentation-interface.md`, section 4), and gives it a function table of its
  own, so that a `call_indirect` on an entry that is not its own traps. The third column says what this part, the frontend, uses each call for; "other parts' only" are made by the battle, interface or sound parts of the same module (the widget kit's `Target` and `Clip` are the kit's, used by every part). This part makes no `commands` call.

`display`, 41 imports:

| Import | Kinds | This part uses it for |
| --- | --- | --- |
| `FrameBegin` | `[int, int, int] -> void` | the frame line (4.A.1) |
| `FrameEnd` | `[] -> void` | the end of each frame |
| `Palette` | `[linear] -> void` | the frame line palette (4.A.1.5) |
| `TargetCreate` | `[linear, int, int] -> void` | the targets of layers and pictures |
| `TargetFree` | `[linear] -> void` | a freed target |
| `Target` | `[linear] -> void` | the widget kit's layers (every item names its target) |
| `Clip` | `[int, int, int, int] -> void` | none in a frontend frame (the widget kit's draws leave the clip at the whole target) |
| `Picture` | `[linear, int, int, int, int, int, linear] -> void` | the pictures an item names (4.A.5, 4.C.5) |
| `PictureFromTarget` | `[linear, linear, int, int, int, int] -> void` | the picture of the options panel's `FLIPSURFACE` (4.D.3; recorded: `frontend-menu-settings`, frame 56), made from a rectangle of the layer's target as drawn so far: `PictureFromTarget(name, source, sx0, sy0, sx1, sy1)` takes both corners as part of the rectangle, with origin offsets 0 and transparent index 0 (`kit:docs/presentation-interface.md`, section 4); no draw of this part's own finds the pixels |
| `Cursor` | `[linear, int, int] -> void` | the cursor line (4.A.2.1) |
| `Sprite` | `[linear, int, int] -> void` | `sprite` items |
| `SpriteLit` | `[linear, int, int, int] -> void` | `sprite_lit` items |
| `Quad` | `[linear, linear, linear] -> void` | `quad` items (4.C.5) |
| `Blit` | `[linear, int, int] -> void` | `blit` items |
| `Copy` | `[linear, int, int, int, int, int, int] -> void` | `copy` items |
| `Clear` | `[int] -> void` | `clear` items (the blanks) |
| `Fill` | `[int, int, int, int, int] -> void` | `fill` items |
| `Fade` | `[int, int, int, int, int] -> void` | `fade` items |
| `OutlineLit` | `[int, int, int, int, int] -> void` | `outline_lit` items (the selection box) |
| `Line` | `[int, int, int, int, int] -> void` | `line` items |
| `Text` | `[linear, int, int, int, int, int, linear] -> void` | `text` items: a string whose box is not inside the clip is no item, and inside is strict, the box's right edge (`x` plus the string's width) must be below the clip's `x1` and its bottom edge (`y` plus the font's height) below `y1` (`kit:docs/presentation-interface.md`, section 3) |
| `Pixels` | `[int, int, linear] -> void` | `pixels` items (4.A.5.1, 4.A.6.2) |
| `SpriteOpaque`, `SpriteBlend`, `SpriteGray`, `SpriteShadow`, `Lens` | `[linear, int, int] -> void` | other parts' only |
| `SpriteErase` | `[linear, int, int, int] -> void` | other parts' only |
| `Gray`, `Circle` | `[int, int, int, int] -> void` | other parts' only |
| `Dither`, `Outline` | `[int, int, int, int, int] -> void` | other parts' only |
| `Pixel` | `[int, int, int] -> void` | other parts' only |
| `CircleDashed` | `[int, int, int, int, int, int] -> void` | other parts' only |
| `Polygon` | `[int, linear, int] -> void` | other parts' only |
| `Terrain` | `[linear, int, int, int, int, int, int] -> void` | other parts' only |
| `Model`, `Cargo` | `[linear] -> void` | other parts' only |
| `Projectile`, `Debris` | `[linear, int, int, int, int, int, int, int] -> void` | other parts' only |
| `Shard` | `[linear, int, int, int, int, int, int, int, linear] -> void` | other parts' only |

`sound`, 8 imports:

| Import | Kinds | This part uses it for |
| --- | --- | --- |
| `Play` | `[linear, int, int, int, int, int] -> void` | the controls' sounds |
| `Loop` | `[linear, int, int, int, int, int] -> void` | the `BGM` loop (4.A.3.1) |
| `PlayFile` | `[linear, int] -> void` | the sound test (4.D) |
| `StopAll` | `[] -> void` | the match load (4.A.6.2) |
| `StopStream` | `[] -> void` | the briefing (4.B) |
| `Wav`, `WavLoop`, `WavFile` | `[linear] -> void` | other parts' only |

`interface`, 12 imports:

| Import | Kinds | This part uses it for |
| --- | --- | --- |
| `View` | `[int, int] -> void` | the view stream's draw count: the frontend makes no `View` call in a frame of tick 0; the sparks' draws count into the call of tick 1 (4.A.4) and the two draws of a match the menus start (4.A.6.4) into the call of tick 2 |
| `StartMatch` | `[linear] -> int` | the skirmish Start (4.C.7) and a campaign mission's start (4.B.9); what it answers is under "What `StartMatch` answers" below |
| `Scroll` | `[int, int, int] -> void` | other parts' only |
| `Speed` | `[int] -> void` | the game speed slider of the options panel's speed page, for a controller who is not in watch mode (4.D.4; recorded in a match by `ui-options-speed-undo`, Unrecorded in the menus): the same request as the interface spec's options menu makes (`kit:docs/presentation-interface.md`, section 4; the host writes the UI log's `speed` record from it) |
| `RestoreSpeed` | `[int] -> void` | the options panel's Cancel, and the speed page's Undo and Restore for a controller who is in watch mode (4.D.4, 4.D.6; `ui-watch-speed` shows only that the two buttons ask no `Speed`: the calls are Unrecorded, and so is Cancel in watch mode): the same restores as the interface spec's options menu makes (interface spec 4.8.3, "Cancel and the speed"; the host writes no record for it) |
| `LeaveMatch` | `[] -> void` | other parts' only (the interface part's exit question, whose effect 4.F.1 "Leaving a match early" describes) |
| `GraphicsRuntimeTooOld` | `[] -> int` | the first opening of the main menu in a run whose first `Load` has a map (4.F.1 "Which run asks"; 4.A.3.1, and 4.F.1 "The recorded frames of a leave"): 1 opens the DirectX warning box, once per run |
| `Select` | `[int, linear] -> void` | other parts' only |
| `Group`, `Groupsel` | `[int, int, linear] -> void` | other parts' only |
| `Pause` | `[int] -> void` | other parts' only, and the `Pause(0)` before each `StartMatch` (the interface spec's "Words used here") |
| `Console` | `[linear] -> void` | other parts' only |

`commands`, 1 import:

| Import | Kinds | This part uses it for |
| --- | --- | --- |
| `Send` | `[linear, int] -> void` | nothing: `Send` is the in-game interface's |

`files`, 13 imports:

| Import | Kinds | This part uses it for |
| --- | --- | --- |
| `OpenRead` | `[linear] -> handle` | every file read |
| `Close` | `[handle] -> int` | every file read |
| `Seek` | `[handle, int] -> int` | file reads |
| `Tell` | `[handle] -> int` | not used by the frontend |
| `Read` | `[handle, linear, int] -> int` | every file read |
| `Length` | `[handle] -> int` | whole-file reads |
| `LengthByName` | `[linear] -> int` | whole-file reads and existence tests |
| `ReadAt` | `[linear, linear, int, int] -> linear` | the map checksum (4.G.2.6) |
| `MatchWildcard` | `[linear, linear] -> int` | not used by the frontend |
| `FindFirst` | `[linear, linear, int, int] -> int` | the map, campaign and unit lists |
| `FindNext` | `[int, linear] -> int` | the map, campaign and unit lists |
| `FindClose` | `[int] -> int` | the map, campaign and unit lists |
| `CountDirectoryEntries` | `[linear, int] -> int` | the number of entries of a listing (4.G) |

### What the frontend reads

- **The load record** (`PresentationLoad`, given once to `Load`; the last three fields are `difficulty`, `side` and `debugKeys`):

  | Field | What this part does with it |
  | --- | --- |
  | `viewSeed` | seeds the view stream (section 3, A; 4.A.4) |
  | `width`, `height` | the display's size, 640 by 480 (4.D.5) |
  | `crtSeed`, `fromSave`, `cameraX`, `cameraZ`, `pageBitCount`, `pageBits` | not read: they belong to the battle and the in-game interface parts (a saved game's camera and build menu pages) |
  | `map` | empty for a session that starts at the menus (`frontend-skirmish`, `frontend-endgame`, `frontend-still-mouse`), otherwise the match's map, as the scenario's `map` key spells it, or the map the saved game names; it is the module's one test of which kind of session it is in (below) |
  | `interfaceType` | the interface type option's first value (4.D.2) |
  | `difficulty` | 0, 1 or 2 for a session that starts in a match, the setting of the scenario's setup or of the saved game; 0 for a session that starts at the menus, where the module knows the difficulty from its own `StartMatch` record |
  | `side` | 0 to 4, the viewer's side as its position in the game's side data (the order that `PresentationPlayer.side` names are looked up in), for a session that starts in a match; 0 for a session that starts at the menus, where the module takes the side from its own `StartMatch` record. It decides the side of the load's frames (4.A.6.2) |
  | `debugKeys` | not read: it is the in-game interface's (bit 0x2 of `uiOptionFlags`, which allows the debug keys) |

- **The frame input**: `frame`, `tick`, `steps`, the input events (`kit:docs/ui-log.md`, "Scripted input"), `matchEvent` and `view`
  (null in every frontend frame), and, in the load's frame and in the frame after the end of a match only, `events` with `eventCount` and `radar` with `radarCount`.
- **The two kinds of session.** In both, frames 1 to 3 have no view, input, steps or match event, and `Frame` of frame 1 is the first call
  after `Load`. A session that starts at the menus (`PresentationLoad.map` empty) has no event in frames 1 to 3: its frame 2 carries no load
  events, and the one stop of all sounds that its recording holds is the match load's (in the stored `frontend-skirmish` it comes after the menus' sounds, 4.A.6.2), not a stop at frame 2. In a recording that starts in a match, the `stop_all` at tick 0 in frame 2 is the harness's scenario start
  (`kit:docs/presentation-gate.md`, "Known gaps of the recording", "The harness's StopAll"; the sound spec, 4.8): the `sound` scope leaves out the `stop_all` of tick 0 in frame 2 of a session that starts at the menus
  and compares it in every other, which the module tells apart by `PresentationLoad.map` (the 149 other stored recordings hold the map their match loads). A session that starts in a match (`map` set) has the load's events in frame 2 (below), and its
  frames 1 to 3 are that match's loading screens (4.A.6).
- **The load's frame** is the first `Frame` call after a match has loaded and before its first frame with a view: its
  `events` hold the load's events, with tick 0. In `frontend-skirmish`, in `frontend-endgame` and in `frontend-still-mouse` it is frame 274, and in `frontend-menu-settings` frame 832, with the same 6 events: one
  `SIM_EVENT_UNIT_SPEECH`, two `SIM_EVENT_SELECTION_ORDERS_DIRTY`, one `SIM_EVENT_RADAR_MAPPED` and two
  `SIM_EVENT_RADAR_UNITS`, with 3 radar snapshots (the mapped one of 6627 bytes, the two units ones of 56 bytes each);
  frames 1 to 3 and 270 to 273 carry none. In `frontend-endmission` it is frame 161 (a campaign mission, 4.A.6.2): its four events are radar events (`SIM_EVENT_RADAR_MAPPED`, `SIM_EVENT_RADAR_UNITS` twice, `SIM_EVENT_RADAR_MAPPED`) with their four snapshots (6312, 8, 728 and 6312 bytes). In a session that starts in a match it is frame 2. In a session that starts in a saved game
  (`load-midgame`, `load-targets`, `load-camera`, `load-input`) the snapshots are taken before the saved units exist, so the first `SIM_EVENT_RADAR_UNITS` snapshot holds no unit (8 bytes in `load-midgame`, `load-camera` and `load-input`), and the frame ends with one more
  `SIM_EVENT_RADAR_UNITS` snapshot (tick 0) taken after the saved game is loaded, which holds the restored units (152 bytes in `load-midgame`, 56 in `load-camera` and `load-input`): drawing each snapshot of the frame in order gives the minimap the
  saved game shows (`kit:docs/presentation-interface.md`, section 2, "The load's frame"). That last snapshot is what the stored `RADAR FINAL` item of frame 2 of those four is made of (4.A.6.2). `load-input` has the three events and the three snapshots of `load-camera`
  (it loads the game that `save-camera` saved), and the frames after its frame 3 have a view: its input is the in-game interface's (the key `F2` comes in frame 4, the first frame with a view, and the options menu is drawn from frame 5), and this spec has no frame of it after frame 3.
- **Of `events`**, this part reads the `SIM_EVENT_RADAR_MAPPED` and `SIM_EVENT_RADAR_UNITS` events of the load's frame, each
  of whose first argument is the index of its snapshot in `radar`: the loading screen's minimap items are made from them
  (4.A.6.2). The other kinds of that frame, and the events of every other frame, are other parts'. An event's `tick` is the tick counter when it was raised
  (for an event raised between two frames, `tick - steps`, which the in-game interface needs); this part reads no event's tick.
- **The input events**: the kinds 1 to 8 are raw input (`kit:docs/ui-log.md`, "Scripted input"; the frames with no view of the stored scenarios carry kinds 4, 5 and 6 only). Kinds 9
  (`PRESENTATION_INPUT_INTERFACE_TYPE`, which sets the interface type option, 4.D.2) and 10 (`PRESENTATION_INPUT_DEBUG_KEYS`, which sets or clears the state that
  allows the debug keys) are host events that a scenario's console line raises: no stored frame with no view carries one, and no screen of this part reads kind 10. Kind 11 (`PRESENTATION_INPUT_CLOSE`, the window's close request) comes only while a battle is on; a frame with no view never carries one, since at any other time the host ends the session itself. The frames of a leave carry the view the match left (held, `mode` 3), so whether the host still delivers kind 11 in them is the core's choice (engine spec, 4.11), Unrecorded.
- **`poses`** and `poseCount` are not read.
- **The files** (4.A.5, and each chapter's list). Nothing is read of the view in the menus; the match setup is the module's own. A search path of `FindFirst` or
  `CountDirectoryEntries` is at most 255 bytes, a sound's name at most 255 bytes of 0x20 to 0x7e, and the host refuses a call that breaks either
  (`kit:docs/presentation-gate.md`, "Running a module").
- **After a match**, in a run that goes on after the end (`after_end`, `kit:docs/scenario-format.md`, section 2): the frame with `matchEvent`
  `PRESENTATION_MATCH_ENDED` is the last frame of the match, with its view; the frames after it have a null `view`, `steps` 0 and the tick that ended the match
  (30 in `frontend-endgame`, whose frames 306 to 431 follow its ENDED frame, 305). The module copies what the end-of-game screens read from the ENDED frame's
  view, which is the last view it is given (4.F.1, 4.F.2). The first frame after the ENDED frame holds the events of the removal of the match, all with the tick that ended the match (30 in each stored recording) and with no radar snapshot: 3 events in frame 306 of `frontend-endgame` and in frame 34 of `view-victory` and of `view-defeat`, 87 in frame 34 of `endgame-army`. This part reads none of them and draws no item for them (those frames hold no item). A run without `after_end` ends at the tick that ends the match and draws no frame after it, so
  none of this reaches the module.

### What `StartMatch` answers

The module calls `StartMatch` with a `PresentationMatch` (4.C.7, 4.B.9). It returns 0 when the host accepts the match and 1 when it refuses it and changes nothing: a call while a
match is loaded, a map or side the host has no data for, or fewer start positions than slots. In the stored recordings of a session that starts at the menus the host
answers 0 to the one call whose setup, written as the setup log of `kit:docs/scenario-format.md`, section 3.6, equals the scenario's stored one, and 1 to every other call
(the call of a campaign mission, game type 1, must carry the settings' map name and no player: 4.B.9, `frontend-endmission`) (`kit:docs/presentation-gate.md`, "Running a module"), and the gate compares that setup line by line in the
`frontend` scope. The match loads before a later frame, whose `matchEvent` is `PRESENTATION_MATCH_LOADED`; the module does not examine the result (4.A.6.1).

### Fuel

Fuel is counted by the rule of the manifest's `fuel.version` 1 (`kit:docs/module-abi.md`, section 11). The entry has no fuel budget and no size budget; the fuel counter is set before each `Frame` to 2147483647 (`kit:docs/presentation-gate.md`, "Running a module": the row's `fuel_budget`, or 2147483647 when the row has none, and this row has none; `kit:docs/module-abi.md`, section 17 and section 11, "a budget for a frame", set when a gate records what a frame burns). A frame is not bounded by a smaller number.

**NaNs.** The presentation module keeps the canonical-NaN rule, version 1 (`kit:docs/module-abi.md`, section 3.3, in
the kit from `interfaces-v237`). Its build runs the kit's canonical-NaN pass, or one written from the rule, on the
linked module, before or after the fuel pass, and last the kit pass's `--check` on the module as it ships, which must
exit 0 (`specs/TEMPLATE.md`, section 2, "NaNs", gives the tool, its exit status and why the order does not matter).
The engine's loader refuses a module that breaks the rule, and the module cannot count on the engine to rewrite it at
load (`specs/engine-core.md`, section 4.9).

### Events

None. The frontend records no sim event.

### Kit gaps

The frontend needs facts that the kit does not give a module. Each rule that needs one says what the module does meanwhile; the
chapters list them in full (4.A.6.2, 4.B Unrecorded, 4.D.2, 4.E Unrecorded "E-G1 to E-G9", 4.F.2 and 4.G "G-Gaps").

| What | Where it matters |
| --- | --- |
| a call that starts a music or narration stream (since interface 1.18 the `music` group, `specs/presentation-music.md`), a call that plays video, and a call that loads a saved game from the menus (`kit:docs/presentation-interface.md`, section 5, says music and loading a saved game from the menus are not calls, and that a minor version adds each; video it leaves out; leaving a match early is the call `LeaveMatch` since interface 1.16), and a call that saves a game (the kit does not name it) | the briefing's narration, the intro and credits, the in-game exit to the menus, the saved-game screens (4.B, 4.A.3, 4.G.8) |
| the files service has read calls only; no settings read or write, no write of a restriction list or a saved game, and no byte layout of a saved game (`kit:docs/scenario-format.md`, section 5: "the format of the file is not specified by the kit") | the options screens' persistence (4.D.2), the unit restriction lists and the saved-game screens (4.G.7, 4.G.8) |
| connection providers, the list of games and its refresh, the modem names, the lobby's slots, chat, pings and network events, and the join attempt | the multiplayer screens (4.E, 4.G): none can run in a module (the kit's runs start with no saved settings and do not cover the lobby, `kit:docs/scenario-format.md`, section 3.5) |
| fields of `PresentationMatch`: `maxUnits`, cheat codes, watchers, game closed, unit limits and the allowed unit set, and which slot is remote | the battle room and the restrictions screen (4.G) |
| `ViewPlayer`: the team, `alliedBy` (the kit's `allied` is 1 for a player allied to the viewer, and `controllerAllied` for one allied to the controller: of the two, only the allies dialog opened over a battle reads `allied`, for the `allied[i]` half of its stages, 4.G.5.3), whether a player of another machine (`type` 3) is human or computer, the game index; the end-of-game result byte; the reject reason; the slot's own index field | the allies and control dialogs, the end-of-game screens (4.F.2, 4.G) |
| the display modes the host offers and a call that changes the display size | the visual options page (4.D.5) |
| the music player's facts (since interface 1.18 the music part's, `specs/presentation-music.md`, sections 3 and 4.2, which replaces this row's numbers where they differ): its number of tracks, its current track and the category of each track. At 1.17 the module had no music call and no input that told it, so the row was a gap. Since 1.18 the module keeps the player itself (`specs/presentation-music.md`, sections 3 and 4.7), and the kit gives the facts, so the row is no longer a gap: the number of tracks is the host's `TrackCount` answer, 16 in a run that starts in the menus and 0 in a run that starts in a match with the gate's host, all the run through (`kit:interfaces/presentation.h`, `MusicCalls`; 4.D.2); the current track is 1 in the former and 0 in the latter; every run starts the table of track categories with track 0 at Battle and every other track at Building (`kit:docs/scenario-format.md`, section 3.5; the stored frames show tracks 0 and 1, `Battle` and `Building`) | the music page of the options panel (4.D.2, "The music player's tracks", 4.D.5) |
| the order in which the load's frame lists its two minimap pictures `RADAR PICTURE` and `RADAR FINAL` (no input of the module shows it): the stored sessions give both orders, and the module's rule is a fit to them | the load's frame of a session that starts at the menus (4.A.6.2, "The order of items 3 and 4") |
| the map header checksum, and `fbiChecksum` with its override | the lobby (4.G) |
| the frame offset at which the multiplayer room's and the unit restrictions' clocks read the menu clock: the kit states the clock (33 milliseconds for each frame drawn) and the reading of its three timers (`kit:docs/display-log.md`, "Three timers of the interface") only; the module reads these clocks as the menu tick of 4.B.1, the end screens' clock, and G-Gap 8 says so | the room's start and portrait clocks, the heartbeat (4.G.2.5, 4.G.6.5) |

**What the kit gives** (the chapters state the rule that follows from each):

- **The viewer's side, in a session that starts in a match**: `PresentationLoad.side` (0 to 4), and `PresentationLoad.difficulty` (0 to 2), which carry the side of the
  load's frames 2 and 3 (4.A.6.2) and the match's difficulty (4.D.9, 4.D.10). In a session that starts at the menus both are 0 and the module takes them from its own
  `StartMatch` record.
- **The radar snapshot of the restored units, in a session that starts in a saved game**: the load's frame ends with one more `SIM_EVENT_RADAR_UNITS` snapshot that holds them
  (`kit:docs/presentation-interface.md`, section 2, "The load's frame"; "What the frontend reads" above).
- **A run that goes on after `PRESENTATION_MATCH_ENDED`**: the scenarios with `after_end` (`frontend-endgame`, `endgame-army`, `view-victory`, `view-defeat`), whose frames after the end are the end-of-game
  screens (4.F.1, 4.F.2) or, with no screen, frames that hold only the removal's events.
- **The record that `FindFirst` and `FindNext` fill**: 280 bytes, with the attributes at 0, the last write time at 12, the size at 16 and the name at 20
  (`kit:docs/module-abi.md`, section 17, "The find record", with "What a search reads" for `state` and `recursive`; the layout is in 4.G, Words, "Reading files").
  The write time of a disk entry is in seconds since 1970-01-01 UTC and is 0 for an entry of an archive.
- **The numbering of `ViewPlayer.type`**: 1 a human on this machine, 2 a computer player, 3 any player of another machine (`kit:interfaces/view.h`), which is the lobby's numbering (4.G).
- **`ViewPlayer.watching`** is the player's lobby watch setting, which a match load does not read to make the player only watch (`kit:interfaces/view.h`).

### What the frontend scope needs

The gate's `frontend` scope judges the items of every frame with no view: with the frontend's own, the loading frames of every
recording (152 stored recordings, 3 frames each), whose items are the interface spec's minimap pictures and light bars (4.A.6 names them); the 275
frames before the match of each of `frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse` (their loading frames included); and the frames after the end of a match, 126 in `frontend-endgame`, 3 in `endgame-army` and 11 in each of
`view-victory` and `view-defeat` (`kit:docs/presentation-gate.md`, "Which scenarios exercise each scope"). The layer of an item in the
digests (`kit:docs/display-log.md`, "Which orders count") is 0 when it depends on no item before it in the frame, and otherwise one more
than the highest layer of the earlier items it depends on (two items depend on each other when they are on the same target and their
areas overlap, or when one reads a whole target, as a `blit`, a `copy` or a `target:` picture does, and the other draws on that target). So a module is `equal` in `frontend` only when every frame holds the items
this spec states, with their areas, in the order it states, items that depend on nothing included: the scope compares the `ordered`
digest as well as the layered one.

## 3. State

The module keeps its state in its own memory (`kit:docs/presentation-interface.md`, section 1); nothing of it is in the state block, and
no trace row hashes it. At `Load` it is given the load record (section 2, "What the frontend reads"): the seed of the view stream, the display size, the
map (empty for a session that starts at the menus), the interface type and, for a session that starts in a match, the difficulty and the viewer's side. At
the end of a match it is given the last view (the frame with `PRESENTATION_MATCH_ENDED`) and nothing more: the module copies what the end-of-game
screens read from it, and the frames after it have no view (section 2, "After a match"). What each chapter keeps between frames:

### A The frame, the main menu and the loading screen

The module's own memory for this chapter:

| Item | Meaning | Created, stepped, reset |
| --- | --- | --- |
| session mode | menus (map empty) or match | set at `Load`; the match mode is left on `PRESENTATION_MATCH_ENDED` |
| which frame of 4.A.1.3 and 4.A.6 comes next | the frame's own number, and, in the loading, which of its three frames | the frame number comes in with each frame; the loading's count starts at the Start frame |
| the main menu layer's pixels | the backdrop B and the layer's target D, 640 by 480 indices (4.A.2.3) | D all 0 at each opening and set to B by the first redraw; written by the redraw's backdrop blit and by the sparks; dropped at the layer's close |
| the cursor's picture of the previous frame | normal or hourglass | the picture of each menus frame's cursor line, given by the rule of 4.A.2.1 (clause 5 repeats it for a frame that no other clause decides); the pointer's position is the host's |
| a screen has finished opening since the last release | yes or no | yes at the start of a session; set to no at each release of 4.A.2.1's table, after that release's own test of the exception, and (Unrecorded) when the main menu is opened again after a return to it; set to yes in the frame in which a screen of 4.A.2.1's list finishes opening (so, in the frame of a `SelectMap` release, after the release's own test) |
| the palette and the colour table C | 256 entries and the 256 indices | the palette is set at a palette set, C is made at the points of 4.A.1.5 |
| the pictures decoded | name, picture target, palette | requests of 4.A.5.1; all freed in the third loading frame |
| the main menu layer | open flag, current gadget, the label's x and text, the pressed gadget | opened and closed by the screens |
| the sparks | 100 records of 4.A.4.1 | all 0 at each opening of the main menu; stepped once per update with the main menu on top; dropped at its close |
| the view stream | the 32-bit state and the count of draws | seeded at `Load` with `viewSeed`; every draw counts |
| the kit's changed flag and key commands | interface spec 4.3 | the main menu's redraw sets the flag; the loading's second frame consumes it |

The module's memory is the `presentation_memory` region of the manifest (section 2).

### B The single player menu, the campaign screens and the mission briefing

The module state of this chapter, created at `Load` unless said:

- the **session values** of 4.B.3 (side, difficulty, any-mission flag, saved side, saved difficulty, campaign mission status);
- the **single player menu's key record** (it is the layer's: 15 characters, reset when the layer is opened);
- the **new game screen's two lists** (campaign names and mission names): made at its opening and at each refill, dropped when its layer closes;
- the **loaded campaign** and **loaded mission** (the campaign name, the mission index, the mission's file name without its extension, the key `missionfile` of its section in the campaign file, 4.B.4.2 (`AC01` for mission 0 of `Arm Campaign`), the mission's briefing text, narration name, glamour sound name, planet, wind range and gravity): made when a campaign or a mission is loaded (4.B.4), replaced by the next load; the start branch (4.B.5.8) loads the chosen mission, so the match that the briefing's `Start` starts is the loaded mission, whose index and file name the module still holds in frame 160 (4.B.9; the battle spec's 4.B.2 reads the file for the match's cells, features and start position);
- the **briefing's state**, made at its opening and dropped at its close: the wrapped and marked text, the page number (-1 at the start), the page's added gadgets, the 15 blink words, the wind and its countdown (both drawn again at each opening, 4.B.6.2), the planet's sequence (it starts again at its first frame at each opening: frame 326 of `frontend-endmission` draws `GreenRotate:0` as frame 98 does), and the `SHUTUP` stage;
- the **panorama's scroll and next tick**, which are not the briefing's but the session's: 0 and 0 when the session starts, kept when the briefing closes and by the next briefing's opening (4.B.8.1, B-Q16: frame 326 of `frontend-endmission` starts from the scroll 20 that frame 158 left).

Nothing else in this chapter persists: the layers' own state is the kit's (4.3.13).

### C The skirmish screen, the map selector and the match setup

The module keeps, for this area:

- **The stored settings** (4.C.4): created in the module's `Load` slot with the defaults; written by the successful `Start` and by the cheat; read when the screen is entered and by the cheat; never reset (it outlives a match).
- **The options** (the screen's working copy, 4.C.1): N, the slots, `commanderDeath`, `mapping`, `lineOfSight`, `losType`, `fixed start locations`, `difficulty`, the map name, the clicked slot; filled from the stored settings at the entry;
  edited by the controls; read by `Start`.
- **The map list** (unsorted names, sorted names, the schemas' start positions are read on demand): made at the first need, kept.
- **The selector's state**: the list's first row, selection and the slider's knob; the picture targets `TEMP RADAR PIC` (made and freed in the picture's making) and `RADARPIC` (made when the first information is shown, freed before each new one and when the selector
  closes); the mission data of the last browsed row stays loaded (the `Start` loads the options' map again); closing the selector frees only the list's data and the `RADARPIC` target.
- **The screen's layer and the selector's layer**: the kit's (4.3.13's layer stack); created at 4.C.1's opening and 4.C.5's opening; closed by the controls above.
- **The two backing-picture targets** (`bitmaps\Skirmsetup4x.PCX`, `bitmaps\DSELECTMAP2.PCX`, 640 by 480): made when the layers open, decoded without the picture cache (4.A.5.1) and freed with the layer.

### D The options screens, the settings and the help, briefing and game settings dialogs

The module's state of this area, with its owner for sharing:

- **The option values** of 4.D.2: created at `Load` with their first values, changed by the screens and (interface type) by the host event; kept for the session.
- **The backup**: created when the options panel opens (empty before the first opening); read by Cancel and the pages' Undo; replaced at the next opening; kept after the panel closes (no reading outside the panel).
- **The panel's stack state**: whether the panel is open, which page is open (none, speed, sound, music, visual), the targets `FLIPSURFACE` and `BKUPSURFACE` (made at the panel's opening, freed at the first page's opening or at the panel's close).
- **The match record** of the last `StartMatch` (difficulty, start positions, the local slot's starting metal and energy, the map and the campaign), for the settings dialog and the restart dialog: written when the module calls `StartMatch`, read until the next call. Its `map` is always the settings' map name (4.B.9 for game type 1), so it is **not** the mission's name that the settings dialog and the restart dialog show: in a campaign match the module started (`gameType` 1) the restart dialog shows the loaded mission's `missionname`, as the campaign file spells it with its number (4.B.4.2: `1: A Hero Returns` for the first mission of `frontend-endmission`); in a match the module did not start (`PresentationLoad`, as in `ui-restart-dialog`: `Com Pattern Five`, the scenario's map name in the campaign `Battle Tactics - Arm Long`) and in a skirmish or multiplayer match it shows the match's map name (`PresentationLoad.map`, or the record's `map`); the settings dialog opens only in `gameType` 2 and 3; for a campaign match the module also keeps the loaded mission's index and file name (section 3 B, 4.B.9) for the length of the match. For a match the module did not start, its difficulty is `PresentationLoad.difficulty` (4.D.8, 4.D.9).
- **The music state** (4.D.2, 4.D.5; since interface 1.18 the number of tracks, the current track, the locked track and the categories are the music part's player, `specs/presentation-music.md`, section 3, whose picks and stops move the current track): the selected track (0 at the start of the run), the locked track (1 at the start of the run), the music player's number of tracks and its current track (16 and 1 in a run that starts in the menus, 0 and 0 in a run that starts in a match, the whole run through: facts of the host's player, which the module does not choose and is told in 4.D.2; since 1.18 the number of tracks is the host's `TrackCount` answer, `kit:interfaces/presentation.h`, where at 1.17 it was a kit gap, section 2); the first two are kept for the session; all four are read by the music page.
- **The watch flag** (0 or 1): whether the controller is in watch mode, which no field of the view holds (4.D.4, "Watch mode on the speed page"); 0 at `Load`, set to 0 at each match load, set to 1 by a watch event of the controller; read by the speed page.
- **The help page** (0 to 2, the `Page` button's stage) and **the briefing page** (the text rules'), per dialog opening.
- Reset at the end of a match: nothing here (options, backup and the match record outlive it).

### E The multiplayer menus: connecting, choosing and creating a game

All of it is the module's own, created at `Load` and kept for the session; no recording shows it.

| State | Created | Stepped | Reset |
| --- | --- | --- | --- |
| the stage and the host and done flags | `Load`: the main menu | each handler above | the flags: at the provider stage's start; cleared on a failed connection |
| the provider list (up to 10 names and kinds), the chosen provider | the provider screen's opening | a selection | at the provider screen's opening |
| the game list (up to 20 entries), its ten text columns, the join record | the refresh | each refresh; the selection rule | at the game list screen's opening |
| the stored nickname (16), game name (16), password (10) and the local player's password (10) | `Load`: empty (the settings are not available: E-G3) | the screens' handlers (above) | never |
| the address text of the TCP/IP screen | its opening | its connect | never |
| the serial port number and speed | the serial screen's opening | the lists' change rules | never |
| the modem names buffer and count, the 20 account records | the modem screen's opening | commits and saves | discarded when the screen closes |
| the error line (up to 249 characters) | `Load`: empty | set by failures; emptied by the game list stage | when shown |
| the busy or normal cursor picture | shared | 4.E.3, 4.E.9 | shared |
| the command line's provider and direct address (E-G1) | `Load` | the provider stage's start | the provider is forgotten once looked for |

### F The end of a game, and the generic dialogs of the frontend

The module's state of this chapter, kept in its own memory; **created** at `Load` (all zero except where said), **set** by the ENDED
frame (the copy), **stepped** by the frames of the end screens, **reset** by the next ENDED frame:

| State | Created / set / reset |
| --- | --- |
| the end state (none, 0 to 8) | none at `Load`; 0 at the ENDED frame; steps as 4.F.4; none once the end mission screen has closed |
| the statistics copy: ten rows (name 30 bytes, seven 32-bit numbers), the seven totals, the result ("won", 4.F.3), the mission index (the loaded mission's, 4.B.4; taken only when the game type is 1, and read only by the end mission screen's `next` test and list, 4.F.7, 4.F.13), the controller's `watching`, the tick | the ENDED frame; kept until the next ENDED frame (the end mission screen's "back" reopens from it); nothing that `Start`, `MainMenu` or the briefing's PREVIOUS does writes it (4.F.7, "What is written where") |
| the end values: the game type (0 none, 1 campaign, 2 skirmish, 3 multiplayer), the result byte (1 won, 0 not) and the "match over" flag (the view's `endFlags` mask 0x4) | the ENDED frame: the view's game type, the result (mask 0x20, 4.F.3) and the flag set; the end mission screen's `Start` with a mission that loads: 1, 0 and clear; its `MainMenu`: 0, 0 and clear (the frontend's return to the main menu; both `frontend-endgame` and `frontend-endmission` click `Main Menu`, but no frame after it shows these values, so the effect is unobservable: the module may keep or drop them); nothing else writes them while the end screens or the briefing show. Every test of 4.F that names the game type reads this item, every one that names the result ("won") or the mission index reads the statistics copy; no rule of this spec reads the result byte or the flag after the ENDED frame |
| the fade: steps left, next fade time, done | end state 2 (steps 10) |
| the glamour: the goal palette, the current palette, the amounts, the deadline, "sound started" | end state 5 branch B, end state 6 |
| the column of bars that starts next (0 upward) and the tick below which the next start must wait | 0 and 0 at the layer's open; stepped by each start of 4.F.7 |
| each bar gadget's `value`, next time, active | the layer's own gadgets: created by the fill, per layer |
| the campaign mission status, 26 bytes | `Load`: 25 `U` and a 0; reset by chapter 4.B's new campaign and the saved-game load; set by the copy |
| the difficulty (0 to 2) | the frontend's option; changed by `Difficulty` |
| the pictures `Outcome0`, `Outcome1` (read by the request of end state 5) and `outcome0`, `outcome1` (the screen's), each a cache entry of its own (4.A.5.1) | made by the requests of 4.F.6 and 4.F.7; kept as 4.A.5.1 says |

### G The multiplayer battle room, its dialogs, the unit restrictions and the saved-game screens

Created when the screen opens, kept while its layer lives, freed by its cleanup: the lobby model (4.G.2.1; it outlives
the room: the network side keeps it), the room's slot-built state, the start animation's clock, the `battlestart` index; the map selector's old map name and map list; the restrictions'
rows, portrait counter and clock, picture rows, limit table; the save and load dialogs' file lists and descriptions;
the allies and control dialogs' rejected slot and flags. Stepped each frame by 4.G.2.5 (room) and 4.G.6.5
(restrictions). Reset to the defaults when the room opens (slot-built 0, dirty 1).

## 4. Behaviour

Within one `Frame` call, only the order of the calls is observable. Chapters A to G follow the screens: A is the frame, the main menu and the loading; B, C the single player, campaign and skirmish screens; D the options screens and dialogs; E, G the multiplayer screens and the saved-game screens; F the end of a game and the generic dialogs. The widget kit, the view stream and the sound frames are cited from the other specs of the module.

### 4.A The frame, the main menu and the loading screen


Words used in this chapter, besides those of `kit:docs/display-log.md`, `kit:docs/presentation-interface.md` and the interface spec
(section 4.3, "the widget kit"):

- **A menus session** is a session whose `PresentationLoad.map` is empty; the map is empty exactly for a session that
  starts at the menus (`kit:docs/presentation-interface.md`, section 2). This is the module's one test of which of the two
  kinds of session it is in: in neither kind do frames 1 to 3 have a view, input, steps or a match event, and only a session
  that starts in a match has the load's events, in frame 2. A menus session's first `Frame` call is
  frame 1 of the frontend. A session with a map starts in a match (frames 1 to 3 are that match's loading, 4.A.6, with the cursor line
  `anims/cursors.gaf:cursorhourglass 320 240`, interface spec 4.1) and has no frontend frame until a match ends (4.A.7).
- **A frontend frame** is a frame whose `view` is null.
- **The pointer** and **a button event** are those of interface spec 4.1 (the pointer starts at 320 240).
- **HB** is the hash of `kit:docs/trace-format.md`, section 3, applied once to a run of bytes: for a picture, to its pixels, row by row, one byte each, written as 16 lowercase hexadecimal digits.
  Every `HB` value this chapter gives is the one the display list shows.
- **The name of a picture the module made.** The module gives `Picture` a string and gives the call that draws the picture the same string, byte for byte; the display log's name of the picture
  (`kit:docs/display-log.md`, "Names") depends on which call draws it:
  - **`Pixels`** (every decode and every layer picture of this spec: `bitmaps\<name>.PCX`, `<prefix>MAIN2.GUI`): the list names the picture of a `pixels` item itself, as `@<target>:<w>x<h>:<HB>`, from the log's name of the
    surface the item draws on (`<target>`, with its `#<n>` suffix if it has one), the picture's size and its pixels, whatever string the module gave. The module gives `Picture` and `Pixels` the **plain name of the target** it draws on
    (`bitmaps\FrontendX.PCX`, `bitmaps\singlebg.PCX`, `<prefix>MAIN2.GUI`, spelled as the log spells a name: a space as `%20`), as the battle part does for its radar pictures. The `picture` line that comes before the item has that same `@` name.
  - **Every other item call that takes a picture** (`Sprite`, `Quad`, the sprite kinds, `Lens`; here the map pictures of 4.C.5, two names and three pictures): the string is the **`@` form** `@<name>:<w>x<h>:<hash field>`, and the list shows the picture as
    `@<name>:<w>x<h>:<HB>`. `<name>` is what the list shows after the `@`, as the log spells it (`RADARPIC`, `TEMP%20RADAR%20PIC`); the host takes it from the part of the string before its last two colons, and takes the size and the
    hash from the picture itself. The module writes the picture's size and the HB of its pixels in the two fields, which is what the list shows; the host reads neither, so each is any text with no colon in it.
    A string that does not start with `@` is listed as `?<w>x<h>:<HB>` and is not the name of any stored picture.
- **The backdrop** is the picture a layer is given as its backing picture (4.A.5.2).

Every frame of the menus session of `frontend-skirmish` is a frame of this chapter up to its frame 275; frame 276 is the first
frame of the match (`matchEvent` `PRESENTATION_MATCH_LOADED`, the battle spec's and the interface spec's).

**The three menu scenarios.** `frontend-skirmish` is the one this chapter and the chapters after it state their numbers from. `frontend-endgame` plays the same menus to frame 275 with its own seed (`viewSeed` 3498, 4.A.4.1) and
is the one that goes on after its match (4.F). `frontend-still-mouse` (`kit:reference/scenarios/frontend-still-mouse.txt`, `frontend 1`, `ticks` 30, `debug_keys` 1) plays the same menus with the same input lines
(the same mouse positions and frames of every click as `frontend-skirmish`: moves, presses and releases at 188 402, 506 187, 322 388, 190 167, 485 346, 500 276 and 550 445 in frames 21 to 23, 71 to 73, 121 to 123, 171 to 173, 191 to 193, 221 to 223 and 271 to 273) and the same setup log, with the same `viewSeed` 3122.
So its frames 1 to 274 hold the same items, in the same order, with the same frame lines and cursor lines as `frontend-skirmish`'s (the stored `scopes.txt` lines of frames 1 to 274 of the two recordings are equal in every column: counts, digests and sounds), frame 273 is the Start frame and frames 274 and 275 are the second and third loading frames (4.A.6.2);
its `ui` log holds the same lines and one more (`0 input mouse move 385 155`, the move of frame 275) up to the match (`1 view 943` and `2 view 945`: the 942 draws of the 21 steps of 4.A.4.1, then the two of 4.A.6.4) and its sound log the same sounds up to the match
(`Loop BGM` in frame 3, then `BIGBUTTON`, `SKIRMISH`, `SKIRMISH`, `SMALLBUTTON`, `SKIRMISH`, `BIGBUTTON` and the `stop_all` of the match load, all stamped tick 0). It differs from `frontend-skirmish` in one frame with no view and in what follows them:
- **Frame 275** carries one input event more: a mouse move to 385 155 (the scenario's `input 0.274`, queued at the end of frame 274 and handled in frame 275). The pointer moves at once (4.A.1.2): the cursor line of frame 275 is `anims/cursors.gaf:cursorhourglass 385 155`
  where `frontend-skirmish`'s is `cursorhourglass 550 445` (the hourglass stays: the top layer is `ARMMAIN2.GUI`, 128 by 352 at 0 128, and 385 155 is outside it, 4.A.2.1). The frame's items are the same four (`fc` 4: the `clear` and the three light bars), and its two digests (the frame line and the cursor line are in them) are `7add1c7a00928cf4` (`fo`) and `1423c48ad4c49169` (`fs`)
  where `frontend-skirmish`'s are `f9e2afa3838e67da` and `ea841d6151dfeafb`.
- **The load record** has `debugKeys` 1 (the scenario's `debug_keys 1`), which this part does not read (section 2); the others are `frontend-skirmish`'s (`difficulty` 0, `side` 0, `interfaceType` 0, empty `map`).
- **Frame 276 and after** are a battle of 30 ticks (the battle and interface specs'): frame 276 is still the hourglass, at 385 155, and from frame 277 the cursor line is `cursorselect 385 155`, since the pointer stays where the last move left it.
  Its sound log ends with one more line, `12 play MessageArrived -585 - - -`, and its commands log has `12 UNITS_FORGET_ATTACKER unit 1`: they belong to the battle, not to this part, but the second rests on what this part hands over: the **pointer** of the match's first frames. The mouse input of the menus is the same input the battle reads, so the battle spec's current mouse event (its 4.E.6, "The mouse events" and "A run that started in the menus") is the last move the menus took, here the move to 385 155 of frame 275, and it is not set again by the match load. The debug key `]` of the scenario (`input 10 char ]`, a frame with no mouse input) therefore finds the pointer at 385 155 on the battle view, where the commander is, makes it the hover unit, and sends the command (the interface spec's 4.7, "The debug keys"; stamped 12, as the key at tick 10). In `frontend-skirmish` and `frontend-endgame` the last move is the one to 550 445 (frame 271), the pointer of the match's first frames.
Every rule and every example of this spec that is stated for frames 1 to 274 of `frontend-skirmish` holds for those of `frontend-still-mouse` in the same words; its frame 275 is stated above.

**Vector: the pointer of the first frames, and a key code made in a frame** (the one rule of the paragraph above, as the stored lists of `frontend-still-mouse` and `ui-debug-keys` show it; a frame's tick is 275 less than its number in `frontend-still-mouse`, and 3 less in `ui-debug-keys`). The pointer is not a mouse event of the battle part's own frames: they take it as the position of their current mouse event, which the move of frame 275 left at 385 155; a run with no menus has no such move, and the current mouse event stays as the battle spec's "at the run's start" gives it. The frames of the vector:

| frame (tick) | what the stored lists hold |
| --- | --- |
| 275 | the move to 385 155 is taken by the menus; the cursor line is `cursorhourglass 385 155` |
| 276 (1) | the first frame with a view: the pass of its step 6 has no event, and it takes the pointer as (mx, my): the hover unit becomes the commander; the cursor line is still `cursorhourglass 385 155` (4.A.2.1, clause 5: the picture of frame 275) |
| 277 (2) to 287 (12) | the cursor line is `cursorselect 385 155`: each frame's pass finds the commander as hover unit (frame 288 and after: `cursornormal 385 155`) |
| 280 (5), 281 (6) | the keys of `5 key down f11` and `6 key up f11`: no command and no sound |
| 285 (10) | `input 10 char ]` is listed in this frame: its pass (step 6) makes the pending code 93 and sends nothing |
| 286 (11) | step 4 handles the code against the hover unit as the passes left it, the commander: `Send` `UNITS_FORGET_ATTACKER` (`unit 1`), stamped 12 (t + 1); the frame's sound column is empty |
| 287 (12) | the sound `12 play MessageArrived` is in this frame's sound column |

`ui-debug-keys` is the same rule with the pointer made by a move in the battle (the move to 294 290 at tick 50, frame 53; the key `]` at tick 51, frame 54, handled in step 4 of frame 55 (tick 52); the command `53 UNITS_FORGET_ATTACKER unit 252`; no sound line after `0 stop_all`). A module that handles the code in the frame that lists it, or that sends the command at a tick before 12 (before 53 in `ui-debug-keys`), is not this rule.


#### 4.A.1 The frontend's frame

##### 4.A.1.1 What a `Frame` call draws

Each `Frame` call of the menus is one frame of the display list. A frame holds the frame line (`FrameBegin`, `Palette`, 4.A.1.5), its items, and the cursor line
(`Cursor`, 4.A.2.1).

**Where a frame ends.** (Elsewhere "4.A.1.1, frame-end point N" cites the list below, and "4.A.1.1, the save-under names" the item **The names of the save-unders** of "The calls of a frame".) On every screen of this spec, a `Frame` call draws from where the previous one stopped up to the
first of these points that it reaches, and ends there:

1. a **blank**, `clear screen 0 0 640 480 0`, that a handler, an opening, a close or a picture load that asks for the screen
   to be blanked first (4.A.5.1) makes: it is the frame's last item (frames 1 and 2, before the main menu is up; frame 23,
   in the single player menu's opening; frame 73, the skirmish menu's opening; frames 273 and 274, in the loading; the main
   menu's EXIT, 4.A.3.4);
2. the **end of a running screen's frame**: after the screen's update and the rules that follow the update in that frame.
   The copy of the layers to `screen` (kit 4.3.5) is made at the start of the next frame;
3. in the loading, the end of each of its frames (4.A.6), the third after its last light bar;
4. after a match, the end of each step of the end states, and the further frames that 4.F gives inside a step;
5. in the options panel with no match loaded, the copy of the redrawn panel to `screen` that follows a selection on it,
   before the button's effect (4.D.3), and, in the frame that finishes such a selection, the end of the button's effect (its last draw, sound or call): the frame in which the opening of the
   panel, the opening of a page, the reopening of a page by its `UNDO` or `RESTORE`, or the close of the panel finishes holds no update after it, and the
   next frame begins with the copy of the layers (4.D.3 to 4.D.6; frames 56, 97, 199, 215 and 257 to 258 of `frontend-menu-settings`);
6. in the multiplayer screens, each of the two showings of the `Updating` or `Connecting` box of a refresh (4.E).

Opening or closing a layer or a message box ends no frame by itself. What a handler or an opening does after such a point
(its draws, sounds and other calls) belongs to the next `Frame` call, ahead of that call's copy of the layers and its update.
So an item is in the frame that is open when it is drawn, and the
items of one update can fall in two frames: the single player menu's opening is cut by its blank into frames 23 and 24, and
the skirmish menu's, whose first act is a blank, ends frame 73 with it and makes its full draw in frame 74. Those two frames go on with the new screen's own first update,
which the options panel's frames do not (frame-end point 5 above): the frame that resumes the options panel's opening (frame 56 of `frontend-menu-settings`, 167 items, 4.D.3) ends with the redraw that
copies the backing picture and holds no `blit screen` of a layer, and the frame after it (57) begins with the copy of the layers.

**The calls of a frame**, in order:

1. `FrameBegin(frame, tick, steps)` with the frame's input. The host makes `screen` the current target at `FrameBegin` (it makes the surface when it does not exist), so the items on `screen` at the start of a frame need no `Target` call (frame 1 is a `clear` on `screen`).
2. `Palette`, at any point between `FrameBegin` and `FrameEnd`: the host keeps the 1024 bytes last given and writes them in the frame line at `FrameEnd` (4.A.1.5).
3. The items, each on the current target. `Target(name)` is called before an item whose target is not the current one; it refuses a name no `TargetCreate` made and a name with a byte below 0x21 or above 0x7e, so a target's name is passed with the log's spelling of a space (`SAVE%20UNDER`). It sets the clip to the whole target. `TargetCreate` does not make its target current. No rule of this spec sets another clip: the module makes no `Clip` call in a frontend frame.
4. A layer, when it opens (frame 2: `MAINMENU.GUI`; frame 23: `SINGLE.GUI`; frame 123: `SELMAP.GUI`): `TargetCreate` of its target (its size), `Target` of it, the item `blit <layer> 0 0 w h screen -x -y`; then `TargetCreate` of the save-under, `Target` of it, the item `blit <save-under> 0 0 w h <layer> 0 0`, then `Target` of the layer for its draws (interface spec 4.3.5). When it closes (frame 23: the main menu; frame 193: `SELMAP.GUI`): the item `blit screen x y x+w y+h <save-under> x y` on `screen`, then `TargetFree` of the save-under and of the layer's target (interface spec 4.3.4).
5. **The names of the save-unders** (`kit:docs/presentation-gate.md`, "The names of surfaces"; `kit:docs/display-log.md`, "Names", the paragraph "A target"). The module passes `SAVE%20UNDER`
   in every call that names a save-under (`TargetCreate`, `Target`, `TargetFree`, the source of `Blit`, `Copy` and a `target:` picture) and never spells a `#` suffix in
   one: a call's name means the newest live surface of that name, so save-unders that nest are freed in the reverse of the order of their making. The names the **list** gives are
   the display log's (`kit:docs/display-log.md`, "A target"), formed from the module's plain names (the module never spells a suffix): a surface made while its name is taken is `SAVE%20UNDER#2`
   (the smallest `#n` from 2 whose name is not taken), and a name is taken while a live surface has it and also, until the end of the frame, when a
   surface of that name was freed earlier in the frame after an item of the frame drew on it or read it. The host gives each surface the log name by that whole rule: a module that frees the main menu's save-under (after the item that reads it) and then makes `SINGLE.GUI`'s, in frame 23, gets `SAVE%20UNDER#2` for the second in the list, as does one that makes it first, and no name stays taken into the next frame. The module does nothing more for the `#2`, and a name freed earlier in the frame that no live surface has means no surface (`Target` of it is refused). In `frontend-skirmish` (and `frontend-endgame` and `frontend-still-mouse`, whose frames 1 to 25 are the same):
   - frame 2: the main menu's save-under is `SAVE%20UNDER`; in frame 23 the close's `blit screen 0 0 640 480 SAVE%20UNDER 0 0` reads it and it is freed, so the save-under that `SINGLE.GUI` makes later in that
     frame is `SAVE%20UNDER#2` (`blit SAVE%20UNDER#2 0 0 640 480 SINGLE.GUI 0 0`), and the single player menu's close in frame 73 reads it by that name (`blit screen 0 0 640 480 SAVE%20UNDER#2 0 0`);
   - frame 74: `SKIRMISH.GUI`'s save-under is `SAVE%20UNDER` again (frame 73 has ended, and the name is free);
   - frame 123: `SELMAP.GUI`'s, made while the skirmish screen's is live, is `SAVE%20UNDER#2` until its close in frame 193 (`blit screen 84 12 578 432 SAVE%20UNDER#2 84 12`);
   - frame 273: the skirmish screen's close reads `SAVE%20UNDER`.
6. A picture the module makes (the decodes of 4.A.5.1, the map pictures of 4.C.5): `TargetCreate` of its target when it has one, `Picture` (`kit:interfaces/presentation.h`: the name, the width and height, the x and y offsets, the transparent index and the pixels row by row, one byte each; the module gives the size and the pixels; the name is as "The name of a picture the module made" of this chapter's words says: the plain name of the target for a picture that `Pixels` draws, the `@` form for a picture that `Sprite` or `Quad` draws; the two map pictures of 4.C.5 are two names, both in the `@` form), then, for a picture drawn by `Pixels`, `Target` of the target and `Pixels` (frame 3: `bitmaps\FrontendX.PCX`; frame 24: `bitmaps\singlebg.PCX`); the map pictures of frame 123 (4.C.5) are drawn by `Sprite` and `Quad` instead. `Picture` comes before the first item that names the picture and is made once for each picture (a repeated call for a name already given is Unrecorded). A decoded backdrop's target is made once for as long as the picture is kept (4.A.5.1).
7. `Cursor(...)`, then `FrameEnd`: a `Frame` call makes one `FrameBegin` and one `FrameEnd`.

**An idle main-menu frame** (frames 4 to 21 of `frontend-skirmish`; frames 22 and 23 begin with the same items) holds these items, in this order:

1. **the layers' copy to `screen`**: for each layer of the stack from the bottom, if it is dirty, `blit screen 0 0 w h <layer> x y` (interface spec 4.3.5, "Blitting the layers", the frontend rule: only a dirty layer; here
   `blit screen 0 0 640 480 MAINMENU.GUI 0 0`); the layer is clean afterwards. The main menu's layer is dirty at the start of every frame from frame 4 on (4.A.4), so this blit is in every such frame and shows the layer as the previous frame left it, sparks and a pressed button included;
2. **the update's items** (interface spec 4.3.13, steps 1 to 9), with the main menu's additions of 4.A.3.3 and 4.A.4: its redraw (4.A.3.2), the drawing of a button that the frame's event presses or releases, the sparks' step (it draws no item), the handler of a selected gadget.

##### 4.A.1.2 The input of a frame

The frame's `inputs` are those of the recording, in order. A mouse move changes the pointer at once (the cursor line of the same frame
shows it: frame 21 has the pointer at 188 402). A mouse button event waits in the queue of interface spec 4.3.13, step 2: **a frame shows the effect of at most one button event, taken by its first update**
(frames 22 and 23 of `frontend-skirmish` hold one press and one release; the end states' second update, 4.F.7 and 4.F.8, and a message
box's opening update, 4.F.9, can each take one more); the events after it wait for the next frames' updates.
**A button event a frame leaves behind (the second take).** After a frame's first update only, when the oldest button event still waiting is of the same kind (the same button; a press, a
release or a double click) as the oldest one at the start of the update, it is lost and no layer sees it: so an event that
the update left waiting (outside the top layer's rectangle with a button held, or with no layer to take it) is gone in that frame, and
so is the second of two like events in a row. The further updates a frame can hold (the end states' second update, 4.F.7 and 4.F.8, and a message box's opening update, 4.F.9) take their own button event and key code and lose nothing after them. (Unrecorded.) No stored frame holds an event before a layer is open (frames 1 and 2 have none). Key and character events become key codes (interface spec 4.7, "Key codes") and wait in the key queue.

**The file's quick keys.** In a menus session before its first match, a full draw of a layer ignores the file's `quickkey` of every
button: a button has a quick key only where the layout, or a later change of its text, chooses
one (4.3.11), or where a screen's chapter gives it one. Once a match has loaded in the session the file's `quickkey` is kept: until a
full draw lays a button out, it holds the key it already has (the file's `quickkey` when it has not been laid out before). At
the layout, a button with `attribs` bit 0x10000, a slider end button and a button with `gaffile` keep that key; any other stage
button ends with none; any other button with an empty text keeps it; every other button takes the key 4.3.11 chooses, or none when
no character of its text is free. (Unrecorded.)

Frames 1 and 2 hold no update's items (no layer is open yet); frames 3 to 23 hold one update's items each. In frame 23 the main menu's update is the last one: the release closes the layer, and the opening of `SINGLE.GUI` that follows in the same frame holds no update's items of its own (4.A.1.4).

##### 4.A.1.3 The frames 1 to 24 (menus session)

The inputs and the counts are those of `frontend-skirmish` (`kit:reference/scenarios/frontend-skirmish.txt`; the display list of the reference run is not in the kit, the kit holds its digests, so this spec states every item; the counts
are the `fc` column of the scopes of `frontend-skirmish`, `kit:reference/presentation/frontend-skirmish/scopes.txt.xz`). Every item count of this chapter is that `fc`, and it is the number of items the module makes: the list holds no item the module does not make (4.A.2.2). **A count of items never includes the cursor line**, which is the last line of a frame's list and no item (4.A.2.2): "N items" is the frame's `fc` throughout 4.A to 4.F, and where a sentence says "N items and the cursor line" it names the line only to say where the frame ends. **The frames of an input** are numbered as the stored tables do: an input `0.N` of a scenario file is made in frame N + 1 (`input 0.20` in frame 21), and an input `30.N` of a scenario that ends its match at tick 30 is made in frame (the ENDED frame) + N (4.F.0). Frames 1 to 25 have `fc` 1, 38, 78, 41 (frames 4 to 21), 49, 195, 128 and 64, and frames 273 to 275 have `fc` 206, 7 and 4. Every frame has tick 0, steps 0 and no view; frames 1 to 25 carry no sim event.

| Frame | Input | Items, in order | `fc` | Palette | Cursor line | Sound |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | none | `clear screen 0 0 640 480 0` | 1 | all zero bytes (HB `8421ae126c7ced25`) | `anims/cursors.gaf:cursornormal 320 240` | none |
| 2 | none | the main menu's opening full draw (4.A.3.1), then `clear screen 0 0 640 480 0` | 38 | all zero | `cursornormal 320 240` | none |
| 3 | none | `pixels` of the backdrop `FrontendX` (4.A.5.1), redraw 1, `blit screen 0 0 640 480 MAINMENU.GUI 0 0`, redraw 2 (with the label) | 78 | the palette of `FrontendX.PCX` (HB `dfd25ad73b99a38e`) | `cursornormal 320 240` | `Loop` `BGM` |
| 4 to 20 | none | the idle frame (4.A.3.2): blit, redraw | 41 each | as frame 3 | `cursornormal 320 240` | none |
| 21 | move to 188 402 | the idle frame | 41 | as frame 3 | `cursornormal 188 402` | none |
| 22 | left down at 188 402 | the idle frame, then the press of `SINGLE` (8 items) | 49 | as frame 3 | `cursornormal 188 402` | none |
| 23 | left up at 188 402 | the idle frame with `SINGLE` still pressed, the release of `SINGLE` (8 items), the close (`blit screen 0 0 640 480 SAVE%20UNDER 0 0`), then the opening of `SINGLE.GUI` (owned by the chapter of the `SINGLE.GUI` screen) up to its blank | 195 | as frame 3 | `cursorhourglass 188 402` | `Play` `BIGBUTTON` |
| 24 | none | the first frame of `SINGLE.GUI` (owned by the chapter of the `SINGLE.GUI` screen) | 128 | as frame 3 | `cursornormal 188 402` | none |

The counts of frames 2 to 22 are: frame 2: 1 `blit` (layer from screen) + 1 `blit` (save-under from layer) + 35 gadget and box items + the `clear`; frame 3: 1 + 36 + 1 + 40;
frames 4 to 21: 1 + 40; frame 22: 41 + 8. Frame 23's 195 are 1 + 40 + 8 + 1 (close) + 145 for `SINGLE.GUI`'s opening (owned by the chapter of the `SINGLE.GUI` screen): items 0 to 40 are the idle frame's, 41 to 48 the release's, 49 the close, and 50 to 194 the opening, whose last item is the `clear`.

##### 4.A.1.4 How a screen opens

The selection of a button that opens a screen closes the layer in the frame of the selection (frame 23: the update's items, then the close's `blit screen 0 0 640 480 SAVE%20UNDER 0 0`), and the opening of the next screen follows:
the layer's opening full draw (interface spec 4.3.5) and the screen's own calls, in the order the screen's chapter gives, cut into frames as 4.A.1.1 says.
The main menu's and `SINGLE.GUI`'s openings blank the screen after their full draw (frames 2 and 23). The skirmish menu's opening blanks the screen as its first act, before its full draw: that blank ends frame 73, the full draw of
`SKIRMISH.GUI` is in frame 74, and no blank follows that full draw. The chapters of those screens give each frame.

##### 4.A.1.5 The frame line

`FrameBegin(frame, tick, steps)` with the frame's input. `Palette` gives 1024 bytes, 256 entries of red, green, blue and 0, the palette the
frame ends with:

| Frames (menus session) | Palette |
| --- | --- |
| 1, 2 | 1024 zero bytes |
| 3 to 272 | the 256 colours of the palette trailing `bitmaps/FrontendX.PCX` (the last 768 bytes of the file, red, green, blue each, each entry followed by a 0 byte) |
| 273 and on | the 1024 bytes of `palettes/PALETTE.PAL` (it is stored as 256 entries of four bytes; the fourth byte is 0 in the file) |

This table is `frontend-skirmish`'s (and `frontend-endgame`'s and `frontend-still-mouse`'s, whose frames to 272 are the same). The other two runs change palette at other frames; the hashes are those of the frame lines (HB):

| `frontend-menu-settings` frames | Palette |
| --- | --- |
| 1, 2 | zero (`8421ae126c7ced25`) |
| 3 to 830 | `FrontendX`'s (`dfd25ad73b99a38e`): the options panel and the screens of the visits set no palette |
| 831 to 862 | `palettes/PALETTE.PAL` (`28d82e7e3b99a38e`): the start of the loading sets it in frame 831, the frame before the load's frame 832, as frame 273 precedes frame 274 in `frontend-skirmish` |

| `frontend-endmission` frames | Palette |
| --- | --- |
| 1, 2 | zero (`8421ae126c7ced25`) |
| 3 to 97 | `FrontendX`'s (`dfd25ad73b99a38e`) |
| 98 to 159 | the briefing picture's (`1931539588da8b6f`, 4.B.6.3): set by step 2 of the opening (4.B.6.2) in the frame after the blank |
| 160 to 217 | `palettes/PALETTE.PAL` (`28d82e7e3b99a38e`): the start of the loading, in frame 160 (the frame before the load's 161), and the match's frames |
| 218 | zero (`8421ae126c7ced25`): the fade of the glamour picture starts from black (4.F.6) |
| 219 to 225 | the seven fade steps `13833ea870339d5f`, `47074caf4d92aead`, `dbbc84abaaf5ad37`, `a8863c290509743d`, `6200d933d9de1107`, `95bff8fffaf86e5c`, `6fcd823b86028b94`, one in each frame |
| 226 to 259 | the glamour picture's palette (`7e811aea440cf8d0`), the eighth step (4.F.6) |
| 260 to 396 | the end mission screen's picture's (`1931539588da8b6f`, 4.F.7), kept by the second briefing (frames 325 to 343) |
| 397 to 461 | `FrontendX`'s again (`dfd25ad73b99a38e`), at the main menu's reopening (4.A.3.6) |

The palette changes at a **palette set**: the load of `FrontendX` (4.A.5.1) sets the first one after frame 2's blank (so frame 3 carries it), the
start of the loading (4.A.6) sets the second before frame 273's blank (so frame 273 carries it, though it still draws the skirmish screen's items). The frame line's palette is the one in force when the frame ends.

After a match (4.A.7) the frames keep `palettes/PALETTE.PAL` until the end mission screen's picture sets its own (`frontend-endgame`: HB `1931539588da8b6f` from frame 333, 4.F.7), and the main menu's reopening sets that of `FrontendX` again with its frame 3 (frame 424, HB `dfd25ad73b99a38e`; 4.A.3.6).

In frames 1 and 2 of a menus session the module need make no `Palette` call: the host's palette is all zero until the first call (a
call that gives 1024 zero bytes writes the same frame line). In a session that starts in a match the module calls `Palette` with the
1024 bytes of `palettes/PALETTE.PAL` in frame 1, and the frame lines of frames 1 to 3 carry it (HB `28d82e7e3b99a38e`).

**The colour table C** (interface spec 4.3.2). Let (r, g, b) be entry i of `palettes/guipal.pal` (1024 bytes: 256 entries of red, green,
blue and an unused byte; HB `d1ccba64adf146f8`) and (R, G, B) entry j of the palette the table is made against. C[i] is the lowest j
that makes |r - R| + |g - G| + |b - B| smallest. Until the table is first made every C[i] is 0: frame 2 of a menus session draws with
every colour 0. A palette set alone does not make it. It is made:

- at each opening of the main menu, against the palette of `FrontendX` (in the first opening after frame 2's blank, so it is in force
  from frame 3);
- at the loading of a match, against `palettes/PALETTE.PAL`;
- at the opening of the mission briefing (4.B.6.2) and of the provider screen (4.E.3), against `palettes/PALETTE.PAL`.

Against either of those two palettes the entries this spec names are C[0] = 0, C[2] = 2, C[4] = 213, C[7] = 85, C[8] = 90,
C[12] = 211, C[15] = 255, C[17] = 82 and C[20] = 84. A table made against another palette is Unrecorded.
The underlines of the quick keys are `line` items of colour C[2] (0 in frame 2, 2 from frame 3) and, on a pressed button, C[0].

##### 4.A.1.6 When `Frame` returns 1

`Frame` returns 0 in every frame of the menus except the frame in which the **EXIT** button of the main menu is selected (4.A.3.4): that frame
ends with a blank (`clear screen 0 0 640 480 0`) and `Frame` returns 1 in it. No other control of the frontend returns 1. (`frontend-skirmish` never selects EXIT; `ui-exit-to-menu` selects it: the move onto it is frame 84, the press frame 85 and the release, in which `Frame` returns 1, frame 86, 4.F.1.)

#### 4.A.2 The cursor

##### 4.A.2.1 The cursor line

`Cursor(picture, x, y)` ends the frame. `picture` is `anims/cursors.gaf:cursornormal` or `anims/cursors.gaf:cursorhourglass` (the log spells the entry
without the frame), `x y` the pointer as it is after the frame's events.

The picture of a frame of the menus is given by the one rule "The cursor line of a menus frame" below (the other chapters point to it). These are the frames of the recordings of the menus whose cursor line is **cursorhourglass**; every other frame of the menus in them is `cursornormal`, and the frames of a match show the interface spec's cursor ("The frames of a match" below, `cursorselect` in 277 to 287 of `frontend-still-mouse`):

- `frontend-skirmish` (the kit holds its digests, not its display list), `frontend-endgame` and `frontend-still-mouse` (the three play the same menus to frame 275): 23, 73 and 273 to 276. The pointer is at 550 445 in 273 and 274; it stays there to 276 in `frontend-skirmish` and is at 385 155 from frame 275 in `frontend-still-mouse`, after the move of that frame (4.A, "The three menu scenarios"). Frame 277, the first frame that is not a loading frame, is not the hourglass ("The frames of a match" below).
- `frontend-menu-settings`: 23, 55, 56 (the pointer at 506 229 in 55 and 56), 367, 409, 451, 493, 535, 577, 619, 661 and 831 to 834.
- `frontend-endmission`: 23, 55, 97, 159 to 163, 324, 325, 345 to 348 and 394 to 396.
- `frontend-endgame`, besides the frames above: 421 to 423 (4.F.4).
- `ui-exit-to-menu`: 86, the release of the main menu's `EXIT` (4.F.1, "The recorded frames of a leave"); its frames 38 to 85 are `cursornormal`.

The end screens' frames are in 4.F.7 and the briefing's in 4.B.6.4. The cursor line names the entry without its frame, so the entry name per frame is all that is judged; how the hourglass animates between frames is Unrecorded, and so is the cursor when the pointer is outside a dialog smaller than the screen over a menu.

**The cursor line of a menus frame: one rule** (recorded by `frontend-menu-settings`, `frontend-endmission` and the digests of `frontend-skirmish`). A menus frame's cursor line is one of the two pictures (the frames of a match are given after the clauses). A *blank frame* is a frame whose last item is `clear screen 0 0 640 480 0` (4.A.1.1, frame-end point 1). The clauses are in order, and the order is the precedence: of the clauses 1 to 4 that apply to a frame the last one decides, and clause 5 gives the picture when none of them applies.

1. **Start.** Frame 1 of a session that starts at the menus shows `cursornormal` (at 320 240).
2. **Update.** A frame whose update finds the pointer inside the top layer's rectangle (interface spec 4.3.13, step 6) shows `cursornormal`. The full-screen layers (640 by 480) always hold the pointer, and `SELMAP.GUI` (494 by 420 at 84 12) does in every stored frame.
3. **Leaving.** The **Leaving frame** of a release of the table below shows `cursorhourglass`, under "The exception". The Leaving frame is the frame of the release, except for the briefing's `PrevMenu`, whose Leaving frame is the next frame: its release frame (344 of `frontend-endmission`) gets no hourglass here and shows what the other clauses give, `cursornormal`.
4. **Opening finished.** The frame in which a screen of the list below finishes opening shows `cursornormal`, whatever the pointer.
5. **Otherwise.** A frame to which none of clauses 1 to 4 applies shows the picture of the frame before it. These are the frames with no update, the opening frames and blank frames that follow a release (for example 56 of `frontend-menu-settings`, 325 and 346 to 348 of `frontend-endmission`) and the loading's frames, whose top layer is `ARMMAIN2.GUI` (128 by 352 at 0 128) with the pointer outside it (274 to 276 of `frontend-skirmish`, 832 to 834 of `frontend-menu-settings`, 160 to 163 of `frontend-endmission`; frame 273 of `frontend-skirmish` holds the release of `Start`, clause 3).

**The frames of a match** are outside the clauses: the frames after the loading's (277 of `frontend-skirmish` and `frontend-still-mouse`, 835, 164) show the interface spec's cursor (4.1, step 5, and 4.7): `cursornormal` in all but `frontend-still-mouse`, whose frames 277 to 287 show `cursorselect` (4.A, "Frame 276 and after"); the first frame with a view (276, 834, 163) still shows the hourglass.

**The releases of clause 3**, with the frames of the recordings (a release is the selection of the control; the screen it leaves or the match it starts follows):

| release | frames |
| --- | --- |
| the main menu's `SINGLE` | 23 (all the runs that start at the menus) |
| the single player menu's `Options` | 55 of `frontend-menu-settings` |
| the single player menu's NEW CAMPAIGN | 55 of `frontend-endmission`; 289 (the exception), 409 and 577 of `frontend-menu-settings` |
| the single player menu's `SKIRMISH` | 73 of `frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse`; 493 and 661 of `frontend-menu-settings` |
| the new game screen's `PrevMenu` | 367, 451 and 619 of `frontend-menu-settings` |
| the new game screen's start branch (4.B.5.8 step 5) | 97 of `frontend-endmission` |
| the briefing's `Start` | 159 of `frontend-endmission` |
| the briefing's `PrevMenu` | 344 of `frontend-endmission` (Leaving frame 345) |
| the skirmish screen's `PrevMenu` | 535 of `frontend-menu-settings` |
| the skirmish screen's `SelectMap` | 123 of `frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse`; 703 of `frontend-menu-settings` |
| the skirmish screen's `Start` | 273 of `frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse`; 831 of `frontend-menu-settings` |
| the end mission screen's `Start` | 324 of `frontend-endmission` |
| the end mission screen's `MainMenu` | 394 of `frontend-endmission`; 421 of `frontend-endgame` |
| the main menu's `EXIT` | 86 of `ui-exit-to-menu`, the session's first release of the table (a run that started in a match, whose menus opened by the leave): the frame ends with the blank, and its cursor line is the hourglass at the pointer (457, 440) |

**When a screen has finished opening** (clause 4). The list of screens is the single player menu, the new game screen, the briefing, the skirmish screen, the map selector and the end mission screen. The finish frame of a screen is the first frame that holds the copy of the screen's layer onto the screen (`blit screen 0 0 640 480 <layer> 0 0`) after the blank frames that follow the release, with the two cases that the table gives by their own frame (the end mission screen after a match, and the map selector):

| screen | finishes opening in |
| --- | --- |
| the single player menu | 24 (the release of 23); 368, 452, 536 and 620 of `frontend-menu-settings` (the releases 367, 451, 535 and 619) |
| the new game screen | 56 of `frontend-endmission` (55); 290, 410 and 578 of `frontend-menu-settings` (289, 409, 577) |
| the briefing | 98 (97) and 326 (324, with the blank frame 325) of `frontend-endmission` |
| the skirmish screen | 74 of `frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse` (73); 494 and 662 of `frontend-menu-settings` (493, 661) |
| the end mission screen | frame d of its opening (4.F.7), the frame that draws the layer from the screen's picture: 349 of `frontend-endmission` after the briefing's release 344 (blank frames 345 to 348) and, after a match, 260 of `frontend-endmission` (frames a to d are 257 to 260) and 333 of `frontend-endgame` (330 to 333); frame d holds no copy of the layer onto the screen where the next frame (261) does |
| the map selector | the frame of the `SelectMap` release itself, which holds the selector's opening draws: 123 of `frontend-skirmish`, `frontend-endgame` and `frontend-still-mouse`, 703 of `frontend-menu-settings` |

A screen's finish counts for the exception below of the next release even when it falls in a release's own frame (703 and 123).

**The exception.** The Leaving frame of a release shows the hourglass only when a screen of the list has finished opening since the previous release (counting the finish in a release's own frame, as said), or when it is the session's first release. When none has, the Leaving frame shows what the other clauses give (the pointer being in the layer, `cursornormal`). The module keeps this as one fact (section 3 A). The panel of the options and its pages and closes (`OK`, `Cancel`) are not releases of the table and open no screen of the list: the click on OPTIONS (frame 55 of `frontend-menu-settings`) is a release (frames 55 and 56 show the hourglass, frame 57 `cursornormal`, and every later frame of the visit `cursornormal`: 96, 97, 199, 215 and 257 to 259), the panel opens and closes, and the click on NEW CAMPAIGN of frame 289, the next release with no screen finished between, shows `cursornormal` (4.B.5.3 step 1); the new game screen finishes opening in frame 290. Only the releases of the table count as releases (the map selector's own close, for one, does not). Unrecorded: the main menu's opening is not the finish of a screen of the list (the return to the main menu, from the end mission screen's `Main Menu` or the single player menu's `PrevMenu`, makes the fact of section 3 A "no", so a release on the main menu after it shows what its update gives, `cursornormal`; no stored frame has one); the finish of the map selector when its map list is empty (4.C.5); and the releases that no table row names (the single player menu's `LoadGame`, `AnyMsn` and `PrevMenu`, the main menu's `MULTI` and `INTRO`).

Examples of the order: frame 23 holds an update that finds the pointer in `MAINMENU.GUI` (clause 2: normal) and the release of `SINGLE` (clause 3: hourglass, which wins). Frame 24 holds an update (clause 2) and the finish of the single player menu (clause 4): normal. Frame 123 holds the release of `SelectMap` (clause 3: hourglass) and the finish of the map selector (clause 4: normal, which wins). Frame 56 of `frontend-menu-settings` has no update: it shows the hourglass of frame 55 (clause 5) and frame 57 shows `cursornormal` (clause 2).

##### 4.A.2.2 What the cursor adds to a frame

The cursor adds a cursor line and nothing else. The display draws the software cursor after a frame's items and puts back the pixels under it once the frame is shown, and neither is an item (`kit:docs/display-log.md`, "What is not an item": "The cursor and the picture shown" and "The cursor's restore"): no list, digest or item count of the `frontend` scope (the `fc` of 4.A.1.3 included) holds a `pixels screen` item for the cursor's box, and no `picture` line goes with it. The module makes no item and no `Pixels` call for the cursor. Every item count and item index of this spec is the stored `fc`'s and the list's own, and counts exactly the items the module makes.

##### 4.A.2.3 The pixels the sparks read

The sparks (4.A.4.1) read the pixels of the main menu layer as they stand at the step. Two pictures of 640 by 480 indices are involved: B, the pixels of the decoded `FrontendX` (4.A.5.3), and D, the layer's pixels, which are all 0 at the opening. After each redraw's `blit <layer> 0 0 640 480 <backdrop> 0 0`, D(X, Y) = B(X, Y) for every pixel; each spark's mark and restore write D (4.A.4.1). The sparks read only the low nibble of D.
The other items of a redraw (the buttons, their glyphs and underlines, the `Credits` sprite, the label, the selection box) are drawn over D too; no spark of the stored run meets a pixel they change, and a spark that does is Unrecorded (the Unrecorded list). The other pixels this chapter's module gives are the decoded pictures of 4.A.5.1, the `<prefix>MAIN2.GUI` picture of 4.A.6.2 and the map pictures that 4.C.5 makes and names with a hash field.

#### 4.A.3 The main menu `MAINMENU.GUI`

The main menu is the layer `guis/MAINMENU.GUI` (640 by 480 at 0 0, kit 4.3.1), opened with the **no-background** open mode (interface spec 4.3.3) and given the backdrop `FrontendX` (4.A.5). Its gadgets, from the file (in file order; coordinates are the layer's own):

| # | Name | Kind | x y | w h | Text (translated, 4.3.1) | Quick key | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | `Mainmenu.GUI` | panel | 0 0 | 640 480 | | | `defaultfocus` = `SINGLE`; no `crdefault`, no `escdefault` |
| 1 | `SINGLE` | button | 139 393 | 96 20 | `SINGLE` | `S` | `attribs` 2 (text centred) |
| 2 | `MULTI` | button | 139 430 | 96 20 | `MULTI` | `M` | |
| 3 | `INTRO` | button | 409 393 | 96 20 | `INTRO` | `I` | |
| 4 | `EXIT` | button | 409 430 | 96 20 | `EXIT` | `E` | |
| 5 | `Credits` | button | 280 440 | 80 40 | none | none | `attribs` 0x402: skipped by the keyboard; its picture is entry `Credits` of `anims/mainmenu.gaf` (5 frames, 80 by 40, offsets 290 219) |
| 6 | `DebugString` | label | 320 300 | 300 0 | `Debug Build` in the file, replaced at the opening (4.A.3.1) | | `attribs` 0x50; inactive in the file |

The buttons 1 to 4 take their picture by the kit's generic rule: entry `BUTTONS0` of `anims/commongui.gaf`, base frame 12 (the frame of the size 96 by 20), so the released picture is frame 12 and the pressed one frame 13
(`anims/commongui.gaf:BUTTONS0:12:0,0`, `:13:0,0`). Their text is drawn by kit 4.3.7 in the large font (`anims/hattfont12.gaf`, LH 14), `attribs` 2.

##### 4.A.3.1 The opening: frames 1 to 3

The frontend opens the main menu in this order. The frames are those of a menus session; their items are exact.

1. **Frame 1.** The screen is blanked: `clear screen 0 0 640 480 0` is the frame's only item. Its cursor line is `cursornormal 320 240`.
2. **Frame 2: the layer's opening full draw** (kit 4.3.5, "A full draw", with the no-background mode and no backdrop yet), made with the all-zero palette, so C is all 0:
   `blit MAINMENU.GUI 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER 0 0 640 480 MAINMENU.GUI 0 0`, then each gadget in file order: the button `SINGLE` (its sprite, its text's glyphs
   with the underline `line` of the quick key, 4.A.3.2), `MULTI`, `INTRO`, `EXIT`, the `Credits` sprite, and the selection box **around the panel** (six `outline_lit MAINMENU.GUI 0 0 640 480 -k -k (639+k) (479+k) row` for k = 1 to 6 with rows 31, 28, 24, 19, 13, 6: the key commands are on and the current gadget is the panel itself, kit 4.3.3 step 4). No label (inactive), no background. Then `clear screen 0 0 640 480 0`, the frame's last item.
   Every line of the underlines is colour 0 in this frame.
   Key commands are on when this draw is made (a session starts with them on; the return to the main menu turns them on before the opening, 4.F.7 "Key commands"), and the panel is the current gadget until the draw is done. Once the draw is done, in the same frame and with no item, the file's `defaultfocus` gadget `SINGLE` becomes the current gadget (kit 4.3.3, "Opening", step 6; the draw is step 4): every later draw of the layer puts the selection box around `SINGLE`, from frame 3's redraw 1 on.
3. **Frame 3** holds the backdrop's decode, the main menu's first idle items and its update. Its items, in order:
   `pixels bitmaps\FrontendX.PCX 0 0 640 480 @bitmaps\FrontendX.PCX:640x480:21d912604037bad6` (the backdrop's decode, 4.A.5.1);
   **redraw 1** (36 items: the redraw of 4.A.3.2 with no label), which the opening itself makes in this frame once the backdrop is set and the colour table made, before the label exists; `blit screen 0 0 640 480 MAINMENU.GUI 0 0` (the layer is dirty);
   **redraw 2** (40 items: the redraw of 4.A.3.2 with the label), which is the frame's update, with the first step of the sparks (4.A.4) after it.
   Redraw 1 is thus made by the opening, in the frame that decodes the backdrop and before the layer's copy to `screen`, and redraw 2 by the update after it; a reopening of the main menu (4.A.3.6) has the same two redraws and the copy between them.
   That is 78 items. In frame 3, in this order: the backdrop is decoded and the palette is set to the backdrop's (frame 3's frame line carries it) and the colour table C is made from it, before redraw 1, so redraws 1 and 2 draw the underlines in colour 2;
   `Loop("BGM", -585, 0, 0, 0, 0)` is asked (counted in frame 3, under the gates of the sound spec 4.2); redraw 1 is made, with the box around `SINGLE` (36 items); then the layer's keyboard mode is on (key commands were on already: the opening turns them on, which changes nothing in a session's first opening); then the label `DebugString` becomes active, with the text `v3.1` (the module's own constant, not read from any data file, never translated) at x = 307 (320 - trunc(26 / 2), 26 being the width of `v3.1` in the large GAF font `anims/hattfont12.gaf`: 8 + 7 + 5 + 6; 4.A.3.2, item 4), whose glyphs are the small font's: origins 307, 313, 319 and 322;
   then the 100 sparks are made, all inactive; then the layer's copy to `screen`, and the update (with redraw 2 and the first step of the sparks).

The opening of a run that starts at the main menu shows no dialog about the machine's state (a Windows CD player window that is open, an old DirectX version, a missing sound driver): such a run makes none of the three machine checks, and the frontend scenarios of the recordings show none of them. The DirectX box is the rule of the kit's "The graphics runtime" (`kit:docs/presentation-interface.md`): the host answers 1 whenever the module asks, and the only recording that asks is `ui-exit-to-menu`, whose frame 41 is the first main-menu opening of its run (it comes after the leave); the scenarios that start at the menus, and the matches the menus start, never ask. The module opens none of them there. The exception is a run that starts in a battle: its first opening of the main menu calls `GraphicsRuntimeTooOld` and opens the DirectX warning when it returns 1 (4.F.1, "The recorded frames of a leave").

A check of the game data is made once, at the first opening of the main menu, after the sparks are made. (Unrecorded: whether a run that starts at the main menu makes it: no stored frontend run shows it either way, since the stock data answers it; it is the module's choice, and the "none of the three" above is of the machine dialogs only.) When
`gamedata/version.tdf` loads and does not give `v3.0` (compared case-insensitively) as the key `GPFVersion` of its section `Version`
(a missing section or key included), a message box (4.F.9; `wrap` 480, `shown` 1, `fit` 1) opens at the opening's end, its items and
its own update (4.F.9) in that frame, with the text
`Warning!  Your copy of Revision.GPF is the wrong version for this executable.  You may experience some problems if you continue playing.  Please download the latest version of the TA patch from www.cavedog.com and reinstall the patch.`
The stock data holds `v3.0`, so no recording shows the box. (Unrecorded.)

##### 4.A.3.2 The redraw and the idle frame

A redraw of the main menu (the opening's redraws 1 and 2, and the changed-flag redraw of every later update) draws, in this order:

1. `blit MAINMENU.GUI 0 0 640 480 bitmaps\FrontendX.PCX 0 0` (the backdrop, 4.A.5.2);
2. for `SINGLE`, `MULTI`, `INTRO`, `EXIT`, each: `sprite MAINMENU.GUI x y x+96 y+20 anims/commongui.gaf:BUTTONS0:<12 or 13>:0,0 x y`, then its text by kit 4.3.7: the string's glyphs as `sprite` items of
   `anims/hattfont12.gaf:Haettenschweiler%20(120):<code>:<xo>,<yo>` (the entry's name, the character code as frame, the glyph's own x offset, its y offset lowered by the height of frame 73, kit 4.3.2) at the text origin, and, after the glyph of the quick key (the first
   character equal to the key: `S`, `M`, `I`, `E`), the underline in colour C[2] (C[0] when pressed), in the order: glyphs before the key, the key's glyph, the line, the glyphs after.
   With W the string's width in `hattfont12` and G the gadget rectangle (left = x, top = y, right = x + 95, bottom = y + 19): the text's x is floor((right - W - left) / 2) + t + left + 1 and its y is floor((bottom - 14 - top) / 2) + f + top,
   with t = f = 1 when the button is pressed, else 0 (`SINGLE`: W = 42, x = 166, y = 395). The underline is the `line` from (xk, y + 13) to (xk + width of the key's glyph - 1, y + 13), xk the key glyph's x;
3. the `Credits` sprite: `sprite MAINMENU.GUI 280 440 360 480 anims/mainmenu.gaf:Credits:0 570 659` (its origin is the gadget's corner plus the frame's offsets 290 219);
4. the label, when active: the four glyphs of `v3.1` in `anims/hattfont11.gaf:Haettenschweiler%20(120)` (the small font) as plain `sprite` items (`:118:0,-3`, `:51:0,-1`, `:46:-1,-8`, `:49:0,-1`) with origins x 307, 313, 319, 322 and y 300 (their y offsets are lowered by the height of frame 73 of that font, 10; no `sprite_lit`, no underline). The origins follow the kit's label rule (interface spec 4.3.9, "Label"): the file gives the label `attribs` 0x50, which holds neither the value 4 (right) nor the value 2 (centred) (0x50 is 0x40 and 0x10), so the text starts at the gadget's left edge; the opening has moved that edge from the file's 320 to 320 - trunc(26 / 2) = 307, 26 being the width of `v3.1` in the large font (8 + 7 + 5 + 6), not in the small font that draws it; the gadget's width 300 plays no part for a left-aligned text; its height 0 makes the text one line whose top is the gadget's y, 300; each next glyph's origin is the one before plus the small font's width of that glyph (6, 6 and 3, giving 313, 319 and 322);
5. the selection box around the current gadget `SINGLE`: six `outline_lit MAINMENU.GUI` items, for k = 1 to 6 with rows 31, 28, 24, 19, 13, 6, the rectangle of `SINGLE` (139 393 to 234 412) grown by k on each side: `outline_lit MAINMENU.GUI (139-k) (393-k) (236+k-1) (414+k-1) (139-k) (393-k) (234+k) (412+k) row`
   (k = 1: `138 392 236 414 138 392 235 413 31`).

The update redraws every time and the layer is dirty each time (4.A.4), so **every idle frame** is: `blit screen 0 0 640 480 MAINMENU.GUI 0 0` and the 40 items above (so 41 items, the `fc` of 4.A.1.3; 1 + 28 + 1 + 4 + 6 = 40: the four buttons draw 8, 7, 7 and 6 items, the backdrop blit is 1, `Credits` 1, the label 4, the box 6). Frames 4 to 21 are the same lines; frame 21 differs only in its own cursor line (188 402).

Nothing is drawn for a pointer hovering over a button, for a click that does not select, or for the keyboard's current gadget other than `SINGLE`'s box (no stored frame has them).

##### 4.A.3.3 What each event does (frames 21 to 23, and the rest)

- A **mouse move** changes only the pointer.
- A **left (or right) button press** inside a button's rectangle (interface spec 4.3.7, "Pressing") gives it the focus and draws it pressed at once: after the redraw of the update, the button is drawn again with the pressed picture (frame 13), its text one pixel right and one down, its underline in C[0]
  (frame 22: `sprite MAINMENU.GUI 139 393 235 413 anims/commongui.gaf:BUTTONS0:13:0,0 139 393`, then the glyph `S` as `sprite MAINMENU.GUI 167 397 175 409 ...:83:0,-1 167 396`, the underline
  `line MAINMENU.GUI 167 409 175 410 167 409 174 409 0`, and the glyphs `I N G L E`: 8 items). The redraw of the *next* update draws it pressed too (frame 23's redraw).
- A **release** over the pressed button selects it: the button is drawn released again (frame 23: 8 items with picture 12 and the line in colour 2), the selection runs the gadget's handler (4.A.3.4), and unless the handler says the layer stays, the layer closes
  (kit 4.3.4: the save-under is copied back, `blit screen 0 0 640 480 SAVE%20UNDER 0 0`, the targets are freed, and the sparks are freed). The release's sound is asked in the same frame (`BIGBUTTON` in frame 23).
- A **key**: the kit's keyboard commands (interface spec 4.3.10, 4.3.11) apply with the keyboard mode on and key commands on: Tab, Up, Down, Left, Right move the current gadget (`Credits` is skipped, `DebugString` is not a candidate), Enter and Space select the current button (there is no `crdefault`
  gadget and no `OK` or `NEXT` button, so Enter acts as Space on the current button), and the quick keys `S`, `M`, `I`, `E` select their buttons. Of the keys queued in a frame in which the main menu is the top layer, none is left for the next frame (Unrecorded: no stored frame queues a key). All Unrecorded.
- The release of `SINGLE` shows `cursorhourglass` in its frame (frame 23), and the frames after it show it until a frame that 4.A.2.1's clauses 2 or 4 give `cursornormal` (frame 24).

##### 4.A.3.4 The handlers of the buttons

Sounds are `Play(name, -585, 0, 0, 0, 0)` of the sound spec (4.2 gates), logged by the table's names, in the frame of the release that selects the gadget.

| Gadget | Sound | Effect |
| --- | --- | --- |
| `SINGLE` | `BIGBUTTON` | hourglass; the main menu closes (the layer stays closed and its sparks are dropped); `SINGLE.GUI` opens in the same frame (4.A.1.4; owned by the chapter of the `SINGLE.GUI` screen). **Stored: frame 23** |
| `MULTI` | `BIGBUTTON` | hourglass; reads `maps/multiplay.tdf` through the files service. Found: the screen is blanked (`clear screen 0 0 640 480 0` is the frame's last item) and the multiplayer screens open (none of this chapter). Not found: a message box with `Please insert the Multiplayer CD (Disc 1) and try again` (`MSGBOX.GUI`, wrap width 200, centred, auto height), the selection is dropped and the main menu stays |
| `INTRO` | `SMLBUTTON` | in a full-screen host: hourglass, the main menu closes and the intro movie plays; in a windowed host: a message box `Debug:  You must be in full-screen mode to play a movie.` (wrap 200, centred, auto height), no hourglass, the selection is dropped. The module has no video call and no input for the window mode (Unrecorded, 4.A.3.6) |
| `EXIT` | `EXIT` | hourglass; the main menu closes, the screen is blanked in the same frame (`clear screen 0 0 640 480 0`) and `Frame` returns 1 (4.A.1.6) |
| `Credits` | `SMLBUTTON` | as `INTRO`, for the credits movie |
| any other | none | the selection is dropped, the layer stays |

`SMLBUTTON` (not `SMALLBUTTON`, an entry of the same file); the names are those of `gamedata/allsound.tdf` (`BIGBUTTON`, `SMLBUTTON`, `EXIT`).

##### 4.A.3.5 Messages and errors of the frontend

A frontend error text (the network screens set one, at most 249 characters) is shown by the next idle frame as a message box of width (the text's width in the large font) + 20 and then cleared. A message box is the interface kit's layer
`MSGBOX.GUI` over the screen's layer. Unrecorded (the network screens' texts are not in this chapter).

##### 4.A.3.6 Opening the main menu again

Whenever the frontend returns to the main menu (the end of a movie, the main-menu button of a screen, the end of a match) the opening of 4.A.3.1 runs again: every open layer is closed, `clear screen 0 0 640 480 0` ends a frame,
the layer opens with its full draw, the backdrop `FrontendX` is requested through the picture cache with a blank (a second `clear`, the frame's last item), and the frame after it is frame 3's (backdrop, palette, `Loop` `BGM`, the two redraws, the label, the sparks made again).
The differences from the first opening: the first two frames carry the palette in force at that time (not zero) and draw with the colour table in force; the `pixels` item for `FrontendX` appears only when the picture is decoded again (4.A.5.1).
Recorded once, by the return from the end mission screen (`frontend-endgame`, frames 421 to 424; 4.F.7, "The close" and "Recorded: the click on `Main Menu`"): the close of the end screen ends frame 421 with its `clear`; frame 422 holds the close's `blit screen 0 0 640 480 SAVE%20UNDER 0 0` and the `clear` of this section (the opening's first); frame 423 is the full draw of frame 2 (38 items, ending with the `clear`), with the palette still the one the end screen's picture set (HB `1931539588da8b6f`) and the colour table in force, so that the four underlines of the quick keys are `line` items of colour 2 where frame 2 of the first opening has 0 (4.A.1.5: the table of the match's load, with C[2] = 2); its cursor line is `cursorhourglass 520 426`;
frame 424 is frame 3 (78 items, the same as frame 3 of `frontend-skirmish` item for item, `pixels bitmaps\FrontendX.PCX` first because the cache holds no copy of it, 4.A.5.1) with the palette of `FrontendX` (HB `dfd25ad73b99a38e`), the cursor line `cursornormal 520 426` and the request `Loop` of `BGM` (4.F.1, "The sounds of the frames after the match"); the frames after it are the idle frame of 4.A.3.2. The other returns (the end of a movie, another screen's main-menu button) are Unrecorded.

#### 4.A.4 The menu sparks

While the main menu layer is the top layer and has its backdrop, each update of a frame makes **one step of 100 sparks** and marks the layer dirty. The step is made after the update's redraw and after the gadgets have taken their input (kit 4.3.13 steps 5 and 7, so after a button the event presses or releases has been drawn), and before the handler of a selected gadget (step 9) closes the layer.
There are 21 steps in `frontend-skirmish`: frames 3 to 23 (in frame 23 the step is made after the release's drawing of `SINGLE`, and the close follows it). Frames 24 and later have no main-menu layer and no step.

##### 4.A.4.1 The rule

State of spark i (i = 0 to 99, all fields 0 at the main menu's opening and again at each opening): x and y (signed 16 bits), active (0 or 1), dx and dy (signed 8 bits), life and fuel (unsigned 8 bits). Below, p is the pixel index x + 640 y of the spark's x and y at that moment.
B is the backdrop's pixels (640 by 480 indices); D is the main menu layer's target (640 by 480 indices) at the moment of the step, that is the backdrop with everything drawn over it since the layer's last redraw: the update's redraw, the drawing of a button that the frame's event pressed or released, and the marks of this step's earlier sparks.
`draw` is one draw of the view stream (section 5, "View stream"; the battle spec 4.D.2) and counts into the `View` record's count.

For i = 0 to 99, in this order:

- **Spark i is active:**
  1. D[p] := B[p].
  2. y := y + dy; x := x + dx.
  3. If x < 0, or x >= 640, or y >= 480, or y < 0, or life = 0: active := 0. No draw. This ends the spark's turn.
  4. Otherwise: life := life - 1 (8 bits).
     - If (D[p] AND 15) < 13: active := 0. No draw.
     - Otherwise D[p] := 0xaa, and then:
       - fuel = 0 and dy is not 0: dy := 0; dx := -3 when x is odd, else 3; fuel := (draw AND 15) + 1. One draw.
       - fuel = 0 and dy = 0: dy := 3 when y is odd, else -3; dx := 0; fuel := (draw AND 15) + 1. One draw.
       - fuel is not 0: fuel := fuel - 1. No draw.
- **Spark i is not active**, four draws at most, in this order:
  1. x := draw mod 640.
  2. y := draw mod 220.
  3. If (D[p] AND 15) <= 12: the turn ends (two draws made).
  4. Otherwise active := 1; life := (draw + 1) mod 256 (8 bits); fuel := (draw AND 31) + 1; then, when life is odd: dy := -3 when y is odd, else 3, and dx := 0; when life is even: dx := -3 when x is odd, else 3, and dy := 0.

After the step the layer is dirty. The step makes no display call and no sound; its draws are the only trace of the sparks in the recordings. **The count of draws of the first 21 steps of `frontend-skirmish` (and of `frontend-still-mouse`, which has the same `viewSeed` 3122 and the same menus) is 942** (338 in frame 3, then 110, 36, 30, 12, 27, 15, 28, 21, 40, 15, 40, 23, 15, 27, 35, 23, 23, 17, 43 and 24 in frame 23). The stored `1 view 943` is these 942 and the one draw of the match's tick 1 that picks a unit's speech line, which is another part's (the sound spec 4.6); the stored `2 view 945` adds the two draws of 4.A.6.4.
`frontend-endgame` makes the same 21 steps (frames 3 to 23, the same menus) with `viewSeed` 3498: its steps make **862** draws, and its stored `1 view 863` and `2 view 865` are that and the speech draw, then the two of 4.A.6.4.
`frontend-menu-settings` (`viewSeed` 3601) and `frontend-endmission` (`viewSeed` 3602) make the same 21 steps in frames 3 to 23 (the same clicks on the main menu: moves, presses and releases at 188 402 in frames 21 to 23), and store `1 view 887` and `2 view 889`, and `1 view 909` and `2 view 911`. The count of each, by what draws:
- **`frontend-menu-settings`**: the options panel and the screens of its visits draw nothing from the stream, so the stored 887 is the sparks' draws plus the one speech draw of the match's tick 1 (as in `frontend-skirmish`: 943 = 942 + 1), which makes the module's 21 steps **886** draws; the two draws of tick 2 (4.A.6.4) give 889. The 886 follow from 4.A.4.1 and the pixels of the decoded `FrontendX`; no other stored log shows them separately, so this count is judged only as stored (889 in all): a module whose steps make another number fails `interface`'s `View` record.
- **`frontend-endmission`**: 909 = **905** sparks' draws + 2 draws at the briefing's opening (the wind, then the countdown, 4.B.6.2 step 5) + 2 draws in frame 157 (the countdown reaches 0, 4.B.8.1 step 1), and **no speech draw**: the tick 1 of this scenario draws nothing else. The stream shows it: with the 905 draws before the briefing, draw 907 mod 64 is 60 (the opening's countdown, 5.B "The wind countdown"), draw 908 mod 5 is 3 (the wind step of frame 157, 1997 to 1998) and draw 909 mod 63 is 9 (the next countdown, which frame 158's rule takes to 8: no draw). The briefing of the next mission (frames 326 to 343, tick 30) draws after the last of these calls. The same log has `30 view 1111`: 200 draws counted at tick 30, which are the match's own and none of the frontend's. They are the draws of the 200 `SIM_EVENT_SMOKE` events that the ended frame (frame 192) holds, one each (the battle spec 4.D.4.3, creation of a smoke record): 911 + 200 = 1111. The `view` line of a tick is written at the end of that tick, and the game plays no tick 31, so the draws made after it are never logged: the second briefing's two opening draws and its wind steps (frames 325 to 343, 4.B.6.2 step 5, 4.B.8.1 step 1) are not in `1111` and must not be added to tick 30's `View` call. Tick 2's two draws are 4.A.6.4's: 911.
The first eight draws of `viewSeed` 3122 are 10233, 9812, 22045, 23846, 12, 15815, 26109 and 2837 (7.A.7); those of `viewSeed` 3498 are 11461, 20749, 21534, 27684, 11668, 17706, 16743 and 16294 (7.A.7b); those of `viewSeed` 3601 (`frontend-menu-settings`) are 11797, 13722, 26535, 15837, 25493, 28943, 9645 and 9696, and those of `viewSeed` 3602 (`frontend-endmission`) 11801, 24471, 11631, 7133, 3040, 102, 12758 and 6769. Which sparks become active depends on the pixels of the decoded `FrontendX` (4.A.5.3), whose `HB` is `21d912604037bad6`.
**The frontend makes no `View` call in a frame of tick 0**: the count of the sparks' draws goes into tick 1's `View` call (the battle spec 4.D.2: the draws before tick 1 count into tick 1's call).
The stream is the one the battle uses: the module's count of draws continues into the match, and across matches (the stream is never reseeded).

The sparks step only while the main menu is the top layer and has its backdrop (a message box above it stops them, and they go on when it closes). When the main menu closes the sparks are dropped, and each opening starts with 100 inactive sparks.

#### 4.A.5 The picture cache and the backdrop

##### 4.A.5.1 The picture cache

The frontend loads a backdrop by name. A request names a picture and may ask for a blank, for the palette to be set, or for no backdrop; a name whose picture is still kept (steps 2 and 4) makes no `pixels` item again, and any other name does; its effects are:

1. If `blank` is set: `clear screen 0 0 640 480 0` is the frame's last item (frame 2's last item is this blank for `FrontendX`).
2. A kept name (compared case-sensitively) gives its picture and palette and makes no `pixels` item. A name not kept is decoded `bitmaps/<name>.PCX` through the files service (the format of 4.A.5.3: 8-bit indices and a palette) into a **picture target** of the file's size (640 by 480 for the three stored files) named
   `bitmaps\<name>.PCX` (backslash); a later request for the same name makes no `pixels` item while the picture is kept. The ten pictures requested most recently are kept: decoding an eleventh frees the target of the one requested longest ago (`TargetFree`), and a later request for that name decodes it again (Unrecorded: the stored run asks for three names).
   The decode's `pixels` item is the first item of the module in the next frame: `pixels bitmaps\<name>.PCX 0 0 640 480 @bitmaps\<name>.PCX:640x480:<HB>` (the item's area is the host's rectangle: 0 0 640 480 for the three stored files; the module gives the picture only), and the `Picture` call has offsets 0 0 and transparent index 0.
3. Unless no backdrop is asked: when there is a top layer, the picture becomes its backdrop (4.A.5.2) and, when the palette is to be set, the picture's palette is set as the palette of the screen (4.A.1.5); when there is no layer, the picture is kept for the next layer, together with its name, and the palette is not set.
4. In a match's third loading frame (4.A.6.2, frame 275), ahead of the light bars, every kept picture is freed (`TargetFree` of each of
   its picture targets), so every name is new again: the cache is empty when the frames after the match begin, and a request from then on is kept by step 2. (Recorded by `frontend-endgame`: the end screens' request `Outcome0` (frame 330) and the screen's own `outcome0` (frame 333) each decode, with a `pixels` item, and the main menu's `FrontendX` of the return (frame 424) decodes again (the earlier one was freed in frame 275); no name is requested twice from frame 306 to frame 424, so the cache's hit is not shown. Other cases: Unrecorded.)

The names stored scenarios use: `FrontendX` (main menu, blank and palette, frame 2/3), `singlebg` (the `SINGLE.GUI` screen's, frame 24), `loadgame2bg` (the loading, 4.A.6, no blank, no palette). `Skirmsetup4x.PCX` and `DSELECTMAP2.PCX` are decoded without the cache (the `SKIRMISH.GUI` and `SELMAP.GUI` screens): they have **no** `pixels` item.
The `pixels` items' pictures are the files' pixels: `FrontendX` HB `21d912604037bad6`, `singlebg` `eb879bc57f8f1697`, `loadgame2bg` `9503c8e587528606` (HB of the files' pixels).

##### 4.A.5.2 The backdrop of a layer

A layer with a backdrop (a picture target set as its backing picture) starts **every redraw that draws a background** (interface spec 4.3.5, "A redraw", step 1) with `blit <layer> 0 0 w h <picture target> 0 0` instead of the tiled background (4.3.6), and the no-background open mode does not suppress it (without a backdrop it still suppresses the tiles).
In the full draw of the main menu's opening the backdrop is not yet set (frame 2 has no background item). In `frontend-skirmish`: `blit MAINMENU.GUI 0 0 640 480 bitmaps\FrontendX.PCX 0 0`, `blit SINGLE.GUI 0 0 640 480 bitmaps\singlebg.PCX 0 0`, `blit SELMAP.GUI 0 0 494 420 bitmaps\DSELECTMAP2.PCX 0 0`.

##### 4.A.5.3 The PCX files

The backdrops are the PCX files `bitmaps/<name>.PCX` of the game's data (read whole through the files service). The module reads these fields and no others:

- **The header**, 128 bytes: byte 0 is 10 and byte 1 is 5, else the file is refused (no picture is made). The picture's width is (the 16-bit little-endian value at bytes 8 and 9) minus (the one at bytes 4 and 5) plus 1; its height is (bytes 10 and 11) minus (bytes 6 and 7) plus 1.
  The bits per pixel, the number of planes and the bytes per line are not read: the module takes 8 bits per pixel, 1 plane and a bytes-per-line value equal to the width, with the encoding byte 1 and no run across the end of a row.
  The files this chapter loads (`FrontendX`, `singlebg`, `loadgame2bg`, `Skirmsetup4x`, `DSELECTMAP2`) are 640 by 480.
- **The pixels** start at byte 128 and are stored row by row from the top row, `width` indices to a row, run-length coded: a byte whose top two bits are both 1 is a run: its low 6 bits are the run length (0 to 63; a run of 0 repeats nothing) and the next byte is the index repeated that many times; any other byte is one index.
  A row ends when it holds `width` indices (a run is cut at the end of its row).
- **The palette** is the last 768 bytes of the file: 256 entries of red, green, blue (the byte just before those 768 bytes, 12, is the marker of the format and is not read). The module widens each entry to four bytes (red, green, blue, 0) where a palette is wanted (4.A.1.5).
  In the stored run only the request for `FrontendX` asks for the screen's palette to be set from the picture (4.A.5.1, "the palette to be set"); the palettes of the other pictures of the stored run are not used (the frame lines of frames 24 to 272 keep the palette of `FrontendX`, 4.A.1.5). The chapters of the other screens say which of their requests set a palette.
- **The picture** the module draws from is the decoded `width` by `height` indices, one byte each, with the offsets 0 0 and the transparent index 0 (the `Picture` call of the `pixels` item, 4.A.5.1); the picture target is the same indices.
- **Glyph metrics.** Every string of the recorded frames, `MULTI`, `INTRO` and `EXIT` among them, takes its glyphs from the frames of the first entry of `anims/hattfont12.gaf` (the small font: `anims/hattfont11.gaf`): the glyph table of that GAF file (`kit:docs/files-gate.md`, "GAF") gives each frame's width, height and x and y offsets, and every width and offset of a string follows from those entries as for `SINGLE` (7.A.3; kit 4.3.2).
- **The other formats of the install.** The layouts of the GAF files (the entries, the frames, their offsets and rows) and of the TDF files (the `.GUI` layouts and the side data) are the kit's: `kit:docs/files-gate.md`, section "COB, GAF and 3DO", paragraph "GAF", and section "Running a loader", paragraph "The TDF reading"; the interface spec's 4.2 says that a module reads them as the game data holds them, and these are the layouts. The FNT layout is 4.A.5.4's.

##### 4.A.5.4 The FNT files

The screens of this spec that draw or measure a string of a FNT font read it from these files of the game's data:
`fonts/smlfont.FNT`, `fonts/armfont.FNT` and `fonts/corefont.FNT` (the fonts that gadgets of the briefing screen, 4.B, and
of the mission briefing dialog, 4.D.8, select), `fonts/comix.fnt` (the frontend's current FNT font: the message box, 4.F.9, and the
`Click to continue.` lines) and `fonts/console.fnt` (a side's panel font, the current font after some matches, 4.F.9). None
of the stored frames 1 to 275 holds a `text` item. The layout of a file:

| Bytes | Meaning |
| --- | --- |
| 0 | the line height of the font, unsigned |
| 1 and 2 | not read by the module |
| 3 | `first`, the code of the first character of the table, unsigned |
| from 4 | a table of 16-bit little-endian offsets from the start of the file, one for each character code from `first` to 255: the entry of the code c is at byte 4 + 2 (c - `first`). An offset of 0: the character has no glyph |
| at a glyph's offset | one byte, the glyph's width in pixels; the glyph's rows follow |

The **width of a string** in a FNT font is the sum of the glyph widths of its characters up to its end or its first line
feed; a character below `first`, or without a glyph, adds 0.

#### 4.A.6 The loading screen and the match start

A match is started by the skirmish screens (their own chapter): when its Start button is selected the frame of the selection (frame 273) is:
the redraw and the release of the screen's own layer, the layer's close (`blit screen 0 0 640 480 SAVE%20UNDER 0 0`), then a **blank** (`clear screen 0 0 640 480 0`) as the frame's last item. `StartMatch` is called in that frame with the match the
screens set up. The frame's palette is the game palette (4.A.1.5) and its cursor line is the hourglass. The sound of the button's release (`BIGBUTTON`) is counted in that frame.

A match started by the **campaign briefing** (its `Start`, 4.B.6.4 and 4.B.9) differs in three points, and has one frame more: the release frame (frame 159 of `frontend-endmission`) holds the briefing's last redraw and the released `Start` and ends with the blank, under the briefing's palette; `StartMatch` is called before the load's frame (the module calls it in the next frame, 160, which holds the layer's close and a second blank, under the game palette; the frame of the call is not observable, only that the call comes before the load's frame and that its setup equals the stored one); the load's frame is 161, the light bars 162 and the first frame with a view 163 (4.A.6.2, "The frames of a campaign start").

##### 4.A.6.1 The result of `StartMatch`

The module goes on to the loading frames below after the Start click and does not examine the result of `StartMatch` (4.C.7, "The result of `StartMatch`"). What follows a refusal in a live host is Unrecorded: the module goes on as if the match had started.

##### 4.A.6.2 The frames after the Start frame

- **Frame 273** (the Start frame): ends with the blank as above. `fc` 206 in `frontend-skirmish`: items 0 to 196 are the blit of the layer and the redraw of 196 items (4.C.1, "The frames while the screen is open": the stage `Circular`, no help text, `Start` drawn pressed in its place), 197 to 203 the released `Start` button (`BUTTONS0:24`, its five glyphs and its underline), 204 the close and 205 the blank.
- **Frame 274**, the loading's second frame (the second frame of every stored scenario's loading) and, in `frontend-skirmish`, the load's frame (section 2): `StopAll()` is made in it (the sound spec 4.8: the one stop of the match load; counted in frame 274). Items, in the list's order (`fc` 7), in this order:
  1. `pixels RADAR%20MAPPED`, a minimap item (below);
  2. `pixels bitmaps\loadgame2bg.PCX 0 0 640 480 @bitmaps\loadgame2bg.PCX:640x480:<HB>`: the backdrop `loadgame2bg` decoded through the cache without blank, palette or backdrop (4.A.5.1);
  3. `pixels RADAR%20PICTURE`, a minimap item;
  4. `pixels RADAR%20FINAL`, a minimap item;
  5. `pixels <prefix>MAIN2.GUI 0 0 128 352 @<prefix>MAIN2.GUI:128x352:<HB>`: the side's layout layer `<prefix>MAIN2.GUI` (prefix `ARM` or
     `COR` of the viewer's side, below; interface spec 4.4; 128 by 352) as its full draw leaves it: the layer's 128 by 352 target, whose
     pixels start all 0, with frame 0 of the entry named by the layer's `panel` key (`ARMPAN2` or `CORPAN2` of `anims/commongui.gaf`)
     drawn over it. Each of those frames is 128 by 352, has offsets 0 0 and no pixel of its transparent index (9), so the target's
     pixels are the frame's, and HB of the 128 by 352 bytes is `471347fa79a62c47` (Arm) or `447cac27febf6beb` (Core); the box is the
     whole 128 by 352;
  6. **only in a menus session:** `sprite <prefix>MAIN2.GUI 0 0 128 352 anims/commongui.gaf:<prefix>PAN2:0 0 0`, the one redraw of the new
     top layer at the update of this frame (the kit's changed flag, interface spec 4.3.13 step 5, is set in this frame and clear again
     after it);
  7. `clear screen 0 0 640 480 0`, the frame's last item.
- **The order of items 3 and 4** (a kit gap, section 2, "Kit gaps"). No input of the module shows the order of the two `pixels` items in the list, so it is a recorded fact of the stored sessions, and the module's rule below is a rule that reproduces them, a fit and not a derived behaviour. The stored cases are:
  - `RADAR PICTURE` then `RADAR FINAL` (the first order): `frontend-skirmish` frame 274 (and in the two scenarios that share its first frames, `frontend-still-mouse` and `frontend-endgame`), `frontend-endmission` frame 161, and frame 2 of each of the 54 stored lists of the scenarios that start in a match (`kit:reference/displaylists`);
  - `RADAR FINAL` then `RADAR PICTURE` (the second order): `frontend-menu-settings` frame 832 only:
  `pixels RADAR%20MAPPED`, `pixels bitmaps\loadgame2bg.PCX ...`, `pixels RADAR%20FINAL 93 0 116 16 ...`, `pixels RADAR%20PICTURE 0 0 126 71 ...`, `pixels ARMMAIN2.GUI 0 0 128 352 ...`, `sprite ARMMAIN2.GUI ...`, the blank.

  The module calls `Pixels` for the two in the second order when the session has opened the options panel (4.D.3) before the match, and in the first order otherwise. Any other history is `(Unrecorded)` and the module takes the first order. The session of the second case differs from the first in more than the panel: it also opened the new game screen three times (frames 290, 410 and 578) and the skirmish screen twice (frames 494 and 662), and the last of them started the match, so the stored data do not say which of these decides the order.
- **The minimap items of the load's frame** (items 1, 3 and 4; in a session that starts in a match, the load's frame is
  frame 2). The frame has no view: the interface spec's `mapWidth` and `mapHeight` are the width and the height at the head of the
  `SIM_EVENT_RADAR_MAPPED` snapshot, and GW and GH are half of each, rounded down. Nothing is selected or hovered, and the blink is off. The module makes them by the minimap rules of the battle spec (its 4.E.9 to 4.E.14, to which the interface spec's 4.6 points: the three targets, the map's
  picture, the seen picture, the composition and the load's items). What 4.E.14 says of the load's frame (frame 2 of a session that starts in a match) holds
  for the load's frame, in `frontend-skirmish` frame 274, with that frame's events and `radar` snapshots (section 2). The map
  is the match's (in a menus session, that of the setup, 4.C.7; under game type 1 the loaded mission's file, whose name the module kept from the start branch, 4.B.9, and not the record's `map`).
  - `RADAR MAPPED` is rewritten from the snapshot of each `SIM_EVENT_RADAR_MAPPED` of the frame, in the events' order (the item shows the surface after the last): with P the map picture's pixel
    and G the gray table, a cell byte 0 gives colour 0, a cell byte 1 gives P and a cell byte 2 gives G(P) (0 is a hidden cell, 1 a cell in sight now and 2 a cell mapped and out of sight, as `kit:docs/sim-events.md` says of `SIM_EVENT_RADAR_MAPPED`).
  - `RADAR FINAL` is composed once for each `SIM_EVENT_RADAR_UNITS` of the frame, from its snapshot, in the events' order, over the `RADAR MAPPED` surface as it stands at that event; the item shows the last composition.
    `frontend-skirmish` has two, with equal snapshots. **`frontend-endmission`'s load frame (161) has four radar events**: `SIM_EVENT_RADAR_MAPPED` (6312 bytes, every cell 0), `SIM_EVENT_RADAR_UNITS` (8 bytes: no unit), `SIM_EVENT_RADAR_UNITS` (728 bytes: the mission's units) and a second `SIM_EVENT_RADAR_MAPPED` (590 cells in sight). This is the case of the battle spec's 4.E.14 that follows the units with a mapped event, and the items of the load are: `RADAR MAPPED` from the **last** mapped event (`pixels RADAR%20MAPPED 37 17 77 119`, 40 by 102), `RADAR FINAL` from the **last** units event composed over the surface of the **first** mapped event (all 0 then), so it holds the units' marks alone (`pixels RADAR%20FINAL 44 27 69 116`, 25 by 89), and `RADAR PICTURE` from the mission's map (4.B.9, `pixels RADAR%20PICTURE 0 0 101 126`).
  - The compositions and the rewrite make no items of their own. Each of the three targets gives at most one `pixels` item
    in the frame: its content after all of the above against the all-zero target of its making. A target with no differing
    pixel gives none.
  - The values of the three items of `frontend-skirmish` are in 7.A.8.
- **Frame 275**, the third loading frame (`fc` 4): the light bars of interface spec 4.5, "The light bars":
  `clear screen 0 0 640 480 0` and three sprites of the viewer's side, the last of them the frame's last item:
  - Arm: `sprite screen 129 0 640 32 anims/armint.gaf:PANELTOP:0 130 0`, `sprite screen 129 448 640 480 anims/armint.gaf:PANELBOT:0 129 415`,
    `sprite screen 0 0 129 480 anims/armint.gaf:PANELSIDE:0 0 0`;
  - Core: `sprite screen 129 0 640 32 anims/corint.gaf:PANELTOP:0 98 39`, `sprite screen 129 448 640 480 anims/corint.gaf:PANELBOT:0 129 448`,
    `sprite screen 0 0 129 480 anims/corint.gaf:PANELSIDE:0 58 56`.
- **The viewer's side** (item 5 above and frame 275). In a menus session it is the `side` of `players[localPlayer]` in the module's last
  `StartMatch` record (4.C.7); in `frontend-skirmish`, in `frontend-endgame` and in `frontend-still-mouse` that is `ARM`. For a campaign mission (game type 1, whose record has no player, 4.B.9) it is the session side (4.B.3: 0, `ARM` in `frontend-endmission`). In a session that starts in a match
  (a scenario that starts in its match, a saved game included) it is `PresentationLoad.side`, the viewer's position in the game's side data (0 Arm, 1 Core; section 2,
  "What the frontend reads"), which `Load` gives (no input of frames 1 to 3 holds it; the view is null up to frame 3). Side 0 is the prefix `ARM` and `armint.gaf`,
  side 1 the prefix `COR` and `corint.gaf` (the interface spec's 4.4 (its list of words) and 4.5, which also say what the other sides of the side data give); the kit's recordings
  have only these two (13 start with side 1, the 10 of the frame-3 list below and `view-acid-plants`, `view-mars-burn` and `view-steps`).
- **Frame 276**, the first frame with a view: `matchEvent` `PRESENTATION_MATCH_LOADED`, tick 1, steps 1 (the battle spec and the interface spec).
- **The frames of a campaign start** (`frontend-endmission`, frames 159 to 163; the briefing's `Start` is released in frame 159):
  - **Frame 159** (the release frame, 4.B.6.4): the briefing's redraw without the rules of 4.B.8, then the released `Start` button, then `clear screen 0 0 640 480 0` (`fc` 52). The frame's palette is still the **briefing picture's** (HB `1931539588da8b6f`, 4.B.6.2 step 2): it is not restored here. The cursor line is the hourglass. The sounds `BIGBUTTON` and then `StopStream` are made in it.
  - **Frame 160**: `blit screen 0 0 640 480 SAVE%20UNDER#2 0 0` (the layer's close), `clear screen 0 0 640 480 0` (`fc` 2). The palette is the game palette (HB `28d82e7e3b99a38e`, 4.A.1.5): the module sets it in this frame, with `Palette`. The module calls `StartMatch` in this frame (4.B.9); the stored data show only that the call comes before frame 161 and that its setup equals the stored one, not the frame of the call. The frame holds no `pixels` item.
  - **Frame 161**, the load's frame, as frame 274 above (items 1 to 7: `RADAR%20MAPPED`, `loadgame2bg`, `RADAR%20PICTURE`, `RADAR%20FINAL`, `ARMMAIN2.GUI`, its sprite, the blank; `fc` 7), with `StopAll()` made in it, its four radar events (4.A.6.2 above) and the match's map being the mission's (4.B.9: the minimap items are made from the mission's file).
  - **Frame 162**, the light bars, as frame 275 above (`clear` and three sprites, the viewer's side being the session side, 4.B.3).
  - **Frame 163**, the first frame with a view: `matchEvent` `PRESENTATION_MATCH_LOADED`, tick 1, steps 1.
  The cursor line is the hourglass from frame 159 to frame 163 (at the pointer, 547 447 in the stored run), as the hourglass stays in frames 273 to 276.

The palette is the game palette in frames 273 to 276; the cursor line is the hourglass in all four (4.A.2.1: the `Start` release of frame 273, then frames with no update that finds the pointer), at the pointer (550 445 in `frontend-skirmish`; in `frontend-still-mouse` 550 445 in frames 273 and 274 and 385 155 from frame 275, after the move of that frame).
**The loading of every other recording** (the first three frames of `kit:reference/presentation/<scenario>/scopes.txt.xz`; the kit holds a recording of every scenario, 152 directories of `kit:reference/presentation`, 149 of them with the loading in frames 1 to 3) is the same without the menu items
(`PresentationLoad.side` gives the side, above; a Core viewer's frame 2 has `pixels CORMAIN2.GUI 0 0 128 352 @CORMAIN2.GUI:128x352:447cac27febf6beb` as its fifth item, `orders-air-fights`):
frame 1 is the `clear` alone (the digest `fa6341a9644554aa` in the 149: its frame line carries the palette `palettes/PALETTE.PAL` (HB `28d82e7e3b99a38e`) and its cursor line is `anims/cursors.gaf:cursorhourglass 320 240`;
the frame 1 of `frontend-skirmish`, of `frontend-endgame` and of `frontend-still-mouse` is the main menu's, which has the all-zero palette (HB `8421ae126c7ced25`) and `cursornormal 320 240`, which makes its digest `2f994ad03f3ef83f`, and both digests are HB of the frame line, the `clear` and the cursor line, 4.A.1.3);
frame 2 is the load's frame: its `pixels` items and the `clear` (`fc` 6 in 145 of the 149; the `RADAR` pictures depend on the map and on the load's snapshots; the other four are the saved games, below); frame 3 is the light bars (4 items).
The digest of frame 3 is `3976862d1e199a9a` in 132 recordings (side 0, tick 0), `78a12a5bfca74b2e` in the 13 with a Core viewer (side 1, tick 0;
`duel-coast-to-coast`, `duel-pass-dark`, `orders-air-fights`, `orders-air-repair`, `orders-attack-nomove-range`, `quad-two-continents`,
`six-painted-desert`, `ten-ring-atoll`, `trio-etorrep-glacier`, `ui-antinuke-range`, `view-acid-plants`, `view-mars-burn`, `view-steps`), and for the four that start in a saved game (side 0; frames 2 and 3 have the saved game's tick and
frame 1 has tick 0) `c3c2e4d34e3cc8d9` in `load-midgame` (tick 900), `8421598916dc9371` in `load-targets` (150) and `856f44f546990271` in `load-camera` and in `load-input` (100, the same saved game). The tick is in the frame line, and the light bars do not depend on it.

A saved game's frame 2 (`load-midgame`, `load-targets`, `load-camera`, `load-input`) holds 5 items (`fc` 5): the `pixels` items of `loadgame2bg`, `RADAR PICTURE`, `RADAR FINAL` and `ARMMAIN2.GUI`, then the `clear`; there is no `RADAR MAPPED` item. Its `SIM_EVENT_RADAR_MAPPED` snapshot has every cell byte 0, so `RADAR MAPPED`
differs in no pixel from its all-zero making and gives no item; the frame's first `SIM_EVENT_RADAR_UNITS` snapshot holds no unit (8 bytes), and the last one, taken after the saved game is loaded (section 2, "What the frontend reads"),
holds the restored units, so that composing each snapshot in order (the rules above) gives `RADAR FINAL` the pixels it shows: in `load-camera` and in `load-input` `pixels RADAR%20FINAL 18 7 22 11 @RADAR%20FINAL:4x4:4dc5cb0be36680b2`. The frames of `load-input` after frame 3 have a view (frame 4 is the first, tick 101, with `matchEvent` `PRESENTATION_MATCH_LOADED`, and the in-game options menu opens in its first frames): they are the interface spec's, this part draws nothing in them, and no frame of the recording after frame 3 has an item of the `frontend` scope.

##### 4.A.6.3 After `StartMatch`

The module makes no call to load the match after `StartMatch`: it draws frames 274 and 275 as above and treats the first frame with a view and `matchEvent` `PRESENTATION_MATCH_LOADED` (frame 276) as the match's (interface spec 4.1, "The first frames"). No recording holds a loading screen with progress bars and the map's name (the bars `Textures`, `Terrain`, `Units`, `Animation`, `3D Data`, `Explosions`, and `Map: <name>`). Unrecorded.

##### 4.A.6.4 The view-stream draws of a match the menus start

In a match that the menus started, the module makes **two draws of the view stream** after everything that the match's
first frame with a view draws, after its `View` call for tick 1 (frame 276 of `frontend-skirmish`, frame 163 of `frontend-endmission`). They count into the
`View` call of the next tick (`2 view 945` in `frontend-skirmish` and in `frontend-still-mouse`, two more than the 943 of tick 1, and `2 view 865` in `frontend-endgame`, two more than its 863; `kit:docs/presentation-gate.md`, "The view
stream of `frontend-skirmish`"). In 3.1c their values only choose music tracks; the interface has no music call, so the
module only advances the stream (since interface 1.18 they are the music part's two picks, with their requests: `SetCategory(0, 0)` and two `PlayTrack`, first in the frame after the load's frame, `specs/presentation-music.md`, 4.4, 4.6 and example 1). They are made once for each match the menus start, the session's later ones
included. A session that starts in a match makes none for that match; a match that its menus start afterwards has them.

Their count goes by the play order option (4.D.2): 2 with play order 4 (custom, the default), as recorded; 1 with play order 2 (random);
none with play order 1 (play all) or 3 (repeat). The CD music option, off or on, changes none of these counts. (Play orders 1 to 3:
Unrecorded.) What 3.1c draws when the disc holds no audio track, or when a track is found playing, is Unrecorded: the interface shows the
module neither, and the module goes by a disc with audio tracks and no track found playing (a choice of this spec).

#### 4.A.7 The end of a match

On the frame whose `matchEvent` is `PRESENTATION_MATCH_ENDED` the match is over for the module: the next frames have a null `view` and are frontend frames, drawn in the same session (no `Load`, no `Shutdown`). The module's state outlives the match: the view stream and its count, the sound options, the interface type, the picture cache (empty since the match loaded),
the colour table and palette of the game. The first screens after a match are the end-of-game screens (the fade, then for a won campaign mission with a glamour picture the glamour screen, then the statistics screen and the outcome pictures, with their bars and sounds; chapter 4.F), whose `MainMenu` button leads back to the main menu through 4.A.3.6 (a `BIGBUTTON` sound, the hourglass, the cursor overlay on).
A test-mode run goes on after the frame that has `ENDED` only when its scenario has `after_end` (section 2, "After a match"): `frontend-endgame` plays 126 frames after it (frames 306 to 431: the fade, the end mission screen, the click on `Main Menu` and the main menu again; 4.F.0 lists them by frame),
`frontend-endmission` (a campaign mission won with the console's `+iwin` at tick 30) 269 frames after it (frames 193 to 461: the fade, the glamour screen, the end mission screen, the briefing of the next mission and the way back to the end mission screen, a click on `Difficulty`, the click on `Main Menu` and the main menu again; 4.F.0 lists them by frame),
`endgame-army` 3 and `view-victory` and `view-defeat` 11 each (the first frames of the fade, known by count and digest: 4.F.0). A run without `after_end` stops at the tick that ends the match and has no frame after it. What the module does in the `ENDED` frame and after it is chapter 4.F's (4.F.1).

### 4.B The single player menu, the campaign screens and the mission briefing

#### 4.B.1 The screens of this chapter and how they follow each other

This chapter owns four screens, in the order the player meets them:

| Screen | Layer file | Opened from | Left by | Stored scenario |
| --- | --- | --- | --- | --- |
| the single player menu | `SINGLE.GUI` | the main menu's SINGLE button (4.A) | SKIRMISH (4.C), NEW CAMPAIGN or the any-mission button (the new game screen), PREVIOUS MENU (the main menu, 4.A), LOAD GAME and OPTIONS (screens of other chapters, opened over it) | `frontend-skirmish`, frames 23 to 73 |
| the new game screen | `NEWGAME.GUI` | the single player menu | START (the briefing), PREVIOUS MENU (the single player menu) | `frontend-endmission`, frames 56 to 97 (START); `frontend-menu-settings`, frames 290 to 367, 410 to 451 and 578 to 619 (side, difficulty, PREVIOUS MENU) |
| the mission briefing | `MSNBRIEF.GUI` | the new game screen's START, or the end mission screen's Start (4.F.7) | START (the match), PREVIOUS (the screen it was opened from: the end mission screen, recorded in frames 343 to 350 of `frontend-endmission`; the new game screen: no recording) | `frontend-endmission`, frames 97 to 159 (and the next mission's briefing after the match, 4.F) |
| the campaign's start | no layer | the briefing's START | the loading screen (4.A) | `frontend-endmission`, frames 159 to 163 (4.B.9, 4.A.6.2) |

Words used here (the others are the widget kit's, the interface spec, section 4.3, and the display log's):

- **The session values** are kept by the module for the whole session (4.B.3): the **side** (0 Arm, 1 Core), the
  **difficulty** (0 Easy, 1 Medium, 2 Hard) and the **any-mission flag**.
- **A control "closes the layer"** when the screen's rule for it does not clear the selected gadget: the
  widget kit then closes the top layer after the rule has run (4.3.4, 4.3.13 step 9); a control "keeps the layer" when the
  rule clears the selected gadget (the hot gadget becomes none) and the kit closes nothing. When the layer closes, the
  screen's rule runs once more with no selected gadget (4.3.13 step 9); this chapter says what, if anything, that run does.
- **Cursor line.** The frontend's cursor has two pictures: `anims/cursors.gaf:cursornormal` and
  `anims/cursors.gaf:cursorhourglass`. The cursor line of a frame (interface spec, 4.1 step 7, and
  display log, "Frames") names the picture shown at the end of the frame's draws. Which picture a frame shows
  is 4.A.2.1's one rule; "the cursor shows the hourglass" in this chapter means that rule's picture for the frame.
- **The menu clock.** The kit's menu clock (4.3.13 step 1) advances 33 ms for each frame drawn (a frame ends with its flip, and a
  frame of the frontend is one flip). A read made while frame f is being drawn sees the 33 ms of the f − 1 frames before it, so the **menu tick**
  (written T below) is the number of whole thirtieths of a second in 33 (f − 1) ms: T(f) = floor(33 × (f − 1) × 30 / 1000), which is
  floor(99 × (f − 1) / 100), an unsigned 32-bit integer (frame 1 has T 0, frame 2 has T 0, frame 3 has T 1, frame 101 has T 99). This is the clock of the kit's three timers
  (`kit:docs/display-log.md`, "Three timers of the interface"), of the widgets' update in a frame with no view (interface spec 4.3.13 step 1) and of the end screens (4.F.4,
  whose fades and bars are recorded to this formula in `frontend-endgame`, frames 306 to 421). Every timed rule of the frontend that this spec states
  reads it: the briefing's panorama and planet (4.B.8), the flash of the side buttons (4.B.5.6), the room's and the restrictions' clocks (4.G); **not** the briefing's blink words, which read the frame's tick (4.B.7.3). No stored frame of the menus before the match
  in `frontend-skirmish` and `frontend-still-mouse` holds a time-driven item (the sparks of the main menu step once for each update, and no button there flashes), so frames 1 to 275 of those two do not judge the formula; the recorded frames that do are the end screens' and the briefing's (`frontend-endmission`, frames 98 to 158, whose panorama scroll and planet index follow the formula: 4.B.8, example B-E9).
- **A frame flip.** Some openers end the frame they run in by blanking the screen: they draw one `clear screen 0 0 640 480 0` item
  (target `screen`) and the frame ends there, with its cursor line; the rest of the opening is the next frame's. The
  openers of this chapter that do so are said to **blank the screen** (4.B.2.2, 4.B.5, 4.B.9). A **menu frame** that
  does not blank the screen is the steady frame of 4.B.2.3: it ends after the layer's own redraw.

#### 4.B.2 The single player menu (`SINGLE.GUI`)

##### 4.B.2.1 The layer file and its gadgets

`guis/SINGLE.GUI` (found in the game's data, 4.2 of the interface spec) is a 640 by 480 panel at (0, 0) with no
`panel` name (so its background is the common archive's `BackTile` tiling, 4.3.6) and the `defaultfocus` gadget
`NewCamp`; it has no `crdefault` and no `escdefault`, so the Enter gadget is none and the Escape gadget is `PrevMenu`
(its name begins with `PREV`, 4.3.3 step 5). Its panel archive is `anims/single.gaf`, which holds only the entry
`AnyMsn` (5 frames of 48 by 44). The gadgets, in file order (all buttons, `attribs` 2 = text centred, `colorf` 15):

| # | Name | x | y | w | h | Text | Active in the file |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `NewCamp` | 447 | 136 | 118 | 18 | `New Campaign` | 1 |
| 2 | `LoadGame` | 447 | 262 | 118 | 18 | `Load Game` | 1 |
| 3 | `Skirmish` | 447 | 178 | 118 | 18 | `Skirmish` | 1 |
| 4 | `PrevMenu` | 447 | 346 | 118 | 18 | `Previous Menu` | 1 |
| 5 | `AnyMsn` | 483 | 292 | 47 | 42 | (none; `attribs` 1026) | 0 |
| 6 | `Options` | 447 | 220 | 118 | 18 | `Options` | 1 |

The texts are shown as the file spells them (the language table maps them to themselves in English; the stored runs are English).
Layout (4.3.3) gives every text button the generic entry `BUTTONS0` of `anims/commongui.gaf`: its frame base is 8 (the
frame 8 is 120 by 20, the nearest to 118 by 18 of frames 0, 4, 8, ...), so each button is **120 by 20**
and its gadget rectangle runs (x, y) to (x + 119, y + 19). The quick keys are `N`, `L`, `S`, `P` and `O` (4.3.11: the first character of each text);
`AnyMsn` has none. `AnyMsn` is drawn only while active (4.B.2.6), as a button of the entry `AnyMsn` of
`anims/single.gaf` (frame 0 when released, 1 when pressed).

##### 4.B.2.2 Opening the screen (frames 23 and 24 of `frontend-skirmish`)

The screen opens in the frame that holds the release on the main menu's SINGLE button (4.A: frame 23), and the cursor line of that frame is the hourglass (4.A.2.1). In that frame, after the main menu's own items (the last of them is the main menu's
close, `blit screen 0 0 640 480 SAVE%20UNDER 0 0`), the module makes these items, in this order:

1. The kit's full draw of the new layer (4.3.5): `blit SINGLE.GUI 0 0 640 480 screen 0 0` and
   `blit SAVE%20UNDER#2 0 0 640 480 SINGLE.GUI 0 0` (the targets `SINGLE.GUI` and `SAVE UNDER`, 640 by 480, are created; the main menu's save-under, read by the close's `blit` and freed earlier in this frame, still holds the name, so this one is `#2` in the list, 4.A.1.1, the save-under names).
2. The background: the nine-part tiling of `BackTile` (4.3.6) over 640 by 480. The tile is 64 by 64, the rows start at y 0, 64, ..., 384
   and a last row at y 416; the row bases are 0, 3, 3, 3, 3, 3, 3 and 6; the columns are at x 0, 64, ..., 512 and a last at 576, with frame
   offsets 0, 1 (eight times) and 2. Example in 4.B.7.
3. The gadgets in file order, the active ones only (`NewCamp`, `LoadGame`, `Skirmish`, `PrevMenu`, `Options`), each as a released
   text button (4.3.7, 4.B.2.3).
4. The selection box around the **panel**: the layer's current gadget is the panel itself during this draw (4.3.3 step 4;
   key commands are on in the frontend), so six `outline_lit` items over the whole target, `outline_lit SINGLE.GUI 0 0 640 480 -k -k (639+k) (479+k) r`
   for k = 1 to 6 with r = 31, 28, 24, 19, 13, 6 (the area is the target, the fields are as the log writes them:
   `-1 -1 640 480 31` down to `-6 -6 645 485 6`).
5. Then the module **blanks the screen**: `clear screen 0 0 640 480 0`. The frame ends; its cursor line is
   `cursor anims/cursors.gaf:cursorhourglass 188 402` (the pointer where the click left it).

The next frame (24), which holds the rest of the opening, has these items in this order:

1. The picture of the screen: the module makes the picture `bitmaps\singlebg.PCX` of the file `bitmaps/singlebg.PCX` (a 640 by 480 PCX, 256 colours)
   and the item `pixels bitmaps\singlebg.PCX 0 0 640 480 @bitmaps\singlebg.PCX:640x480:<HB>`, where `<HB>` is
   `HB` (`kit:docs/trace-format.md`, section 3) of the 307,200 palette indices row by row (here `eb879bc57f8f1697`). The same picture is the
   layer's **backing picture**: every redraw of the layer begins with it (item 2). The screen's palette is not changed (the PCX's palette is not used).
   This `pixels` is the first item of frame 24.
2. A redraw of the layer (4.3.5): `blit SINGLE.GUI 0 0 640 480 bitmaps\singlebg.PCX 0 0`, then the five buttons in file order, then the selection
   box around the current gadget, **`NewCamp`** (the `defaultfocus` gadget): the six `outline_lit` items grown by 1 to 6 around the gadget rectangle
   (447, 136) to (566, 155), `outline_lit SINGLE.GUI 446 135 568 157 446 135 567 156 31` to `441 130 573 162 441 130 572 161 6`.
3. The layer's blit to the screen and the update's redraw (the changed flag is set by the selection box): `blit screen 0 0 640 480 SINGLE.GUI 0 0`, then
   the redraw of item 2 again.
4. The cursor line, `cursor anims/cursors.gaf:cursornormal 188 402`: the cursor is normal (4.A.2.1).

The opener also sets the layer's keyboard mode on (4.3.10), arms the layer's text rule (the any-mission toggle, 4.B.2.6) and activates `AnyMsn` when the any-mission flag is set (4.B.2.6).
None of these draws anything but `AnyMsn`.

##### 4.B.2.3 A steady frame (frames 25 to 71)

Every frame from 25 on, while nothing is pressed, holds exactly these items in this order
(`frontend-skirmish` frames 25 to 71: `fc` 64):

1. `blit screen 0 0 640 480 SINGLE.GUI 0 0` (the dirty layer is copied to the screen, 4.3.5).
2. `blit SINGLE.GUI 0 0 640 480 bitmaps\singlebg.PCX 0 0` (the redraw begins with the backing picture).
3. For each of `NewCamp`, `LoadGame`, `Skirmish`, `PrevMenu`, `Options` in this order, a released text button (4.3.7):
   - `sprite SINGLE.GUI x y x+120 y+20 anims/commongui.gaf:BUTTONS0:8:0,0 x y`;
   - the text in the font `anims/hattfont12.gaf`, drawn as the kit draws a centred button's text with a quick key: with W the width of the
     whole text, the text's first pixel is at **x_t = floor((x + 119 - W - x) / 2) + x + 1 = floor((119 - W) / 2) + x + 1** and its top at
     **y_t = floor((y + 19 - 14 - y) / 2) + y = y + 2** (LH = 14); the part of the text before the key character (none here: the key is the first
     character), the key character, a `line` under the key character, then the rest, each letter a `sprite` of its glyph with its origin at
     (x_t plus the widths of the glyphs before it, y_t), spaces drawn as nothing but advancing x;
   - the underline is `line SINGLE.GUI xk (y_t+13) xk2 (y_t+14) xk (y_t+13) (xk2-1) (y_t+13) 2`, where xk and xk2 are the left and right edge of the key
     character's glyph.
   The five texts give (x_t, y_t): `New Campaign` (W 92) 461, 138; `Load Game` (66) 474, 264; `Skirmish` (58) 478, 180; `Previous Menu` (96) 459, 348;
   `Options` (49) 483, 222. The glyph item for a character c at (gx, gy) is `sprite SINGLE.GUI gx-xo gy-yo gx-xo+w gy-yo+h
   anims/hattfont12.gaf:Haettenschweiler%20(120):<c>:<xo>,<yo> gx gy`, with w, h, xo and the GAF frame's y offset read from frame c of the first entry
   of `anims/hattfont12.gaf` and yo = (that y offset) minus the height of frame 73 (12): for `N` (frame 78) w 8, h 12, xo 0, yo -1
   (`sprite SINGLE.GUI 461 139 469 151 anims/hattfont12.gaf:Haettenschweiler%20(120):78:0,-1 461 138`), for a lower case letter such as `e` (frame 101) w 7, h 10, xo 0, yo -3.
4. The selection box around `NewCamp` (item 2 of 4.B.2.2's second frame): six `outline_lit` items.
5. The cursor line: `cursor anims/cursors.gaf:cursornormal <pointer x> <pointer y>`.

A mouse move changes only the cursor line (frame 71 moves the pointer to (506, 187): `cursor ... 506 187`). Nothing else changes: the buttons have no hover
picture.

##### 4.B.2.4 The controls

A control acts when it is selected (4.3.7: a release inside its rectangle after a press inside it, or a key command of 4.3.10) and the layer is
the top layer. Every sound is a request `Play` of the sound table's entry (the interface spec's sound part, 4.8 "The menus' sounds"; volume -585, no position),
the entry looked up by the name in the first column (case does not matter) and logged as the table spells it.

| Gadget | Sound (logged name) | Cursor line of the release's frame | The layer | What follows |
| --- | --- | --- | --- | --- |
| `NewCamp` | `BigButton` (`BIGBUTTON`) | 4.A.2.1's release table and exception | closes | the new game screen, 4.B.5, opened as its any-mission variant (quirk B-Q1) |
| `LoadGame` | `BigButton` (`BIGBUTTON`) | 4.A.2.1 (Unrecorded) | kept | the saved-game screen opens over this layer (its own chapter); the selection is cleared |
| `Skirmish` | `skirmish` (`SKIRMISH`) | 4.A.2.1's release table | closes | the skirmish menu (4.C), see 4.B.2.5 |
| `Options` | `options` (`OPTIONS`) | 4.A.2.1's release table | kept | the options panel opens over this layer (its own chapter) |
| `PrevMenu` | `Previous` (`PREVIOUS`) | 4.A.2.1 (Unrecorded) | closes | the main menu (4.A) |
| `AnyMsn` | `bigButton` (`BIGBUTTON`) | 4.A.2.1 (Unrecorded) | closes | the new game screen as for `NewCamp` |

For `LoadGame` and `Options` the order is: the sound, the cursor, then the other screen opens. No other gadget exists; any other
selection (a key command that selects nothing) keeps the layer. The Escape key selects `PrevMenu`. There is no Enter gadget: Enter acts as
Space on the current gadget (4.3.10), so Enter on the current `NewCamp` selects it.

The run with no selected gadget does nothing.

##### 4.B.2.5 The click on SKIRMISH (frames 71 to 73)

The recorded click is the pointer move at frame 71 (to (506, 187)), the left press at frame 72 and the release at frame 73, all inside `Skirmish`
(rectangle (447, 178) to (566, 197)).

- Frame 71: the steady frame of 4.B.2.3 with the cursor line `cursornormal 506 187`.
- Frame 72 (the press): the steady items of 4.B.2.3 (items 1 to 4: the redraw with all five buttons released and the selection box around `NewCamp`), then the
  pressed `Skirmish` button drawn by the kit (4.3.7: `Skirmish` is pressed and drawn): `sprite SINGLE.GUI 447 178 567 198 anims/commongui.gaf:BUTTONS0:9:0,0 447 178`
  (frame base 8 plus status 1), the text one pixel right and down (x_t = 479, y_t = 181 here), the underline in colour 0:
  `line SINGLE.GUI 479 194 487 195 479 194 486 194 0`, then the cursor line.
- Frame 73 (the release): the redraw (`blit screen 0 0 640 480 SINGLE.GUI 0 0`, `blit SINGLE.GUI 0 0 640 480 bitmaps\singlebg.PCX 0 0`) with `Skirmish` still
  pressed at its place in file order (third), the selection box, and then the kit's release: `Skirmish` is drawn released again (the items of a released
  button, at the end of the list: `sprite ... BUTTONS0:8`, its text, its underline in colour 2). The control then acts (4.B.2.4): the sound request
  `SKIRMISH` is made in this frame (the first `SKIRMISH` line of the stored `sound.txt`, `0 play SKIRMISH -585 - - -`; the sound part's example 8 counts it in frame 73) and the cursor line
  of the frame is the hourglass (4.A.2.1). The layer closes: `blit screen 0 0 640 480 SAVE%20UNDER#2 0 0` (4.3.4; the save-under's name in the list is `SAVE%20UNDER#2`, and the module calls it `SAVE%20UNDER`, 4.A.1.1, the save-under names). The skirmish menu (4.C) then
  opens in the same frame and blanks the screen as its first act, `clear screen 0 0 640 480 0`, which ends frame 73 with the cursor line
  `cursor anims/cursors.gaf:cursorhourglass 506 187`. Frame 74 is the skirmish menu's.

The other controls that close the layer end the frame the same way when the screen they open blanks the screen first (the new game screen does, 4.B.5; the
main menu's opener is 4.A's). The frame of the release holds, after the control's own items, the kit's close item and then the opener's first items.

##### 4.B.2.6 The any-mission toggle

The layer's text rule is armed (the layer's record of its last 15 untaken keys, interface spec 4.3.10, "The layer's record of typed keys", in upper case, oldest first; a key that a quick key or a hot key then acts on is in the record too): after a key is added to the record, when the **last seven
keys** are `DRDEATH` the toggle runs; no other record changes it. On the toggle:

1. When the any-mission flag is 0: `AnyMsn` becomes active and the flag becomes 1; otherwise `AnyMsn` becomes inactive and the flag becomes 0.
2. The flag is saved to the settings (4.B.3) and the changed flag is set.

At the opening of the screen (4.B.2.2), `AnyMsn` is made active when the flag is 1. The letters of `DRDEATH` are not quick keys of this layer; they reach the record all the same as every key that no keyboard command takes does (a quick key's key enters it too).

#### 4.B.3 The session values and the slots the campaign screens use

The module keeps these in its own memory from `Load`, with these start values (the stored runs start with no saved settings):

| Value | Start | Who changes it |
| --- | --- | --- |
| side | 0 (Arm) | the new game screen's side controls (4.B.5.6); read when the screens open and by the briefing and the loading frames (4.A.6.2). Recorded: `frontend-menu-settings` presses `Core` in frame 330 (the radio button selects on the press, 4.B.5.6), leaves with `PrevMenu` (released in frame 367) and opens the screen again in frame 410, which draws side 1 |
| difficulty | 1 (Medium) | the new game screen's DIFFICULTY button; the skirmish menu sets and reads the same value (4.C: it opens with `difficulty` := the skirmish option, and a campaign started later uses the value it left). Recorded: one click in frame 349 makes it 2 (`Hard`), drawn again in frame 410; the match record's `difficulty` (4.B.9) is this value |
| any-mission flag | 0 | the toggle of 4.B.2.6 |
| campaign mission status | 25 entries, each 0x55, one entry of 0 after them | reset by the new game screen's START (4.B.5); read by the end-of-mission screens |
| saved side, saved difficulty | 0, 1 | written by the new game screen's START (the "save settings" of 4.B.5), by 4.C and by every other saving of the settings; read when the skirmish menu is entered, which sets side and difficulty from them |

The values are not persisted beyond the session; within a session they are the module's.

**The two slots.** The campaign screens treat slot 0 as the human and slot 1 as the computer: the chosen side for slot 0, the other side for slot 1, the colours 0 and 1. These values are not part of the record that 4.B.9 passes (every player of that record is open: the mission's file decides the slots), and no screen of this chapter shows them; the session side is what the load's frames read (4.A.6.2).

#### 4.B.4 What the campaign screens read from the game data

Every file is read through the read calls of the files service (`OpenRead`, `Close`, `Seek`, `Tell`, `Read`, `Length`, `LengthByName`, `ReadAt`, `MatchWildcard`, `FindFirst`, `FindNext`, `FindClose`, `CountDirectoryEntries`: `kit:docs/module-abi.md`, section 17), case-insensitively; a name is looked up first in the loose directory, then in the archives as 4.2 says.
A file **read whole** is opened with `OpenRead`, sized with `Length`, read with `Read` and closed with `Close`; a TDF is read whole and parsed as `kit:docs/files-gate.md`, "The TDF reading", says; a file that is missing or empty gives nothing.
**Languages:** the stored data and the kit are English; where the files service is also searched in `camps-<language>`, `maps-<language>` directories and for keys prefixed with the
language name, only the English forms are specified (**Unrecorded**).

##### 4.B.4.1 The campaign list

The names of the campaigns come from the search `FindFirst("camps\*.TDF", fd, -1, 1)`, `FindNext(handle, fd)` until it returns -1, `FindClose(handle)` (`fd` is the record of 4.C.5, "The map list": the attribute word at offset 0, the name at offset 20;
`state` -1 searches the disk and then, `recursive` being 1, the archives in search order). The entries come in the files service's listing order (the loose directory, then each archive in mount order, hidden duplicates left out, 4.2).
An entry whose name starts with `.` or whose attribute word is exactly 0x10 is left out. Each kept name is the entry's name **without its last extension**, then the names are **sorted by name without regard to case**
(a comparison of the names folded to lower case, byte by byte as unsigned values, ascending; a stable sort: names equal without regard to case keep their listing order).
The stock data lists 14 names (`Arm Campaign`, `Arm Campaign - Core Contingency ` (a trailing space is part of the name), `Battle Tactics - Arm Long`, `... Arm Medium`,
`... Arm Short`, `... Arm Very Short`, `... Core Long`, ..., `Core Campaign`, `Core Campaign - Core Contingency `, `EXAMPLE`, `Krogoth Encounter`).

The **campaign list for a side** is made from that list, by reading each campaign file `camps/<name>.tdf` in order (a TDF, 4.3.1's reader), taking its section `HEADER`
and its key `campaignside` (a string; missing is the empty string): the name is **kept** when `campaignside` equals the side's name in the side data
(`gamedata/sidedata.tdf`, the `name` key of the section `SIDE<n>`: `ARM`, `CORE`) or equals `ALL`, compared case-sensitively. A file without a section `HEADER` is skipped
(the scan goes on). **A campaign file that cannot be read** (empty or missing) is not kept, and neither is any name that sorts after it (quirk B-Q3). In the stock data every file reads, and the Arm list holds the names whose `campaignside` is `ARM`
(in sorted order: `Arm Campaign`, `Arm Campaign - Core Contingency `, the four `Battle Tactics - Arm ...`, `EXAMPLE`, `Krogoth Encounter`), the Core list those whose is `CORE`.

##### 4.B.4.2 The mission list of a campaign

A campaign file's missions are its sections `MISSION0`, `MISSION1`, ... , counted up from 0 until a section is missing (a gap ends the list). The **name of mission n** is the string key
`missionname` of the section `MISSION<n>` (English: the key as is); when the key is missing the name is `Error -- Unnamed Mission`. The list shows the names in order of n.
The key `missionfile` of the section is the mission's file `maps/<missionfile>` with its extension replaced by `.OTA` (`AC01.ota` gives `maps/AC01.OTA`), which the campaign's start and the briefing read (4.B.4.3).
Loading a campaign by name also loads its mission 0 (4.B.4.3), whose data the briefing then shows if the player starts without choosing.

##### 4.B.4.3 The mission file

The mission n of a campaign **loads** as follows. The data of the mission loaded before (the briefing text, the planet,
the wind range, the gravity) is discarded first; its narration and glamour sound names stay until a load reads the new `GlobalHeader`
(loading a campaign by name empties them before it loads mission 0). (Unrecorded.) The load **fails** when the section
`MISSION<n>` is missing, when its key `missionfile` is empty or missing, when `maps/<missionfile>` (extension `.OTA`) is
empty or missing, when that file has no section `GlobalHeader`, or when it has no usable schema section for the kind of game
(in this last case the values of the keys below have been read already). A failed load shows an error box of the host,
titled `Error`: it is no display item and no call of the interface, and the module shows nothing for it. A campaign file
that is missing or empty shows such a box too and leaves no campaign loaded (the mission list is empty). When mission 0
fails during the load of a campaign, the campaign stays loaded and its mission names are still listed. What the start
branch does after a failure is 4.B.5.8 step 4. (The success path is recorded: `frontend-endmission` loads `AC01` through the start branch and shows its briefing, frames 98 to 158, and again after the match, frames 325 to 343. Everything about a failed load is Unrecorded.)

| Key of `GlobalHeader` | Used for |
| --- | --- |
| `brief` | the briefing text `camps\briefs\<brief>.TXT` (read whole; none when the key is empty or the file is missing) |
| `narration` | the narration `camps\briefs\` and the key's value with its extension replaced by `.WAV` (none when the key is empty; the music spec owns the path's rules, 4.10, Unrecorded for a value with a `.`) |
| `glamoursound` | the end-of-mission glamour sound `camps\briefs\` and the key's value with its extension replaced by `.WAV` (the music spec owns the path's rules, 4.10) |
| `Planet` | the briefing's planet name (4.B.6.2); empty when missing |
| `minwindspeed`, `maxwindspeed` | the wind range of the briefing's information window (signed integers, 0 when missing) |
| `gravity` | the gravity shown (signed integer, 0 when missing) |
| `missiondescription`, `mapping`, `lineofsight`, `memory`, `numplayers`, `nomovie`, `UseOnlyUnits`, `glamour` | not used by the screens of this chapter |

The keys are read as TDF keys (case-insensitive, 4.3.1's reader). The rest of the file (the schemas, units, features, victory and defeat) belongs to the core's mission loader.

#### 4.B.5 The new game screen (`NEWGAME.GUI`)

##### 4.B.5.1 The two variants and which is reached

The screen has two **variants**: the **any-mission variant** (two lists: the campaigns and, under them, the missions of the selected campaign; the picture `bitmaps/playanygame4.PCX`) and
the **campaign variant** (one tall campaign list; the picture `bitmaps/newcampaign4.PCX` or, when `camps` holds two files or fewer, the **simplified layout** with no list and the picture `bitmaps/newcampaign4x.PCX`).
Both the NEW CAMPAIGN button and the any-mission button of the single player menu open the **any-mission variant** (quirk B-Q1; recorded: the click on NEW CAMPAIGN opens it in frame 56 of `frontend-endmission` and in frames 290, 410 and 578 of `frontend-menu-settings`); the campaign variant is opened only by the briefing's PREVIOUS
control when the match being set up came from the campaign variant, which never happens. The campaign variant is specified in 4.B.5.9 for completeness; no recording reaches it.

##### 4.B.5.2 The layer file and its gadgets

`guis/NEWGAME.GUI`: panel 640 by 480 at (0, 0), no `panel` name, `crdefault` `Start`, `escdefault` `PrevMenu`, no `defaultfocus`. Panel archive `anims/newgame.gaf`
(entries `Side0` and `Side1`, 4 frames of 160 by 160 each). The gadgets in file order:

| # | Name | Kind | x | y | w | h | `attribs` | Group | Text | Active in the file |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `PrevMenu` | button | 461 | 372 | 119 | 19 | 2 | 243 | `Previous Menu` | 1 |
| 2 | `Start` | button | 486 | 416 | 95 | 29 | 2 | 243 | `Start` | 1 |
| 3 | `Campaign` | list | 34 | 314 | 318 | 142 | 1 | 7 | | 0 |
| 4 | `CampaignKnob` | slider | 369 | 314 | 15 | 136 | 2 | 7 | | 0 |
| 5 | `MissionsKnob` | slider | 369 | 388 | 15 | 74 | 2 | 19 | | 0 |
| 6 | `Missions` | list | 34 | 386 | 318 | 78 | 1 | 19 | | 0 |
| 7 | `Side0` | button, radio (0x10, skipped by the keyboard 0x400, centred 2) | 177 | 74 | 132 | 106 | 1042 | 49 | | 1 |
| 8 | `Side1` | button, as `Side0` | 424 | 74 | 129 | 104 | 1042 | 49 | | 1 |
| 9 | `SIDENAME` | label | 380 | 140 | 0 | 0 | 1026 | 243 | (empty, never set) | 1 |
| 10 | `Difficulty` | stage button, 3 stages | 461 | 327 | 108 | 20 | 2 | 45 | `Easy|Medium|Hard` | 1 |
| 11 | `Arm` | button, radio | 209 | 250 | 95 | 20 | 18 | 35 | `Arm` | 1 |
| 12 | `Core` | button, radio | 456 | 250 | 95 | 20 | 18 | 35 | `Core` | 1 |
| 13 | `TEXT` | label (width shrinks to the text) | 463 | 308 | 117 | 12 | 1 | 243 | `Set Difficulty` | 1 |

The quick keys are `P` (`PrevMenu`), `S` (`Start`), `A` (`Arm`) and `C` (`Core`); `Difficulty` and the side buttons have none. The lists and sliders of the same group are linked (4.3.9); the file has no `FONT` gadgets, so the lists and labels use the default fonts (the kit's rules).
The side pictures: `Side0` and `Side1` are the entries of `anims/newgame.gaf`, frame 0 when the radio button's status is 0 and frame 1 when it is 1 (4.3.7); at the opening, after the layer's
full draw (4.B.5.3, step 5), the module sets the x and y offsets of frame 0 of each of the two entries to 0 (the stock file's are 0 already). The `Easy`, `Medium` and `Hard` gadgets do not exist in this file, so setting
their status does nothing.

##### 4.B.5.3 Opening the screen (any-mission variant)

The opener starts in the frame that holds the release on the single player menu's control (4.B.2.5; frame 55 of `frontend-endmission`, frame 289 of `frontend-menu-settings`), after the close item of the single player menu's layer:

1. It **blanks the screen** (4.B.1): `clear screen 0 0 640 480 0` follows the close item, and the release frame ends with it. Its cursor line is the hourglass, except when no screen of 4.A.2.1's list of screens has finished opening since the previous release (4.A.2.1, "The exception": `frontend-endmission` frame 55 has the hourglass; `frontend-menu-settings` frame 289 has `cursornormal`, no screen having opened since the click on OPTIONS in frame 55).

All the rest is in the next frame, in this order:

2. The layer is loaded without drawing it (the deferred open mode, 4.3.3), its handler and its run with no selected gadget are the rules of 4.B.5.5 to 4.B.5.8,
   and `bitmaps/playanygame4.PCX` becomes its backing picture (the item `pixels bitmaps\playanygame4.PCX 0 0 640 480 @bitmaps\playanygame4.PCX:640x480:<HB>` when the picture is not kept, 4.A.5.1; the palette is not changed).
3. The file's geometry is changed before the layout: `Campaign` y := 308, h := 48 (the list shows three rows, at y 310, 325 and 340); `CampaignKnob` y := 308, h := 48; `Missions` h := 62, **its y staying 386** (the list is the rectangle (34, 386) to (352, 448) and shows **four** rows, at y 388, 403, 418 and 433: `copy NEWGAME.GUI 34 386 352 448 bitmaps\playanygame4.PCX 34 386 351 447 34 386` in every redraw; the 62 is not the 48 of `Campaign`).
4. The kit's full draw of the layer (4.3.5): `blit NEWGAME.GUI 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER 0 0 640 480 NEWGAME.GUI 0 0`,
   `blit NEWGAME.GUI 0 0 640 480 bitmaps\playanygame4.PCX 0 0`, the gadgets active in the file in file order (`PrevMenu`, `Start`, `Side0`, `Side1`,
   `SIDENAME`, `Difficulty`, `Arm`, `Core`, `TEXT`), then the selection box around **`Arm`**, not around the panel: the file has no `defaultfocus`, and the box goes round the first gadget in the keyboard's order (interface spec 4.3.3 step 6 and 4.3.10: the order runs from the top row of the screen down and, along a row, from the left, as one key x + 5000 y gives, 5.B). Of the gadgets that order reaches (active and not skipped by the keyboard: `PrevMenu` (461, 372), `Start` (486, 416), `Difficulty` (461, 327), `Arm` (209, 250), `Core` (456, 250)) the first is `Arm`. The box is `outline_lit NEWGAME.GUI 208 249 306 271 208 249 305 270 31`, then the grown rectangles 207 248 307 272 (28), 206 247 308 273 (24), 205 246 309 274 (19), 204 245 310 275 (13) and 203 244 311 276 (6) (the six items of the interface spec's box around `Arm`'s rectangle after layout, 96 by 20 at (209, 250), grown by 1 to 6).
5. The frame-0 offsets of the two side entries are set to 0 (4.B.5.2), then **the side controls from the session side** and **the difficulty** (4.B.5.4); none of this draws.
6. `Campaign` and `CampaignKnob` are activated; `Campaign`'s change rule is "refill the missions" (4.B.5.7); the campaign list is filled for the side of slot 0
   (4.B.5.6, with the sound `smlbutton`). When the rows do not fit in `Campaign`, `CampaignKnob` is active and its slider is drawn at once (4.3.8, the knob from the list);
   when they fit, `CampaignKnob` is inactive and nothing is drawn.
7. `Missions` and `MissionsKnob` are activated and the missions of the campaign list's row 0 are listed (4.B.5.7), with the same rule for `MissionsKnob`.
8. `Missions` becomes the current gadget, the layer's keyboard mode is on, the layer is redrawn whole (the backing picture, every active gadget in file order with the
   lists and the sliders and their end buttons; **no selection box**: the current gadget is a list, which draws none, interface spec 4.3.10) and the cursor is normal (4.A.2.1).
9. The frame goes on as a menu frame: `blit screen 0 0 640 480 NEWGAME.GUI 0 0`, then the update, whose redraw (the changed flag is still set) draws the layer
   again; the frame ends there with the cursor line (`cursornormal` at the pointer).

The opening frame (frame 56 of `frontend-endmission`, frame 290 of `frontend-menu-settings`: 527 items; frame 410, the second visit with the session side 1, has the same structure without the `pixels` item (the backing picture is still cached, 4.A.5.1), the states of 4.B.5.4 in its redraws, and 519 items; frame 578, the third visit, which opens with side 0 and `Medium` again (4.C.4) and the picture still cached, has 526 items: the first visit's 527 without the `pixels` item) holds, in this order: the `pixels` item of step 2 (1); the full draw of step 4 (items 1 to 61: the three `blit`, the gadgets, the six `outline_lit`); the two sliders drawn at once by steps 6 and 7 (7 items for `CampaignKnob`, 9 for `MissionsKnob`); the redraw of step 8 (224 items, from its `blit NEWGAME.GUI 0 0 640 480 bitmaps\playanygame4.PCX 0 0` to the four `SLIDERS` end buttons); `blit screen 0 0 640 480 NEWGAME.GUI 0 0`; the redraw of step 9 (224 items). In the redraws `Side0` and `Arm` are pressed (`Side0:1`, `BUTTONS0:13`), `Difficulty` shows `Medium` (`stagebuttn3:1`) and the lists draw `copy`, the rows and the `fade` over row 0 (`fade NEWGAME.GUI 36 310 353 326 30`, `fade NEWGAME.GUI 36 388 353 404 30`); the frames that follow while the screen is open (frames 57 to 95 of `frontend-endmission`, 291 to 329 of `frontend-menu-settings`) are the steady frame: `blit screen 0 0 640 480 NEWGAME.GUI 0 0`, the redraw (224 items), 225 items, without a selection box. A visit that finds the session side 1 or another difficulty draws those states instead (4.B.5.4).

##### 4.B.5.4 The side and difficulty controls at the opening

- Side 0: slot 0's side := 0 and slot 1's := 1, and the status of `Arm` and of `Side0` := 1 (the kit releases the other buttons of each radio group). Side 1: the sides are exchanged and `Core` and `Side1` are set.
- Difficulty: the stage of `Difficulty` := the session difficulty (0, 1 or 2; any other value leaves the stage), which shows `Easy`, `Medium` or `Hard`. The changed flag is set.

##### 4.B.5.5 The controls

The handler's rules, in this order (the first that applies; "start", the final row, is the `Start` branch). The sound names are looked up as in 4.B.2.4:

| Control | What it does | The layer |
| --- | --- | --- |
| `Missions` (list selected) or `Start` | the **start** branch (4.B.5.8) | closes when the branch succeeds, else kept |
| `PrevMenu` | sound `Previous` (`PREVIOUS`); the single player menu is opened again (4.B.2.2, from its first step); hourglass | closes |
| `Difficulty` | sound `SmlButton` (`SMLBUTTON`); the session difficulty := (difficulty + 1) mod 3 (0 to 1 to 2 to 0; any other value does nothing); the kit has stepped the button's stage the same way | kept |
| `Side0` or `Arm` | the **Arm rule** (4.B.5.6) | kept |
| `Side1` or `Core` | the **Core rule** (4.B.5.6) | kept |
| anything else (the lists' rows, the sliders) | nothing | kept |

**When a control is selected.** `Start`, `PrevMenu` and the stage button `Difficulty` select on the release (the frame in which the button comes up); the radio buttons `Side0`, `Side1`, `Arm` and `Core` select on the press (interface spec 4.3.7), so the Core rule runs in the frame of the press (frame 330 of `frontend-menu-settings`), and the release that follows (frame 331) selects nothing.

Recorded (`frontend-menu-settings`; the pointer moves onto `Difficulty` in frame 347, the button goes down in 348 and up in 349): the `Difficulty` release in frame 349 (the sound `SMLBUTTON` is counted in that frame) holds the steady frame (the box around `Core`, see below) and then the stepped stage, `stagebuttn3:2` (`Hard`) with its text, as the last items of the frame (230 items); the `PrevMenu` release in frame 367 (and in frame 451) holds the steady frame with `PrevMenu` pressed (`BUTTONS0:9`; the pointer moves onto it in frame 365, the button goes down in 366 and up in 367), the close `blit screen 0 0 640 480 SAVE%20UNDER 0 0` and the single player menu's opening draw as 4.B.2.2 says (the sound `PREVIOUS` is counted in the frame); the cursor line of that frame is the hourglass. The frame holds the steady frame of the visit, the pressed `PrevMenu` (14 items), the close (1 item) and the single player menu's opening draw (145 items, 4.B.2.2): 383 items in frame 367 (steady frame 223), 377 in frame 451 (steady frame 217) and 385 in frame 619 (steady frame 225, side 0 and `Medium`), each steady frame being the count of the frames before the press. The session side and difficulty are kept by the clicks: the next opening (frame 410) draws the states of 4.B.5.4 for side 1 and difficulty 2 (`Hard`).

**The current gadget and the box.** A release on a button or on the stage button makes that gadget current, and so does the press of a radio button (interface spec 4.3.13, the update, step 9), so the steady frames that follow carry the six `outline_lit` around it, and the frame in which the gadget is selected itself carries the box of the gadget that was current before (none when that was a list, which draws no box). In `frontend-menu-settings` the box is around `Arm` in the opening frame (4.B.5.3 step 4) and in none of the redraws that follow (the current gadget is `Missions`, a list, so frame 330, the press that selects `Core`, has none); around `Core` from frame 331 (`outline_lit NEWGAME.GUI 455 249 553 271 455 249 552 270 31` to `450 244 558 276 450 244 557 275 6`) to frame 349 (frame 349, which selects `Difficulty` on its release, still has `Core`'s); and around `Difficulty` from frame 350 (`460 326 582 348 ...`).

The Enter gadget is `Start` and the Escape gadget `PrevMenu` (the file's `crdefault` and `escdefault`). The `Campaign` list changes with a click on a row (4.3.9); when its selected
row changes by a click or by the Up and Down keys, its change rule runs (4.B.5.7).
The lists' attribs have no "a click selects" bit, so a click on a row only moves the row; the `Missions` list is selected (and the start branch runs) when the Space key (or Enter,
which is Space when no Enter gadget applies to it) acts on it as the current gadget.

The run with no selected gadget (when the layer closes or the screen is left): nothing is drawn, and the two lists the screen made are not kept.

##### 4.B.5.6 The side rules

**The Core rule**, in this order: the status of `Core` and `Side1` := 1; the sound `SideSelect2` (`SIDESELECT2`); `Side1`'s flash level := 31 (4.3.7: the button draws lit, then the level falls, see "The flash" below);
session side := 1; slot 0's side := 1 and slot 1's := 0; the campaign list is refilled for side 1 (below) **when the screen is not the simplified layout**; the missions list is refilled (4.B.5.7) in the any-mission variant. The selection is cleared.

**The Arm rule**, in this order: the status of `Arm` and `Side0` := 1; the sound `SideSelect` (`SIDESELECT`); `Side0`'s flash level := 31; session side := 0; slot 0's side := 0 and slot 1's := 1;
the campaign list is refilled for side 0 (**always**); `Campaign` becomes active exactly when the screen is not the simplified layout; the missions list is refilled in the any-mission variant. The selection is cleared.

**What the Core click draws** (`frontend-menu-settings`: the pointer moves onto `Core` at 503 260 in frame 329, the left button goes down in frame 330 and comes up in frame 331). `Core` is a radio button and selects on the press (interface spec 4.3.7): the Core rule runs in frame 330, and its sounds `SIDESELECT2` and then `SMLBUTTON` (the campaign list's refill) are counted in frame 330; frame 331, the release, asks for no sound and draws nothing of its own. Frame 329 holds the steady frame and nothing for the pointer (225 items). Frame 330 (262 items) holds the steady frame as before the click (225 items: `blit screen 0 0 640 480 NEWGAME.GUI 0 0` and the redraw of 224, with `Side0:1`, `Arm` pressed `BUTTONS0:13`, `Core` released `BUTTONS0:12` and `stagebuttn3:1`), then, in this order: `Arm` released (`BUTTONS0:12`, its glyphs and underline, 5 items), `Core` pressed (`BUTTONS0:13`, its glyphs one pixel lower and right, the underline in C[0], 6 items), `sprite NEWGAME.GUI 177 74 337 234 anims/newgame.gaf:Side0:0 177 74` (1 item: the released `Side0`, the kit's radio release of `Side0` when `Side1` is set, interface spec 4.3.7; `Side1` itself is **not** drawn in this frame), then the two sliders of the new lists, `Campaign`'s from the new list (8 items) and `Missions`'s from the new missions list (17 items): 225 + 5 + 6 + 1 + 8 + 17 = 262. The refilled lists' rows come with the redraw of frame 331 (225 items; frames 331 to 347 hold 225 items each, the items of the refilled lists and of the side's picture being those that the campaign files and the picture give, so their number is the data's and not stated apart; frame 348, the press on `Difficulty`, holds 232 and frame 349 230, and the steady frames from 350 hold 223, `Hard` having two glyphs fewer than `Medium`): `Side0:0`, `sprite_lit NEWGAME.GUI 424 74 584 234 anims/newgame.gaf:Side1:1 424 74 31` (the flash), `Arm` released, `Core` pressed, and the box of `Core`. The Arm rule is the mirror image (Unrecorded: no recording clicks `Arm` or `Side0`).

**What a click on a side picture draws** (`frontend-cc-mission`: the pointer moves onto the `Side1` picture at 490 120 in frame 95, the left button goes down in frame 96 and comes up in frame 97; `Arm` is the pressed side button, the screen the any-mission one of 4.B.5.3, with the picture `playanygame4.PCX`). `Side1` is a radio button that selects on the press (interface spec 4.3.7), so the Core rule runs in frame 96 and the release selects nothing; the sounds `SIDESELECT2` and `SMLBUTTON` of the rule are counted in frame 96, as for the `Core` click: frames 95 and 97 count no sound and frame 96 counts exactly those two. Frame 95 holds the steady frame (225 items) and, last, the cursor line `cursor anims/cursors.gaf:cursornormal 490 120` (the arrow at the pointer, which frames 96 and 97 repeat; the cursor line is not counted in the item counts of this chapter, but the stored digests of the frame judge it: it is the menus' cursor line of 4.A.2.1, a picture the kit stores only in those digests). The two clicks differ in what frame 96 shows: the press of the `Core` button draws `Arm` released, `Core` pressed, `Side0` released and the sliders, and the press of the picture draws the items below, in an order that is observed and not derived (the order of the draws of a radio press is interface spec 4.3.7's; why `Arm` is the button released, why `Core` is not drawn and why `Side1` is drawn plain are Unrecorded here). Unrecorded too: the click on the `Side0` picture, the press on the `Side1` picture while side 1 is already selected, and the rectangle the press is tested against (the picture's 160 by 160 or the table row's 129 by 104, both holding the point 490 120; the hit test itself is that of interface spec 5, "The hit tests include both edges"), no recording making them. Frame 96 (257 items) holds the steady frame (225 items: `Side0:1`, `Side1:0`, `Arm` pressed `BUTTONS0:13`, `Core` released `BUTTONS0:12`) and then, in this order: `sprite NEWGAME.GUI 177 74 337 234 anims/newgame.gaf:Side0:0 177 74` (the released `Side0`), `sprite NEWGAME.GUI 424 74 584 234 anims/newgame.gaf:Side1:1 424 74` (`Side1`, plain, not lit), `Arm` released (`BUTTONS0:12`, its glyphs `A`, `r`, `m` and the underline in colour C[2]: 5 items), and the two sliders of the new lists: `Campaign`'s (8 items: the thumbs `SLIDERS:0` at 369 318 and `SLIDERS:2` at 369 330 and the six track pieces at x 372 from y 321 to 333) and `Missions`'s (17 items: the thumbs `SLIDERS:0`, `1`, `1` and `2` at x 369 from y 398 and the track pieces at x 372 from y 401 to 435): 225 + 1 + 1 + 5 + 25 = 257. The kit stores only counts and hashes for this scenario, never its display list: the sum 25, the counts of every frame and the sounds are stored, and the item lines, positions and the split 8 and 17 quoted here are the reference's own drawing of these frames (as for the `Core` click), not stored, so an implementation is judged on the counts and on the digests of the whole frame. `Core` is not drawn in this frame. Frame 97, the release (225 items), holds the steady frame of the new side: `Side0:0`, `sprite_lit ... anims/newgame.gaf:Side1:1 424 74 31` (the flash at its first level, 4.B.5.6, "The flash"), `Arm` released (`BUTTONS0:12`), `Core` pressed (`BUTTONS0:13`) and the six `outline_lit` of the box around `Side1` (the first `outline_lit NEWGAME.GUI 423 73 585 235 423 73 584 234 31`, the others growing by one to the outer ring at level 6, as for `Core`). The box is the picture's drawn rectangle (the 160 by 160 frame of `anims/newgame.gaf` at 424 74, 4.B.5.2, and not the rectangle of the gadget's table row, 129 by 104) grown by one on each side, as the box around `Core` is that button's drawn rectangle grown by one. The press made `Side1` the current gadget, as the press of a radio button does (interface spec 4.3.13, the update, step 9); frame 96 has no box, the gadget current before the press drawing none (a list: which one is Unrecorded). Frame 97 has 225 items although it holds the six box items. The stored counts give only the 225; in the reference's own drawing the two lists, refilled for side 1, come to six fewer items than frame 95's (fewer row glyphs, more slider pieces), the plain `Side1` of frame 95 becoming the lit one. Frames 98 to 132 hold 225 items each, the items of the refilled lists being the data's, and the flash falls and the box stays as "The flash" and "The current gadget and the box" say.

**The flash** (recorded in frames 331 to 347 of `frontend-menu-settings`). The level 31 of the rule is the level of the first drawing, frame 331: `sprite_lit ... Side1:1 424 74 31`. The level then falls by 2 at each later drawing that follows a move of the menu clock (4.B.1; the clock moves in every frame from 331 to 346, the first frame after them where it stands still being 402, where T = 396 as in frame 401, a repeat of the clock as in frames 201 and 202, 4.F.4): 29 in frame 332, 27 in 333, and so on to **1** in frame 346. The level does not go below 0: at the next drawing, frame 347, the level is 0 and the button is drawn as the plain `sprite NEWGAME.GUI 424 74 584 234 anims/newgame.gaf:Side1:1 424 74` (the kind `sprite`, not `sprite_lit`), which it stays in every later frame (348 to 352 and on). Whether the fall follows the menu clock or the frame is not told by the stored frames (the clock moves in each of them); the rule is the kit's, 4.3.7.

**Refilling the campaign list for a side:** the sound `smlbutton` (`SMLBUTTON`); the campaign list of 4.B.4.1 for that side is put in `Campaign` (the rows in order, row 0 selected and first shown, the list's slider active only when the rows do not fit, 4.3.9); the changed flag is set.

##### 4.B.5.7 Refilling the missions

The campaign selected in `Campaign` (the name of its selected row) is loaded (4.B.4.2, 4.B.4.3: its mission 0 is loaded as a side effect) and its mission names (4.B.4.2) are put in `Missions` (row 0 selected and
first shown; its slider active only when the rows do not fit); the changed flag is set. When the campaign list is empty the missions list is the empty one.

##### 4.B.5.8 The start branch

In this order:

1. The sound `bigButton` (`BIGBUTTON`).
2. The campaign mission status is reset (4.B.3).
3. The campaign is loaded: the name of the selected row of `Campaign` in the any-mission variant and in the campaign variant with a list; in the simplified layout `Arm Campaign` when slot 0's side is 0, else `Core Campaign`.
4. The mission index is the selected row of `Missions` in the any-mission variant, else 0. The mission of that index is loaded (4.B.4.3). **When it fails** the branch ends here: the sound has been played, the selection is cleared and the layer stays.
5. Otherwise: the cursor shows the hourglass (4.A.2.1); slot 0's colour := 0 and slot 1's := 1; the settings are saved (saved side := side, saved difficulty := difficulty); and the briefing is entered (4.B.6.2); the layer closes. The briefing's PREVIOUS opens this screen again (4.B.5.3).

Recorded (`frontend-endmission`, frame 97: the release on `Start` at 533 430, the row 0 of `Missions` (`1: A Hero Returns`) selected, the session side 0 and difficulty 1): the sound `BIGBUTTON` is counted in the frame, which holds, in this order, `blit screen 0 0 640 480 NEWGAME.GUI 0 0` and the steady redraw of the screen (224 items), the released `Start` (`BUTTONS0:24`, its glyphs and underline, 7 items), the close `blit screen 0 0 640 480 SAVE%20UNDER 0 0`, the briefing's full draw (4.B.6.2 step 1: 39 items) and `clear screen 0 0 640 480 0`, with the cursor line `cursorhourglass` at the pointer: 273 items.

##### 4.B.5.9 The campaign variant (not reachable, for completeness)

It differs from 4.B.5.3 to 4.B.5.8 as follows. Picture: `bitmaps/newcampaign4x.PCX` and the simplified layout when `camps/*.TDF` lists two files or fewer, else `bitmaps/newcampaign4.PCX` and the full layout. The gadget geometry of 4.B.5.3 step 3 is not applied (`Campaign` keeps y 314, h 142). In the simplified layout `Campaign`, `CampaignKnob`, `Missions` and `MissionsKnob`
stay inactive and the campaign list is not filled; in the full layout `Campaign` and `CampaignKnob` are activated and filled, `Missions` stays inactive and `Campaign` has no change rule. The current gadget is `Difficulty` in the simplified layout and `Campaign` in the full one.
Its start branch fires on `Campaign` or `Start` (the mission index is 0) and enters the briefing as the "campaign briefing" (4.B.6), whose PREVIOUS returns to the campaign variant. The Core rule leaves the campaign list alone in the simplified layout, the Arm rule refills it (quirk B-Q4).

#### 4.B.6 The mission briefing (`MSNBRIEF.GUI`)

##### 4.B.6.1 The layer file and its gadgets

`guis/MSNBRIEF.GUI`: panel 640 by 480 at (0, 0) with the panel name `PANEL`, `crdefault` `Start`, `escdefault` `PrevMenu`, `defaultfocus` `SHUTUP`. The gadgets in file order:

| # | Name | Kind | x | y | w | h | `attribs` | Text | Active in the file |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `PrevMenu` | button | 475 | 394 | 120 | 20 | 2 | `Previous` | 1 |
| 2 | `Start` | button | 499 | 432 | 96 | 31 | 2 | `Start` | 1 |
| 3 | `PLANET` | hot spot (not clickable) | 0 | 0 | 224 | 107 | 1026 | | 1 |
| 4 | `PANORAMA` | hot spot (not clickable) | 45 | 130 | 550 | 123 | 1026 | | 1 |
| 5 | `MOREBAR` | label | 47 | 437 | 370 | 15 | 1298 | (empty) | 1 |
| 6 | `TextRegion` | label | 48 | 285 | 360 | 148 | 1297 | (empty) | 1 |
| 7 | `FONT` | font | | | | | | file `fonts/smlfont.FNT` | 1 |
| 8 | `FONT` | font | | | | | | file `fonts/armfont.FNT` | 1 |
| 9 | `FONT` | font | | | | | | file `fonts/corefont.FNT` | 1 |
| 10 | `SOLARSYSTEM` | hot spot (not clickable) | 415 | 0 | 225 | 107 | 1024 | | 0 |
| 11 | `SHUTUP` | stage button, 2 stages | 475 | 283 | 120 | 20 | 16385 | `No Narration|Narration` | 1 |

The fonts are numbered 0, 1, 2 in file order (gadgets 7, 8, 9): a gadget's font number is its `fontnumber` key; the module sets those of `TextRegion` and of `SOLARSYSTEM` to the side + 1
(1 `armfont`, 2 `corefont`) when the mission has briefing text (4.B.7.1). `MOREBAR` and `SHUTUP` keep font 0: the bar's text is drawn in `smlfont` (`text MSNBRIEF.GUI 216 437 252 448 smlfont 51 254 254 216 437 MORE...`, `frontend-endmission`, frames 98 to 159; 4.B.7.2). The FNT file's first byte is the font's height: 11 (`smlfont`), 17 (`armfont`), 14 (`corefont`).
`PrevMenu` and `Start` take the quick keys `P` and `S`; `SHUTUP` is a stage button and takes none.

##### 4.B.6.2 Opening the screen

The opener starts in the frame that holds the release on the new game screen's START (4.B.5.8; frame 97 of `frontend-endmission`), after the close item of that layer (`blit screen 0 0 640 480 SAVE%20UNDER 0 0`): step 1 is made in that frame, the blank of step 2 ends it (the cursor line is the hourglass), and the rest is made in the next frame (98), which goes on as a steady frame (step 9); the cursor line of frame 98 is `cursornormal` (4.A.2.1, clause 4). A briefing opened from the end mission screen's `Start` (4.F.7) opens in the same two frames, the first being the frame that puts that screen's save-under back (frame 325 of `frontend-endmission`) and the second frame 326, with key commands off and so no selection box (4.B.6.3, "A briefing opened with key commands off"). In this order:

1. The layer is opened with the **no-background** mode (4.3.3) and a save-under, and given its full draw (the layer's pictures: the panel archive `anims/msnbrief.gaf` does not exist in the stock data; its pictures are found in the common archive); the buttons draw as generic
   `BUTTONS0` and `stagebuttn1` buttons (4.3.3), the hot spots as `fill` of colour C[7] (4.3.9). The items of this draw, after the close item of the new game screen (frame 97): `blit MSNBRIEF.GUI 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER#2 0 0 640 480 MSNBRIEF.GUI 0 0` (the save-under's name is the second, the new game screen's still being taken in the frame, interface spec 4.3.5), `PrevMenu`, `Start`, `fill MSNBRIEF.GUI 0 0 224 107 85` (`PLANET`), `fill MSNBRIEF.GUI 45 130 595 253 85` (`PANORAMA`), `SHUTUP` at its stage 0 (`stagebuttn1:0`, the text `No Narration`), and the selection box around the **whole panel** (six `outline_lit MSNBRIEF.GUI 0 0 640 480 -k -k (639+k) (479+k) r` for k = 1 to 6, the light rows 31, 28, 24, 19, 13, 6: the layer has no current gadget until step 8; with key commands off, the case of a briefing opened from the end mission screen, no ring is drawn at all: 4.B.6.3, "A briefing opened with key commands off"). The frame's `blit screen` of the new game screen and its redraw precede them; the frame holds no `pixels` item (the backing picture of step 2 is drawn in the next frame).
2. **The backing picture** `bitmaps/mbrief<prefix>.PCX` is loaded, with `<prefix>` the `nameprefix` key of the chosen side's section in `gamedata/sidedata.tdf` (`ARM` or `COR`: the item is `pixels bitmaps\mbriefARM.PCX 0 0 640 480 @bitmaps\mbriefARM.PCX:640x480:<HB>`, made as in 4.B.2.2),
   **the screen is blanked first** (`clear screen`, which ends the release frame), and **the screen's palette is set from the picture** (a `Palette` call with the file's 256 entries as red, green, blue and 0). The colour table (4.3.2) is made again from `palettes/guipal.pal`, **against the battle palette** `palettes/PALETTE.PAL`
   (the table that the battle uses), not against the picture's palette (quirk B-Q5).
3. The Enter gadget is `Start` and the Escape gadget `PrevMenu` (as the file says). The labels `MOREBAR` and `TextRegion` lose their "not clickable" bit (0x10): a click can select them (4.B.6.4).
4. `SOLARSYSTEM` is made inactive; the `SHUTUP` stage := 1 (`Narration`).
5. **The wind.** With min and max the mission's `minwindspeed` and `maxwindspeed` (4.B.4.3, signed 32-bit): with m = max - min + 1 (32-bit arithmetic), wind := min + (d1 mod |m|), d1 a draw of the view stream (section 5; 0 to 32767); then the wind
   countdown := d2 mod 64 (the second draw). When m is 0 (max = min - 1), what 3.1c does after the draw d1 is undefined. (Unrecorded) (a choice of this spec: the module traps).
6. **The planet.** The name is the mission's `Planet` key (`Green planet` for mission 0 of `Arm Campaign`); when it equals `Lunar` and the session side is 1 (Core) it becomes `Lunar2`. It is matched, by exact comparison, against the first column of this table; the row's other columns are the briefing GAF file, the panorama entry and the rotating-planet entry. An unknown or empty name takes row 1 (`Green planet`).

   | # | Planet | GAF file `anims/<file>.gaf` | Panorama entry | Planet entry |
   | --- | --- | --- | --- | --- |
   | 1 | `Green planet` | `Greenbrief` | `GreenPan` | `GreenRotate` |
   | 2 | `Archipelago` | `Archibrief` | `ArchiPan` | `ArchiRotate` |
   | 3 | `Wet Desert` | `WDesertbrief` | `WDesPan` | `WDesertRotate` |
   | 4 | `Desert` | `Desertbrief` | `DDesPan` | `DDesRotate` |
   | 5 | `Lava` | `Lavabrief` | `LavaPan` | `LavaRotate` |
   | 6 | `Red Planet` | `Marsbrief` | `MarsPan` | `MarsRotate` |
   | 7 | `Lunar` | `Lunarbrief` | `LunarPan` | `LunarRotate` |
   | 8 | `Metal` | `Metalbrief` | `MetalPan` | `MetalRotate` |
   | 9 | `Lunar2` | `Lunar2brief` | `Lunar2Pan` | `Lunar2Rotate` |
   | 10 | `Ice` | `Icebrief` | `IcePan` | `IceRotate` |
   | 11 | `Lush` | `Lushbrief` | `LushPan` | `LushRotate` |
   | 12 | `Slate` | `Slatebrief` | `SlatePan` | `SlateRotate` |
   | 13 | `Water World` | `Waterbrief` | `WaterPan` | `WaterRotate` |
   | 14 | `Acid` | `Acidbrief` | `AcidPan` | `AcidRotate` |
   | 15 | `Crystal` | `Crystalbrief` | `CrystPan` | `CrystalRotate` |

   The file `anims/<file>.gaf` becomes the layer's **panel archive** (its entries serve `PanMask`, the panorama and the planet; entries are found without regard to case). When the file exists: `PANORAMA` takes the picture entry of the panorama column (frame index 0) and the
   per-frame draw of 4.B.8.1 as its rule when the entry exists, and `PLANET` the planet column's entry (frame index 0) and the draw of 4.B.8.2, whose animation starts at frame 0 (a GAF sequence at index 0). When the file does not exist the hot spots keep no picture (they stay the `fill` of C[7], and their per-frame rules do not exist).
7. `SOLARSYSTEM` stays inactive; room for **15 blink words** is made (4.B.7.3); the briefing text is set up (4.B.7.1) and the narration is started (4.B.10).
8. The layer's keyboard mode is on and `SHUTUP` becomes the current gadget (`defaultfocus`). (Two flags, both of interface spec 4.3.10: the layer's **keyboard mode** is the layer's own switch for taking key codes at its update, which this opener turns on; **key commands** are the widgets' one global switch that lets a taken key act as a command and makes the selection box appear, which the opener leaves as it finds it: on after the menus, off after a battle, so the briefing that the end mission screen opens, 4.B.6.3, takes no command and draws no box although its keyboard mode is on.) The layer is redrawn with its backing picture and every gadget (4.3.5); the cursor mode is normal. The redraw's items are those of 4.B.6.3 without its first item: `blit MSNBRIEF.GUI 0 0 640 480 bitmaps\mbriefARM.PCX 0 0`, `PrevMenu`, `Start`, the two hot spots, `MOREBAR`, `SHUTUP` (stage 1: `stagebuttn1:1`, the text `Narration`), the line labels, and the six `outline_lit` around `SHUTUP` ((475, 283) to (594, 302): `outline_lit MSNBRIEF.GUI 474 282 596 304 474 282 595 303 31` ... `469 277 601 309 469 277 600 308 6`; with key commands off, none: 4.B.6.3).
9. **The frame goes on as a steady frame** (4.B.6.3) with the same tick: `blit screen 0 0 640 480 MSNBRIEF.GUI 0 0`, the redraw again, and the two rules (4.B.8) with the menu tick T of that frame (frame 98: T = 96). `frontend-endmission`, frame 98: `pixels` (step 2), the step 8 redraw (43 items), the steady frame (1 + 43 items) and the rules (9 items), then the cursor line: `fc` 97.

The current gadget is `SHUTUP` (`defaultfocus`), so the selection box (4.3.10) is six `outline_lit` items around (475, 283) to (594, 302) and the layer is redrawn at every update.

##### 4.B.6.3 The frame

Each frame the kit's update (4.3.13) redraws the layer (the selection box sets the changed flag), and **then**, in index order, the two hot spots' rules run (4.3.13 step 7, each active gadget in turn: `PLANET`, then `PANORAMA`) and draw directly on the layer's target after the redraw.
A frame holds, in this order: `blit screen 0 0 640 480 MSNBRIEF.GUI 0 0`; the redraw (`blit MSNBRIEF.GUI 0 0 640 480 bitmaps\mbriefARM.PCX 0 0` (the backing picture), `PrevMenu`, `Start`, the two hot spots drawn by the kit, `MOREBAR`, `TextRegion` (an empty label: nothing), `SHUTUP`, then the line labels of the page (4.B.7.2), which are appended after the file's gadgets;
the selection box around `SHUTUP`); then `PLANET`'s rule (4.B.8.2) and `PANORAMA`'s (4.B.8.1); then the cursor line (`cursornormal` at the pointer). A steady frame of `frontend-endmission` (frames 99 to 157) holds 53 items and the cursor line: 1 + 43 + 9. The palette is the briefing picture's (HB `1931539588da8b6f`) from frame 98 on (frame 97's frame line still holds the previous screen's palette, `dfd25ad73b99a38e`; step 2 of 4.B.6.2 sets the picture's in the frame after the blank).

**The hot spots' kit draw** (interface spec 4.3.9: a compressed picture is drawn as a `sprite` with its top left corner at the hot spot's (x, y)): the picture is the frame at the hot spot's **frame index** of the entry (the index that the hot spot's rule left in the previous frame: 0 in frame 98), the item `sprite MSNBRIEF.GUI <x> <y> <x + width> <y + height> <file>:<entry>:<index> <x + x offset> <y + y offset>` while the frame has its own offsets, and `...:<index>:0,0 <x> <y>` after a rule has set the frame's offsets to 0 (4.B.8). The stock `GreenRotate` frame 0 has the offsets (131, 71) and `GreenPan` frame 0 (320, 214), so the first draws of frame 98 (both passes) are `sprite MSNBRIEF.GUI 0 0 223 107 anims/greenbrief.gaf:GreenRotate:0 131 71` and `sprite MSNBRIEF.GUI 45 130 640 252 anims/greenbrief.gaf:GreenPan:0 365 344` (the area of the panorama frame is clipped to the layer), and from frame 99 on `GreenRotate:<i>:0,0 0 0` and `GreenPan:<j>:0,0 45 130` (the area of frame 3 of `GreenPan` is `45 130 565 252`). The frame offsets that a rule has set to 0 stay 0 until the briefing closes; the next briefing's pictures have their own offsets again (`frontend-endmission`, frame 326 draws `GreenRotate:0 131 71` as frame 98 does).
**A briefing opened with key commands off** (from the end mission screen after a match, 4.F.7; `frontend-endmission`, frames 325 to 344; key commands are off as the match left them, 4.F.7 "Key commands", and the opening does not turn them on): the layer draws no selection box, in the opening or later, so **no `outline_lit` item appears and nothing sets the changed flag**. The frames:
- **Frame 325**, the opening frame, 35 items and the cursor line (the hourglass at the pointer): the close of the end mission screen's layer (`blit screen 0 0 640 480 SAVE%20UNDER 0 0`), the items of 4.B.6.2 step 1 without the six rings (the two `blit` items, `PrevMenu` 10 items, `Start` 7, the two `fill`, `SHUTUP` at stage 0, `stagebuttn1:0` with the eleven glyphs of `No Narration`, 12 items), and the blank. No sound is asked for.
- **Frame 326**, 85 items and the cursor line (`cursornormal`): the `pixels` item of step 2, the redraw of step 8 without the rings (37 items), the copy `blit screen 0 0 640 480 MSNBRIEF.GUI 0 0`, the same redraw again (37 items) and the 9 items of the two rules (4.B.8), that is 1 + 37 + 1 + 37 + 9.
- **Frames 327 to 342** (the steady frames), 10 items and the cursor line: the copy of the layer and the 9 items of the rules, in that order. There is no redraw (the changed flag is not set), so no button, hot spot or label is drawn again; the rules draw after the copy.
- **A press and a release on a button** (frames 343 and 344, `Previous`): the press adds the pressed button after the copy and before the rules (frame 343: the copy, `Previous` pressed (`BUTTONS0:9`, its glyphs one pixel lower and right, the underline in C[0]), the 9 items of the rules: 20 items and the cursor line); the release frame holds the copy, the released `Previous` (`BUTTONS0:8`, 10 items) and the blank, 12 items and the cursor line, with no rule items (the selection ends the update).
The planet's and the panorama's states are those the first briefing left (4.B.8.1: the scroll is kept; the planet's sequence starts at frame 0 again, frame 326 drawing `GreenRotate:0` as frame 98 does).
With the pointer on `Start`, and with the button down, the kit draws as everywhere (4.3.7): the press of frame 158 adds the pressed `Start` after the selection box and before the rules (`BUTTONS0:25`, the text one pixel lower and right, the underline in C[0]: 7 items); the pointer's move (frame 157) adds nothing.

##### 4.B.6.4 The controls

| Gadget | Sound (logged) | What it does | The layer |
| --- | --- | --- | --- |
| `Start` | `BigButton` (`BIGBUTTON`), then `StopStream` (frame 159 of `frontend-endmission`) | in the release frame: the redraw with the selection box and **no rules** (4.B.6.3), the released `Start` (`BUTTONS0:24`, its glyphs and underline: the last items before the blank), the cursor line is the hourglass, the narration stops (`StopStream`), the screen is blanked (`clear screen`, which ends the release frame; the palette is still the briefing's). The next frame (160) holds the close, the blank and the game palette, and the campaign starts there (4.B.9, 4.A.6.2) | closes in that next frame: its close item `blit screen 0 0 640 480 SAVE%20UNDER#2 0 0` (the save-under's name is the second, 4.B.6.2 step 1) is the first item of frame 160 |
| `SHUTUP` | `Options` (`OPTIONS`), then `SmallButton` (`SMALLBUTTON`) after the rule below | the kit has stepped the stage (1 to 0 to 1 ...). If the stage is now 0: `StopStream`. Otherwise (and no match is loaded): the narration is started again (4.B.10; `StartNarration` between `OPTIONS` and `SMALLBUTTON`, `specs/presentation-music.md`, 4.10). | kept |
| `PrevMenu` | `Previous` (`PREVIOUS`) | `StopStream` (before the sound); the screen is blanked (`clear screen`, which ends the release frame; its cursor line is still `cursornormal`, the hourglass shows from the next frame); the briefing's close item is the first item of the next frame (`blit screen 0 0 640 480 SAVE%20UNDER#2 0 0`), followed by a `clear`; then the screen the briefing was opened from opens again: the end mission screen when it was opened from it (recorded, frames 343 to 350 of `frontend-endmission`: 4.B.6.3 for the release frame, 4.F.7 "Coming back to the screen from the frontend" for the rest), the new game screen when it was opened from there (4.B.5.3: its blank is the first item of the next frame, after this layer's close item; Unrecorded: no scenario clicks it there) | closes |
| `TextRegion` or `MOREBAR` (a click on the page area or the "more" bar) | `More` (`MORE`) | **when the briefing has text**: the next page is shown (4.B.7.2) and the changed flag is set; otherwise nothing | kept |

For `Start` the order of the sound and the others is as in the table (sound first). The run with no selected gadget (when the layer closes): nothing is drawn, and the blink words and the wrapped text are not kept.
Keys: `Start` is Enter, `PrevMenu` Escape; quick keys `P` and `S`.

#### 4.B.7 The briefing's text and pages

##### 4.B.7.1 The text of the briefing

When the mission has briefing text (`camps\briefs\<brief>.TXT`, read whole), the opener makes the following; when it has none, none of these four steps is done (the rest of the opener is, the narration of 4.B.10 included; Unrecorded, U-B4), `SOLARSYSTEM` and the labels keep font number 0 (`smlfont`) and the page area stays empty.

1. `SOLARSYSTEM` and `TextRegion` take the font number side + 1.
2. **Wrapping.** The text is wrapped to the width 360 (the `TextRegion` width) in the FNT font of `TextRegion` (the width of a string: 4.A.5.4). The result is the text with line breaks `\r\n` inserted, built by this rule on the text's bytes: bytes are copied in order, stopping at a NUL or a byte 0xFF;
   after each copied byte, if the **next** byte is a space, a line feed or `-`, the width of the current output line (from its start, after the last inserted break or after the last line feed copied, up to and including the byte just copied) is measured; if it is **at least 360**, the output is cut back to the **last space or `-` in the output line** (the text after it is dropped from the output and will be copied again),
   that space or `-` is **replaced by `\r\n`**, the copy resumes with the byte after it, and the new output line starts there (so the `-` is lost, quirk B-Q6). When the line that has reached 360 holds no space and no `-` (a word wider than a whole line), what 3.1c does is undefined (4.F.10). (Unrecorded) (a choice of this spec: the module traps). The last word of a text, with no space, line feed or `-` after it, is never measured.
3. **Colour spans.** The wrapped text is copied again with these changes: a `&` toggles "inside a span"; where a **line feed occurs inside a span**, the byte before it (the `\r`) becomes `&`, then `\r\n` is written, then `&` and the same colour letter as the span's opening `&` is repeated, so a span that crosses a line break is closed at the end of the line and reopened on the next.
4. The first page is shown (4.B.7.2).

##### 4.B.7.2 Pages

The page rule runs at the opening (page 0) and on each `More` click. With side s (0 or 1), the font number s + 1, divisor **d = (font height) + 2** (the font height of 4.B.6.1) and **n = floor(148 / d)** text lines per page (148 is `TextRegion`'s height; `armfont` d 19, n 7; `corefont` d 16, n 9):

1. The **page number** goes up by one (at the first run it goes from -1 to 0). The first line of page p is the line after the (p x n)-th line feed of the wrapped, marked text (line feeds counted from 1); for p = 0 it is the start. When that does not exist the page number becomes 0.
2. The **bar `MOREBAR`**: its text is `MORE...` when a following page exists, else (the last page) `BACK TO START` when the page number is above 0, else empty; its colour is the palette index at position s x 4 + 1 of the table `53 51 64 208 117 86 82 212` (side 0: body 53, green 51, yellow 64, red 208; side 1: 117, 86, 82, 212; palette indices drawn directly, not through C); the changed flag is set. The bar is drawn in the kit's redraw as one `text` item in the **font of the bar's own font number, 0: `smlfont`** (the side's font is not used): `text MSNBRIEF.GUI 216 437 252 448 smlfont 51 254 254 216 437 MORE...` in `frontend-endmission`, frames 98 to 159 (the area is the string's width in `smlfont`, 36, by the font's height, 11; `fore` the colour, `back` and `key` 254). The bar is centred as a label of the kit (interface spec 4.3.9: x = 47 + floor(370 / 2) - floor(W / 2), y = 437) with W the width of the string in the **small GAF font** whatever the font it is drawn in: W = 33 for `MORE...` (7, 6, 6, 5 and three times 3), so x = 216.
3. The gadgets added by the previous page are dropped and all blink words are cleared; the blink words use the font of `TextRegion` (4.B.7.3).
4. For each of the n lines of the page, a label gadget named `TextRegion` is added after the layer's last gadget: x = `TextRegion`.x + 5 (53 on this screen, whose `TextRegion` is at x 48), y = `TextRegion`.y + floor(d / 2) + (line index within the page) x d (so the first is at y 285 + floor(d / 2) here), width = the layer's width - x - 5 (640 - 53 - 5 = 582 here), height 15, `attribs` 0x411 (not clickable), the font number s + 1,
   palette index s x 4 of the table above (a palette index drawn directly, not through C), and as its text the **line's bytes up to the line feed** (the `\r` is kept; control characters are not drawn, 4.3.2). While copying: a `&` outside a span, followed by a letter, **opens a span**: the two bytes are dropped,
   the letter picks the palette index at position s x 4 + 3 (`R`), + 2 (`Y`), + 1 (`G`), + 3 (any other letter) of that table; a **blink word** is added whose text is the bytes up to the next `&` (at most 127), at x = (the line labels' x, 53 here) + the width of the line's text so far (4.A.5.4) and the line's y, colours (the span colour, then 94, both palette indices drawn directly), periods 1.0 and 0.25 (4.B.7.3); and the copy goes on with the first byte of the word as an ordinary
   byte of the line (the span's words are in the line's text as well as in the blink word, quirk B-Q7). A `&` inside a span **closes** it: the `&` is dropped. A line past the end of the text is an empty label.

##### 4.B.7.3 Blink words

A blink word has a text, a position (x, y), two colours A and B, two periods PA and PB (single-precision floats), a phase (0 or 1) and the tick of the next toggle (a single-precision float). The layer holds **15**; adding one when 15 exist does nothing.
Adding at tick T: phase 0, **next toggle = float(30) x PA + float(T)**. At each frame's drawing (4.B.8.1, after the information window), for each word in the order added, at tick T. **T here is the tick of the frame, not the menu tick of 4.B.1**: it is constant while a briefing is open (0 in frames 98 to 159 of `frontend-endmission`, 30 in frames 326 to 343, the tick the match ended at), and a word is added at that same tick, so its next toggle, 30 x PA + T, is above T and a word never leaves phase 0 (`frontend-endmission`: the blink word of the first briefing, `*PRIORITY CRITICAL*`, is drawn in its colour A, 64, in frames 98 to 158, and that of the briefing after the match, `*SPECIAL PRIORITY`, in frames 326 to 343):

1. When **next toggle < float(T)**: phase 1 gives next toggle := float(30) x PA + float(T) and phase 0; phase 0 gives next toggle := float(30) x PB + float(T) and phase 1.
2. The word is drawn on the layer's target in the FNT font of the word list (the font number of `TextRegion`) with colour A in phase 0, B (94) in phase 1, as a `text` item at (x, y) with the string unwrapped.

#### 4.B.8 The windows of the briefing

Both rules draw directly on the layer's target (named `MSNBRIEF.GUI` by 4.3.3 step 3, the file name as given) after the kit's redraw of the frame (4.B.6.3), at the menu tick T of 4.B.1.

##### 4.B.8.1 The information window and the panorama (`PANORAMA`'s rule)

Each frame, in this order:

1. **The wind** (signed 32-bit): the countdown goes down by 1; when it is now 0 or below: wind := wind + (d1 mod 5) - 2, then wind := max(wind, min), then wind := min(wind, max), then the countdown := d2 mod 63 (**63 here, 64 at the opening**, quirk B-Q2), with d1, d2 the next two draws of the view stream (4.D.2) in that order. The wind and the countdown are the briefing's own: each opening draws them again (4.B.6.2 step 5; frame 98 of `frontend-endmission` shows `Wind Speed : 1997`, frame 326 `Wind Speed : 478`), whereas the panorama's scroll and next tick of step 5 below are the session's.
2. A `fill MSNBRIEF.GUI 415 0 640 107 C[0]`: the rectangle of `SOLARSYSTEM` ((415, 0) to (639, 106)) in the colour C[0]. (The kit draws nothing for the inactive gadget.)
3. In the FNT font of `SOLARSYSTEM` (the side's font) and the body colour (the palette index at position s x 4 of the table of 4.B.7.2): the string `Wind Speed : <wind>` (the wind in decimal) as a `text` item (`kit:docs/display-log.md`, "Kinds": `<font> <fore> <back> <key> <x> <y> <text>`) with font the lower-case file name of the font without directory or extension (`armfont` for side 0, `corefont` for side 1; `smlfont` when the mission has no briefing text, 4.B.7.1), `fore` the body colour, and `back` and `key` both 254 (the key colour the game sets at its start, which the stored `text` items show as `... 255 254 254 ...`), at (415 + 80, 0 + 20) with the width limit 144 (the rectangle's right edge 639 minus its left edge 415 minus 80); the string `Gravity : <g>` at (495, 40) with the same limit, where
   `g` is the mission's `gravity` x 0.008928571428571428 (a double) written with one decimal place (`%.1f`, round half to even on the exact binary value; gravity 112 gives `1.0`).
4. The blink words are drawn (4.B.7.3).
5. When `PANORAMA` has a picture entry (4.B.6.2 step 6), with **total** the sum of the widths of all the entry's frames, **in every frame**:
   - **the scroll step, the one conditional part**: when **the panorama's next tick is below T** (a signed comparison; the first value is 0) the **scroll** (a signed 16-bit counter, 0 when the session starts and **kept from one briefing to the next**: the briefing of frame 326 of `frontend-endmission` starts from the value that frame 158 left, 20, and draws at x = 24 after its first step) goes up by 1 and returns to 0 when it reaches **total**, and the panorama's next tick := T + 2. In the stored briefing the step is made once in every third frame;
   - the layer is marked dirty, and the window rectangle is `PANORAMA`'s: (45, 130) to (594, 252); the hot spot's frame index := (T / 3) mod (the frame count) (this only picks the frame the kit's own draw of the hot spot uses);
   - **then, in every frame whether or not the scroll stepped**, the draws: `fill MSNBRIEF.GUI 45 130 595 253 C[0]` (the colour C[`colorb`] of the file's gadget, `colorb` 0), the entry's frames drawn **left to right and then once more the first**: for k = 0 to count (count + 1 frames), frame k mod count, with its x and y offsets taken as 0, as a `sprite` at x = 45 - scroll plus the sum of the widths of the frames drawn before it, y = 130, and last the entry **`PanMask`** of the panel archive, its frame number **equal to the session side** (0 or 1), offsets 0, drawn as a `sprite` at (0, 0): the mask (640 by 480, transparent inside the window) hides what lies outside the window. The sprites are not clipped to the window (4.B.1: 640 by 480 is the target), and a `sprite` whose area lies outside the target is no item (`kit:docs/display-log.md`, "The area of a draw"), so of the entry's frames only those whose rectangle meets the target make an item: in the stored briefing one, the first, whose area runs to 640 (`sprite MSNBRIEF.GUI 44 130 640 252 anims/greenbrief.gaf:GreenPan:0:0,0 44 130` in frame 99, `25 130 640 252 ...` at scroll 20 in frame 157).

   **The items of the rules in a steady frame** (frames 99 to 157 of `frontend-endmission`, 9 items, the rules of 4.B.6.3 after the redraw): `PLANET`'s rule 2 (its `fill` and the planet's `sprite`), the information window 3 (the `fill` of step 2 and the two `text` items of step 3), the blink word 1 (step 4: `*PRIORITY CRITICAL*`), and `PANORAMA`'s rule 3 (the `fill`, the one panorama `sprite` that meets the target, and `PanMask`): 2 + 3 + 1 + 3 = 9, in this order. Frame 98 holds the same 9 (the first draws have the frames' own offsets, 4.B.6.3), and the briefing after the match, frames 326 to 343, the same 9.
   `PANORAMA` and `PLANET` have this rule only when their picture entry exists; without the entry none of the rules of 4.B.8 exists (no wind text, no blink words, no clearing of the information window).

##### 4.B.8.2 The planet (`PLANET`'s rule)

Each frame at which **the planet timer** has elapsed: the timer is taken as always elapsed (the rule runs in every frame). When it runs:

1. **The `SHUTUP` stage.** In every stored briefing the stage is **1** (`Narration`) in every frame: the opening sets it to 1, and no frame's rule lowers it while the mission has a narration (the key `narration` is not empty, 4.B.4.3) until a click on `SHUTUP` stops it (4.B.6.4) or the briefing closes. `SHUTUP` is drawn `stagebuttn1:1` with the 8 glyphs of `Narration` after the sprite in every frame (`frontend-endmission`, frames 98 to 159). (At interface 1.17 the interface gave the module no call that starts or queries a stream, 4.B.10; since 1.18 the module starts the narration with `StartNarration`, `specs/presentation-music.md`, 4.10, and still has no call that queries it; this is the behaviour to reproduce. A mission with no narration is Unrecorded: the rule of its first frame then sets the stage to 0 and the changed flag.)
2. When `PLANET` has a picture entry: the layer is marked dirty; the sequence is stepped once (a GAF sequence: with the frames left of the current frame starting as the first frame's duration; when the frames left < 2: the index goes up by one and returns to 0 at the count (all the stock rotate entries loop), the frames left := the new frame's duration; otherwise the frames left := the frames left - 1; the stock entries have a
   duration of 3 for every frame); the hot spot's frame index := the sequence's index; the frame is the entry's frame at that index (nothing is drawn when it does not exist). The frame's offsets are taken as 0; then `fill MSNBRIEF.GUI 0 0 224 107 C[0]`, and the frame as a `sprite` at x = 0 + floor(224 / 2) - floor(width / 2), y = 0 + floor(107 / 2) - floor(height / 2) (integer divisions: 112 - floor(w/2), 53 - floor(h/2); for the stock 223 by 107 frame: 1, 0).
   Without a picture entry the changed flag is set.

#### 4.B.9 Starting the campaign's mission

The briefing's `Start` (4.B.6.4) is released in one frame (frame 159 of `frontend-endmission`), which ends with the blank. The module calls `StartMatch` once, in the **next** frame (frame 160; the frame of the call is not observable, only that it comes before the load's frame and that its setup equals the stored one): the frame that holds the briefing layer's close and ends with a second blank (4.A.6.2). The load's frame is the frame after that call (frame 161).
The `PresentationMatch` it passes (`kit:interfaces/presentation.h`; the keys of `kit:docs/scenario-format.md`, sections 3.3 and 3.6):

| Field | Value |
| --- | --- |
| `gameType` | `PRESENTATION_GAME_TYPE_CAMPAIGN` (1) |
| `campaign` | the campaign's name as the campaign list shows it (the file name without extension, 4.B.4.1): the name that was loaded when the briefing was entered (4.B.5.8 step 3), `Arm Campaign` in `frontend-endmission` |
| `map` | the **map name of the stored settings** (4.C.4), the string that a skirmish start passes as its `map` (4.C.7), **not** the mission's name in the campaign: `Canal Crossing` in `frontend-endmission`, where no skirmish screen was entered and the name is the settings' default (the first map of the unsorted map list, 4.C.4, 4.C.5). The map list is made for this call when the settings have no name yet |
| `difficulty` | the session difficulty (0, 1 or 2) |
| `localPlayer` | 0 |
| `players[i]`, every `i` below `PRESENTATION_MAX_PLAYERS` | all zero: `controller` `PRESENTATION_CONTROLLER_OPEN` (0), the other fields 0 and `side` null. The mission's own file decides the slots (`kit:docs/scenario-format.md`, 3.3), and a slot that is not open adds a `player<i>.controller` line to the setup log, which the host then refuses |
| `commanderDeath`, `mapping`, `lineOfSight`, `losType`, `startPositions`, `playerSlots` | 0 (the host does not read them under the campaign game type) |

**The setup log.** The host writes the record as the setup log of `kit:docs/scenario-format.md`, 3.6, and accepts the match (returns 0) only when it equals the scenario's stored log. For `frontend-endmission` (`kit:reference/setup/frontend-endmission.txt`) that is `game_type 1`, `campaign Arm Campaign` and `map Canal Crossing`, and nothing else: `difficulty` is left out when it is 1 (the session's value in that run; any other value is written as `difficulty <n>`), `local_player` is left out at 0, and the keys that the mission decides, `player_slots` and the slots are not written under game type 1. A `map` of the mission's name in the campaign (`1: A Hero Returns`) or any non-open slot makes the log differ and the host refuses (returns 1): the match then does not load.

**The match's data.** The mission that is played is the one the start branch chose (4.B.5.8: the campaign, the mission index and the difficulty); `map` does not name it. **The module keeps the chosen mission's index and its file name** (section 3 B): the file name is the key `missionfile` of the mission's section in the campaign's file, read when the start branch loads the mission (4.B.4.2, 4.B.4.3), without its extension (`AC01` for mission 0 of `Arm Campaign`), and it is kept until the next campaign or mission load, through the briefing and the match. The map the match is played on and whose picture the load's minimap items show is that file's: `maps/AC01.TNT` and the mission file `maps/AC01.OTA` (the load's `pixels RADAR%20PICTURE` of `frontend-endmission` is the picture of that map; the battle spec's 4.B.2, 4.E.3 and 4.E.9 read the same file for the match's features, start position and minimap, and its A-U4 states the name rule), whereas **every `terrain` item of the match carries the name of `map`** (`Canal%20Crossing` in frames 163 on): the name is the record's, the cells are the mission's (the battle spec's A-U4). The metal and energy of the sides are the mission's (`kit:docs/scenario-format.md` 3.3). The viewer's side of the load's frames is the session side (4.B.3), 0 in the stored run (4.A.6.2).

The module proceeds with the loading frames (4.A.6) and does not examine the result of `StartMatch`. A refusal in a live host (a mission whose data the host lacks, 4.B.4.3, U-B7) is Unrecorded: the module goes on as if the match had started.

#### 4.B.10 Sound, narration and video

- **Menu sounds** of this chapter are all requests of the sound table at -585 with no position (4.B.2.4, 4.B.5.5, 4.B.5.6, 4.B.6.4): `BIGBUTTON`, `SKIRMISH`, `OPTIONS`, `PREVIOUS`, `SMLBUTTON`, `SMALLBUTTON`, `SIDESELECT`, `SIDESELECT2`, `MORE`; all exist in `gamedata/allsound.tdf`.
- **The narration** is the file `camps\briefs\` and the mission's `narration` key (4.B.4.3) with its extension replaced by `.WAV` (`specs/presentation-music.md`, 4.10), a stream that starts after the host's own short delay (`specs/host-display.md`, 4.8, "The narration"), in the briefing's opener and again when `SHUTUP` returns to stage 1, **unless a match is loaded** (the in-match briefing dialog asks for none; the briefing after a match, from the end mission screen, does: `frontend-endmission` frame 326). Since interface 1.18 the module asks for it with `StartNarration` (`specs/presentation-music.md`, 4.10, which gives the path, the frames and the delay's owner). At 1.17 the interface gave no call that starts a stream (the sound part's section 4.9: `StopStream` is the
  only music request), and the module made none at 1.17 (gap B-G1, historical: since 1.18 it asks, as the sentence above says), and behaves as 4.B.8.2 step 1 says: a briefing whose mission has a narration shows `SHUTUP` at stage 1 until the briefing closes or `SHUTUP` is clicked (the recorded briefings show it at stage 1 throughout). It makes `StopStream` where 4.B.6.4 says (at the start, at PREVIOUS and when `SHUTUP` goes to stage 0): the start and PREVIOUS are recorded (`StopStream` in frames 159 and 344 of `frontend-endmission`, 4.B.6.4, 4.F.7), a `SHUTUP` to stage 0 is not. The same holds for the end-of-mission glamour sound (the key `glamoursound`, the end screen's chapter).
- **Video.** No screen of this chapter plays a movie. Of the briefing's features, the narration (audio) and the animated planet and panorama (GAF frames, 4.B.8) are not video. The only movies of the campaign path are the end-of-campaign movies after the last mission (the key `nomovie` of the mission file
  decides) and the intro movie of the main menu's state, which belong to the end-of-mission screens and to 4.A; they are out of scope (video playback). Nothing is substituted in this chapter.

#### 4.B.11 Helpers of the campaign screens that other chapters use

- **The Difficulty buttons** (used by the end-of-mission and the options screens): on the top layer's gadget `Difficulty` the stage := the session difficulty and the status of the gadget `Easy`, `Medium` or `Hard` (the one for the difficulty) := 1; the changed flag is set. (The layer must have a `Difficulty` gadget.)
- **The side list for the saved-game screens**: the names of the sides (the `name` keys of `gamedata/sidedata.tdf`, in side order: `ARM`, `CORE`), each with every character **after the first** raised by 32 (`Arm`, `Core`), as a list of strings.
- **The slot counts of the skirmish menu** (chapter 4.C describes the menu; these are the counts it needs, over the first `playerSlots` slots of the skirmish options, a slot is open, human or computer): the number of computer slots; the number of human slots; the index of the first open slot or -1; 1 when every slot is open; for a colour c and a slot to skip,
  1 when some other slot with a controller other than 0 has colour c; the lowest colour 0 to 9 that no slot (open or not) has, or -1; for an ally group g, the number of slots of group g with a controller other than 0.

### 4.C The skirmish screen, the map selector and the match setup


Scenario of the recorded frames: `frontend-skirmish` (`kit:reference/scenarios/frontend-skirmish.txt`), frames 74 to 273 of its stored list.
"The interface spec, section 4.3.x" is the widget kit of `specs/presentation-interface.md`. "The list" is the display list of the reference run of
that scenario (not in the kit; the kit holds its digests); every item line quoted below is a line of it, and "frame N" is its frame N.

Words defined here, used below:

- **Slot**: one row of the skirmish screen, numbered from 0. The screen has **N slots**, N from 3 to 10 (4 unless the cheat
  text changed it). A slot is **open**, **human** or **computer** (its **kind**).
- **Team**: a slot's ally group, 0 to 4, or 5 for none. **Side**: 0 (the first `[SIDEn]` of `gamedata/sidedata.tdf`, ARM) or 1
  (CORE). **Colour**: 0 to 9, the frame of the `32xlogos` entry of `textures/logos.gaf`.
- **The options**: the values the screen edits: the N slots (kind, side, team, colour, metal, energy), `commanderDeath`
  (0 or 1), `mapping` (0 or 1), `lineOfSight` (0 or 1), `losType` (0 or 1), `fixed start locations` (0 or 1), `difficulty` (0, 1 or 2),
  the map name (up to 255 bytes) and the **clicked slot** (see 4.C.2).
- **The stored settings**: the module's own copy of the skirmish settings that persist between sessions (4.C.4).
- **Reading a file as a TDF**: the module opens the file with `OpenRead`, takes its size with `Length`, reads it whole into its memory with `Read`, closes it with `Close`, and parses it as `kit:docs/files-gate.md`,
  "The TDF reading", says; a file that is missing or empty does not load.
- **The translation lookup**: the identity in every stored run. The game looks a text up in `gamedata/translate.tdf` under the column of
  the language it runs in; the language of the stored runs is English and the file has no English column: no text changes. A
  module for another language reads that file; that is not recorded.


#### 4.C.1 The skirmish screen

##### What is recorded

| Frames | Input (frame of the event) | What the screen does |
| --- | --- | --- |
| 73 | release on the single menu's Skirmish button (chapter 4.B) | the last items of the frame are `blit screen 0 0 640 480 SAVE%20UNDER#2 0 0` (the single menu closing) and `clear screen 0 0 640 480 0`, the screen blanked: the first act of opening this screen. The frame ends there. |
| 74 | none | the screen opens (below) |
| 75 to 120 | none | the screen as it stands, redrawn each frame |
| 121 | move to (322, 388) | hover on `SelectMap` |
| 122 | left down at (322, 388) | `SelectMap` pressed |
| 123 | left up | `SelectMap` released: sound `SKIRMISH`, the map selector opens (4.C.5) |
| 124 to 192 | | the selector (4.C.5) |
| 193 | left up at (485, 346), the selector's `LOAD` | sound `SMALLBUTTON`, the selector closes, the screen is redrawn with the new map name |
| 194 to 220 | | the screen, `SelectMap` the current gadget |
| 221 | move to (500, 276) | hover on `LineOfSight` |
| 222 | left down | `LineOfSight` pressed, the help text appears |
| 223 | left up | `LineOfSight` released: sound `SKIRMISH`, stage 1 `True` to 2 `Circular` |
| 224 to 270 | | the screen |
| 271 | move to (550, 445) | the pointer is over `Start`; the frame is as frames 224 to 270 (237 items), the help text still shown |
| 272 | left down | `Start` pressed |
| 273 | left up | `Start` released: sound `BIGBUTTON`, the match is started (4.C.7), the screen closes, the frame's cursor line is `anims/cursors.gaf:cursorhourglass` (4.A.2.1) |
| 274, 275 | | the loading screen (chapter 4.A; the sound spec makes `StopAll` in 274) |

##### The layer

The screen is the layer `SKIRMISH.GUI` (interface spec 4.3.1), 640 by 480 at (0, 0), opened with the background mode and with a
save-under, without dim. Its panel has `panel=` (empty: the background entry is the `BackTile` fallback of 4.3.6), `crdefault`
`Start`, `escdefault` `PrevMenu` and an empty `defaultfocus`. Its fifteen gadgets, in file order (the kit lays them out and draws
them in this order; `x y w h` are the file's; a stage button's texts are separated by `|`):

| # | name | kind | x y w h | text / stages | link, help |
| --- | --- | --- | --- | --- | --- |
| 1 | `Start` | button, centred text | 502 430 96 31 | `Start` | |
| 2 | `PrevMenu` | button, centred text | 476 379 120 20 | `Previous Menu` | |
| 3 | `TEXT` | label | 476 132 117 13 | `Location` | link `StartLocation` |
| 4 | `TEXT` | label | 476 76 119 12 | `Commander` | link `CommanderDeath` |
| 5 | `SelectMap` | button, centred text | 263 379 120 20 | `Select Map` | |
| 6 | `StartLocation` | stage button, 2 stages | 476 153 120 20 | `Fixed|Random` | |
| 7 | `CommanderDeath` | stage button, 2 stages | 476 96 120 20 | `Game ends|Continues` | |
| 8 | `Mapping` | stage button, 2 stages | 476 210 120 20 | `Unmapped|Mapped` | |
| 9 | `TEXT` | label | 476 189 117 14 | `Mapping` | link `Mapping` |
| 10 | `MapName` | label | 47 382 195 15 | (empty) | no link |
| 11 | `TEXT` | label | 476 246 119 12 | `Line of Sight` | link `LineOfSight` |
| 12 | `LineOfSight` | stage button, 3 stages | 476 267 120 20 | `Permanent|True|Circular` | |
| 13 | `HELPTEXT` | label | 42 330 447 20 | (empty) | |
| 14 | `Difficulty` | stage button, 3 stages | 476 324 120 20 | `Easy|Medium|Hard` | help `Adjust skirmish difficulty.` |
| 15 | `TEXT` | label | 476 303 118 12 | `Difficulty` | link `Difficulty` |

The labels with a link are clicked by the kit's label rule (4.3.9): a click on the text `Location` acts as a click on
`StartLocation`. Quick keys and hot keys are the kit's (4.3.11) from these texts in this order, with the texts of the rows (below)
set after the file's: the underlines of frame 75 are under `S` of `Start`, `P` of `Previous Menu`, `L`, `C`, `e` of `Select Map`,
`M`, `i` of `Line of Sight`, `D`, and in the rows under `a` of `Player` (slot 0), `o` of `Computer` (slot 1), `n` of the first
`Open` (slot 2), and nowhere in the second `Open` (slot 3: every letter of `Open` is taken).

**The line under a label's hot key** (the interface spec's 4.3.9 marks it Unrecorded and gives no row or width; the frames of this screen
record it). Only a label with a `link` has a hot key. The keys are given as the layer is laid out, gadget by gadget in index order
(4.3.11): a label takes the first character of its text, spaces skipped, that equals, case-insensitively, no button's quick key and no
label's hot key held at that moment (for a button not yet laid out, see **The file's quick keys**, 4.A.1.2; a stage button, once
laid out, holds none). An empty text gives none. When the label is drawn and is not grayed, and its text holds the key's character (compared exactly),
one `line` item follows the glyphs of the text, in C[2]. With (x, y) the label's left and top on the layer's target, a the sum of the
small font's glyph widths of the text before the first such character and k the width of that character's glyph, it runs from
(x + a, y + 11) to (x + a + k - 1, y + 11); the row is y + LH - 1, with LH = 12 the line height of the small font. a is counted from
the label's left whatever its alignment. A label with no hot key, or whose text lacks the character, has no line; a grayed label has
its fade (4.3.9) and no line. On this screen:

| Label at (x, y) | Key | a, k | The item |
| --- | --- | --- | --- |
| `Location` (476, 132) | `L` | 0, 5 | `line SKIRMISH.GUI 476 143 481 144 476 143 480 143 2` |
| `Commander` (476, 76) | `C` | 0, 6 | `line SKIRMISH.GUI 476 87 482 88 476 87 481 87 2` |
| `Mapping` (476, 189) | `M` | 0, 7 | `line SKIRMISH.GUI 476 200 483 201 476 200 482 200 2` |
| `Line of Sight` (476, 246) | `i` (`L` is taken) | 5, 4 | `line SKIRMISH.GUI 481 257 485 258 481 257 484 257 2` |
| `Difficulty` (476, 303) | `D` | 0, 6 | `line SKIRMISH.GUI 476 314 482 315 476 314 481 314 2` |

The keyboard mode is turned on when the screen opens; the kit's key commands apply: Enter selects `Start`, Escape selects
`PrevMenu`, and the selection box (4.3.10) is drawn around the current gadget in every redraw.

##### The backing picture

The screen sets a **backing picture** when it opens: the picture `bitmaps/Skirmsetup4x.PCX` of the game's files (640 by 480), kept in
a surface (target) named `bitmaps\Skirmsetup4x.PCX`. From then on every redraw of the layer begins with
`blit SKIRMISH.GUI 0 0 640 480 bitmaps\Skirmsetup4x.PCX 0 0` and draws no `BackTile` tile (the tiles are drawn only by the full draw of
the opening, before the picture is set). This is a rule of the frontend that 4.3.6 does not state; it holds for every frontend layer
that has a backing picture, whatever its open modes, and for the changed-flag redraw too. The module makes the target (640 by 480,
the name above) and makes **no `Pixels` call for it**: the list has no `pixels` item for this target (quirk C-Q1).

##### The opening (frame 74)

The frame holds, in this order (item indices of the list, from 0; every item count and index of this chapter is the stored `fc`'s and the list's own, 4.A.2.2):

1. 0, 1: the kit's full draw of a new layer (4.3.5): `blit SKIRMISH.GUI 0 0 640 480 screen 0 0` and
   `blit SAVE%20UNDER 0 0 640 480 SKIRMISH.GUI 0 0`.
2. 2 to 208 (207 items): the 80 `BackTile` sprites (10 columns by 8 rows, 4.3.6, items 2 to 81), then
   the fifteen gadgets as the file has them: the stage buttons show stage 0 (`Fixed`, `Game ends`, `Unmapped`, `Permanent`, `Easy`),
   the `MapName` label is empty, there are no rows; then the six `outline_lit` items of the selection box around the panel
   (`outline_lit SKIRMISH.GUI 0 0 640 480 -1 -1 640 480 31` to `... -6 -6 645 485 6`), items 203 to 208.
3. 209 to 401 (193 items): `blit SKIRMISH.GUI 0 0 640 480 bitmaps\Skirmsetup4x.PCX 0 0` (item 209), then the gadgets in their state
   after the setup of the screen (below): `MapName` shows the map name, the stage buttons show the options' stages, the rows are
   there, and the selection box is around `CommanderDeath`, items 396 to 401
   (`outline_lit SKIRMISH.GUI 475 95 597 117 475 95 596 116 31` to `470 90 602 122 470 90 601 121 6`).
4. 402: `blit screen 0 0 640 480 SKIRMISH.GUI 0 0`, the frame's blit of the dirty layer.
5. 403 to 595 (193 items): the same 193 items as 209 to 401, one for one.

596 items in all, `fc` 596 (2 + 207 + 193 + 1 + 193). The stored skirmish settings are loaded into the options (4.C.4) when the screen is entered, before frame 74. If the options' map cannot be loaded (4.C.5, "Loading a map"), the map name becomes the first map of the unsorted list (4.C.5); the `Difficulty` button's stage is the options' `difficulty` (0 `Easy`, 1 `Medium`, 2 `Hard`). What the items show:

1. Items 2 to 208 show the layer as the file has it: the fifteen gadgets only, the stage buttons at stage 0, `MapName` empty, no rows, no backing picture (the `BackTile` sprites).
2. Items 209 to 401 begin with the backing picture's `blit` and show the layer after the rows are added and every control is set (below), the selection box around `CommanderDeath`.
3. From item 209 on the cheat text rule (4.C.3) and the keyboard mode are on; the frame's cursor line is `anims/cursors.gaf:cursornormal`.
4. Items 403 to 595 equal items 209 to 401.

##### The rows

Let `step = trunc(200 / N)` and `y0 = trunc((180 - (N - 1) * step) / 2) + 79` (integers; `trunc` toward zero). Slot `i` (from 0)
has its row at `y = y0 + i * step`. For N = 4: `step` 50, rows at y 94, 144, 194 and 244. Each row adds six gadgets after the
file's, in this order for slot 0, then slot 1, and so on (so the gadget count is 15 + 6 N; all of them active):

| name | kind | x | width, height | picture | text and help |
| --- | --- | --- | --- | --- | --- |
| `Player<i>` | button, centred text (attribs 2) | 45 | 112, 20 | `skirmname` of `anims/skirmish.gaf`, frame 0 | text: `Player`, `Computer` or `Open` (setup step 2); no help |
| `Side<i>` | stage button, 2 stages, no text | 163 | 44, 20 | `SIDEx` of `anims/skirmish.gaf`, frame = the stage | no help |
| `Color<i>` | clickable hot spot | 214 | 20, 20 | frame `colour` of `32xlogos` in `textures/logos.gaf` | no help |
| `Allies<i>` | clickable hot spot | 241 | 40, 20 | frame `icon` of `TEAMICONSx` in `anims/skirmish.gaf` | help `Click to select an allegiance symbol.` |
| `Metal<i>` | button, centred text, no quick key (attribs 0x10002) | 286 | 46, 20 | `skirmmet`, frame 0 | text: the metal as a decimal number; help `Left click to increase metal. Right click to decrease metal.` |
| `Energy<i>` | the same | 337 | 46, 20 | `skirmmet`, frame 0 | text: the energy; help `Left click to increase energy. Right click to decrease energy.` |

All sit at `y` of the row. The buttons' widths and heights are those of frame 0 of their entry: `skirmname` 112 by 20, `SIDEx` 44 by 20, `skirmmet` 46 by 20
(so `Side` is 44 wide, not 45, and `Metal` and `Energy` 46). The `Color` hot spot is drawn by the kit as a `quad` of the picture's (1, 1) to (31, 31) onto its rectangle
(4.3.9); the `Allies` picture is compressed: the kit draws it as a `sprite` at the rectangle's top left corner (4.3.9): its
origin is that corner plus the frame's own offsets (`anims/skirmish.gaf:TEAMICONSx:10 485 267` for the corner (241, 94): offsets 244
and 173).

The setup of the screen (the state that items 209 to 401 of the opening show, above), for each slot `i` below N, in slot order:

1. If every slot is open, slot 0 becomes human and slot 1 computer (done once, before the loop).
2. The `Player<i>` text: `Player` (human), `Computer` (computer) or `Open` (open); `Player` and `Computer` go through the translation lookup (`Open` does not; the later cycling of the kind does translate it).
3. For an open slot the five gadgets `Side<i>`, `Allies<i>`, `Metal<i>`, `Energy<i>` and `Color<i>` are made inactive (not drawn, not
   hit-tested); `Player<i>` stays active.
4. `Side<i>` stage = the slot's side. `Metal<i>` and `Energy<i>` text = the values in decimal.
5. `Color<i>` picture = `32xlogos`, frame = the colour. `Allies<i>` picture = `TEAMICONSx`, frame 10 (then corrected by step 6).
6. After all slots, **the ally icons** are set (below).

Then the four option buttons (and the labels' help) are set from the options:

| Gadget | Stage 0 | Stage 1 | Stage 2 |
| --- | --- | --- | --- |
| `StartLocation` | `Fixed`, when `fixed start locations` is not 0; help `Commanders are placed at pre-determined locations.` | `Random`; help `Commanders are randomly placed on the battle field.` | |
| `CommanderDeath` | `Game ends`, when `commanderDeath` is not 0; help `Game ends when commander is destroyed.` | `Continues`; help `Game continues after Commander is destroyed.` | |
| `Mapping` | `Unmapped`, when `mapping` is not 0; help `Terrain is blacked out until explored.` | `Mapped`; help `Terrain is visible.` | |
| `LineOfSight` | `Permanent`, when `lineOfSight` is 0; help `All mapped terrain is visible.` | `True`, when `lineOfSight` is not 0 and `losType` is 1; help `Terrain elevations affect a unit's view.` | `Circular`, otherwise; help `Terrain elevations do not affect a unit's view.` |

The help is the gadget's `help` text (the kit puts it in `HELPTEXT` while the gadget is hovered, 4.3.13; the texts are passed
through the translation lookup). The `MapName` label text is set to the options' map name, and the layer is marked changed.

**The ally icons.** For each slot `i` below N: let `t` be its team and `c` the number of slots below N, itself included, whose
team is `t` and whose kind is not open. The `Allies<i>` picture is the frame of `TEAMICONSx`:

- `10` when `c` is 0 (only possible for an open slot, whose gadget is not drawn),
- `2 t + 1` when `c` is 1,
- `2 t` otherwise.

(Team 5 with two or more members shows frame 10, with one member frame 11. The recorded rows show frame 10: two slots,
both team 5.) After every change of a slot's kind or team the `Allies<i>` pictures follow this rule again.

##### The frames while the screen is open

Every frame after the opening holds, in this order (frame 75: `fc` 194; here and in 4.C.5 the item counts and indices are `fc` and leave out the `picture` lines and the cursor line, so frame 75's list holds 195 lines: the blit, the 193 items of the redraw and the cursor line; in frame 123 the three leading `picture` lines (`RADARPIC`, `TEMP RADAR PIC`, `RADARPIC`) are not counted in the indices quoted below):

1. `blit screen 0 0 640 480 SKIRMISH.GUI 0 0`, the dirty layer's blit (the layer is redrawn in every frame: the kit's
   selection box marks it changed, 4.3.10, QW7); in the frames of a layer closing or opening the order differs, below;
2. one redraw: the backing-picture `blit`, the 15 gadgets in file order, the rows, the selection box (its length is below);
3. then what the frame's input did: a button pressed or released after the frame's redraw is drawn at once, after the pass
   (4.3.7): frame 122 ends with `sprite SKIRMISH.GUI 263 379 383 399 anims/commongui.gaf:BUTTONS0:9:0,0 263 379` and the pressed
   text of `Select Map` (one pixel right and down), and frame 272 ends with the pressed `Start` (`BUTTONS0:25`, text at (533, 439)).

**The length of the redraw.** The pass is 1 (the backing `blit`) + the items of the gadgets + 6 (the selection box). A button, a stage button and a label
draw, in this order: its picture (1 `sprite`; none for a label), then one `sprite` for each character of its text other than a space (4.3.2, text drawing), then, when the
gadget has a quick key whose letter the text holds, 1 `line` (the underline, 4.3.11). A stage button has no quick key, and a button of attribs 0x10002 (`Metal<i>`, `Energy<i>`)
neither. The `Color<i>` hot spot is 1 `quad`, the `Side<i>` stage button and the `Allies<i>` hot spot 1 `sprite` each (they have no text). `HELPTEXT` with an empty text and a gadget not drawn (an open slot's five gadgets) give 0.
The pass so depends on the text of `MapName` (13 characters other than a space in `Canal Crossing`, 12 in `Coast To Coast`), on the stage texts and on the help text. The groups, with the counts of frame 75 (map `Canal Crossing`) and of frame 194 (map `Coast To Coast`):

| Group | Gadgets (in file order) | Items in frame 75 | Items in frame 194 |
| --- | --- | --- | --- |
| backing `blit` | | 1 | 1 |
| `Start` | picture 1, `Start` 5, underline 1 | 7 | 7 |
| `PrevMenu` | picture 1, `Previous Menu` 12, underline 1 | 14 | 14 |
| the two labels `Location` and `Commander` | 8 + 1, 9 + 1 | 19 | 19 |
| `SelectMap` | picture 1, `Select Map` 9, underline 1 | 11 | 11 |
| three stage buttons `StartLocation`, `CommanderDeath`, `Mapping` (stage 0: `Fixed`, `Game ends`, `Unmapped`) | 1 + 5, 1 + 8, 1 + 8 | 6 + 9 + 9 = 24 | 24 |
| label `Mapping` | 7 + 1 | 8 | 8 |
| `MapName` | the map name's characters other than a space | 13 | 12 |
| label `Line of Sight` | 11 + 1 | 12 | 12 |
| `LineOfSight` (stage 1 `True`) | 1 + 4 | 5 | 5 |
| `HELPTEXT` | empty | 0 | 0 |
| `Difficulty` (stage 1 `Medium`) | 1 + 6 | 7 | 7 |
| label `Difficulty` | 10 + 1 | 11 | 11 |
| row 0, `Player` | `Player0` 1 + 6 + 1; `Side0` 1; `Color0` 1; `Allies0` 1; `Metal0` 1 + 4 (`1000`); `Energy0` 1 + 4 | 21 | 21 |
| row 1, `Computer` | `Player1` 1 + 8 + 1; the same five gadgets 13 | 23 | 23 |
| row 2, `Open` | `Player2` 1 + 4 + 1 (the other five not drawn) | 6 | 6 |
| row 3, `Open` | `Player3` 1 + 4, no underline (no free letter) | 5 | 5 |
| selection box | 6 `outline_lit` | 6 | 6 |
| **Pass** | | **193** | **192** |

The gadget groups from `Start` to `Difficulty` (label) are 131 items in frame 75, the rows 55. The frame is 1 (the blit of the layer) + the redraw: `fc` 194 and 193. Frames 75 to 121 hold the map `Canal Crossing`
(the first of the unsorted list, 4.C.5), frames 194 to 221 hold `Coast To Coast`, which the selector's `LOAD` put in the label. A change of any text changes the redraw by one item for each character other than a space.

**Frames 221 to 223.** The move onto `LineOfSight` is in frame 221 (194 items: nothing changes); the left-down is in frame 222, the left-up in frame 223.

| Frame | Input | Items | Composition |
| --- | --- | --- | --- |
| 221 | move | 193 | 1 (the blit of the layer), then the redraw of 192: 1 + 192 |
| 222 | left down | 233 | 1, then the redraw of 192 with the help text `Terrain elevations affect a unit's view.` (35 characters other than a space, small font, at (42, 330), drawn by the `HELPTEXT` label after `LineOfSight`'s items), then the pressed `LineOfSight` at once: `stagebuttn3:4` (1) and the 4 glyphs of `True` (5 items): 1 + 192 + 35 + 5 = 233 |
| 223 | left up | 237 | 1, then the redraw of 192 + 35, in which `LineOfSight` still shows the pressed picture (`stagebuttn3:4`, `True`), then the released button at once: `stagebuttn3:2` (1) and the 8 glyphs of `Circular` (9 items): 1 + 192 + 35 + 9 = 237 |
| 224 and after | | 237 | 1 (the blit of the layer), then the redraw of 192 (which holds `LineOfSight` with `True`, 4 glyphs), + 4 (`Circular` has 8 characters, `True` 4: the difference), + 40 (`Terrain elevations do not affect a unit's view.`: 40 characters other than a space, the help text): 1 + 192 + 4 + 40 = 237 |

The help text follows the kit's hover rule (4.3.13): it first shows in frame 222 (the frame after the move onto `LineOfSight`): the pass draws
`Terrain elevations affect a unit's view.` in the small font at (42, 330), the `HELPTEXT` label's rectangle; in frame 272 (the
frame after the move onto `Start`, which has no help) the label is empty again. After a click that changes a stage button the
handler sets the new help text itself (4.C.2), as frame 224 shows (`Terrain elevations do not affect a unit's view.`).

When a click closes the screen (the successful `Start`, `PrevMenu`; 4.C.2 says which controls close and which stay),
the kit closes the layer (4.3.4): frame 273 ends with `blit screen 0 0 640 480 SAVE%20UNDER 0 0` (from the save-under of the
layer; the list names it `SAVE%20UNDER`, 4.A.1.1, the save-under names), then `clear screen 0 0 640 480 0`, the blank of the loading screen, and its cursor line is `cursorhourglass`.

#### 4.C.2 The controls of the skirmish screen

A control is a gadget selected by the kit (release, Enter, Space or a quick key). The **clicked slot** is set first, whatever
gadget it is: `Player<i>`, `Side<i>`, `Color<i>`, `Allies<i>`, `Metal<i>` and `Energy<i>` set it to the slot i (`Side2` to
2), and every other gadget (`Start`, `PrevMenu`, `SelectMap`, `StartLocation`, `CommanderDeath`, `Mapping`,
`LineOfSight`, `Difficulty`, `MapName`, `HELPTEXT` and the labels) sets it to 0. The **click mode** is the kit's: 1 when the last button-down on a button, list, slider, label or
hot spot was the left button, 2 when it was the right button, and 0 on a layer where there was none; keys that select a gadget
leave it as it was. Sounds are requests of the sound spec's gates (volume -585, no position), by table name
(`gamedata/allsound.tdf`: `BIGBUTTON`, `SKIRMISH`, `SMALLBUTTON`, `PREVIOUS`, `SKIRMISHCHEAT`; a name is matched
case-insensitively and the log writes the table's). A selected gadget closes the layer unless the rule below says it stays
(4.3.13 step 9); "stays" means the selection is cleared.

| Control | Sound | Effect | Layer |
| --- | --- | --- | --- |
| `Start` | `BIGBUTTON` (first, before any check) | the start rules, 4.C.7 | closes on success, stays when refused |
| `PrevMenu` | `PREVIOUS` | the cursor line is `cursorhourglass` (4.A.2.1); the frontend returns to the single menu (chapter 4.B). The options are not stored. | closes |
| `Player<i>` | `SKIRMISH` | cycles the slot's kind (below) | stays |
| `Side<i>` | `SKIRMISH` | side = (side + 1) mod `S`, `S` the number of sides in `gamedata/sidedata.tdf` (2); the kit has advanced the stage button itself | stays |
| `Allies<i>` | `SKIRMISH` | team = (team + 1) mod 6; the ally icons are set again | stays |
| `Color<i>` | `SKIRMISH` | by click mode: 1 steps the colour up, 2 down (below); any other click mode: nothing is changed | stays |
| `Energy<i>` | `SKIRMISH` only when click mode is 1 or 2 | energy: mode 1: `e = min(e + 500, 10000)`, then 700 becomes 500; mode 2: `e = max(e - 500, 200)`; the text of `Energy<i>` is the new value in decimal | stays |
| `Metal<i>` | the same | the same on metal | stays |
| `CommanderDeath` | `SKIRMISH` | `commanderDeath` ^= 1; the gadget's help becomes the text of the new stage (table above) and the `HELPTEXT` label is refreshed | stays |
| `StartLocation` | `SKIRMISH` | `fixed start locations` ^= 1; help and label likewise | stays |
| `Mapping` | `SKIRMISH` | `mapping` ^= 1; likewise | stays |
| `LineOfSight` | `SKIRMISH` | `lineOfSight` 0: becomes 1 and `losType` 1; else `losType` 1: becomes 0; else (`losType` 0) `lineOfSight` becomes 0 and `losType` 1; the help becomes the new stage's; the label is refreshed | stays |
| `SelectMap` | `SKIRMISH` | the map selector opens (4.C.5); the frame's cursor line is `cursornormal` (4.A.2.1, clauses 3 and 4) | stays (the selector is a new layer over it) |
| `Difficulty` | `SKIRMISH` | difficulty 0 to 1 to 2 to 0 (the options' and the game's `difficulty` together); the kit has advanced the stage | stays |
| any other gadget | none | nothing | stays |

The recorded clicks are `SelectMap` (frames 122, 123: `SKIRMISH` in 123), `LineOfSight` (222, 223: `SKIRMISH` in 223) and `Start` (272,
273: `BIGBUTTON` in 273); the others are (Unrecorded) and given from the rules of the game.

**Cycling a slot's kind** (the `Player<i>` click):

| Kind before | Kind after |
| --- | --- |
| open | computer |
| human | open |
| computer | human, when no slot below N is human; else open |

The text becomes `Computer`, `Open` or `Player` and the quick keys are chosen again. The row's gadgets and colour after the change:

| New kind | Gadgets of the row | Colour |
| --- | --- | --- |
| open | `Player<i>` active, the other five inactive | unchanged |
| computer or human, another non-open slot below N has this slot's colour | all six active | the **free colour** (the lowest colour 0 to 9 that no slot below N, open ones included, has; -1 when there is none); the `Color<i>` picture is set to it |
| computer or human, no other non-open slot below N has the colour | all six active | unchanged |

The `Allies<i>` pictures follow the ally-icon rule again.

**Stepping the colour** (the `Color<i>` click). Step the colour by +1 (left click, click mode 1) or -1 (right click, click mode 2), take the
remainder by the number of frames of `32xlogos` (10), a result of -1 becoming that count minus 1 (9); repeat while another non-open slot has the
colour. The gadget's picture frame is set to it and the layer marked changed.

**The keys.** `Start` is selected by Enter (`crdefault`) and by `S`; `PrevMenu` by Escape and by `P`; the other quick keys and hot keys
are the kit's. Every key that no keyboard command takes enters the layer's record of typed keys, and the cheat text reads it (4.C.3).

#### 4.C.3 The cheat text

The layer keeps the kit's record of its last 15 untaken keys, upper case, the newest last (interface spec 4.3.10, "The layer's record of typed keys": with the keyboard mode and key commands on, every key that
the kit's keyboard commands (Tab, Escape, Enter, Space, the arrows) do not take is shifted in before the gadgets see it, and the gadgets still act on the same key press; here the record is also the cheat's input, the screen's text rule). After every key that enters the record the screen reads the record's end:

| Ends with | N becomes | Record cleared after |
| --- | --- | --- |
| `*IV` | 4 | yes |
| `*V` | 5 | no |
| `*VI` | 6 | no |
| `*VII` | 7 | no |
| `*VIII` | 8 | yes |
| `*III` | 3 | yes |
| `*IX` | 9 | yes |
| `*X` | 10 | yes |

The rows are tested in this order and the first that matches wins (it matters only for what a record ends with after a longer
sequence). "Cleared" leaves all 15 characters of the record 0. When a row matches (guard: nothing else):

1. the options are stored (4.C.4, as the Start does), N is set to the new value and stored as the stored number of slots, and all the stored
   settings are loaded into the options again (which restores each slot below the new N from its stored keys, defaults for slots never stored);
2. the layer's gadget count goes back to 15 (the rows are removed), and the rows for the new N are added and every control is set as in the setup of the screen (4.C.1: `Player<i>` texts, stages, colours, metal, energy, ally icons, `MapName`);
3. the sound `SKIRMISHCHEAT` (table name) is requested;
4. the kit's "next" step of key navigation (4.3.10: as Tab) is made, and the layer is marked changed.

It applies even when N does not change. The rest of the keys: the kit's quick keys and hot keys act on the same key press, so the
`I` of a cheat is also the hot key of the `Line of Sight` label (it cycles the line of sight, 4.C.2) and `S`, `P`, `e` would press
buttons; that is the kit's rule, not this screen's. (Unrecorded: no stored scenario types a key on this screen.)

#### 4.C.4 The stored settings

Settings outlive a session in 3.1c; the module has no access to them, so it keeps its own copy in its memory, **for the whole
session** (it outlives a match; see State below). In the kit's runs the copy starts as the defaults ("the menus start with no saved
settings", `kit:docs/scenario-format.md`, 3.5). Its entries and defaults:

| Entry | Default |
| --- | --- |
| number of slots N | 4 |
| `commanderDeath`, `mapping`, `lineOfSight`, `losType` | 1, 1, 1, 1 |
| `fixed start locations` | 1 |
| `difficulty` | 1 |
| `side` (the campaign's side) | 0 |
| map name | the first map of the unsorted map list (4.C.5), chosen when the settings are loaded and the key is absent |
| for each slot `i`: kind | open (0) |
| side | `i mod 2` |
| colour | `i` |
| team | 5 |
| metal, energy | 1000, 1000 |

- **Read**: when the skirmish screen is entered from the single menu (frame 73; chapter 4.B makes that call), and by the cheat. A slot is
  read only for `i` below the stored N; the entry of a slot never stored keeps its default. **A read sets the session's side and difficulty too**:
  the session side (4.B.3, the value the new game screen shows and changes) becomes the stored `side`, and the session difficulty the stored `difficulty`, whatever the new game screen
  left in them (the skirmish menu then sets the difficulty from the skirmish option, 4.B.3). Recorded in `frontend-menu-settings`: the new game screen opens with `Arm` and `Medium` (frame 290), the visit sets `Core` (frame 330) and `Hard` (frame 349), and the screen opened again after `PrevMenu` shows what the visit left (frames 410 and 411: `Core`, `Hard`); after the skirmish screen
  has been entered once (frames 494 and 495) and left by `PrevMenu`, the new game screen opens with `Arm` and `Medium` again (frames 578 and 579: `Side0` at frame 1, `Side1` at frame 0, the difficulty button at its stage 1),
  since no start has written the stored side (0) or the stored difficulty (1). The side of that opening is the value to set at the skirmish entry: a module that leaves the session side as the new game screen left it shows `Core` there.
- **Written**: by the successful `Start` (before the screen closes) and by the cheat (first thing), and by the options panel's `PREV` (`(Unrecorded)`: no stored run clicks it; it writes every entry of the list from the session's current values, the `side` and `difficulty` entries among them, 4.D.3); every entry above, the slots
  only for `i` below the current N, N itself, and also the `difficulty` entry (the campaign's). `PrevMenu` writes
  nothing, so edits left with `PrevMenu` are lost when the screen is entered again.

#### 4.C.5 The map list and the map selector

##### The map list

The list is made from the files service when first needed:

1. The module lists the files `Maps\*.ota` through the `files` imports `FindFirst`, `FindNext` and `FindClose` (`kit:docs/module-abi.md`, section 17), on the disk and in the archives in search order (`state` -1, `recursive` 1), the entries in the **listing order** of `kit:docs/files-gate.md` (an entry hidden by the disk or an earlier archive is not listed). The listing is the entry `FindFirst` fills, then each entry `FindNext` fills until it returns -1; `FindFirst` returns -1 when no entry matches (the list is then empty). Each entry is filled into a 280-byte record of the module's memory, the kit's find record (`kit:docs/module-abi.md`, section 17, "The find record"; the host refuses a record whose 280 bytes are not all in the module's memory). Little-endian:

   | Offset | Size | Field |
   | --- | --- | --- |
   | 0 | 4 | attributes: for an archive's file 0x01, for an archive's directory 0x11; for a disk entry the host file system's attribute bits (read-only 0x01, hidden 0x02, system 0x04, directory 0x10, archive 0x20) |
   | 4, 8 | 4 each | 0 |
   | 12 | 4 | the write time (0 for an archive's entry), which 4.G.7 reads |
   | 16 | 4 | size in bytes (0 for an archive's directory; not read by the module in this chapter) |
   | 20 | 260 | the entry's name, zero-terminated, with its extension and no directory |

   The module keeps every name that is not `.` and not `..`, with its extension and in the order of the entries: the **unsorted list**.
2. For each name `n`: the file `maps\<n without extension>.OTA` is read as a TDF (`kit:docs/files-gate.md`, "The TDF reading"). The map is in the list
   when the file loads and has a `GlobalHeader` section and at least one section `Schema <k>` (k = 0, 1, ... while the section
   exists) whose `type` equals, ignoring case, `Network 1`, `Network 2`, `Network 3` or `Network 4`. **Where the sections are looked up**: `GlobalHeader` is a section at the top level of the
   file (the first with that name, names compared ignoring case) and each `Schema <k>` is a **sub-section of `GlobalHeader`**, not a section at the top of the file; a section
   named `Schema <k>` at the top level is never looked at, and `specials` and its sub-sections are in turn sub-sections of the schema. Every stored `.ota` file (275, 635 schemas) has exactly one top-level
   section, `GlobalHeader`, holding its schemas. A schema with no `type` field is passed over and the walk goes on to the next `<k>`; the walk stops at the first `<k>` with no section
   (Unrecorded: no stored file has a gap or a schema with no `type`). (A `GlobalHeader` section missing is fatal in the game:
   Unrecorded.)
3. The entry's text is the file name without its extension, with the case the listing gave it (the translation lookup of its lower-case form
   if that differs from the lower-case form itself, else the name: the name, in every stored run).

In the install of the stored runs: 275 `.ota` files, 99 in the list, the first of the unsorted list `Canal Crossing` (from
`btmaps.ccx`). The **sorted list** is the list ordered by the bytes of the names with `A` to `Z` folded to `a` to `z` (a stable
sort, so equal names keep their unsorted order; the names never start with a backslash; the comparison is on bytes and a space sorts before a letter:
`Core Prime Industrial Area` is before `Coremageddon`). Its row 12 is `Canal Crossing`, row 16 `Coast To Coast`, rows 12 to 23:
`Canal Crossing`, `Cavedog Links CC`, `Checker Ponds`, `Cluster Freak`, `Coast To Coast`, `Comet Catcher`, `Core Prime Industrial Area`, `Coremageddon`,
`Crater Islands`, `Crystal Cracked`, `Crystal Isles`, `Crystal Maze`.

##### Loading a map (what the screen reads of a map)

"Loading the map `m`" reads, and may fail on:

- `maps\<m>.OTA` as a TDF; when it does not load, the name tried next is the first key of the translation table whose value equals `m` without regard to case (none in English), with the file
  `maps\<that key>.OTA` and, below, its `.TNT`; the load fails when that name has no key or its file does not load either;
- its `GlobalHeader` section (a top-level section; fail: an error box of the host, not a game dialog) and the schema choice below (fail when none), the schemas being its sub-sections `Schema <k>` ("The map list", step 2);
- from the header: `missiondescription` (default `No description available`; passed through the translation lookup of its lower-case form,
  falling back to the text itself when that returns the lower-case form), `memory` and `numplayers` (strings, default empty);
- `maps\<m>.TNT` for the picture (4.C.6).

The **schema choice** (used for the number of start positions): let `P` = (the highest slot number `i`, from 0 to 9, whose slot is not open) + 1. **All ten slots of the options are looked at**, the ones at or above N too, which the screen does not show: such a slot is open (a slot never set is open, 4.C.4) unless the cheat text (4.C.3) lowered N and left the slot as it was. In the lobby (4.G.2.2, step 13; 4.G.3.1) the slots looked at are the room's ten, and a slot counts when its type is neither 0 (open) nor 4 (blocked).
When none of the slots counts, `P` is the game's current player count, which has no observable effect here (the skirmish `Start` refuses first). `P` is an input of the choice only: the number the `Start` checks is the start positions of the map (the count of the schema taken, below), against the number of computer slots below N plus 1 (4.C.7). Candidates are the sections `Schema 0`, `Schema 1`,
... whose `type` equals `Network 1`, then those equal to `Network 2`, then `Network 3`, then `Network 4` (that order of types; within a
type, in section order). A candidate's **count** is the number of sub-sections of its `specials` section whose `specialwhat` begins with
`StartPos` (ignoring case). A candidate with count `c` is taken, replacing an earlier taken one, when `c` is not 0 and
(`c` = `P`, or `P` = 0, or (`c` > the count taken so far and the count taken so far is not `P`)). The number of **start positions** of the map
is the count of the schema finally taken. (Coast To Coast and Canal Crossing have one schema, `Network 1`, with 10 start positions each.)

**Listed and loadable** (one rule for the skirmish selector, the lobby's selector (4.G.3.1) and the lobby's first map (4.G.2.2, step 13)). A map is **listed** when its `.OTA` file loads and its `GlobalHeader` has at least one sub-section `Schema <k>` with a `type` key equal (without regard to case) to `Network 1`, `Network 2`, `Network 3` or `Network 4` ("The map list", step 2); the `StartPos` sections are not looked at.
A map **loads** when, besides its file and header, the schema choice above takes a schema, which it does exactly when at least one such schema has a count that is not 0 (the first candidate with a non-zero count is always taken, whatever `P` is). So a map whose `Network` schemas have no `StartPos` section is listed and never loads; every other listed map loads.
A load that fails at the schema choice has already read the header: the mission name is the name that was asked for (not the previous map's) and `missiondescription`, `memory` and `numplayers` are the new map's, while no start-position count, unit or feature is read.
**After a failed load**: in the skirmish selector the opening, a click on a row and Up or Down show nothing, so `DESCRIPTION`, `SIZE` and the picture keep what the last map that loaded showed; `Select Map` and Enter do not look at the result: the options' map name and the `MapName` label become the text of the selected row and the selector closes, and the failure shows at the `Start` (the first row of the table in 4.C.7, whose message box is `The terrain for the selected map does not exist.`).
The lobby's selector does the same, except that its change rule makes `MAPPIC` inactive when the load fails, and that `Select Map` and Enter write the record's `map` (the mission name) and `mapCrc` (4.G.2.6) whatever the result (4.G.3.1).

##### Opening the selector (frame 123)

**One layer file, two screens.** `SELMAP.GUI` is the layer of two screens: the skirmish screen's map selector (this section) and the multiplayer lobby's (4.G.3.1). The file, its gadgets and the kit's rules are the same for both;
what differs is how the layer opens (the skirmish selector with the dim and no background, its panel at 84, 12 as the file gives it; the lobby's also centred, its panel at 73, 30: its draws on the panel's own target are the same, and the blits between the panel and the screen use that position, 4.G.1), what the layer's handler and the list's change rule do with a click on `Select Map`, `Cancel` or a row, the entries of the list and what follows the close: the controls are those of the screen that opened the layer (this section's, or 4.G.3.1's).

Guard: the screen's `SelectMap` click. The map list (above) is made; the cursor line of frame 123 is `cursornormal`: the selector finishes opening in the release's own frame (4.A.2.1, clauses 3 and 4). If the list is empty the screen opens the message box `There are no skirmish maps to choose from` (width 320; the message box is the frontend's shared dialog, chapter 4.F; Unrecorded here) and the selector does not open. Otherwise, in frame 123 after the release's own redraw
items (the released `SelectMap` button, items 194 to 204), the frame holds, in order:

1. **The dim**: `fade SKIRMISH.GUI 0 0 640 480 -24` (item 205): the skirmish layer's target faded by the kit's dim mode (4.3.3).
2. **The layer** `SELMAP.GUI`: 494 by 420 at (84, 12), opened with the dim mode and the no-background mode (4.3.3), a save-under. Its full draw:
   `blit SELMAP.GUI 0 0 494 420 screen -84 -12` (item 206), `blit SAVE%20UNDER#2 0 0 494 420 SELMAP.GUI 0 0` (207; the second live save-under: the module makes it with `TargetCreate` and `Target` of `SAVE%20UNDER`, 4.A.1.1), then pass 1 of the gadgets (below), then the selection box around the panel (`outline_lit SELMAP.GUI 0 0 494 420 -1 -1
   494 420 31` to `-6 -6 499 425 6`), items 317 to 322.
3. **The setup**: the backing picture `bitmaps/DSELECTMAP2.PCX` (640 by 480; its target `bitmaps\DSELECTMAP2.PCX`, no `Pixels`, C-Q1); the list
   gets the sorted list (below), the slider is drawn (items 323 to 343 of the frame: bar and knob, 21 items), the list's selection is moved to the
   row of the options' map name (below), then the first map's information is shown (4.C.6: 3 items, 344 to 346) and the keyboard mode turned on.
4. **The redraw** (items 347 to 606): `blit SELMAP.GUI 0 0 494 420 bitmaps\DSELECTMAP2.PCX 0 0`, the list, `Cancel`, `Select Map`, the slider,
   the map's picture (`quad`), the two labels, the slider's end buttons. No selection box (the current gadget is the list).

**The frames after the opening** (124 to 192). A frame in which nothing is pressed holds `fc` 261 items (frames 125 to 171): `blit screen 84 12 578 432 SELMAP.GUI 84 12`,
and the 260 items of the redraw of item 4 above. Frame 124 holds 262: its first item is `blit screen 0 0 640 480 SKIRMISH.GUI 0 0`, before the blit of the selector. The skirmish layer under the selector is blitted
to the screen in the frame after the dim (it was changed by the dim of frame 123, drawn after that frame's own blit of it) and in no later frame while the selector is open; its pixels in the blit are the dimmed ones.

The gadgets of `SELMAP.GUI` (file order; the panel has `crdefault` `MAPNAMES`, `escdefault` `PREVMENU`, `defaultfocus` `MAPNAMES`, `panel=NULL`):

| # | name | kind | x y w h | content |
| --- | --- | --- | --- | --- |
| 1 | `MAPNAMES` | list box, left text (attribs 1) | 60 86 230 193 | rows set below |
| 2 | `PREVMENU` | button, centred | 356 360 96 20 | `Cancel` |
| 3 | `LOAD` | button, centred | 357 325 96 20 | `Select Map` |
| 4 | `SLIDER` | slider (vertical, group 1 with the list) | 305 75 16 203 | range 197, knob size 175 |
| 5 | `MAPPIC` | hot spot, not clickable | 347 147 125 125 | picture set below |
| 6 | `DESCRIPTION` | label, shrinks | 60 300 235 31 | `Description` |
| 7 | `SIZE` | label, shrinks | 60 330 235 18 | `Size` |

The kit adds the slider's two end buttons (4.3.8: the vertical slider becomes y 85, height 183; the end buttons are `SLIDERS:6` at (305, 75) and
`SLIDERS:8` at (305, 268)). The first redraw of the selector draws, in order: `Cancel` (`BUTTONS0:12` at (356, 360), text `Cancel` with underline), `Select Map` (`BUTTONS0:12` at (357,
325), text with underline), the slider (bar and knob of size 175 at 0: the list has no text rows yet, so the bar keeps the file's knob size, interface spec 4.3.8, "Knob size from the list"; the knob is sized from the list only once the list is given the sorted list, below), `fill SELMAP.GUI 347 147 472 272 85` (the hot spot has no picture yet: the kit's
`fill` in C[7], which is 85, 4.A.1.5), the labels at their file texts (`Description` at (60, 300), `Size` at (60, 330), small font), and the two end buttons.

**The list's rows.** The list has `n` rows (99), the lines being the sorted list. Its height is cut to a multiple of LH + 2 (4.3.5): 192; its
row step is LH + 1 = 15 (the large font: LH = 14); `V = trunc((192 - 2) / 15) = 12` rows are visible. With h = 192 the cut height,
s = 15 the row step and f = trunc(h / s), the list's **largest first row** is n - f when f is at least 1 and below n (here
99 - 12 = 87), 0 when f is n or more, and n - 1 when f is 0. Selecting the row of the options' map name:
the list's selection is set to the index `s` of the first row whose text equals the name byte for byte (none: row 0); when `s` is below the
first shown row or above the last shown row (`s` > 11 here), the first shown row becomes `min(s, largest first row)`: `s` = 12, first row 12 (so frame 123's rows start at
`Canal Crossing`). The slider follows: its knob size is `trunc(q * (h - 3))` where `q` is the double-precision (64-bit) quotient of the integers `V` and `n`, a real number (`q` = 12 / 99 = 0.1212..., not 0), times the integer `h - 3`, `h` being the slider's height after its end buttons (183): `trunc(0.1212... * 180)` = `trunc(21.8)` = 21, and at least 10 (the quotient is taken first: for V = 7 and n = 10 the product of the double 0.7 and 180 is just under 126 and the knob is 125); its
range is `h - knob - 3` = 159; its knob position is `trunc(range * first / largest first row)` = `trunc(159 * 12 / 87)` = 21. Each row `k` of the 12 shown draws
its text (large font) at (62, 88 + 15 k) (4.3.9); the selected row `fade ... 30`: `fade SELMAP.GUI 62 88 291 104 30` for the selected row 0 of the first shown.
The layer has a backing picture: the list first draws `copy SELMAP.GUI 60 86 290 278 bitmaps\DSELECTMAP2.PCX 60 86 289 277 60 86` (its rectangle copied from
the picture; the tiling of 4.3.9 is for a layer without one).

**The vertical slider.** For the slider at (x, y) with height h (here 305, 85, 183; w 16), the bar's
`limit = y + h - 1`: `sprite` of frame 0 of `SLIDERS` at (x, y); frame 1 at y + 16, then every 16 while `yy + 16 - 1 <= limit`; frame 2 at `limit - 16 + 1`.
The knob of size `K` at position `p`: top `t = y + 3 + p`, `cap = t + K - 1`, x = x + 3 (308): frame 3 at (308, t); frame 4 at (308, t + 1), (308, t + 4), ... while `yy + 3 < cap`; one more frame 4 at
(308, cap - 3); frame 5 at (308, cap). (Frames: 0, 1, 2 are 16 by 16; 3 and 5 are 10 by 1; 4 is 10 by 3; the end buttons are 16 by 10.) The recorded knobs: 175 at 0 (the file's, in that first redraw),
21 at 0 (after the list is set up) and 21 at 21 (after the scroll).

##### In the selector

- **A click on a row** (left button-down in the list's hit rectangle, 4.3.9): the row `floor((py - top - 2) / 15) + first` is selected (frame 172: the click at (190, 167) is at
  local (106, 155): row `floor(67/15) + 12` = 16, `Coast To Coast`). In that frame the list is drawn again at once: the `copy`, then one `sprite` for each non-space character of the 12 shown rows (160 glyph sprites, 4.3.9), with the new `fade` at (62, 148) after the glyphs of the selected row (162 items), and then **the selection
  callback** runs: the map of the row is loaded (above); if that succeeds the map's information is shown (4.C.6): `DESCRIPTION` and `SIZE` get their texts and the picture is made (3 items in frame 172:
  the `sprite`, the `clear`, the `quad`). The labels show in frame 173's redraw. The list does not select the gadget (no attribs 0x40): the selector stays.
  **The counts.** A row, a label and a button text are glyph sprites, one for each character that is not a space. An idle frame of the selector has `fc` 261 = 7 (2 `blit`, `copy`, `fade`, `quad`, 2 `line`) + 160 (the rows' glyphs) + 54 (the labels' glyphs: `16 X 17  Four land masses separated by` and `canals.` are 37, `16 mb  Players: 2, 4, 8` is 17, of `Canal Crossing`) + 40 (the buttons' sprites and glyphs and the slider's). **Frame 172 has `fc` 426**: the 261 of an idle frame, then the list's 162 items above, then the 3 items of the picture. **Frames 173 to 191 have `fc` 255**: the labels' glyphs are those of `Coast To Coast` (`7 X 4  Water between two coasts. Weak` and `tides.` are 35, `16 mb  Players: 2` is 13: 48), so 261 - 54 + 48 = 255.
- **`LOAD`** (frame 193: left up at (485, 346) = local (401, 334)): sound `SMALLBUTTON`; the options' map name becomes the text of the list's selected row (not translated back), the map is loaded again, and the
  `MapName` label of the skirmish layer below becomes that text; the selector closes (below). **`MAPNAMES` selected by Enter** (the list is the Enter gadget): the same without the sound.
- **`PREVMENU`** (`Cancel`, Escape): sound `PREVIOUS`; nothing else; the selector closes.
- **Any other gadget** (the slider and its end buttons, the hot spot, the labels): nothing, the selector stays.

**Closing** (frame 193): the kit's close (4.3.4): the frame's redraw shows `Select Map` pressed (`BUTTONS0:13`), the release draws it released (`BUTTONS0:12`), then
`blit screen 84 12 578 432 SAVE%20UNDER#2 84 12` (item 266; the module passes `SAVE%20UNDER` to `Blit` and to `TargetFree`, 4.A.1.1), then the skirmish layer, its dim being over, is redrawn (item 267 on: `blit SKIRMISH.GUI 0 0 640 480 bitmaps\Skirmsetup4x.PCX 0 0`, the pass, with the
selection box now around `SelectMap`, which became the current gadget when it was selected; the pass is 192 items, `Coast To Coast` being the map name, and no `blit` of the layer to `screen` comes before it, so the frame holds `fc` 459 items). The map picture's target `RADARPIC` is freed.

#### 4.C.6 The map's information and the picture

**When**: when the selector opens (guard: the map of the list's selected row loads, which is the options' map when the list has it, else row 0), and each time the selection of the list changes (guard: the map of the new row loads). The frame's changed flag is set.

1. `SIZE` label text: `<memory>  <the translation lookup of "Players">: <numplayers>` (two spaces after `<memory>`), with `memory` and `numplayers` the header strings: `16 mb  Players: 2, 4, 8`
   for `Canal Crossing`, `16 mb  Players: 2` for `Coast To Coast`.
2. `DESCRIPTION` label text: the translated `missiondescription`. The kit draws these labels wrapped (4.3.2) in the small font: `DESCRIPTION` is 235 wide and
   31 high (h > 2 LH + 1, wrapped), `SIZE` is 18 high (one line). The wrap is the kit's, with M 235 and the height 31 (so up to three lines, at y 300, 314 and 328:
   each line takes 14 of the 31, and a line is drawn while the height left is above 0; a third line is Unrecorded); the stored lines are
   `16 X 17  Four land masses separated by` / `canals.` (rows at y 300 and 314) and `7 X 4  Water between two coasts. Weak` / `tides.`. The second is the case
   of 4.3.2's rule that a break byte is not counted in the width it ends: the line `7 X 4  Water between two coasts. Weak` is 234 wide, and the space after `Weak` ends the line (the next break is the end of the string, which would make it wider than 235), so `Weak` stays on it and `tides.` starts the next.
3. The picture of `MAPPIC` (below). If the TNT has no minimap or cannot be read, the hot spot gets no picture and the kit draws its `fill` in C[7] (85) over its rectangle (not recorded for
   a map without).

##### The map's picture

The picture is made from the map's TNT file `maps\<name>.TNT`, read with `OpenRead`, `Read`, `Seek` and `Close` (`Seek` to an offset, then `Read`):

- the header: the 32-bit values at byte 4 and byte 8 are `cw` and `ch`, the map's size in 16-pixel cells; the 32-bit value at byte 0x28 is the offset of the minimap; bit 0 of the
  value at 0x2c is set when the minimap is present (otherwise: no picture);
- at the offset: a 32-bit width `tw`, a 32-bit height `th`, then `tw * th` colour bytes, row by row. Both are 252 in the stored maps; the rules below take `tw` = 252 (the row length of
  every `T` access); other sizes are Unrecorded.

Let `T` be those bytes (252 by 252), `S` = 125, `MW = 16 * cw - 32`, `MH = 16 * ch - 128`. All divisions are 32-bit integer divisions truncating toward zero, and in `a * b / c` the product is formed first:

```text
if MW >= MH:  dwx = S;                  dhy = trunc(MH * S / MW);  sw = 252;                 sh = trunc(MH * 252 / MW);
              ox = 0;                   oy = trunc((S - dhy) / 2)
otherwise:    dwx = trunc(MW * S / MH); dhy = S;                   sw = trunc(MW * 252 / MH); sh = 252;
              ox = trunc((S - dwx) / 2); oy = 0
dty = trunc(((sh - 1) << 16) / dhy)        rs = trunc(((sw - 1) << 16) / dwx)
Out(x, y) = 0 for every (x, y) of the 125 by 125 picture, then, for r = 0 .. dhy - 1 and k = 0 .. dwx - 1:
    if oy + r <= 123 and ox + k <= 123:   Out(ox + k, oy + r) = T[ ((r * dty) >> 16) * 252 + ((k * rs) >> 16) ]
```

So the row 124 and the column 124 of the 125 by 125 picture stay 0 (C-Q2). `Out` has the colour bytes of `T` unchanged (no palette lookup).

The display items, in the order of frame 123 (items 344 to 346) and frame 172 (the last three):

1. `sprite TEMP%20RADAR%20PIC 0 0 252 252 @RADARPIC:252x252:<hash> 0 0`: the picture named `RADARPIC` (252 by 252, pixels `T`, offsets 0, 0, transparent index 0) drawn at (0, 0) on the target
   `TEMP RADAR PIC` (252 by 252, made for the purpose and freed after the `quad`).
2. `clear RADARPIC 0 0 125 125 0`: the target `RADARPIC` (125 by 125, the previous map's target of that name freed before the new one is made) cleared to colour 0.
3. `quad RADARPIC <ox> <oy> <min(ox+dwx+1, 125)> <min(oy+dhy+1, 125)> @TEMP%20RADAR%20PIC:252x252:<hash> <ox>,<oy> <ox+dwx>,<oy> <ox+dwx>,<oy+dhy> <ox>,<oy+dhy> 0,0,<sw-1>,0,<sw-1>,<sh-1>,0,<sh-1>`: for
   `Canal Crossing` `quad RADARPIC 4 0 122 125 @TEMP%20RADAR%20PIC:252x252:8effc523437128c2 4,0 121,0 121,125 4,125 0,0,236,0,236,251,0,251`; for `Coast To Coast`
   `quad RADARPIC 0 27 125 98 @TEMP%20RADAR%20PIC:252x252:459a07658ec912d9 0,27 125,27 125,97 0,97 0,0,251,0,251,141,0,141` (the area is the corners' box, x from `ox` to `ox + dwx + 1`, y from `oy` to `oy + dhy + 1`, cut to the 125 by 125 target: `4 0 122 125` and `0 27 125 98`). The picture of this item is the target
   `TEMP RADAR PIC` as a picture named `TEMP RADAR PIC` of 252 by 252 with the pixels of `T`, which no `Pixels` call gives.
4. The picture the hot spot draws is the target `RADARPIC`'s pixels `Out` as a picture named `RADARPIC` (125 by 125): the layer's redraw draws
   `quad SELMAP.GUI 347 147 472 272 @RADARPIC:125x125:<hash> 347,147 471,147 471,271 347,271 1,1,124,1,124,124,1,124` (the kit's hot spot rule, 4.3.9).

The module calls `Picture` for the three pictures it makes (252 by 252 `RADARPIC`, 252 by 252 `TEMP RADAR PIC`, 125 by 125 `RADARPIC`), `TargetCreate` and `TargetFree` for the two targets as above, and the item calls
named. The module gives `Picture` the name, size and pixels and names the picture in the item calls (`Sprite`, `Quad`) by the same string, in the `@` form `@<name>:<w>x<h>:<hash field>` (the words of 4.A, "The name of a picture the module made"): `<name>` is `RADARPIC` or `TEMP%20RADAR%20PIC`, and the two fields are the size and the HB of the picture's pixels, which the module writes and the host does not read. The two 252 by 252 pictures hold the same pixels `T`, so their hash fields are equal; the 125 by 125 `RADARPIC` is a third string.

#### 4.C.7 Start and the match

##### The click on Start

Guard of the whole: `Start` is selected (a release on it, Enter, or the quick key `S`). The sound `BIGBUTTON` is requested first. Let `c` be the number of computer
slots below N and `h` the number of human slots below N. The first row of this table whose condition holds applies (all message boxes are the frontend's shared message box, chapter 4.F; Unrecorded):

| Condition | Result |
| --- | --- |
| the options' map does not load (4.C.5, "Loading a map") | message box `The terrain for the selected map does not exist.` (width 480); the selection is cleared; the screen stays |
| `c` < 1 or `h` < 1 | message box `There must be at least one player and one computer opponent` (width 480); the screen stays |
| `c` + 1 is greater than the number of start positions of the map (4.C.5) | message box `There are too many players enabled for this map` (480); the screen stays |
| every non-open slot below N has the same team and that team is not 5 | message box `All players may not be in the same allied group.` (480); the screen stays (with no non-open slot outside team 5 the condition does not hold; a single team-5 slot among others of one team does not hold it either) |
| none of the above | the stored settings are written (4.C.4), the cursor line is `cursorhourglass` (4.A.2.1), `StartMatch` is called with the match below, and the layer closes (4.C.1, frame 273's last items); the loading frames of 4.A.6 follow (4.C.7, "The result of `StartMatch`") |

"The screen stays" is the kit's: the selection is cleared and the layer is neither closed nor redrawn differently (no stored case: Unrecorded).

**What the match holds.** From the record: each human or computer slot has its colour and side; a human slot is a human player and the match's local player is the **last human slot**; a computer slot is a computer player; an open slot is empty. Each human or computer slot is allied with itself and with every non-open slot of its team when the team is not 5. The module makes none of this beyond the record.

##### `PresentationMatch`

`StartMatch` is called once, in the frame of the release (frame 273), with:

| Field | Value |
| --- | --- |
| `gameType` | 2 (`PRESENTATION_GAME_TYPE_SKIRMISH`) |
| `campaign` | null (unread) |
| `map` | the options' map name, as the list gave it (`Coast To Coast`) |
| `difficulty` | the game's `difficulty` (the `Difficulty` button's stage: 0, 1 or 2) |
| `commanderDeath`, `mapping`, `lineOfSight`, `losType` | the options' |
| `startPositions` | `PRESENTATION_START_POSITIONS_FIXED` (0) when `fixed start locations` is not 0, else `_RANDOM` (1) |
| `playerSlots` | N |
| `localPlayer` | the last human slot below N |
| `players[i]`, i below N | `controller`: 0 (open), 1 (`PRESENTATION_CONTROLLER_AI`, a computer slot), 2 (`PRESENTATION_CONTROLLER_HUMAN`, a human slot). A human slot is 2 and a computer slot is 1 (C-Q3). `side`: the name of side `i`'s side in `gamedata/sidedata.tdf`, the `name` key of `[SIDE<side>]` as the side data spells it (`ARM` for side 0 and `CORE` for side 1 in the stock file; the module gives the file's spelling); the host refuses a name that is not one of the game's side data. `team`: the slot's team (0 to 4, 5 none). `color`: the colour (0 to 9, or -1 when none was free). `metal`, `energy`: the values. |
| `players[i]`, i from N | unread (zero) |

For an open slot the fields after `controller` are unread by the host; the module gives the slot's values anyway.

**The setup log of `frontend-skirmish`** (`kit:reference/setup/frontend-skirmish.txt`). The screen's state at the click of frame 273 is: N = 4; slot 0 human, side 0, team 5, colour 0, 1000, 1000; slot 1
computer, side 1, team 5, colour 1, 1000, 1000; slots 2, 3 open; `commanderDeath` 1, `mapping` 1, `lineOfSight` 1, `losType` 0 (the click of frame 223), `fixed start locations` 1, `difficulty` 1; map `Coast To Coast`
(chosen at frame 193). The record is `gameType` 2, `map` `Coast To Coast`, `difficulty` 1, `commanderDeath` 1, `mapping` 1, `lineOfSight` 1, `losType` 0, `startPositions` 0, `playerSlots` 4, `localPlayer` 0,
`players[0]` = (2, `ARM`, 5, 0, 1000, 1000), `players[1]` = (1, `CORE`, 5, 1, 1000, 1000), `players[2]` and `[3]` open. The host writes the setup log by `kit:docs/scenario-format.md`, 3.6: a key whose value is its
default is left out, except `map` and every non-open slot's `controller`. Which keys are left out here: `game_type` (default 2), `difficulty` (1 = default 1), `commander_death` (1), `mapping` (1),
`line_of_sight` (1), `start_positions` (written only as `random`), `local_player` (0 is the first human slot), and for each slot `side` (0 is ARM and 1 is CORE: the default is the slot number mod 2),
`team` (5), `color` (the slot number), `metal` and `energy` (1000). Written: `map`, `los_type 0` (the default is 1), `player_slots 4`, `player0.controller human`, `player1.controller ai`.
`player_slots` is 4: the screen has four slots (the default N), the slots 2 and 3 are open, and the default of the key is "the highest named slot plus one", slot 1 being the highest
slot with a `controller` key, so 2; 4 is not 2, so the key is written; it makes the two open slots part of the match (open slots below the player count are set up as empty players,
`kit:docs/scenario-format.md`, 3.2). The record above gives a setup log equal to the scenario's.

##### The result of `StartMatch`

The module goes on to the loading frames of 4.A.6 after the Start click and does not examine the result of `StartMatch`: the layer closes as the table above says. The gate's host answers 0 to the one `StartMatch` of `frontend-skirmish` when the setup log it writes from the record equals the scenario's, and 1 otherwise; the log is compared in the `frontend` scope (`kit:docs/presentation-gate.md`, "The match the menus start"). What follows a refusal in a live host is Unrecorded: the module goes on as if the match had started. The stored settings are written before `StartMatch` is called.

**What a campaign start shares with it** (4.B.9). The record of a campaign mission has the `map` of the same stored settings entry (4.C.4: the options' map name, the one the skirmish screen last wrote at a successful Start, or the first map of the unsorted list while none was written: `Canal Crossing` in `frontend-endmission`, whose menus never enter the skirmish screen), passes no player (every `players[i]` open, so the setup log has no slot line) and is judged by the same comparison of the setup log with the scenario's stored one. It differs in the game type (1), the `campaign` string and the frames that follow the call (4.A.6.2, "The frames of a campaign start"). A skirmish start that follows a campaign start in one session reads the settings as the campaign left them: the campaign start writes no map and no slot (it writes only the side and the difficulty, 4.B.5.8 step 5).

### 4.D The options screens, the settings and the help, briefing and game settings dialogs

#### 4.D.1 The screens of this chapter

Two kinds of frames show them.

- **Frames with no view** (scope `frontend`): the options screen opened from the frontend's menus (4.D.3 to 4.D.6). It opens
  from two menus, the single-player menu (button `Options`) and the network service selection menu (button `SETTINGS`), both
  belonging to chapters 4.B and 4.E; both open it with the menu's layer on top of the stack and leave the frontend's state unchanged,
  so the frames in which it is open are the menu's frames with the layers of this chapter above the menu's layer.
- **Frames with a view** (scope `interface`): the dialogs the in-game options menu opens: help, the mission briefing, the
  game settings and the restart dialog (4.D.7 to 4.D.10), over the battle. The in-game options panel with its four pages and the restart dialog are recorded
  by `ui-restart-dialog`, `ui-options-speed-undo`, `ui-options-visual-restore`, `ui-options-sound-pages` and `ui-options-music-page` (kit v187), and the speed page of a controller in watch mode by `ui-watch-speed` (4.D.4), and the rules below
  cite their frames. The frontend's own panel and its music page are recorded by `frontend-menu-settings` (frames 55 to 258: the panel's opening, the music page with its clicks on `MUSIC`, `TRACKTYPE`, `TRACKMODE`, `UNDO`, `RESTORE` and `CANCEL`; 4.D.3, 4.D.5, 4.D.6); the other pages of the frontend's panel, the help, the briefing and the game settings dialogs stay Unrecorded, and so do **clicks on `NOTRAK` and on `MUSICVOL` in the frontend's music page** `(Unrecorded)`: the stored frames show both at the values of the page's opening (4.D.5) and click neither (they are clicked in a match, `ui-options-music-page`).

Unreachable in the stored data and by the module's inputs: the standalone video mode dialog `SELVMODE.GUI` (no caller opens
it); the window's close request is the interface spec's (4.8.4), and a frame with no view does not receive it.

##### Words used here

The words of the interface spec section 4.3 (layer, gadget, open modes, handler, selected, "stays", changed flag, key
commands, keyboard mode, current gadget, redraw, full draw, dirty), and section 4.8 (options flag, pause request,
`gameType`, "plays S", the option values). **The options panel** is the layer an `Options` button opens: `PREFS.GUI` when a match
is loaded (interface spec 4.8.3) and `STARTOPT.GUI` when none is. **A page** is a layer opened over the panel and merged
into it (interface spec 4.3.3, "Merging"), one for each of the buttons `SPEEDS`, `SOUND`, `MUSIC`, `VISUALS`. **In a match** means
that the module has a view (`PlayerView` not null); that picks the panel's file.
The button names are those of the files: `SPEEDS` is captioned `INTERFACE`, `PREV` is captioned `OK`.

#### 4.D.2 The options and the settings

##### The option values

The module keeps these values in its own memory (State, below). They are created at `Load` with their first values below,
outlive every match and every screen, and are the same values the other chapters read under the names given.

| Option | Range | First value | Read by |
| --- | --- | --- | --- |
| interface type | 0 left click, 1 right click | `PresentationLoad.interfaceType` (a host event `PRESENTATION_INPUT_INTERFACE_TYPE` sets it too) | the interface spec 4.7 |
| message lines | 0 to 30 | 10 | the interface spec 4.7 (messages) |
| text scroll (seconds) | 0 to 20 | 10 | the interface spec 4.7 (messages) |
| scroll speed | 1 to 65 | 32 | the interface spec 4.7 (camera) |
| game speed | 1 to 21 | 10 | the speed held of the interface spec (4.7, "The game speed"), which the speed page's `GAME` slider asks for through `Speed` (not in watch mode) and the panel's restores put back through `RestoreSpeed` (4.D.4, 4.D.6) |
| effects volume | 0 to 64 | 27 | the sound spec 4.2 |
| sound mode | 0 off, 1 flat, 2 positional | 1 | the sound spec 4.2 |
| speech switch | on, off | on | the sound spec |
| unit chat level | 0, 5, 10 | 10 | the sound spec |
| unit chat text level | 0, 5, 10 | 5 | the sound spec |
| acknowledgement effects flag | on, off | on | nothing (no screen shows it; Undo and Cancel copy it, D-Q1) |
| build effects flag | on, off | on | nothing (no screen shows it; Undo and Cancel copy it and the speech switch takes it, D-Q1) |
| music volume | 0 to 64 | 32 | nothing |
| CD music | off, on | on | nothing |
| play order | 1 play all, 2 random, 3 repeat, 4 custom | 4 | nothing |
| selected track | 0 and up | 0 | nothing |
| locked track | 0 and up | 1 (the music page's `Repeat`, 4.D.5: its first write with the play order 3 can set it to 0) | nothing |
| gamma | 0 to 20 | 12 | nothing (4.D.5, "Gamma") |
| anti-alias | off, on | on | the battle spec (the kept pictures) |
| shadows | off, on | on | the battle spec (4.C.9, "The three shadow options"); the console line `+shadow` toggles it |
| unit shadows | off, on | on | the battle spec (the same section); the console line `+tshadow` toggles it |
| feature shadows | off, on | on | the battle spec, option `B-Opt-1` |
| shading | off, on | on | the battle spec (the kept pictures) |
| dithered fog | off, on | off | the battle spec, option `B-Opt-2` |
| display size | 640 by 480 and the list of 4.D.5 | 640 by 480 | nothing |
| the track category of each track | 0 to 4 (Building, Battle, Victory, Defeat, Unused), one for each track 0 to the player's number of tracks, and for track 1 when it has none (`specs/presentation-music.md`, section 3) | track 0: 1 (Battle: `ui-options-music-page`, frame 14, `TRACKTYPE` at stage 1; `frontend-menu-settings`, frames 97 and 98); every other track: 0 (Building: every run starts the table so, `kit:docs/scenario-format.md`, section 3.5; track 1 is shown in `ui-options-music-page`, frame 53, and `frontend-menu-settings`, frame 99); a track above the player's number of tracks: the page shows one only with no tracks, track 1, the locked track's first value, which the play order 3 selects until the next comparison (4.D.5; frame 53 of `ui-options-music-page`), and nothing writes its entry (`specs/presentation-music.md`, section 3) | nothing |

**The music player's tracks** (at 1.17 a kit gap, section 2; since 1.18 the kit gives them, section 2, the row of the music player's facts). The music page (4.D.5) reads two numbers the module does not choose: the player's number of tracks and its current track. Before the first match of a session, in the menus, the player has 16 tracks and its current track is 1, and no recorded frontend input changes either (`frontend-menu-settings`, frames 98 and 99; the effect of the page's four disc buttons with these 16 tracks is `(Unrecorded)`, 4.D.5: no stored frame clicks one; at interface 1.17 the module, which had no music call, treated them as changing nothing the page shows, and since 1.18 they act on the music part's player, `specs/presentation-music.md`, 4.7); in a match it has no tracks and no current track, which is the number 0 (`ui-options-music-page`: `NO DISC` from frame 14 on). Since interface 1.18 the two numbers are the music part's (`specs/presentation-music.md`, sections 3, 4.2, 4.5 and 4.7): N is `TrackCount`, which the gate's host answers 16 in a run that starts in the menus and 0 in one that starts in a match (`kit:interfaces/presentation.h`, `MusicCalls`), its picks move the current track and a stop sets it back to 1, and the four disc buttons act as its 4.7 says; that replaces the rule below that the module keeps 16 and 1 throughout a match the menus started and that the disc buttons change nothing the page shows. **When the state is one or the other**: it is a property of how the run started, not of a match starting. A run that starts in the menus (`PresentationLoad.map` empty, 4.A) has 16 tracks and the current track 1 from its first frame, and nothing in the interface changes either at `StartMatch` or at the load's frame (`PRESENTATION_MATCH_LOADED` comes in the first frame with a view): at interface 1.17 the module kept 16 and 1 throughout the match of such a run (since 1.18 the music part's picks and stops move the current track, as above), `frontend-menu-settings`'s frames 832 to 862 included (no stored frame of a match that the menus started shows the page, so the state during that match is `(Unrecorded)`, and 16 and 1 was this spec's rule at 1.17); a run that starts in a match (`PresentationLoad.map` set) has 0 tracks and the current track 0 from its first frame, as in `ui-options-music-page`. What the menus after a match show is Unrecorded.

The first values are those of a machine with no saved settings, which is the state of every kit run
(`kit:docs/scenario-format.md`, section on the menus). The sound spec section 3 gives the same four sound defaults. The effects
volume, the sound mode, the speech switch and the unit chat levels are the sound spec's options; feature shadows and dithered fog are the
battle spec's `B-Opt-1` and `B-Opt-2` (the console lines `+fshadow` and `+dither` toggle them as well). One value of each pair is the value of the
other chapter: a change on a screen of this chapter is seen by it at its next frame, and a console toggle is seen by the
screens. **The shadow options** are the battle spec's three: the shadows decide the draw of structures and, together with the unit shadows, of units; the
feature shadows decide the features. `ui-options-visual-restore`: with the unit shadows off and the shadows on, the letter `n` of `draw` ends the units' `model`
items and not the structures' (frame 45); with the shadows off it ends both (frame 96).

**What the module can persist.** Nothing: reading and writing the player's saved settings is **not available to the module** (the host's
per-user settings: `HOST_SCOPE_GAME` of `kit:interfaces/host.h`; the module's files imports are the 13 read calls of `kit:docs/module-abi.md`,
section 17, and it has no setting call; kit gap table, section 2). The interface gives no setting call; the module therefore starts with
the table's first values, keeps its changes in memory for the session, and "saved as the player's settings" below has no
observable effect. The single saved setting the interface carries is the interface type, in `PresentationLoad`. The saved
settings hold more than this chapter's values (the skirmish menu's slots, the nickname, and so on); they belong to the
chapters of the screens that show them.

##### The backup

When the options panel opens (4.D.3 and the interface spec 4.8.3, step 4) the module copies every option of the table above
into a **backup**: interface type, message lines, text scroll, scroll speed, game speed, effects volume, sound mode,
speech switch, acknowledgement effects flag, build effects flag, unit chat level, unit chat text level, music volume, CD
music, play order, locked track, the category of each track (the table's row), gamma, the six visual options
(anti-alias, shadows, unit shadows, feature shadows, shading, dithered fog) and the display size. Not copied: the selected
track. A second opening replaces the backup (`ui-options-visual-restore`: console lines change the shadows and the dithered fog between three visits, and each visit's
Undo and Cancel give back the values that visit opened with: frames 60, 119 and 127). Cancel (4.D.3) and the pages' Undo buttons (4.D.6) copy values back from it.

##### Restore

The Restore buttons of the pages set the page's options to fixed values (4.D.6). They are the first values of the table
except where 4.D.6 says otherwise (the interface spec 4.8, "option values", lists the speed page's).

#### 4.D.3 The options panel of the frontend

##### Where it opens, and the frames it fills

The panel's opening starts in the frame that handles the release of the left button on `Options` of the single-player menu or on
`SETTINGS` of the multiplayer connection menu (chapters 4.B and 4.E give those buttons, their sounds and their cursor). No frontend
state changes. While the panel or a page is open only the top layer sees the input (interface spec 4.3.13), and the menu
below is not drawn again until it is the top layer again (below, "Closing").

##### Opening

When no match is loaded, in this order (recorded: `frontend-menu-settings`, frames 55 to 58):

1. In the frame of the release (55) the handler of `Options` plays `OPTIONS` (4.B.2.4), then the whole `screen` is cleared to colour 0: `clear screen 0 0 640 480 0`. This blank ends the frame (4.A.1.1), whose cursor line is `cursorhourglass 506 229`.

Steps 2 to 7 are made in the next frame (56), which ends with them: it holds no update, no copy of the layers and no sound, and its cursor line is the hourglass, as frame 55's (4.A.1.1, frame-end point 5; 4.A.2.1, clause 5):

2. A target `FLIPSURFACE` is made with the size of the layer below the panel (the menu's layer: its panel's width and height, `w` by `h`) and given that layer's
   pixels as the layer's target stands at that moment, by `PictureFromTarget`, as the interface spec 4.8.3, step 1, does at 128 by 352 for the options menu's panel: the picture `FLIPSURFACE` is made from the
   rectangle 0 0 to `w - 1` `h - 1`, both corners included, of the target of the layer below, as every item drawn on it so far has left it (offsets 0 0, transparent index 0; `kit:docs/presentation-interface.md`, "`PictureFromTarget`"),
   and `Pixels` draws that picture at 0 0 on `FLIPSURFACE`: `pixels FLIPSURFACE 0 0 <w> <h> @FLIPSURFACE:<w>x<h>:<HB>` (the `picture` line before it holds the bytes, `kit:docs/display-log.md`, "The display list"). The module draws no item of its own to find these pixels (`kit:docs/presentation-interface.md`, "`PictureFromTarget`"). The frontend's recorded case is frame 56: `pixels FLIPSURFACE 0 0 640 480 @FLIPSURFACE:640x480:2d46e0b5f734796b`, the first item of the frame, the picture of `SINGLE.GUI` as frame 55's items left it; the interface spec's recorded case is the one of `ui-dialogs`, frame 33.
3. A target `BKUPSURFACE` of 300 by 480 takes the screen: `blit BKUPSURFACE 0 0 300 480 screen 0 0` (the second item). The screen is the cleared one.
4. `STARTOPT.GUI` opens with the no-background mode, key commands turn on, and the layer is drawn in full
   (interface spec 4.3.3): `blit STARTOPT.GUI 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER 0 0 640 480 STARTOPT.GUI 0 0` (the panel's save-under is `SAVE%20UNDER` in the list; the single player menu's, made in frame 23, is `SAVE%20UNDER#2`, 4.A.1.1, the save-under names), then the 81 items of the full draw: the eight buttons in the file's order (`SOUND`, `SPEEDS`, `VISUALS`, `PREV`, `CANCEL`, `MUSIC`, `RESTORE`, `UNDO`), each a `sprite` of `anims/commongui.gaf:BUTTONS0:8` at its position (120 by 20)
   followed by the glyphs of its caption (a `line` under the quick key's letter), (75 items), and last the selection box with no current gadget yet: six `outline_lit` rings around the whole layer, the first `outline_lit STARTOPT.GUI 0 0 640 480 -1 -1 640 480 31` (the list's `x 6` form). There is no `BackTile` tiling (no background). Its backing picture is `bitmaps\options4x.PCX` (640 by 480, found through the files service); the
   opener sets it after the full draw, and asks for a redraw that copies it (interface spec 4.3.5, "A redraw", step 1): `blit STARTOPT.GUI 0 0 640 480 bitmaps\options4x.PCX 0 0` and the same 75 items of the buttons, then the six rings of the selection box on `PREV`, the first `outline_lit STARTOPT.GUI 477 284 599 306 477 284 598 305 31` (82 items). The module makes no `pixels` item for the backing picture. The panel's
   file position is (0, 0), its size 640 by 480, its `defaultfocus` gadget is `PREV`, which therefore is the current gadget
   and wears the selection box (key commands on); the Enter gadget is none (no button of the file begins with `OK` or `NEXT`), and the
   Escape gadget is `PREV` (`escdefault` is empty, and `PREV` is the first button whose name begins with `PREV` or `Cancel`).
5. The layer's handler is the panel's (below), the keyboard mode is on.
6. The backup is taken (4.D.2).
7. `MUSIC` is grayed when the machine has no music device, a fact the kit does not give. The in-game panel follows the same rule, and the interface spec 4.8.3 takes the
   device as present: every stored panel draws `MUSIC` as the other buttons, with no `gray` item (`ui-options-music-page`, frames 11 and 12; `frontend-menu-settings`, frame 56). **`MUSIC` is not grayed**
   (the device is taken as present).

Frame 56 holds 167 items: the `pixels` item, the backup's blit, the opener's `blit` to `screen`, the save-under blit with the 81 items of the full draw (82), and the backing picture's blit with the 81 items of the redraw (82). It ends there: the copy of the layers comes in the next frame.

No light bar runs in the frontend, and the panel plays no sound when it opens (the menu's own button played one, in frame 55). The frames
that follow have the cursor line of the layer below the cursor's rule (interface spec 4.3.13, step 6: inside the panel's
rectangle the cursor is `cursornormal`): frame 57, the first update, is normal. **The frames while the panel is open.** Frame 57 begins with the copy of the layers: `blit screen 0 0 640 480 SINGLE.GUI 0 0` (the layer below, dirty since the opening) and `blit screen 0 0 640 480 STARTOPT.GUI 0 0`,
then the redraw of the panel (the 82 items of the opening's redraw): 84 items. Each later update does the same with the panel alone, since the selection box sets the changed flag at every update (interface spec 4.3.13, step 5; quirk A-Q4 is the main menu's case): `blit screen 0 0 640 480 STARTOPT.GUI 0 0` and the 82 items, 83 items in each of frames 58 to 95.

**The panel's gadgets** (`STARTOPT.GUI`, all active; positions in the layer's pixels):

| Gadget | Kind | Position, size | Caption | Notes |
| --- | --- | --- | --- | --- |
| `SOUND` | radio button (`attribs` 18), group 30 | 68, 82; 120 by 20 | `SOUND` | quick key `S` |
| `MUSIC` | radio button, group 30 | 68, 132; 120 by 20 | `MUSIC` | quick key `M`; not grayed (step 7) |
| `SPEEDS` | radio button, group 30 | 68, 182; 120 by 20 | `INTERFACE` | quick key `I` |
| `VISUALS` | radio button, group 30 | 68, 232; 120 by 20 | `VISUALS` | quick key `V` |
| `PREV` | button, group 243 | 478, 285; 120 by 20 | `OK` | quick key `O`; `defaultfocus`, Escape gadget |
| `CANCEL` | button, group 243 | 478, 325; 120 by 20 | `Cancel` | quick key `C` |
| `RESTORE` | button, group 243 | 478, 365; 120 by 20 | `Restore Default` | quick key `R` |
| `UNDO` | button, group 243 | 478, 405; 120 by 20 | `Undo Changes` | quick key `U` |

(The gadget order of the file is `SOUND`, `SPEEDS`, `VISUALS`, `PREV`, `CANCEL`, `MUSIC`, `RESTORE`, `UNDO`; the keyboard moves by
position, interface spec 4.3.10.)

The quick keys of the table (`S`, `M`, `I`, `V`, `O`, `C`, `R`, `U`) are the layout's choice (4.3.11) in a menus session before its first match, where every full draw of a layer drops the keys of its buttons first (4.A.1.2): with a page merged
into the panel in such a session, the panel's buttons choose the same keys again (a page's own buttons hold no file key at that layout). Once a match has loaded in the session that drop does not happen, and a merged page's buttons still hold their
file keys when the layout runs again over the whole layer (interface spec 4.3.3, "Merging"): a key a page button holds is not free for the panel's buttons. With the speed page, whose stage button `UNITCHAT` holds `O`, `PREV` (text `OK`) takes `K`; with the
visual page, whose stage button `SHADING` holds `O`, `PREV` takes `K`; with the sound page, whose button `TEST` holds `c`, `CANCEL` takes `a` and `PREV` keeps `O`; with the music page no panel key changes. Every other button of the panel keeps the key of the table. The in-game panel's pages are other
files and give the keys of interface spec 4.8.3. Recorded there, by the underlines of the panel's buttons: with the speed page `PREV` takes `K` and `CANCEL` keeps `C`
(`ui-options-speed-undo`, frame 22); with the sound page (`ui-options-sound-pages`, frame 16), the visual page (`ui-options-visual-restore`, frame 52) and the music page
(`ui-options-music-page`, frame 15) `PREV` keeps `O` and `CANCEL` takes `a`; `SOUND`, `SPEEDS`, `VISUALS` and `MUSIC` keep `S`, `I`, `V` and `M` with all four.

##### The panel's buttons

Every selection of a gadget of the panel, whatever it is, first sets the gadget's state to pressed (peers of its group released
and drawn), and then, with no match loaded, the whole panel is redrawn at once (interface spec 4.3.5, "A redraw", with its
background picture and the selection box) and the layers are blitted to the screen (the panel is dirty: `blit screen 0 0 640 480 STARTOPT.GUI 0 0`).
That ends the frame (4.A.1.1). Recorded, the click on `MUSIC` (`frontend-menu-settings`: the pointer moves onto it in frame 95, the button goes down in frame 96, which selects it (`MUSIC` is a radio button), and comes up in frame 97; frame 96, 173 items, cursor `cursornormal 128 142`): the copy of the layers `blit screen 0 0 640 480 STARTOPT.GUI 0 0`;
the update's redraw of the panel, 82 items with the box on `PREV`, followed by the 7 items of the pressed `MUSIC` (a `sprite` of `BUTTONS0:9` at 68 132 and the glyphs of its caption, drawn at once on the press, one pixel lower and right than the released button's); then the selection's redraw: the backing picture's
`blit STARTOPT.GUI 0 0 640 480 bitmaps\options4x.PCX 0 0` and the 81 items with `MUSIC` pressed (`BUTTONS0:9`) and the six rings of the selection box on it (the first `outline_lit STARTOPT.GUI 67 131 189 153 67 131 188 152 31`), 82 items; and last the copy `blit screen 0 0 640 480 STARTOPT.GUI 0 0`.
The rest of the handler, the button's sound first and then its effect, is made in the next frame (97), which ends where the button's effect does and holds no update (4.A.1.1, frame-end point 5):

| Gadget | Plays | Effect |
| --- | --- | --- |
| `SPEEDS` | `OPTIONS` | the speed page opens (4.D.4); the panel stays |
| `VISUALS` | `OPTIONS` | the visual page opens (4.D.5) |
| `MUSIC` | `OPTIONS` | the music page opens (4.D.5) |
| `SOUND` | `OPTIONS` | the sound page opens (4.D.5) |
| `PREV` | `OPTIONS` | the panel closes (below); the values are saved as the player's settings: the module has no settings call (4.D.2), but the stored settings of 4.C.4 take every entry from the session's current values, the side and difficulty among them, which a later entry into the skirmish screen reads (`(Unrecorded)`: no stored run clicks `PREV`) |
| `CANCEL` | `PREVIOUS` | every option goes back to the backup (4.D.6, "Cancel"); the panel closes |
| `RESTORE`, `UNDO` | none | nothing: the button stays pressed (D-Q5) |

**A page's opening**, the frame that follows the selection (`MUSIC`: frame 97, 439 items), in this order. The layer's names in the list follow 4.A.1.1, the save-under names.
1. The panel is opened again over itself, with the no-background mode, as in step 4 of the opening: `blit STARTOPT.GUI#2 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER#3 0 0 640 480 STARTOPT.GUI#2 0 0` and the 81 items of its full draw (the selection box with no current gadget, as in frame 56), 83 items.
2. The page merges into it (interface spec 4.3.3, "Merging"): the layer loses its save-under, `blit screen 0 0 640 480 SAVE%20UNDER#3 0 0`, takes the page's name (`MUSIC` for `MUSIC.GUI`: the layer's name is the string the page was opened with, without the file's `.GUI`; the speed page `SPEEDS.GUI` and the visual page `VISUALS.GUI` keep the file's whole name and the sound page is `SOUNDS`; only `MUSIC` is recorded)
   and gets new targets: `blit MUSIC 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER#4 0 0 640 480 MUSIC 0 0`, then its full draw, in which the layer's no-background mode is gone: the 80 tiles of the background first (`sprite MUSIC <x> <y> <x+64> <y+64> anims/commongui.gaf:BackTile:<f>:0,0 <x> <y>`, row by row, x from 0 to 576 in steps of 64, y = 0 for the first row, 64 to 384 for the six rows after it and 416 for the last (flush with the bottom of the layer; 4.3.6 of the interface spec),
   `f` = 0, then 1 eight times, then 2 in the first row; 3, 4 eight times, 5 in each of the six rows after it; 6, 7 eight times, 8 in the last row), then the gadgets of the merged layer in the order of the layer, the panel's eight buttons and the page's (4.D.5, "The order of the page's items" for the music page), as the file leaves them before the opening has given them their values (every stage button at its first stage, the knob of `MUSICVOL` at 292, `MUSIC` released), and the selection box on `PREV` (`outline_lit ... MUSIC 477 284 599 306 477 284 598 305 31`): 216 items with the save-under's blit.
3. The page's values are set (4.D.5), its radio button on the panel is pressed (`MUSIC`: `BUTTONS0:9`), the page's backing picture (`bitmaps\optmusic4x.PCX` for `MUSIC`) is set and the layer redrawn once over it: `blit MUSIC 0 0 640 480 bitmaps\optmusic4x.PCX 0 0` and the 136 items of the redraw (no tile: the picture covers them), 137 items.
4. The saved screen goes back and both targets are freed (the interface spec 4.8.3 gives the same sequence in a match; this is done once, in the frame of the first page that opens, and not again): `blit screen 0 0 300 480 BKUPSURFACE 0 0` (the cleared screen), the last item. The cursor line is `cursornormal`.

The next update (frame 98) is the copy `blit screen 0 0 640 480 MUSIC 0 0` and the redraw (137 items), and so on at every update: the page's layer is dirty at every update for the same reason as the panel's. Selecting a panel button while a page is open is the pages' rule
(4.D.4): the page closes, then the panel's rule applies to the button: the frame that handles the selection holds the update's copy of the layers and redraw of the page, the page's close (`blit screen 0 0 640 480 SAVE%20UNDER#4 0 0`, the page's save-under), then the panel's pressed redraw and its copy as above, and ends there.
Recorded, `CANCEL` (`frontend-menu-settings`: the pointer moves onto it in frame 255, the button goes down in 256 and comes up in 257, which selects it; frame 257, 228 items): `blit screen 0 0 640 480 MUSIC 0 0`, the page's redraw (143 items), `blit screen 0 0 640 480 SAVE%20UNDER#4 0 0`, the redraw of the panel layer below (82 items: `CANCEL` and `MUSIC` pressed, the selection box still on `MUSIC`), `blit screen 0 0 640 480 STARTOPT.GUI 0 0`; the sound and the effect come in frame 258.

**Closing** (`PREV`, `CANCEL`, Escape): the layer closes by the kit (interface spec 4.3.4): the cleanup above if no page opened
before (the blit of the backup, the two targets freed), `blit screen 0 0 640 480 SAVE%20UNDER 0 0` from the layer's save-under, the layer freed, and
the menu's layer, now the top, is dirty and blitted in full at the next copy of the layers. The close ends its frame (4.A.1.1, frame-end point 5): with a page opened before, frame 258 of `frontend-menu-settings` (after `CANCEL`) holds that one item and the cursor line; the next frame (259) begins
with `blit screen 0 0 640 480 SINGLE.GUI 0 0` and the menu's redraw as its update: 64 items, the copy of the layer and then the redraw of 63 items, whose first item is the backdrop's blit (frames 259 and 260 hold 64 items each). The options flag of the interface spec 4.8 is not involved in
the frontend (no battle).

#### 4.D.4 The speed page

The page is `SPEEDS.GUI` (640 by 480 file, position (0, 0)): the panel (4.D.3) is closed over by a new `STARTOPT.GUI` layer that loses its
targets after the page's items (4.D.3; interface spec 4.8.3, "The speed page"), `SPEEDS.GUI` merges into it with its gadgets moved by the file's panel
position (0, 0), and the layer is named `SPEEDS.GUI` (640 by 480, with save-under). The backing picture is `bitmaps\optinterface4x.PCX`, set
after the full draw, with a redraw that copies it. `SPEEDS` is pressed (status 1). Key commands are on, every label gets `attribs` 8,
the keyboard mode is on. The panel's gadgets stay in the merged layer with the rules of 4.D.3.

In a match the page is `SPEEDSRT.GUI` and the rules are the interface spec 4.8.3, with the numbers of Exactness below. Recorded by `ui-options-speed-undo` (frames 21 and 22; a controller who is not in watch mode) and by `ui-watch-speed` (a controller in watch mode, "Watch mode on the speed page" below),
in the layer's pixels: `UNITCHAT` at (141, 102) (`stagebuttn3`; `Medium` at the first values, stage 1) and `LEFTCLICK` at (141, 220) (`stagebuttn2`; `Left Click`, stage 0), both 120 by 20;
`RESTORE` at (141, 270) and `UNDO` at (141, 305), both `BUTTONS0:8`; the static labels `Game`, `Screen Scroll`, `Unit Chat`, `Text Lines`, `Text Delay (secs)` and `Button Interface`
and no digit near the sliders (D-Q3). A click on `LEFTCLICK` (frames 24 to 27) and one on `UNITCHAT` (frames 28 to 31) each draw the pressed picture, then the next stage (`Right Click`;
`stagebuttn3:2`) and play `OPTIONS`; the page stays. `UNDO` (frames 32 to 35): pressed in frame 33, and in frame 34 the page closes and opens again (`SPEEDSRT.GUI#2`, its full draw and its redraw),
showing `Left Click` and `Medium`; it sends no command. The eight sounds of tick 11 in the sound log (the menu being open, `steps` 0) are `OPTIONS` and `PANEL` of the panel's opening, then
`OPTIONS` for `SPEEDS`, `LEFTCLICK`, `UNITCHAT`, `UNDO`, `PREV` and the menu's `Resume`.

**The gadgets of `SPEEDS.GUI`**, with their effect (the sliders' values and steps are the interface spec 4.8.3 and 4.8.6; "ranges" are the
values the option takes, the slider's `top`):

| Gadget | Kind, position, size | top | Effect |
| --- | --- | --- | --- |
| `GAME` | slider 281, 102; 121 by 16 | 21 | the interface spec's rule for `GAME` (4.8.3, "The speed page"): unless the page is in watch mode ("Watch mode on the speed page", below), `Speed(s)` with s = max(1, value) and at most 20, which becomes the game speed option; a value of 21 also adds the message line `Game Speed  +10` (it goes to the message ring; nothing shows it before a match). In watch mode the rule does nothing: no call, no line, and the game speed option keeps its value. The slider's change rule also runs once at the page's opening, so the opening calls `Speed` with the game speed option (10 at the first opening), except in watch mode. Recorded in a match by `ui-options-speed-undo` (not in watch mode) and `ui-watch-speed` (in watch mode); Unrecorded in the menus |
| `SCREEN` | slider 281, 159; 121 by 16 | 65 | scroll speed := max(1, value) |
| `TXTSCROL` | slider 281, 215; 121 by 16 | 20 | text scroll := value |
| `MAXLINES` | slider 281, 271; 121 by 16 | 30 | message lines := value |
| `UNITCHAT` | stage button 282, 326; 120 by 20 (`Off|Medium|Full`, 3 stages) | | plays `OPTIONS`; unit chat text level := 5 times the stage |
| `LEFTCLICK` | stage button 281, 383; 120 by 20 (`Left Click|Right Click`, 2 stages) | | plays `OPTIONS`; interface type := the stage |
| labels | `TEXT` 283, 82 `Game Speed`; `TEXT` 282, 139 `Screen Scroll`; `TXTTEXT` 284, 194 `Screen Text Delay`; `TEXT` 301, 363 `Interface`; `TEXT` 279, 306 `Unit Text Acks`; `TEXT` 283, 250 `Text Lines`; `GAMETEXT` 298, 93 (no text) | | drawn by the kit's label rule |

At the opening the knob of each slider is set from the option (the knob arithmetic below), the stage buttons take `UNITCHAT` = unit chat text level / 5 and `LEFTCLICK` = interface type, and each slider's change rule runs once.
The values are not changed by that run (Exactness proves the round trip exact for every value of every slider of this chapter); only the
game speed rule has an effect that matters (game speed 21 becomes 20, and nothing else, but for the `Speed` call it makes).

The page's other buttons are the panel's (`PREV`, `CANCEL`, `SOUND`, `VISUALS`, `MUSIC`, `SPEEDS`): the page closes (the layer
is freed with its targets), the panel's rule of 4.D.3 for that button applies, and `SPEEDS` reopens the page. `UNDO` and `RESTORE` act on the page (4.D.6).

**Game speed in the frontend.** The game speed option is the speed held of the interface spec (4.7, "The game speed"; the battle spec's 4.A.8, "The speed held"): 10 at the start of a menus session, and the `GAME` slider changes it through `Speed` (above), so that the driver paces the next match with it (the `StartMatch` record carries no speed; `kit:interfaces/presentation.h` 1.13, `Speed` and `RestoreSpeed`; `kit:docs/presentation-interface.md`, section 4). The slider applies its rule unless the page is in watch mode
(below); before any match the watch flag is 0, so it applies. The panel opens in the menus only with every player of the match table not active, so the page in the menus is never in watch mode. The panel's Cancel and the speed page's Undo and Restore put the speed back as 4.D.6 says.

**Watch mode on the speed page.** The page is in watch mode when **both** hold: the watch flag is 1, and the `ViewPlayer.active` of `PlayerView.controller`, in the view of the frame (the latest the module has been given in this match), is not 0 (a frame of the menus has no view, and then the page is not in watch mode, even when the flag was left at 1 by an earlier match: in the menus the page never is). The second condition is Unrecorded: the controller's `active` is 1 in every stored run. The test is made at each opening of the
page (the panel's `SPEEDS`, and the reopening after `UNDO` or `RESTORE`), at each change of the `GAME` slider, and at `UNDO` and `RESTORE`.

The watch flag is the module's own state: the view does not hold the controller's watch mode (`ViewPlayer.watching` is the lobby's watch setting, which a match load does not read to make a player only watch, and it stays 0 for the watching controller of `ui-watch-speed`). It is
- set to 0 at each match load (the frame of `PRESENTATION_MATCH_LOADED`), and 0 at `Load`;
- set to 1 when a `SIM_EVENT_WATCH_MODE_NOTICE` or a `SIM_EVENT_WATCH_PROMPT` whose `args[0]` is the controller (`PlayerView.controller`) is handled (the interface spec 4.8.7, step 1 of the frame); an event of another player does nothing to it;
- never set to 0 by anything else in a match: the in-game Watching button of the control dialog (4.G.4.2) sets the lobby setting that `ViewPlayer.watching` holds and not this flag.

Both events are sent in the tick in which the controller is placed in watch mode, so the flag is set in the frame that holds the event (`kit:docs/sim-events.md`, `SIM_EVENT_WATCH_PROMPT` and `SIM_EVENT_WATCH_MODE_NOTICE`). A controller placed in watch mode with no event (a computer player alive and no combat player left, the notice's second condition) is Unrecorded, as is a controller who is in watch mode from the match load (the lobby's watcher flag, 4.G): the flag is 0 for both, which is the module's choice, not the reference's behaviour (the reference's page asks nothing there).

What the page does in watch mode (and what it sends in the same situations when the flag is 0):

| Moment | Not in watch mode | In watch mode |
| --- | --- | --- |
| the page opens (the press on `SPEEDS`; the reopening after `UNDO` or `RESTORE`) | `Speed(game speed option)` | nothing |
| each run of the `GAME` slider's change rule (a move of the held knob that changes its position, a click beside the knob, a step of an arrow, a Left or Right key: the interface spec's 4.3.8; the rule also runs once at the page's opening; a press on the knob and a release that move nothing run it no more, `ui-score-panel` tick 271 and `ui-message-keys` tick 121) | `Speed(s)`, s as in the table above | nothing: no call, no line, and the game speed option keeps its value (Unrecorded: no stored output shows the option); the knob itself moves and is redrawn as outside watch mode |
| `UNDO` | the options take the backup (4.D.6), the page reopens and the opening calls `Speed(backup game speed)` | the options take the backup, the page reopens, and `RestoreSpeed(backup game speed)` is called once (Unrecorded: the call writes nothing, and no stored output shows it or its order against the reopening) |
| `RESTORE` | the options take the first values (4.D.6), the page reopens and the opening calls `Speed(10)` | the options take the first values, the page reopens, and `RestoreSpeed(10)` is called once (Unrecorded, as for `UNDO`) |
| `PREV` and the other panel buttons | nothing | nothing (the panel's `CANCEL` calls `RestoreSpeed` with the backup's game speed in both cases, 4.D.6) |

`RestoreSpeed` writes no `speed` record and adds no message line (section 2).

**Recorded by `ui-watch-speed`** (game type 3: slot 0 is the controller, slot 1 a remote human, slot 2 a computer player; the commander of slot 0 self-destructs at tick 20, and the match goes on). In the scenario file an `input T.K` is delivered to the frame K after the frame of tick T that has `steps` 1 (`input 346` is frame 349, `input 346.K` frame 349 + K; the recording lists the same). The stored UI log has no `speed` record at all, the commands list of the run holds no command, and the two stored views of ticks 335 and 345, both before the panel opens, hold `gameSpeed` 10.
- Frame 333 (tick 330, `steps` 1): the event list holds `SIM_EVENT_WATCH_MODE_NOTICE` with `args[0]` 0, the controller; the watch flag becomes 1 here. The notice's box opens in the same frame (4.G.4.2, `ui-watch-notice` shows it alone). The stored views of ticks 335 and 345 hold `controller` 0, `active` 1, `watching` 0, the controller's own `unitCount` 0 with `unitsCreated` 1, `endFlags` 0 and `gameSpeed` 10: nothing in them says that the controller is in watch mode.
- The click on `OK` (525, 270; frames 343 to 345) closes the notice in frame 346. `F2` goes down in frame 348 (tick 345) and up in frame 350 (`input 346.1`); the in-game menu is open for the clicks below.
- Frames 352 (move), 353 (press) and 354 (release), at 61 248: the options panel opens (sounds `OPTIONS` and `PANEL`, tick 346), as in `ui-options-speed-undo` (11.2 to 11.4).
- Frames 356 (move), 357 (press) and 358 (release), at 61 249: `SPEEDS`. The page opens in frame 357, the press (the UI log of `ui-options-speed-undo` has its `speed 10` between its press and release lines). Here the log has the press line and then the release line with nothing between them: the opening calls no `Speed`. Sound `OPTIONS` (tick 346).
- Frames 360 (move to 200 160), 361 (press, on the `GAME` knob), 362 (move to 164 160, the held knob dragged left) and 363 (release): the knob follows the drag and its redraw is drawn (frame 362, the drag, has 8 items more than frames 361 and 363, as a drag outside watch mode does); the slider's change rule, which runs when the knob moves, does nothing in watch mode: no `speed` record, and the speed held stays 10. Outside watch mode the drag to a lower value asks for a lower speed (compare `ui-score-panel` tick 271, `speed 1`).
- Frames 365 (move to 200 441), 366 (press: `UNDO` drawn pressed) and 367 (release): `UNDO`; the page closes and opens again in frame 367 (`UNITCHAT` and `LEFTCLICK` as the backup shows them) and `RestoreSpeed(10)` is called (the backup's game speed is 10; the data show only that no `Speed` is asked and no `speed` record is written, and the call follows from the rule). Sound `OPTIONS`; no `speed` record.
- Frames 369 (move to 200 407), 370 (press) and 371 (release): `RESTORE`; the page reopens in frame 371 with the first values and `RestoreSpeed(10)` is called (as for `UNDO`, only the absence of a request is shown). Sound `OPTIONS`; no `speed` record.
- Frames 373 (move to 61 392), 374 (press) and 375 (release): `PREV` closes the panel; frame 375 is also the frame of tick 347 (`steps` 1), with the move to 300 300. Sound `OPTIONS`; nothing is sent.
The sound log of tick 346 is `OPTIONS`, `PANEL`, then `OPTIONS` four times (`SPEEDS`, `UNDO`, `RESTORE`, `PREV`), and the display digests of the frames 349 to 375 are the interface scope's.

The interface spec (section 2, "What the interface reads") and the battle spec (4.A.8, A-U19) take the controller's watch mode as clear in game type 3 (the view does not hold it); `ui-watch-speed` is the stored run that shows a controller in watch mode, and its speed page is the rule that this section states with the watch flag. The other rules that name watch mode (the banners, the speed keys, the chat dialog, the score panel) are Unrecorded.

**The texts of the counters.** The interface spec 4.8.3 says that `MAXLINES` and `TXTSCROL` write `MAXLINESTEXT` and `TEXTSCROLLTEXT`. No
`.GUI` file of the game data holds a gadget of either name, so those writes find no gadget and draw nothing: no digit appears
next to the sliders on `SPEEDS.GUI` or on `SPEEDSRT.GUI` (D-Q3).

#### 4.D.5 The sound, music and visual pages

All three open as the speed page does (4.D.4): a new panel layer that loses its targets, the page merged into it, the panel's radio button of the page
pressed (status 1), key commands on, labels with `attribs` 8, keyboard mode on, a full draw, then the backing picture and a
redraw. In a match the pages are the `...RT.GUI` files, merged into the panel's `PANEL` gadget as the interface spec 4.8.3 says; the gadgets named
below are the same in both files. Positions below are the file's; in the frontend the layer adds the page file's own panel
position ((0, 0), or (0, 1) for `SOUNDS.GUI`), and in a match the 150 by 352 page is centred in the 150 by 354 `PANEL`, which moves its gadgets by (128, 1)
(the stored speed page: `GAME` at x 141, y 25).

##### The sound page

File `SOUNDS.GUI` (640 by 479, position (0, 1)) in the frontend, picture `bitmaps\optsound4x.PCX`, panel button `SOUND`; in a match `SOUNDSRT.GUI`.
Gadgets:

| Gadget | Kind, frontend position, size | Effect |
| --- | --- | --- |
| `MODE` | stage button 277, 101; 120 by 20; `Off|Mono|3D`, 3 stages | sound mode := the stage; see below |
| `VOLTEXT` | label 277, 149; 120 by 18; `Sound Volume`; active only while the sound mode is not 0 | |
| `FXVOL` | slider 276, 171; 121 by 16 (in a match 122 wide); top 64; locked while the sound mode is 0 | effects volume := the slider's value |
| `SPEECH` | stage button 277, 236; 120 by 20; `Off|Medium|Full`, 3 stages; grayed while the sound mode is 0 | plays `OPTIONS`; speech switch := the stage is not 0; unit chat level := 5 times the stage |
| `TEST` | button 276, 284; 120 by 20; `Sound Test`; grayed while the sound mode is 0 | `PlayFile` of the file `sounds\explode.wav` (logged `explode.wav`) at volume -585, under the sound spec's gates (4.8 of that spec); the button stays |
| labels `TEXT` | `Sound Mode`, `Unit Sounds` | |

(In a match: `MODE` 14, 24; `FXVOL` 12, 68; `VOLTEXT` 12, 51; `SPEECH` 13, 108; `TEST` 14, 152, caption `TEST`; and `RESTORE` and `UNDO` are in the page file. `ui-options-sound-pages`,
frame 16, draws them in the layer's pixels, 128 to the right and 1 down: `MODE` (142, 25) with `Mono`, `SPEECH` (141, 109) with `Full`, `TEST` (142, 153), the bar of `FXVOL` from 149 to 253 with its end buttons at 140 and 253, the knob at 190,
`RESTORE` (141, 270) and `UNDO` (141, 305), and the labels `Sound Mode`, `Sound Volume` and `Unit Sounds`.)

At the opening: the knob of `FXVOL` from the effects volume (the Exactness rule); each slider's change rule runs once (effects volume := the slider's value); `SPEECH`
takes the stage unit chat level / 5 when the speech switch is on and 0 when it is off; `MODE` takes the sound mode; `VOLTEXT` is
active when the mode is not 0; `FXVOL`, `TEST` and `SPEECH` are grayed (locked for the slider) when the mode is 0.

Selecting `MODE`, in this order (the stage has advanced by the kit before the handler runs): the sound mode becomes the stage (0, 1 or 2); when it is 0, **`StopAll`**; when it is 1
and no match is loaded, **`Loop`** of `BGM` (under the sound spec's gates, which the mode just set decides); `MODE` takes the mode as its stage; `VOLTEXT` is active when the mode is not 0 and `FXVOL`, `TEST`, `SPEECH` are grayed when it is 0; the
selection is cleared (the page stays); then plays `OPTIONS` (so a switch to mode 0 plays nothing, the gate being closed). The changed
flag is set by every selection on the page.

Recorded in a match (`ui-options-sound-pages`, four visits; sound log ticks 5, 14, 17 and 48). Three clicks on `MODE` step `Mono` to `3D` (frame 20), `Off` (frame 24) and `Mono` (frame 36): the log
has `OPTIONS` for the first, `stop_all` alone for the second and `OPTIONS` for the third, with no `Loop` (a match is loaded). The `stop_all` comes with the click that makes the stage 0, as D-Q2 says (the handler reads the new stage). With the mode 0 (frames 25 to 36) `gray` and `fade -20` items cover the bar of `FXVOL` with its two end buttons (149, 69
to 253, 85), `SPEECH` (141, 109 to 261, 129) and `TEST` (142, 153 to 262, 173); `Sound Volume` is not drawn, `SPEECH` keeps its `Full`, `TEST` has no quick-key underline, and clicks on `TEST` and `SPEECH` there change nothing and play nothing.
`SPEECH` plays `OPTIONS` and steps `Full` to `Off` (frames 43 and 44). `TEST` plays no `OPTIONS`, only `play_file explode.wav` at -585 (ticks 5 and 48), and the button stays. A click on the bar of `FXVOL` left of the knob moves the knob (190 to 155, frame 48) and plays nothing (since interface 1.19 its change rule makes the music part's `music_volume`, `specs/presentation-music.md`, 4.7).
`UNDO` (frames 55 to 57) shows the page of the panel's opening again (`Mono`, `Full`, the knob at 190) and plays one `OPTIONS`; in visit 2 `RESTORE` (frame 102) gives `Mono`, `Full` and the knob at 190 where the visit opened with `Off` and the knob at 155
(the values stay after `PREV`: frame 89). `UNDO`, `RESTORE` and the panel's `CANCEL` (visit 3, `PREVIOUS` at tick 17) put nothing in the log but their own sound (and, since interface 1.19, the music part's `music_volume` lines, `specs/presentation-music.md`, 4.7): the only `stop_all` is the one of tick 5. With `SPEECH` at `Off` the move order of tick 11 draws no
acknowledgement in the sound log; after the `CANCEL` the move order of tick 44 plays `kcarmmov.WAV`.

Selecting `UNDO`: Undo of the sound options (4.D.6); the page closes and opens again; plays `OPTIONS` (after the reopening). Selecting `RESTORE`: Restore of the sound options (4.D.6),
the same, then plays `OPTIONS`. Neither plays through `MODE`'s rule: they make no `StopAll` and no `Loop`.

##### The music page

The page opens from `MUSIC`, which is not grayed (4.D.3 step 7). Two states of the music player are recorded (4.D.2, "The music player's tracks"): in a match no track (`ui-options-music-page`), and in the menus before the first match 16 tracks with the current track 1 (`frontend-menu-settings`). At interface 1.17 the module had no music call
(`kit:docs/presentation-interface.md`, section 5), and a stage button here changed only the options of 4.D.2 and the page's own values. Since interface 1.18 the page's controls (the disc buttons, `NOTRAK`, `TRACKMODE`, `TRACKTYPE`, `UNDO`, `RESTORE`, the panel's `CANCEL` and the page's close) also act on the music part's player and can ask for tracks and stop it, as `specs/presentation-music.md`, 4.7, says; that replaces what this section says of them where the two differ.

Page file `MUSIC.GUI` (frontend, picture `bitmaps\optmusic4x.PCX`; in a match `MUSICRT.GUI`, merged with the no-background mode as well). Gadgets: `NOTRAK` (stage button `Off|On`),
`MUSICVOL` (slider, top 64, 121 by 16), `TRACKMODE` (`Play All|Random|Repeat|Custom`), `CDPREV`, `CDSTOP`, `CDPLAY`, `CDNEXT` (30 by 15 buttons with the pictures of the
page archive `anims/music.gaf`, `anims/musicrt.gaf`), `TRACKNUM` (label, text `#`), `TRACKTYPE` (`Building|Battle|Victory|Defeat|Unused`), labels `CD Music`, `Music Volume`.
In the frontend, in the layer's pixels (recorded, `frontend-menu-settings`, frame 98): `NOTRAK` (280, 103) 120 by 20 at `On` (`stagebuttn1:1`, its caption `On`, glyphs from 283, 106); the label `CD Music` in the small font, glyphs from (317, 84); the bar of `MUSICVOL` from 289 to 392 with its end buttons at 280 and 392 and the knob at 336 (`SLIDERS:13`: the knob 44 for the volume 32),
the label `Music Volume` at (304, 153); `TRACKMODE` (281, 215) at `Custom` (`stagebuttn4:3`); `CDPREV`, `CDSTOP`, `CDPLAY` and `CDNEXT` at (281, 262), (311, 262), (341, 262) and (371, 262), 30 by 15 (`anims/music.gaf:CDPREV:0` and the others, frame 0, items of the form `sprite MUSIC 281 262 311 277 anims/music.gaf:CDPREV:0 562 413`);
`TRACKNUM` a text in the small font from x 319 at y 284 (`NO DISC`); `TRACKTYPE` (280, 313) (`stagebuttn4`, stage 1 `Battle`); the panel's eight buttons as 4.D.3, `MUSIC` pressed (`BUTTONS0:9`); the selection box on `PREV`.
The page's `RESTORE` and `UNDO` gadgets of a match are not in this file: the panel's buttons of the same names act (4.D.6).
With no tracks: the selected track stays 0, `TRACKNUM` reads `NO DISC`, `TRACKTYPE` shows the category of track 0 and is grayed unless CD music is on and the play
order is 4, the transport buttons, `TRACKMODE` and the slider are grayed while CD music is off; `TRACKNUM` draws as it does with CD music on (no `gray` item: `ui-options-music-page`, frames 20 to 35). Every control plays `OPTIONS` and
keeps the page open, except that a grayed control plays nothing; `NOTRAK` sets CD music from its stage, `TRACKMODE` sets the play order to its stage plus 1, `MUSICVOL` sets the music volume (the frontend's `NOTRAK` and `MUSICVOL` are `(Unrecorded)`: they are clicked in a match only; the frontend's page shows them at their opening values from frame 97, `NOTRAK` at `On` and the knob at 336, which are the first values of CD music (on) and of the music volume (32) as the opening puts them on the page); `UNDO` and `RESTORE` as 4.D.6.
**The order of the page's items** (recorded, `frontend-menu-settings`, the page's redraw of frame 98 and the page's full draw of frame 97): after the panel's eight buttons and before the selection box, the page draws, in this order: `NOTRAK` (the button's `sprite` and the glyphs of its caption); the label `CD Music` (seven glyphs of the small font from (317, 84)); the bar of `MUSICVOL` (its tiles from left to right, `SLIDERS:10` at 289, five of `SLIDERS:11`, `SLIDERS:12` at 376) and its knob (`SLIDERS:13` at 336, 173); the label `Music Volume` (small font, from (304, 153)); `TRACKTYPE` (the button and the glyphs of its caption); the four disc buttons (`CDPREV`, `CDSTOP`, `CDPLAY`, `CDNEXT`); the text of `TRACKNUM`; `TRACKMODE` (the button and the glyphs of its caption); and last the slider's two end buttons (`SLIDERS:16` at 280, 170 and `SLIDERS:18` at 392, 170).
In the frontend `TRACKTYPE` is grayed by the same rule, with the two items `gray 280 313 400 333` and `fade 280 313 400 333 -20` right after the items of `TRACKTYPE` (its button and the glyphs of its caption) and before the disc buttons (frames 142 to 199 and from 232 on, the play order being 1, 2 or 3; frames 142 and 232 are the first updates after `TRACKMODE` made it so).

**The selected track and what the page shows.** The page keeps a *selected track* S, a number the module keeps from one visit to the next: 0 at the start of the run. **The page shows S** when: `TRACKTYPE`'s stage is the category of S, `TRACKNUM` reads `NO DISC` for 0 and else the number S, and the changed flag is set; with the play order 3 the locked track also becomes S when S is not above the number of tracks. **The page returns to the player's current track.** In every frame in which the page is open, the number the page shows (0 when it reads `NO DISC`) is checked against the music player's current track (4.D.2: 0 in a run that starts in a match, 1 in a menus session), at the point of the frame where the kit's update has drawn the help text and has not yet taken a selected gadget (the interface spec's 4.3.13, steps 8 and 9). When the shown number is another, the page shows the current track in the next frame's redraw: S is the current track, `TRACKNUM` reads it (`NO DISC` for 0) and `TRACKTYPE` shows its category. So the frame after the one in which the shown number differs shows the new values, and a page that shows the current track is left alone. The events:
- **The opening** (the page's values are set after its full draw, 4.D.3): `NOTRAK` takes CD music, `MUSICVOL`'s knob the music volume, `TRACKMODE` the play order minus 1; with the play order 3, S becomes the locked track first; the page then shows S; with the play order 4 the category of S then becomes `TRACKTYPE`'s stage.
- **A click on `TRACKMODE`** sets the play order and clears its selection. When the new play order is 3 (`Repeat`), S first becomes the locked track (1 at the start of the run; 4.D.6 has it restored by `UNDO`, which stores the backup only when it is not above the number of tracks, so with no disc a backup of 1 changes nothing); when it is 4 (`Custom`), `TRACKTYPE`'s stage first becomes the category of S, and that category then becomes the stage. After either, the page shows S.
- **A click on `TRACKTYPE`**, when CD music is on and the play order is 4 (otherwise nothing, and no sound), steps its stage by one modulo 5, the category of S becomes the stage, and the page shows S.
- The other stages leave S as it is, and the page shows S again, which changes nothing it shows.

With no tracks, the click that makes `Repeat` (the update of frame 52 of `ui-options-music-page`) leaves the selected track 1: the redraw of the next update (frame 53) shows `TRACKNUM` as `1` (font 11, from x 198) and `TRACKTYPE` at the category of track 1 (`Building`, stage 0), and the comparison of that update (the text reads 1, the current track is 0) makes the page show `NO DISC` and `Battle`, so frame 54 shows `NO DISC` and `Battle` as frame 52 does. With the play order 3 the update of frame 53, where S becomes 0 and the page shows it, sets the locked track := 0, so a later click that makes `Repeat` selects 0 and shows nothing different (Unrecorded).
In the menus the current track is 1: the page opens (frame 97) with the selected track 0 and shows `NO DISC` and `Battle` (track 0's category) in frames 97 and 98; the first comparison (frame 98's update) reads `NO DISC`, differs from 1 and selects track 1, so frame 99 shows `1` (from x 337) and `Building`, the category of track 1. `Repeat` then selects the locked track, 1, and the comparison finds the two equal, so the page shows no flicker (quirk D-Q11).
Closing the page in a match asks the music player for the next track; in the frontend it stops the CD audio. At interface 1.17 neither was a call of the module; since 1.18 both are the music part's player (a pick in a match, a stop in the frontend, `specs/presentation-music.md`, 4.7).

Recorded in the frontend (`frontend-menu-settings`; the values of `TRACKTYPE`, `TRACKNUM` and `TRACKMODE` in the frames of the page, example 7.D.3): the buttons of the page select on the release, and each click is a move onto the button, the press in the next frame and the release in the one after, whose frame holds the sound and the new stage: `TRACKTYPE` steps from `Building` to `Battle` at the click of frames 127 (move), 128 (press) and 129 (release: `Battle` is shown from frame 129), `TRACKMODE` from `Custom` through `Play All` (frames 139, 140 and 141: shown from frame 141), `Random` (151 to 153) and `Repeat` (163 to 165), a click on the grayed `TRACKTYPE` (frames 185 to 187) changes nothing and plays nothing, `UNDO` (frames 197 to 199) and `RESTORE` (frames 213 to 215) show `Custom` again with the values of 4.D.6, and a last click on `TRACKMODE` (frames 229 to 231) gives `Play All` (frame 231).
The nine `OPTIONS` of the scenario's sound log, after the main menu's `BIGBUTTON`, are those of the clicks on `Options`, `MUSIC`, `TRACKTYPE` (once), `TRACKMODE` (three times), `UNDO`, `RESTORE` and `TRACKMODE` (once).

Recorded in a match (`ui-options-music-page`, four visits; frame 15 shows the first values), in the layer's pixels: `NOTRAK` (142, 25) at `On`; the bar of `MUSICVOL` from 149 to 252 with its end buttons at 140 and 252 and the knob at 196; `TRACKMODE` (142, 109) at `Custom` (stage 3);
`CDPREV`, `CDSTOP`, `CDPLAY` and `CDNEXT` at (141, 152), (172, 152), (202, 152) and (232, 152), 30 by 15; `TRACKNUM` reading `NO DISC` (text from x 180, y 180); `TRACKTYPE` (141, 203) at `Battle` (stage 1); `RESTORE` (141, 270) and `UNDO` (141, 305). With `NOTRAK` at `Off`
(frames 20 to 35) `gray` and `fade -20` items cover the bar with its end buttons, `TRACKTYPE`, the four disc buttons (drawn with their picture 2) and `TRACKMODE`; `TRACKNUM` has no such item. With `TRACKMODE` at `Play All`, `Random` or `Repeat` only `TRACKTYPE` is covered (frames 45 to 56), at `Custom` nothing.
In the log of tick 4 the sixteen `OPTIONS` after the panel's `PANEL` are one for each button click of the visit except the three on `TRACKMODE`, `CDPREV` and `CDPLAY` with `NOTRAK` at `Off` and the two on the bar of `MUSICVOL`, which play nothing; the bar moves the knob (196 to 160, frame 39). `TRACKMODE` takes its stages in turn (four clicks
return to `Custom`); `TRACKTYPE` steps track 0's category (`Battle` to `Victory`, frames 59 and 60); the four disc buttons change nothing on the page, there, where the player has no track (with the player's 16 tracks of the menus the disc buttons select a track, play it or stop it and so can change the selected track and the current track that the page's comparison reads: `(Unrecorded)`, no stored frame clicks one). The values stay after `PREV` (visit 2 opens with `Victory`, the knob at 159 and `Play All`: frame 106).

##### The visual page

File `VISUALS.GUI` (639 by 480, position (0, 0)) in the frontend, picture `bitmaps\optvisual4x.PCX`, panel button `VISUALS`; in a match `VISUALRT.GUI`. Gadgets:

| Gadget | Kind, frontend position, size | Effect |
| --- | --- | --- |
| `GAMMA` | slider 278, 99; 122 by 16; top 20 | gamma := the slider's value (in a match 13, 24; 120 wide). The module asks the host for nothing: the gamma is a correction of the host's picture, and the palette the host logs is the game's palette before it |
| `VIDSLDR` | slider 278, 181; 121 by 16; top = the number of modes minus 1 | frontend only (below) |
| `VIDVAL` | label 281, 165; `640x480` in the file | frontend only: `<w> X <h>` (below) |
| `SHADING` | stage button 278, 245; `Off|On` | plays `OPTIONS`; shading := the stage; with a match loaded the kept pictures of all units are dropped (the battle spec, the kept pictures); changed |
| `ANTI` | stage button 278, 313; `Off|On` | the same for anti-alias |
| `BSHADOWS` | stage button 278, 381; `Off|On` | shadows, unit shadows and feature shadows := the stage; kept pictures dropped in a match (`ui-options-visual-restore`, frames 55 and 56: pressed, then `Off`; in frame 56 every `model` item has `cache` `n` and a `draw` ending with `n`, and no feature shadow is drawn; `cache` is `k` again from frame 57) |
| labels | `Gamma`, `Screen Size`, `Shading`, `Anti-aliasing`, `Shadows` | |

(In a match: `SHADING` 13, 63, `ANTI` 13, 108, `BSHADOWS` 13, 152, `GAMMA` 13, 24, and the page file holds `RESTORE` and `UNDO`.)

At the opening: `ANTI`, `BSHADOWS`, `SHADING` take the stage of anti-alias, feature shadows (not the unit shadows: `ui-options-visual-restore` opens frames 51 and 52 with the unit shadows off and `BSHADOWS` at `On`, frames 114 and 115 with the unit shadows on and `BSHADOWS` at `Off`) and shading; `GAMMA`'s knob from the gamma; no change rule runs. In the frontend the display size list is built (below).

**The screen size** (frontend only). The module's list of sizes is the windowed host's: 640 by 480, 800 by 600, 1024 by 768, ordered by width then height (a size with width below 640 or height below 480 is dropped; none is);
a host with a larger screen adds 1280 by 1024 and 1600 by 1200 (the module cannot know: it uses the three). `VIDSLDR`'s top is the count minus 1 (2). When the display size option equals a
listed size, the knob is set from its index (`index / top * (range - 1)` in single precision, then the whole-number rule of Exactness; with a list of one size
the division is by zero and the knob is undefined: not reachable with three sizes) and `VIDVAL` is `<w> X <h>` (`640 X 480`); otherwise the knob stays 0 and `VIDVAL` keeps
the file's `640x480`. Moving the slider sets the display size option to the mode at the slider's value and `VIDVAL` to its text, and sets the changed flag. The option
has no other effect: the module has no call that changes the size of the display (`PresentationLoad.width` and `height` are the display's).

#### 4.D.6 Cancel, Undo and Restore

Values, by control; "backup" is 4.D.2. Sounds are `OPTIONS` for the page buttons, `PREVIOUS` for Cancel, as in the tables above.

| Control | Option values it sets |
| --- | --- |
| panel `CANCEL` | `RestoreSpeed` with the game speed of the backup (the speed the panel opened with), whether or not it changed since (interface spec 4.8.3, "Cancel and the speed"; no `speed` record); and all of: effects volume, acknowledgement effects flag, build effects flag and unit chat level := backup; **speech switch := the backup's build effects flag** (D-Q1); sound mode := backup; music volume, play order := backup; the category of each track (shifted, D-Q4); CD music := backup; locked track := backup (stored only when not above the number of tracks); text scroll, game speed, scroll speed, interface type, unit chat text level, message lines := backup; anti-alias, shadows, unit shadows, feature shadows, shading and dithered fog := backup; gamma := backup; display size := backup when no match is loaded. No `StopAll`, no `Loop` is made, whatever the sound mode becomes. The panel closes |
| speed page `UNDO` | text scroll, game speed, scroll speed, interface type, unit chat level, unit chat text level, message lines := backup; the page closes and opens again, and the reopened `GAME` slider's change rule asks `Speed` for the game speed (4.D.4); in watch mode (4.D.4, "Watch mode on the speed page"), where the slider asks nothing, `RestoreSpeed` with the backup's game speed instead (interface spec 4.8.3; `ui-watch-speed`, frame 367, shows only that no `Speed` is asked: the call is Unrecorded) |
| speed page `RESTORE` | text scroll 10, message lines 10, game speed 10, scroll speed 32, interface type 0, unit chat level 10, unit chat text level 5; page reopened, and its `GAME` slider asks `Speed(10)`; in watch mode `RestoreSpeed(10)` instead (`ui-watch-speed`, frame 371, shows only that no `Speed` is asked: the call is Unrecorded) |
| sound page `UNDO` | the sound part of Cancel: effects volume, acknowledgement effects flag and build effects flag := backup, speech switch := the backup's build effects flag (D-Q1), sound mode := backup, unit chat level := backup; reopened |
| sound page `RESTORE` | effects volume 27; acknowledgement effects flag and build effects flag on; speech switch on; sound mode 1; unit chat level 10; reopened |
| music page `UNDO` | music volume, play order, categories, CD music := backup; locked track := backup (stored only when not above the number of tracks); reopened |
| music page `RESTORE` | music volume 32, play order 4, CD music on; the locked track and the categories are unchanged; reopened |
| visual page `UNDO` | anti-alias, shadows, unit shadows, feature shadows, shading, dithered fog := backup; gamma := backup; display size := backup when no match is loaded; reopened |
| visual page `RESTORE` | anti-alias, shadows, unit shadows, feature shadows, shading on; gamma 12; when no match is loaded: display size 640 by 480 and dithered fog off (in a match dithered fog is kept: D-Q6); reopened |

**In the frontend, the frames of a page's `UNDO` and `RESTORE`** (recorded for the music page, `frontend-menu-settings`, frames 199 and 215). The page handles the selection in the frame of the release, with no pressed redraw of the panel and no copy of it (that rule, 4.D.3, is the panel's buttons' own), and the frame does not end before the page is open again: the copy of the layers `blit screen 0 0 640 480 MUSIC 0 0`, the update's redraw of the page with the pressed button
(148 items in frame 215, 147 in frame 199, the items of the page as the last update left it), then the page's close (`blit screen 0 0 640 480 SAVE%20UNDER#4 0 0` in frame 199, `#5` in frame 215: the list's names, 4.A.1.1, the save-under names), the values of the table, the page's opening again as 4.D.3 ("A page's opening") has it, items 1 to 3 (the panel opened over itself, the merge, the full draw with the 80 tiles, the backing picture and the redraw), but not item 4 (the saved screen is not blitted again, the targets being freed already),
and the sound `OPTIONS`, after the reopening; the frame ends there with the cursor line. In frame 199 the reopened layers are `STARTOPT.GUI#2`, `MUSIC#2` and the save-unders `SAVE%20UNDER#3` and `#5` (the earlier `MUSIC` was freed in that frame, so its name is taken); in frame 215 they are `STARTOPT.GUI#2`, `MUSIC`, `SAVE%20UNDER#3` and `#4`. The totals are 582 and 583 items. The next frame begins with the copies of both layers, the panel's
`blit screen 0 0 640 480 STARTOPT.GUI 0 0` (the layer below the page, dirty since the page closed) and the page's, then the page's redraw (frame 200: 134 items; frame 216: 134 items), and the page redraws at every update after that. The music page's values after them are in 4.D.5 and example 7.D.3.

**Recorded in a match** (the in-game pages share these rules with the frontend's, whose other pages stay Unrecorded). The speed page's `UNDO`: `ui-options-speed-undo`, frames 33 to 35 (4.D.4), and, for a controller in watch mode, `ui-watch-speed`, frames 365 to 367 (`UNDO`) and 369 to 371 (`RESTORE`), which show that no `Speed` is asked (the `RestoreSpeed(10)` call itself is Unrecorded, 4.D.4); after the panel closes
the right click of tick 21 gives no order and the left-click move gives the one `ORDERS_GROUP_COMMAND` (stamped 32), as with interface type 0. The sound page's `UNDO` and `RESTORE`: `ui-options-sound-pages`, frames 57 and 98 (`UNDO`) and 102 (`RESTORE`; 4.D.5). The music page's `UNDO` (`ui-options-music-page`, frames 80
and 115: the knob, `TRACKMODE` and `NOTRAK` of the visit's opening again) and `RESTORE` (frame 119: the knob at 196, `Custom`, `On`; `TRACKTYPE` stays as it was). The visual page, `ui-options-visual-restore`: `UNDO` (frames 60 and 119), `RESTORE` (frames 68 and 165) and the
panel's `CANCEL` (frame 127) give back, or set, the three shadow options and the dithered fog as the table says, and `UNDO` and `CANCEL` give back the values the game held when the panel opened, not values of an earlier visit: at the visit of frame 51 the unit shadows were off and stay off after `UNDO` (frame 60: `n` ends the units' `draw`); `RESTORE` turns all three
shadow options on (frame 68: `n` gone) and leaves the dithered fog on (frames 68 and 165: the `dither` items stay). The panel's `CANCEL` plays `PREVIOUS` (the sound logs of the four scenarios) and makes no `StopAll` and no `Loop`; after the sound page's `CANCEL` the unit acknowledgement plays again (`ui-options-sound-pages`, tick 44), and the music page opens
at the values of its own opening after one (`ui-options-music-page`, frame 171).

The reopening of a page after `UNDO` or `RESTORE` is the page's opening (4.D.4, 4.D.5), so its sliders and stages show the new values. The speed
page's Undo and Restore also set the unit chat level (a value of the sound page): the speech stage of a later sound page follows it.

#### 4.D.7 The help dialog

**Opening.** The `HELP` button of the in-game options menu (interface spec 4.8.2): plays `OPTIONS`; `HELP.GUI` opens with the dim, view-centred and
no-background modes (the interface spec 4.3.3: `fade ARMOPT.GUI 0 0 128 352 -24` over the options menu, the panel at (138, 30) for its 492 by 419 size, Example D.2); the backing picture is
`bitmaps\dhelp.PCX`; page 1 is put in the layer (below); the keyboard mode turns on; the layer is redrawn (the picture copied). The Enter and Escape gadgets are `OK` (`crdefault`, `escdefault`), the current gadget is `Page` (`defaultfocus`).
The pause request and the options flag are as the options menu left them.

**The gadgets of `HELP.GUI`.** `TEXT` (label 6, 16; 365 by 16, text `Keyboard Commands`; inactive in the file, so not drawn), `OK` (button 310, 377; 120 by 20, `OK`), `Page` (stage button 63, 377; 120 by 20; `Page 1|Page 2|Page 3`, 3 stages, the first shown).

**The pages.** The text is read from the file `gamedata/help.tdf`, record `Help`, keys `Line0`, `Line1`, ... Page n (0 to 2) holds the keys `Line17n` to `Line17n + 16`. The keys are taken in order, `Line17n` first; a key that is present makes
one row; a key that is absent makes none and leaves no gap. The rows of a page are numbered from 0 in the order they are made, so **k counts the present keys only, not the key's index**, and row k is at y = 50 + 18 k: the y moves on by 18 only after a row is made,
so the row of the next present key takes the y the absent key's row would have had. (Example: with `Line5` absent from the file, page 1 has 16 rows: `Line4` is row 4 at y 122, `Line6` is row 5 at y 140, not 158, and `Line16`, the last key, is row 15 at y 320.) A key's value is `<keys>|<description>` (the text before its first `|`,
and the text after); the value `|` alone (it is `Line12` and `Line31` of the stored file) makes a row whose left text is one space and whose right text is empty. Each row is two labels
(`TEXT`, `attribs` 1, height 15, light row 15, small font) over the layer: the left one at x 40, width 78, the keys, and the right one at x 125, width 300, the description; both texts translated
(English: unchanged) and drawn by the kit's label rule (one line, cut at the width). The labels are added after the layer's opening draw, and only redraws follow (no full draw lays them out: interface spec 4.3.3, "Label"), so each keeps the light row 15 it was added with and its glyphs are `sprite_lit` items with row 15; the same holds for the rows of a later page (Unrecorded). The file of the install has keys `Line0` to `Line48`: page 1 holds 17 rows (the last at y 338), page 2 holds 17 (last y 338), page 3 holds
15 (last y 302). A page is put in the layer by dropping every label added for the page before and adding the new ones; the changed flag is set.

**Selections.** `Page`: plays `OPTIONS`; the stage has advanced (wrapping 0, 1, 2, 0), and the page `stage` is put in the layer (rows as above); the dialog stays. `OK`: plays `OPTIONS`; the dialog closes
(auto-close): the options menu is redrawn without its dim (interface spec 4.3.4). Any other selection stays.

The files read, each whole (chapter 4.G, Words, "Reading files"): `guis/help.gui`, `bitmaps/dhelp.pcx`, `gamedata/help.tdf`, and for the texts `gamedata/translate.tdf`.

#### 4.D.8 The mission briefing dialog

**Opening.** The `MISSION` button of the in-game options menu when `gameType` is 1 (a campaign mission): plays `OPTIONS`; `BRIEFING.GUI` opens with no mode at all (so no dim, no centring: the
panel is at the file's position (16, 138), 607 by 203, with a save-under); the backing picture is `bitmaps\igmbrief.PCX`, set after the full draw; the labels `MOREBAR` and `TextRegion` become clickable (their
`attribs` bit 0x10 is cleared); the text and the first page are put in by the briefing text rules of the mission briefing screen (4.B.7), with the numbers of this layer (the paragraph "The text and the pages" below); a redraw copies the picture. The keyboard mode is **off** (the opener does not turn it on), so Enter and Escape select
nothing on this layer; Escape in a battle closes the top layer by the interface spec 4.8.2 ("Escape"), which closes this dialog and turns the options flag off.

**The text and the pages.** The rules of 4.B.7.1 to 4.B.7.3 hold here with the numbers of this layer's own gadgets, never the briefing screen's constants (48, 285, 53 and 582 of 4.B.6 and 4.B.7.2 belong to that screen's `TextRegion`, which is at x 48 on a layer 640 wide): the text is wrapped to the width of this `TextRegion`, 360; the divisor d is the font's height plus 2 and
n = floor(148 / d) (the height of this `TextRegion`); a page's line labels are at x = 24 + 5 = **29**, y = 17 + floor(d / 2) + (the line's index within the page) x d, with the width = the layer's width, 607, minus 29 minus 5 = **573** (the width of a label added with the width -1 is the layer's width minus its x minus 5), height 15,
`attribs` 0x411 and the colours and font of 4.B.7.2 (positions are relative to the layer, which is at (16, 138) on the screen); a blink word is at x = 29 + the width of the line's text so far, and at the line's y. The `OK` button and the page marker are as the gadget list says. So with armfont (d 19, n 7) the first line is at y 17 + 9 = 26 and the seventh at 140, and with corefont (d 16, n 9) the first is at 25 and the ninth at 153.

**Gadgets.** `OK` (button 478, 165; 95 by 20; `OK`); `MOREBAR` (label 23, 175; 370 by 15; the page marker: `MORE...` while a later page exists, `BACK TO START` on the last page of a text of more than one page, and empty when the text is one page; translated);
`TextRegion` (label 24, 17; 360 by 148; the text region); three font gadgets of the file (`smlfont`, `armfont`, `corefont`: the font of the text, chosen by the side the campaign menu chose).

**Selections.** `OK`: plays `OPTIONS`; the dialog closes (the blink words of the text are freed). `TextRegion` or `MOREBAR`: plays `OPTIONS`; the next page of the text is put in (wrapping to the first after the last); the changed flag is set; the dialog stays.
The dialog asks for no narration: a briefing asks for one only while no match is loaded (4.B.10; `specs/presentation-music.md`, 4.10).

**What the text is.** The briefing text of the mission is the file `camps\briefs\<brief>.txt` (read whole: chapter 4.G, Words, "Reading files") (or the language's folder first), named by the key `brief` of the mission's definition (`maps/<mission>.ota`; for a campaign mission `camps/<campaign>.tdf`
names the mission's file). The module has the mission's file name only from the mission it started (4.B.9: the record's `map` is the settings' map name, so the file name is the one the module kept when the start branch chose the mission) and the campaign's name: a
match that the module did not start has no mission file name: the interface gives none for it, and the module therefore has none.

#### 4.D.9 The game settings dialog

**Opening.** The `MISSION` button when `gameType` is 2 or 3 (its caption was made `Settings` by the options menu): plays `OPTIONS`; `GAMEOPTIONS.GUI` opens with the dim, view-centred and no-background modes (panel 269 by 351 at (249, 64), Example D.2); the backing picture is `bitmaps\gamesettings.PCX`; the labels below are added; the keyboard mode turns on; a redraw copies the picture. The Enter and Escape gadgets are `OK` (button 85, 311; 95 by 20; `OK`);
the current gadget is the first the kit's "next" step reaches from the panel, which is `OK` (the file has no `defaultfocus`), so key commands put the selection box on `OK`.

**The labels.** Each is a `TEXT` label of height 15, light row 15, `attribs` 1 (left), in the small font, one line cut at its width, added after the file's gadgets and drawn by the redraw. They are added after the layer's opening draw, and the redraw that follows is not a full draw (interface spec 4.3.3, "Label": a full draw would lay them out and make the row 0), so each glyph is a `sprite_lit` item with row 15, not a `sprite`. Names are at x 18, width 110; values at x 140, width 120. Rows, in order (y in layer pixels; the texts are translated, English unchanged):

| y | Name | Value |
| --- | --- | --- |
| 90 | `Commander Death:` | `Game Continues`, `Game Ends` or `Deathmatch` for `PlayerView.commanderDeath` 0, 1, 2 |
| 108 | `Starting Locations:` | `gameType` 2: `Fixed` when the match's start positions are fixed, else `Random`. `gameType` 3: the lobby host's setting (the interface gives none; Unrecorded) |
| 126 | `Mapping Mode:` | `Unmapped` when `PlayerView.sightOptions` bit 0x1 is set (mapping on, the map starts unexplored), else `Mapped` |
| 144 | `Line of Sight:` | `Permanent` when `sightOptions` bit 0x2 is clear; else `True` when bit 0x4 is set, else `Circular` |

Then, for `gameType` 2: `Difficulty:` at y 162 (`Easy`, `Medium` or `Hard` for the match's difficulty 0, 1, 2) and `Map:` at y 180. For `gameType` 3: `Cheat Codes:` at y 162 and `Watching:` at y 180 (each `Disallowed` or
`Allowed`, the lobby host's settings; the interface gives none, Unrecorded) and `Map:` at y 198. `Map:`'s value is the mission's name (the match's `map`; this dialog opens only in `gameType` 2 and 3, section 3 B, "The match record"). Then three more rows, each 18 below the one before:
`Starting Metal:` (the local slot's starting metal in decimal; `gameType` 3: the lobby host's starting metal setting, which the room keeps in hundreds (`metal`, 4.G.2.1), shown as that number times 100 in decimal, so 1000 for a stored 10; the interface gives none, Unrecorded), `Starting Energy:` (the same for energy) and `Max Units:` (`PlayerView.maxUnits` in decimal). So the last row is at y 234 for `gameType` 2 and at 252 for `gameType` 3.

The match's start positions, difficulty, local starting metal and energy are the fields of the `PresentationMatch` the module sent to `StartMatch` (`startPositions` 0 fixed 1 random, `difficulty`, `players[localPlayer].metal` and `.energy`), which it keeps for the session. A
match it did not start (a test-mode scenario without menus, or a saved game) has none: the module then takes the difficulty from `PresentationLoad.difficulty` (0, 1 or 2: the setup's or the saved game's), and the scenario defaults for the rest, fixed start positions, 1000 metal and 1000 energy.

**Selections.** `OK`: plays `OPTIONS`; the dialog closes (auto-close). Any other selection stays.

#### 4.D.10 The restart dialog and the exit to the menu

**The restart dialog** (`RESTART` of the exit menu, in `gameType` 1 and 2: interface spec 4.8.4). `RESTART.GUI` opens with the view-centred mode only (no dim; panel 252 by 221 at (258, 129), Example D.2); the backing picture is `bitmaps\drestart.PCX`. The cursor shows `cursornormal`.
Recorded by `ui-restart-dialog`: the click on `RESTART` of the exit menu is handled in frame 32, which holds the exit menu's last redraw, its close (`blit screen 309 162 459 317 SAVE%20UNDER#3 309 162`), the 78 items of the redraw of `ARMOPT.GUI`, `blit RESTART.GUI 0 0 252 221 screen -258 -129`, the full draw (60 items; the box of the selection around the whole panel; `Adjust Difficulty`
at x 67 to 158, y 111 to 122, `Difficulty` at (67, 127) as `stagebuttn3:0` with `Easy`, `CANCEL` (43, 178) and `RESTART` (134, 178) as `BUTTONS0:20`), `blit RESTART.GUI 0 0 252 221 bitmaps\drestart.PCX 0 0`, the redraw (58 items: the mission name `Com Pattern Five` centred at x 78 to 173, y 51 to 61, no second line, and the box on `Difficulty`) and the layers' two `blit`s (`blit screen 258 129 510 350 RESTART.GUI 258 129`);
no `fade` item (no dim). Frames 33 and 34 redraw the 58 items again (key commands on), and the cursor is `cursornormal` from frame 33. `CANCEL` (click in frames 34 to 36): pressed in frame 35, and in frame 36 the layer closes (`SAVE%20UNDER#4` blitted back, `ARMOPT.GUI` blitted); the exit menu is not reopened, and frame 37 redraws `ARMOPT.GUI` (78 items). The sound log has one `OPTIONS` for each of the four clicks of the run (`EXIT`, `RESTART`, `CANCEL` and `Resume`) and the commands list is empty.
`Difficulty` and `RESTART` are not clicked in any stored run: D-Q8 and the rule of `RESTART` below stay Unrecorded. The mission's name (for a campaign match the module started the loaded mission's `missionname`, with its number as in `1: A Hero Returns`; otherwise the match's map name: section 3 B, "The match record") is wrapped by the game's word-wrap rule (the one the briefing text uses, the campaign chapter) to the width of `MISSIONNAME` (200), and split at its first line feed: the first line is the text of `MISSIONNAME` (label 25, 50; centred) and the second, when there is one, the text
of `MISSIONNAME1` (label 25, 68; it is in the file's last position, drawn after the others). The wrap is measured in the small GAF font `anims/hattfont11.gaf`, not in the font the labels draw in (4.F.10). The button `Difficulty` (67, 127; 120 by 20; `Easy|Medium|Hard`) takes the stage of the current difficulty
(0, 1, 2: the match's difficulty, the `StartMatch` record's or, for a match the module did not start, `PresentationLoad.difficulty`, 4.D.9), pressed state included; a value other than 0, 1 or 2 leaves the button at its first stage. The keyboard mode is on; the current gadget is `Difficulty` (`defaultfocus`); `CANCEL` is the Enter and Escape gadget. Gadgets: `HEADING` (inactive, `Restart`), `Adjust` (label 67, 110, `Adjust Difficulty`), `CANCEL` (43, 178; 80 by 20), `RESTART` (134, 178; 80 by 20).
Selecting any gadget plays `OPTIONS` first. `Difficulty`: plays `OPTIONS` again (twice in all, D-Q8); the dialog stays. `RESTART`: the match restarts at the difficulty of the stage (the interface gives no call for a restart: the match
ends by its own rules or by the exit question's leave (`kit:docs/presentation-interface.md`, section 5, and `LeaveMatch` below); the module therefore requests none; Unrecorded); the dialog closes. `CANCEL`: the dialog closes. The exit menu is not reopened.

**The question's main-menu intent** (interface spec 4.8.4, `CHOICE1` with the intent "to the main menu"): plays `EXIT`, then the module calls `LeaveMatch` (the interface spec, 4.8.4); what the frames after it hold is "Leaving a match early" in 4.F.1. The desktop intent is the interface spec's.

### 4.E The multiplayer menus: connecting, choosing and creating a game


The screens here are **(Unrecorded)** throughout: no stored scenario enters the multiplayer menus (`kit:docs/presentation-gate.md`,
"frontend"), so no gate judges them and there are no examples. The network side of the lobby (what is sent and received, the session, the players) is outside this spec and is named here only as
**the connection attempt (out of scope)**, **the refresh (out of scope)** and so on. Every fact such a screen needs from the host
that no slot of `kit:interfaces/presentation.h` gives is a numbered gap, `E-G1` to `E-G9`, in "Unrecorded".


#### 4.E.1 The flow and the words of this chapter

**The screens.** Seven layers belong here. The first three are full-screen menus with a backing picture; the next three are small
dialogs opened over a dimmed screen; the seventh can never open (4.E.9).

| Screen | Layer file | Backing picture | Opened by |
| --- | --- | --- | --- |
| provider screen | `SELPROV.GUI` | `bitmaps\selconnect2.PCX` | the main menu's `MULTI` (4.E.2) |
| TCP/IP screen | `TCP.GUI` | none | a provider that is TCP/IP (4.E.4) |
| serial screen | `SERIAL.GUI` | none | a provider that is serial (4.E.5) |
| modem screen | `MODEM.GUI` | none | a provider that is a modem (4.E.6) |
| game list screen | `SELGAME.GUI` | `bitmaps\selectgame2x.PCX` | a connection that succeeded (4.E.7) |
| new game screen | `NEWMULTI.GUI` | `bitmaps\createnew.PCX` | `New` of the game list screen (4.E.8) |
| score reporting screen | `REPORT.GUI` | `bitmaps\scorebg.PCX` | never (4.E.9) |

The layer files and pictures are whole-file reads (chapter 4.G, Words, "Reading files"). `MODEM.GUI` and `REPORT.GUI` are found in the mount order of `kit:docs/files-gate.md` (the first archive that has them wins): the
versions in `rev31.gp3` are the ones the game draws (the `MODEM.GUI` of `totala1.hpi` is an older layout of the same gadgets).
The backing pictures are 640 by 480 8-bit PCX files read from the game data as `bitmaps\<name>.PCX`; the game data has no
`ReportError` picture.

**The flow.** One word for where the flow stands is its **stage**; the stages and what moves between them:

| Stage | What it shows | Leaves when | To |
| --- | --- | --- | --- |
| provider | the provider screen | `Previous Menu` | the main menu (chapter 4.A) |
| | | `Select`, or Space or Enter on the list | the address stage of the chosen provider |
| | | a service button (4.E.3) | stays |
| address | the TCP/IP, serial or modem screen, or nothing for a provider with no screen | the screen's own button (below) | the connection stage, or the provider stage |
| connection | the frame after an address screen's button: the connection attempt (out of scope) | it succeeds | the game list stage, or for Host on a serial or modem provider the battle room stage |
| | | it fails | the provider stage, with an error line (4.E.2) |
| game list | the game list screen | `Previous Menu` | the provider stage (the session is closed first; out of scope) |
| | | `Join` or `Watch` | the join attempt (out of scope); success: the battle room (not this chapter); failure: the game list screen is opened again |
| | | `New` | the new game screen (the game list screen closes and the new game screen opens in the same handler) |
| | | the refresh fails | the provider stage |
| new game | the new game screen | `Previous` | the game list screen |
| | | `Next` | the battle room stage (the game is created, out of scope) |

From the battle room, leaving a game goes back to the game list stage when the provider is not a modem and not a serial one, and
to the provider stage when it is (this chapter's part of that rule; the battle room is not this chapter's). A game the host
started from a lobby (E-G1) skips the provider and address stages and joins at once; this chapter does not specify it.

**Words.**

- **The layer stays** and **the layer closes** are the kit's rule for a selected gadget (the interface spec, section 4.3.13,
  step 9): after a gadget's handler has run, the selected gadget closes its layer (section 4.3.4) unless the handler cleared the
  selection, which is what "the layer stays" says below. A handler that sets the next stage and does not clear the selection
  therefore closes its own layer. Opening a layer clears the selection too, so a layer a handler opens, and the layers under it,
  stay open; the handlers that close their own layer and open another say so.
- **Open modes** are the kit's (section 4.3.3). The three menus with a backing picture open with the no-background mode only. The
  three address screens (and the message boxes) open with the dim mode only: the layer below is faded (`fade <layer> 0 0 w h -24`),
  or, with no layer, the whole screen is faded by -24; on close the layer below is redrawn with its background. The panel of an
  address screen has no `panel` key, so its background is the kit's `Listbox` tiling (section 4.3.6).
- **A backing picture** is set after a layer is opened. From then on a full redraw of the layer first copies the picture:
  `blit <layer> 0 0 640 480 bitmaps\<name>.PCX 0 0` (the main menu's frame 22 shows the same line for `MAINMENU.GUI`; chapter 4.A defines
  the picture rules). A text input on such a layer copies the picture's rectangle under it (section 4.3.9). None of the three set
  the palette.
- **Blank the screen** fills the whole screen with colour 0 (the item `clear screen 0 0 640 480 0`, as the recorded frame 1 holds)
  and presents.
- **A redraw** is the kit's (section 4.3.5, "A redraw", on the top layer): an opener "redraws" after it has set its texts.
- **Rows.** *Set the rows* of a list to n strings: the list's first shown row and its selected row are 0, and the list's slider
  (the gadget of the same group) is active exactly when the rows do not all fit the list's height, with row step S (section 4.3.9):
  the first shown row can be at most `max(0, n - floor(H / S))` (H the list's height after layout), and -1 for n = 0. *Select row r*
  of a list: its selected row is r, and when r is not among the shown rows the first shown row becomes r, kept at most that
  maximum, and the slider's knob follows as in section 4.3.8. A list click or Up or Down on a list changes its selected row, and
  copies it (at most the number of rows - 1) to every list of the same group (`assoc`).
- **A text input's maximum** (`maxchars`) is the number of characters it takes. Setting a text input's text with a maximum m sets
  both. A text input that becomes current (by the keyboard, by a handler, by the kit's open rule 7) while its text is longer than
  its maximum is **emptied** (quirk E-Q1).
- **The error line** is one text the module keeps. A stage change that fails sets it; the game list stage shows it, once, in a
  message box, in each frame in which the game list screen is idle, and then empties it.
- **The message box** is `MSGBOX.GUI` opened by the rule of "The message box" in Exactness (shared with the other chapters). The texts and
  widths this chapter uses are in the table of 4.E.10.
- **Sounds** are requested with `Play` under the gates of the sound spec, 4.2; the logged name is the sound table's spelling
  (`gamedata/allsound.tdf`), and the lookup ignores case. This chapter asks for `BIGBUTTON`, `PREVIOUS`, `MULTI`, `OPTIONS` and
  `SMLBUTTON`, at the frame in which the handler runs.
- **The settings** are the game's persistent key and value store (E-G3). The keys used here are `Nickname`, `Game Name`, `Password`
  (strings), `TCPADDR` (a 128-byte blob), `SERBAUD` and `SERPORT` (4-byte integers) and `MODEMNUMBERS` (a 5160-byte blob).

#### 4.E.2 Entering the multiplayer menus

The main menu's `MULTI` (chapter 4.A: sound `BIGBUTTON`, the busy cursor, the check for `maps/multiplay.tdf` and its message) asks
for the provider stage. The step that opens the provider screen, in this order:

1. The flags that the address screens set (4.E.4 to 4.E.6: **host** and **done**) are cleared.
2. When the game was started from a lobby (E-G1): the provider and address stages are skipped (not this chapter's).
3. The provider screen is opened (4.E.3).
4. The **chosen provider** is looked for once: when the command line named a provider (E-G1: 1 TCP/IP, 2 IPX, 3 modem, 4 serial),
   the list's entry of that kind, if there is one, is the chosen provider and the address stage follows at once, as if `Select` had
   been used. The command-line choice is forgotten whether it matched or not. With no command line (every stored run) nothing is
   chosen and the provider screen waits.

The error line of a failed connection is set to `An error occurred trying to use this service` (the text of the game's string
table, key as written), a connection attempt failing at the address stage sets it too, and the stage returns to this step.

#### 4.E.3 The provider screen (`SELPROV.GUI`)

Opened in this order (each step is in the frame in which the provider stage runs):

1. If the top layer is already `SELPROV.GUI` it is closed first.
2. The palette is set to the game's palette (`palettes/PALETTE.PAL`) for all 256 entries and the colour table of the interface
   spec, section 4.3.2, is rebuilt from it.
3. `SELPROV.GUI` is opened with the no-background mode (full draw of section 4.3.5; the layer keeps its save-under).
4. The backing picture `selconnect2` is set, and **the screen is blanked first** (the picture is set with the blank-first option and
   without the palette option).
5. The multiplayer map list is refreshed (chapter 4.C; no display).
6. The provider list is fetched from the host: up to 10 entries, each a name and a kind (E-G1).
7. Online services (E-G1): for each service the host reports, in the host's order, skipping those with id -1, a button is added by
   copying the gadget `SERVICEX` (inactive in the file) with these changes: its name is `SERVICE<k>` (k the service's index in the
   host's array, counting the skipped ones), its text is the service's name (translated; its quick key is chosen by section
   4.3.11, after the earlier gadgets', so from its own letters), its `y` is `y0 + j * (h + 1)` for the j-th added button (j from 0),
   where y0 and h are the `y` and `height` of `SERVICEX` in the file, it is active, and its colour index is 0. With no services, or
   no `SERVICEX`, nothing is added.
8. The Enter gadget is `SELECT`. The list `DPLAY` gets one row for each provider (names in order; set the rows).
9. Every label gets the shadow bit (no visible effect without a FNT font, section 4.3.1), keyboard mode is on, and the layer is
   redrawn.

The first current gadget is the one the kit's "next" step reaches from the panel (section 4.3.3, step 6): `DPLAY`. The Escape
gadget is `PREVMENU` (the file's `escdefault`).

| Gadget | Kind | What it does when selected |
| --- | --- | --- |
| `DPLAY` | list | selected (by Space while it is current): the same as `SELECT` |
| `SELECT` (`Select`) | button | the chosen provider is the list's selected row (and, when an online configuration with a lobby password is loaded (E-G5), the stored password becomes that password, at most 10 characters); sound `BIGBUTTON`; the address stage follows; the layer closes |
| `PREVMENU` (`Previous Menu`) | button | sound `PREVIOUS`; the main menu follows (chapter 4.A); the layer closes |
| `SETTINGS` (`Options`) | button | sound `OPTIONS`; the layer stays; the options panel is opened over it (the options chapter) |
| `SERVICE<k>` | button | sound `BIGBUTTON`; the busy cursor (the hourglass picture) shows while the service runs (E-G1); then the normal cursor picture; a result 0 ends the game; any other result opens a message box (4.E.10) with the service's message, or, when it is empty, the text of 4.E.10; the layer stays |
| `SLIDER` | slider | the kit's |

`DPLAY` has no click-selects bit, so a click on a row only selects the row; the list is selected by Space while it is current, and
`SELECT` is also what Enter selects. When the list is empty, `SELECT` still sets the chosen provider from row 0 (Unrecorded: the
record read is the host's first entry, or undefined with no entry).

The chosen provider's kind decides the address stage (4.E.4): a modem opens the modem screen, a serial one the serial screen,
TCP/IP the TCP/IP screen. Any other kind (IPX, an online service's) has no screen: the connection attempt (out of scope) is made at
once, with the host and done flags still clear; on success the game list stage follows, and on failure the error line is set and
the provider stage restarts (4.E.2).

#### 4.E.4 The TCP/IP screen (`TCP.GUI`)

Opened (dim mode, no backing picture) in this order:

1. The layer opens; the backing picture is cleared (the screen below is the faded provider picture, or the faded blank screen).
2. The address text is the settings' `TCPADDR` (up to 127 characters read from the 128-byte blob), or the empty string when the key
   is absent; when the command line gave a direct address (E-G1) it is that address (at most 63 characters). It goes into the text
   input `ADDRESS` through the translation (it changes only if a translation entry has the same text).
3. When the command line gave a direct address: the address is used without a click (the connect rule below, as if `ADDRESS`
   were selected), after which the host flag is set to whether the command line asked to host (E-G1); otherwise `ADDRESS` is made current and focused (caret at its end; emptied if longer than 63, E-Q1), keyboard
   mode is on, and the layer is redrawn.

The panel's Enter gadget names `HOST`, which `TCP.GUI` does not have (E-Q8); the Escape gadget is `PREV`; the first current gadget
is `ADDRESS`. The label `TEXT` reads `Enter TCP address (leave blank to search)`.

| Gadget | Kind | What it does |
| --- | --- | --- |
| `OK` (`OK`) | button | **connect** (below) |
| `ADDRESS` | text input | Enter (the input's own rule, section 4.3.9) selects it: **connect** |
| `PREV` (`Cancel`) | button | sound `PREVIOUS`; the provider stage's entry step (4.E.2) runs in the next step; the layer closes |
| any other | | the layer stays |

**Connect**, in this order: the host flag and the done flag are set; the address is made from the text of `ADDRESS` (the
connection attempt's input, out of scope); sound `SMLBUTTON`; the screen is blanked; the text of `ADDRESS` (128 bytes) is kept in the module's memory as the value of `TCPADDR`
(writing the settings is **not available to the module**: E-G3); the layer closes. In the next frame of the address stage the connection attempt is made (out of
scope): success goes to the game list stage, failure clears both flags, sets the error line and restarts the provider stage.


#### 4.E.5 The serial screen (`SERIAL.GUI`)

Opened (dim mode, no backing picture, the backing picture cleared) in this order:

1. The list `PORTS` gets 4 rows, `COM1`, `COM2`, `COM3`, `COM4`; the list `SPEEDS` gets 6 rows, `115200`, `57600`, `38400`,
   `19200`, `14400`, `9600` (set the rows).
2. When the settings have `SERBAUD`: select row `SERBAUD` of `SPEEDS`; when they have `SERPORT`: select row `SERPORT` of `PORTS`
   (the values are used as read, 4 bytes each, whatever the row count).
3. `PORTS` and `SPEEDS` each get a change rule: when the list's selected row v is not negative, the port number is v + 1 (1 to 4) or
   the speed is the v-th of 115200, 57600, 38400, 19200, 14400, 9600; both are applied once now and again at every change of
   either list. They are the connection attempt's inputs (out of scope).
4. Keyboard mode is on; the layer is redrawn.

The Enter gadget is `HOST` (the file's `crdefault`), the Escape gadget is the first button whose name begins with `PREV`, which is
`PREV`; the first current gadget is `HOST`. Labels read `Speed` and `Port`.

| Gadget | Kind | What it does |
| --- | --- | --- |
| `HOST` (`Host`) | button | host flag and done flag set; address made; sound `SMLBUTTON`; the screen is blanked; then **save** |
| `JOIN` (`Join`) | button | done flag set, host flag clear; address made; sound `SMLBUTTON`; no blanking; then **save** |
| `PREV` (`Cancel`) | button | sound `PREVIOUS`; the provider stage's entry step runs in the next step; the layer closes; nothing is saved |
| `PORTS`, `SPEEDS`, other | | the layer stays |

**Save**: the selected row of `SPEEDS` is kept in the module's memory as the value of `SERBAUD` and the selected row of `PORTS` as that of `SERPORT`
(the rows, not the speed or the number; 4 bytes each; writing the settings is **not available to the module**: E-G3); the layer closes. In the next frame of the address stage the connection
attempt is made, as in 4.E.4. For `HOST` on a serial provider, success goes straight to creating the game (the battle room stage,
without the game list screen); for `JOIN`, to the game list stage.

#### 4.E.6 The modem screen (`MODEM.GUI`)

Opened (dim mode, no backing picture) in this order:

1. The host is asked for the modem names (E-G4). When it cannot give them, the layer is opened with no rows, keyboard mode is turned on and the layer is redrawn (the screen stays usable but empty; Unrecorded). Otherwise the names are put in a 200-byte buffer, one string after the
   other, by the rule of E-Q5, and the count is the number of names the host gave.
2. When the count is 0: the layer closes, the error line is set to `Unable to find any modems` and the provider stage restarts.
   (The error line is not shown by the provider screen; the next game list frame shows it, E-Q10.)
3. The list `MODEMS` gets the rows of the buffer, as many as the count (set the rows).
4. The accounts are read from the settings' `MODEMNUMBERS` (20 records, "Accounts and numbers" in Exactness); when the key is absent every record is name
   `UNUSED`, number empty. The list `ACCOUNTS` gets 20 rows, the 20 names in order (set the rows), then select row r of
   `ACCOUNTS` where r is the list's selected row from before the rows were set (0 on opening).
5. `ACCOUNTS` gets a change rule, **show account**, and it is applied once now: when the list's selected row v is not negative,
   the text of `NAME` becomes the v-th account's name and the text of `NUMBER` its number (both through the translation), `NAME`
   becomes current and focused with its caret at its end (E-Q1: emptied if longer than 63), and the changed flag is set.
6. Keyboard mode is on; the layer is redrawn.

The Enter gadget is `HOST` (the file's `crdefault`; E-Q9 changes it), the Escape gadget `PREV`; the first current gadget is `HOST`
until step 5 makes `NAME` current. Labels read `Modem`, `Phone Numbers`, `Name` and `Number`; the buttons read `Dial` (`JOIN`),
`Cancel` (`PREV`) and `Answer` (`HOST`).

To **commit the account** is: the text of `NAME` becomes the selected account's name and the text of `NUMBER` its number (at most
128 characters each), the 20 names are put in the list again (set the rows) and the selected row is selected again as before.

| Gadget | Kind | What it does |
| --- | --- | --- |
| `NAME` | text input | selected by Enter: commit the account; `NUMBER` is focused (caret at its end); the changed flag is set; the layer stays |
| `NUMBER` | text input | selected by Enter: commit the account; `JOIN` becomes current and focused; **the Enter gadget becomes `JOIN`**; the changed flag is set; the layer stays |
| `HOST` (`Answer`) | button | commit the account; **save the numbers**; host and done flags set; address made; sound `SMLBUTTON`; the screen is blanked; the layer closes |
| `JOIN` (`Dial`), or `ACCOUNTS` selected (Space on the list) | | commit the account; save the numbers; done flag set, host flag clear; address made; sound `SMLBUTTON`; a message box (4.E.10, `Connecting... press ESC to abort`, with `OK`) is opened over the screen; the modem screen and the box stay (E-Q7) |
| `PREV` (`Cancel`) | button | sound `PREVIOUS`; the provider stage's entry step runs in the next step; the layer closes; nothing is saved |
| `ACCOUNTS` | list | a click or Up or Down changes the row: show account (above) |
| `MODEMS`, other | | the layer stays |

**Save the numbers**: when the account records exist, the selected row's record (when the selected row is above 0) moves to the
front and every record above it moves down by one place; then the 20 records are kept in the module's memory as the value of `MODEMNUMBERS` (5160 bytes; writing the settings is **not available to the module**: E-G3). The
list's rows are not re-set by it, so the next open shows the new order.

Closing the screen discards the modem names and the account records (nothing observable). The connection attempt's address always
takes the **first** name of the modem buffer, whatever row of `MODEMS` is selected (E-Q5).

#### 4.E.7 The game list screen (`SELGAME.GUI`)

**Opening** (one step of the game list stage; each part in this order):

1. The player slots are reset (lobby state, out of scope) and the screen is blanked.
2. `SELGAME.GUI` is opened with the no-background mode; the backing picture `selectgame2x` is set (no blank-first, no palette).
3. The text input `PASSWORD` is set to the stored password (at most 10 characters; maximum 10) and `NICKNAME` to the nickname
   (maximum 10): the nickname is the settings' `Nickname`, or after a previous screen the one the player typed. The button `WATCH` is
   grayed. (The file has no gadget named `JOIN`: grayed-out by that name finds nothing, E-Q2.)
4. Every list on the layer gets the **selection rule** (below), and the list entries it reads are the ones the refresh made.
5. The layer is redrawn, empty.
6. **The refresh** is made (below). When it fails, in the frame that follows the refresh's two showings and in this order: the refresh's own box closes (below); the layer `SELGAME.GUI` closes (4.3.4); the message box `Invalid TCP/IP Address` (4.E.10; 4.F.9: width 200, with `OK`) opens, its items being in this frame
   (4.F.9); and the next stage is set to the provider stage. Nothing else of this opening is done (steps 7 and 8 are skipped; step 9 still shows the error line when it holds text).
   **The provider stage does not wait for the box**: the stages run in every frame, whatever layers are open, and the box is a layer like the others. The frame after the one above only moves the flow from the game list stage to the provider stage (the session is closed first; out of scope), and has no item of the stage's own;
   the frame after that runs the provider stage's opening (4.E.3, steps 1 to 9), which opens `SELPROV.GUI` **over** the box: step 1 of 4.E.3 closes the top layer only when it is `SELPROV.GUI`, so the box stays in the stack below it. While `SELPROV.GUI`
   (or any layer a later stage opens) is above it, the box draws nothing and takes no mouse or key (4.F.9, "The frame's input while a message box is open"); its `OK` can be selected only when no layer is above it, and closing it by 4.F.9 changes no stage.
7. The list `GAMENAME` becomes current (the Enter gadget is `STARTNEW`; the Escape gadget `PREVMENU`), every label gets the shadow
   bit, keyboard mode is on, and the layer is redrawn.
8. When the local player has a reject reason that is not 0 and not 2 (E-G6): the layer is redrawn, a message box with the text of
   the reason (4.E.10) opens (width 320, with `OK`), the layer is marked changed, and the reason is set to 0.
9. Still in the same step, after step 8, the error line is shown (4.E.1).

The first current gadget before step 7 is the file's `defaultfocus`, `STARTNEW`.

**The refresh** (what `Update` does and step 6 of the opening). The message box `Updating...` (TCP/IP and IPX providers) or
`Connecting  (ESC to abort)` (any other provider; two spaces) is opened without `OK` and the layers are copied to the screen; that is shown twice, two frames of which the second
has no item of its own (4.A.1.1). In the next frame the host is asked for the list of games (E-G2); while it works Esc aborts it. Then the box closes. When the host gave no list (a failure, count
below 0) nothing more happens (the old rows stay on a refresh by `Update`). Otherwise the ten text columns below are rebuilt from
the entries (at most 20), in the host's order, and each list gets its column as its rows (set the rows), all the lists in this
order: `GAMENAME`, `PLAYERS`, `MAPNAME`, `STATUS`, `METAL`, `ENERGY`, `COMMANDER`, `LOS`, `PING`, `FULLMAP`. At the end the selection
rule is applied to `GAMENAME` once.

**The columns.** One row for each entry, strings by the table "The game list rows" in Exactness. The lists of one group (`assoc` 1: the
ten lists and the slider) share one selected row. A row's help text is the list's `help` (`Game Name`, `Players in game / Max
players`, `Map game will play on`, `Tells if game is in play`, `Starting energy amount`, `Tells if you start with map`, `Type of Line
of Sight`, `Does dead commander end game?`, `Starting metal amount`, `Average latency (big is bad)`), shown in the label `HELPTEXT`
(section 4.3.13, "Help text").

**The selection rule** runs whenever a list's selected row changes by a click or by Up or Down, and at the end of the refresh. With
the entry E of the list's selected row (the entry at that index in the host's order), its flags word F, its version V, and
the list's row count n:

- The selected entry's record is kept for the join (out of scope).
- `JOINGAME` is **grayed** (the button's grayed state, bit 0) when n = 0, or the low byte of V is below the game's version 3, or F
  has bit 15 (locked) or bit 4 (playing). `WATCH` is grayed on the same conditions, or when F has no bit 7 (watching is not allowed).
  (Exactness, "The game list rows", states both rules as one expression.) Other bits of the button's flag word are kept.
- The text input `PASSWORD` is active exactly when bit 0 of the 16-bit word at byte 4 of the entry's settings is set (a password is
  required), and inactive otherwise. (The file has no gadget `PASSWORDTEXT`; a rule that names it finds nothing, E-Q2.) An
  input made inactive while it is current moves the current gadget by the kit's "next" step (section 4.3.10).
- The changed flag is set.

With no entry at all (n = 0 at the first opening) the entry read is not defined (Unrecorded); the module takes a record of
zeros, which leaves `PASSWORD` inactive.

**Controls.**

| Gadget | Kind | What it does |
| --- | --- | --- |
| `UPDATE` (`Update`) | button | the text of `PASSWORD` becomes the local player's password (E-G6); sound `MULTI`; the refresh; the changed flag set; the layer stays |
| `PREVMENU` (`Previous Menu`) | button | the provider stage's entry step follows (the session is closed first, out of scope); sound `PREVIOUS`; the layer closes |
| `STARTNEW` (`New`) | button | the local player's watching flag is cleared (E-G6); sound `BIGBUTTON`; the nickname is the text of `NICKNAME` (kept as typed, empty or not); the screen is blanked; the layer closes; the new game screen opens (4.E.8); the layer opened stays |
| `JOINGAME` (`Join`), `WATCH` (`Watch`), or a list selected (Space on `GAMENAME` or another list) | | **join or watch**, below |
| `NICKNAME`, `PASSWORD`, `SLIDER`, other | | the kit's; the layer stays |

**Join or watch**, the selected entry being the one of the selected row (the join record, E-G2). In this order:

1. When the entry's version byte (the low byte of V) is not exactly 3: the error line is set to `You do not have a compatible version
   for this game.` and the layer stays, with no sound, whatever the flags word. (A newer version's game leaves the buttons enabled, 4.E.7 selection rule; it fails here.)
2. When the entry's version byte is 3 and its flags word has bit 15 or bit 4: sound `PREVIOUS`, the layer stays, nothing else. (No message.)
3. The nickname is the text of `NICKNAME`. When it is empty: `NICKNAME` is made current and focused (caret at its end; emptied
   if longer than its maximum 10, E-Q1), a message box `You must enter your name` (width 200, with `OK`) opens, and the layer stays.
4. The stored password and the local player's password become the text of `PASSWORD`, at most 10 characters.
5. The network flag "the host's slot is a networked player" is recorded when the host's player slot has bit 0x10 (out of scope).
6. For `WATCH`: the local player's watching flag is set, sound `MULTI`, the join-as-watcher attempt follows, the layer closes. For the
   others: the watching flag is cleared, sound `BIGBUTTON`, the join attempt follows, the layer closes.

The join attempt (out of scope) succeeds into the battle room (the lobby's chapter); when it fails, this screen's whole opening runs
again (a new blank, a new refresh), with the reject reason of step 8 if the attempt left one. After a join (not a watch) that
succeeded, the screen is blanked (`clear screen 0 0 640 480 0`) and the score reporting rule runs (4.E.9; it opens nothing).

#### 4.E.8 The new game screen (`NEWMULTI.GUI`)

**Opening**, in this order: `NEWMULTI.GUI` is opened with the no-background mode; the backing picture `createnew` is set; the
nickname is chosen: the lobby player name when an online configuration with one is loaded (E-G5, at most 16 characters), and when
the nickname is still empty the host's user name (E-G5, at most 16); `GAMENAME` is set to the stored game name, then its maximum is
set to 16; `NICKNAME` is set to the nickname and its maximum to 16; `PASSWORD` is set to the **local player's password when it is
not empty, else the stored password**, with maximum 10; every label gets the shadow bit; keyboard mode is on; the layer is
redrawn. The first current gadget is the Enter gadget `OK` (the file's `defaultfocus` and `crdefault`; its Escape gadget is
`CANCEL`). The buttons read `Next` (`OK`) and `Previous` (`CANCEL`).

| Gadget | Kind | What it does |
| --- | --- | --- |
| `GAMENAME` | text input | selected by Enter: `NICKNAME` becomes current and focused (caret at its end; E-Q1); the changed flag is set; the layer stays |
| `NICKNAME` | text input | selected by Enter: `PASSWORD` becomes current and focused likewise |
| `PASSWORD` | text input | selected by Enter: `OK` becomes current (the selection box is drawn around it); the layer stays |
| `OK` (`Next`) | button | **create**, below |
| `CANCEL` (`Previous`) | button | sound `PREVIOUS`; the layer closes at once and the game list screen opens (the whole opening of 4.E.7, with a new refresh) |
| other | | the layer stays |

**Create**, in this order:

1. Sound `BIGBUTTON`.
2. The stored password becomes the text of `PASSWORD`, at most 10 characters.
3. When the text of `GAMENAME` is empty: `GAMENAME` is made current and focused, a message box `You must enter a game name` (width 320,
   with `OK`) opens, the layer stays, nothing else.
4. When the text of `NICKNAME` is empty: `NICKNAME` is made current and focused, a message box `You must enter your name` (width
   320, with `OK`) opens, the layer stays, nothing else.
5. The stored game name is the text of `GAMENAME`, the nickname that of `NICKNAME`.
6. The score reporting rule runs (4.E.9) and opens nothing; then the game is created (the battle room stage; the connection side
   is out of scope) and the layer closes.

A name that is only spaces is not empty. The stored game name and nickname, and the stored password, are the settings' `Game Name`,
`Nickname` and `Password`: the module keeps the values in its memory (writing the settings is **not available to the module**: E-G3).

#### 4.E.9 The score reporting screen (`REPORT.GUI`) and the rule that would open it

**The rule** runs after a successful join (4.E.7) and at `Next` of the new game screen (4.E.8). It does nothing unless the game
type is 3 (multiplayer); then the busy cursor (the hourglass picture) shows, asks the host for the score reporting service (E-G7), and sets the
cursor back to the mode it had. The service's answer is, with the stock host, a count of reporting services of 0 (and, for an
unnamed user on an IPX, serial or modem provider, no service); with count 0 nothing opens and the rule returns "none". A positive
count (never on the stock host) would open the screen below. (An answer of failure other than "no service" would show a message box
`Unable to initialize scores reporting.`, width 400, with `OK`, and the picture `ReportError`; unreachable.)

**The screen** (unreachable; stated for completeness). `REPORT.GUI` with the dim mode, the backing picture `scorebg` (with the
palette set from the picture), the normal cursor picture. For each service i below the count, `CHK<i>` and `SERVICE<i>` are made active and the
label's text is the service's name. The layer is opened centred (kit mode, the redraw flag 0x141) and redrawn. Keyboard mode is on.
Every update calls the host's heartbeat (out of scope). `OK`: the mask is the sum, over the active `CHK0` upward until the first
inactive one (at most 16), of 2^i for each checked box; the busy cursor shows; the host is told the mask; then the stage moves
to the battle room (the screen opened by a join) or to the creation of the game (opened by `Next`). Any other gadget: the layer stays.

#### 4.E.10 The message boxes of this chapter

| When | Text | Width | `OK` |
| --- | --- | --- | --- |
| a refresh on TCP/IP or IPX | `Updating...` | 150 | no |
| a refresh on any other provider | `Connecting  (ESC to abort)` | 150 | no |
| the refresh failed on opening | `Invalid TCP/IP Address` | 200 | yes |
| `Dial` | `Connecting... press ESC to abort` | 250 | yes |
| `Next` with no game name | `You must enter a game name` | 320 | yes |
| `Next` with no name | `You must enter your name` | 320 | yes |
| `Join` or `Watch` with no name | `You must enter your name` | 200 | yes |
| the error line | the line | the line's width in the large font + 20 | yes |
| a join reject reason (E-G6) | the table below | 320 | yes |
| a service button's result | the host's message, or `The <service name> service failed or took` + two line feeds + `too long. Please see the readme` + two line feeds + `file for more information.` | 320 | yes |

Reject reasons: 3 `The game is closed`; 4 `You did not have the correct password`; 5 `The game is full`; 6 `You have lost
connection with the game`; 7 `You need a unit you don't have for this game`; 8 `You need a newer version of the game to enter`;
9 `No watching is allowed for this game`; 10 `The creator has left the game`; any other except 0 and 2 `You were rejected from the game`.
Every text goes through the translation.

Other error lines: `An error occurred trying to use this service` (a failed connection), `Unable to find any modems` (4.E.6).

### 4.F The end of a game, and the generic dialogs of the frontend

#### 4.F.0 What this chapter covers, and who specifies the rest

| Group of behaviour looked at | Specified by | Here |
| --- | --- | --- |
| The layer stack, `.GUI` files, open modes (dim, no save-under, no background, centred, view-centred, merge, deferred), the full draw and the redraw, the close, the blit of the layers, buttons, sliders, lists, labels, hot spots, text inputs, progress bars, the selection box, the quick keys, the update | the interface spec, section 4.3 (4.3.1 to 4.3.13) | cited; this chapter gives only which file is opened with which mode, which texts and values it sets, and what its handler does |
| The colour table `C[n]` | the interface spec, section 4.3.2 | cited; the end screens never rebuild it |
| Cursor modes 19 (`cursornormal`) and 20 (`cursorhourglass`) | the interface spec, section 4.7, "The cursor modes and pictures"; the cursor of a layer, 4.3.13 step 6 | cited |
| The in-game exit menu, its yes-or-no question (`YESORNO.GUI` with `CHOICE1`, `CHOICE2`, `TITLE`), pause, options, tab menu, share dialog | the interface spec, 4.8.1 to 4.8.6 | cited, not restated. Its "Yes" with the main-menu intent leaves the match without these screens: 4.F.1 |
| The messages over the battle view (the chat ring) | the interface spec, 4.7, "The messages" | cited by 4.F.8 |
| The end-of-game state machine, the statistics, the score, the fades, the glamour screen, the end mission screen with its bars and mission list, the "Click to continue." text | **this chapter**, 4.F.1 to 4.F.7 | |
| The campaign's next-mission flow after the end mission screen (briefing, the mission list's data) | chapter 4.B (campaign menus); this chapter states what the end screen hands on | 4.F.6, 4.F.7 |
| The saved-game screens that `LoadGame` and `SaveGame` open | chapter 4.G (saved-game screens) | 4.F.6 names the hand-over only |
| The generic message box (`MSGBOX.GUI`), word wrap, the cut of a text to a width | **this chapter**, 4.F.9 to 4.F.11 (the interface spec has no part for them) | |
| Network packets, the score reports, leaving a network session at the end | the core / the host: the interface has no slot for them (4.F.8) | |

The view has what the end screens read of the match, with five exceptions that 4.F.2 lists as gaps.

**What the stored recordings hold of this chapter.** `frontend-endgame` (the menus of `frontend-skirmish` to a skirmish of two players on
Coast To Coast, game type 2, ended by the console's `+iwin` at tick 30, the run going on for 126 frames after the ENDED frame, `after_end 127`)
records the end of a skirmish won by the viewer, from the ENDED frame to the main menu. Its frames, each by the rule that makes it:

| Frames | What they hold | Rule |
| --- | --- | --- |
| 305 | the ENDED frame: a battle frame, 124 items (`fc` 0) | 4.F.1 |
| 306 | the first frame with no view: no item, end state 0 | 4.F.1, 4.F.4 |
| 307, 308 | end states 2 and 3 (the fade's start): no item | 4.F.4, 4.F.5 |
| 309, 311, 313 ... 327 | the ten `fade` items, levels −19 to −28, each alone in its frame (the frames between have no item) | 4.F.5 |
| 328, 329 | end states 3 (done) and 4: no item | 4.F.4 |
| 330 to 333 | end state 5 (branch C) and the opening of `ENDMSN.GUI`: four frames, one run of the step | 4.F.6, 4.F.7 |
| 334 to 420 | end state 7: the bars appear column by column and grow; the sounds | 4.F.7 |
| 419 to 421 | the pointer moves onto `Main Menu`, is pressed and released | 4.F.7, "What the gadgets do" |
| 421 to 424 | the end screen closes and the main menu opens again | 4.F.7 ("The close"), 4.A.3.6 |
| 425 to 431 | the main menu's idle frames | 4.A.3 |

`Frame` returns 0 in every one of them. The recording stops on its frame budget, in the main menu, before the bars of end state 7 are complete:
end state 8, the skip by a third key code, a defeat and branch A of end state 5 stay **(Unrecorded)**. `view-victory` and `view-defeat` (runs that begin in a match, ended at tick 30, with 11 frames after the ENDED frame) and `endgame-army` (3 frames after it)
record the same first frames after the ENDED frame (frame 33 in all three): no item in the first three, then a `fade` item (`fc` 1) in every second frame
(`view-victory` and `view-defeat`: frames 37, 39, 41, 43); they confirm 4.F.4 and 4.F.5 for a session that never had menus (their items are known by count
and digest only).

`frontend-endmission` (the menus of `frontend-skirmish` to the first mission of the Arm campaign through `New Campaign` and `Start`, ended by `+iwin` at tick 30,
`after_end 270`: 269 frames after the ENDED frame, game type 1, a win) records the campaign path: the glamour screen, the end mission screen with its mission list, `Start` and the briefing of the next mission,
the briefing's `Previous` and the end mission screen opened again, a click on `Difficulty` and the click on `Main Menu`. The match's own frames are 163 to 192 (one frame to a tick); the ENDED frame is 192. The inputs `input 30.N` of its scenario
file are made in frame 192 + N (the frame of the cursor line that shows the pointer's move; so `30.5` is frame 197). Its frames, each by the rule that makes it:

| Frames | What they hold | Rule |
| --- | --- | --- |
| 192 | the ENDED frame: a battle frame (`fc` 0), no sound request | 4.F.1 |
| 193 to 195 | end states 0, 2 and 3 (no fade yet): no item | 4.F.4, 4.F.5 |
| 196, 198, 200, 203, 205, 207, 209, 211, 213, 215 | the ten `fade` items, levels −19 to −28, each alone in its frame (frame 202 repeats the end clock of 201, so the fade has no step there) | 4.F.5 |
| 216, 217 | end states 3 (done) and 4: no item | 4.F.4 |
| 218 | end state 5, branch B: `pixels` of the glamour picture, its `blit` to the screen, the palette set to all zero | 4.F.6 |
| 219 to 226 | the palette fade: eight steps, no item, the frame line's palette hash moves at each | 4.F.6 |
| 227 to 256 | end state 6 waits (the key pressed in frame 197 is in the queue): no item | 4.F.6 |
| 257 | the key is taken: `StopStream`, the opening of `ENDMSN.GUI` begins: frame a, `clear` | 4.F.6, 4.F.7 |
| 258 to 261 | the opening: frames b, c, d and the first run of end state 7 (`ENDGAMESTATBAR`) | 4.F.7 |
| 262 to 321 | end state 7: the bars appear and grow; columns start in frames 272, 283, 294, 306 and 317; a key press in frame 292 | 4.F.7 |
| 322 to 325 | the pointer moves onto `Start` (322), is pressed (323) and released (324, `BIGBUTTON`); the briefing of mission 2 opens (325) | 4.F.7, 4.B.6 |
| 326 to 342 | the briefing | 4.B.6 to 4.B.8 |
| 343 to 349 | the pointer is pressed (343) and released (344) on `Previous`; the screen is blanked (345 to 347); the end mission screen opens again (348, 349) | 4.F.7 ("Coming back to the screen") |
| 350 to 391 | end state 7 on the reopened screen: columns start in frames 349 (above), 360, 371 and 382 (the fifth, in frame 393, is in the next row); the pointer moves onto `Difficulty` (377), is pressed (378) and released (379, `SKIRMISH`) | 4.F.7 |
| 392 to 396 | the pointer moves onto `Main Menu` (392), is pressed (393, where the fifth column starts, `ENDGAMESTATBAR`) and released (394, `BIGBUTTON`); the screen closes (394, 395); the main menu opens (396) | 4.F.7 |
| 397 to 461 | the main menu's frame 3 with `Loop BGM` (397), then its idle frames | 4.A.3 |

`Frame` returns 0 in every one of them. Neither visit to the end mission screen reaches the score column or end state 8 (the click on `Start` and the click on `Main Menu` come first), so the score bars are never drawn.

#### 4.F.1 How a match ends, from the module's side

**What ends a match.** The simulation decides it (`kit:docs/sim-events.md`; not this spec's): the view's `endFlags` has mask 0x4
(the match is over) from the tick that ended it, with mask 0x20 (won) or 0x40 (lost) set at the same tick by the rule
that ended it (all enemies defeated or commander dead per the game type's rules, the console's `+iwin` and `+ilose`
(`console-iwin`, `console-ilose`), a mission's victory or defeat condition, or `PLAYERS_LEAVE_GAME`, which sets mask 0x4
alone). `PRESENTATION_MATCH_ENDED` is on the frame whose ticks set mask 0x4 (`kit:docs/presentation-interface.md`,
section 4, "The match").

**The ENDED frame** (frame 305 of `frontend-endgame`, tick 30, `steps` 1). It has a view (the one of its last tick), and the module draws it as every
frame with a view (the battle spec and the interface spec: 124 items, its `fc` 0). It carries one `MessageArrived` request (recorded, frame 305) and the match's removal events are not in it (they come in frame 306). (`frontend-endmission`, frame 192: a game type 1 match won by `+iwin` at tick 30; its ENDED frame carries no sound request, and frame 193 only the music part's `music_stop` and `music_category 4` of the match's end (`specs/presentation-music.md`, 4.6): the first request of another part after the match is frame 257's `StopStream`.) Besides drawing, in that frame:

1. The module keeps a copy of everything the end screens read (4.F.2 lists it) from this frame's view: the statistics
   rows, the maxima, the result, the mission index (game type 1 only), the controller's `watching` flag and the tick, and the end values of section 3 F (the match's game type,
   the result byte and the "match over" flag). The copy is made
   once, from the view of the ENDED frame, whatever later frames carry. Nothing it makes is visible before 4.F.7.
2. After that frame's draw and flip, the module closes the layers the battle left open, as the interface spec says a battle's
   "back to the main layout" does (4.3.4, 4.4.2), and closes the side panel's layers too: every layer is gone, so the
   next frames have no layer under the end screens. The cursor shows `cursornormal` and the key queue is emptied: a key
   pressed before the ENDED frame is never seen by the end screens. The items that closing a layer with a save-under makes (the `blit` of the save-under back to
   `screen`) come after the ENDED frame's own flip, so they are the first items of the next frame. (Unrecorded: the stored battles have only their main
   layout open, whose closing makes no item: frame 306 has none. The side panels have no save-under: the stored battle layers close with no item.)
3. The end-of-game state becomes **0** (below). Nothing is drawn for it before the next frame.

**The frames after the ENDED frame** have `view` null, `matchEvent` NONE and `steps` 0, and the tick of the ENDED frame (30). The module is in its menus again,
in the same session (no `Load`, no `Shutdown`); `Frame` returns 0 in each of them: the frontend asks to end the session only at the main menu's `EXIT`
(4.A.1.6), and the end screens' own buttons lead back to the main menu (4.F.7). The first of them (frame 306) draws no item (end state 0, 4.F.4) and has the
cursor line `cursornormal` at the pointer where the match left it (550 445; 547 447 in `frontend-endmission`, where the click on `Start` that began the match was made) and the palette of the ENDED frame (the frame line's hash is unchanged until
the end mission screen sets its picture's palette, frame 333). It holds the events of the removal of the match's units
(`kit:docs/presentation-interface.md`, section 2, "The match's end"; three in `frontend-endgame`: `SIM_EVENT_REMOVE_UNIT_SPEECH`,
the viewer's `SIM_EVENT_FORCES_DESTROYED` and `SIM_EVENT_POP_TO_GAME_LAYOUT`). The module takes them as the battle spec says (4.D.1, the removal of the match's units): a
`SIM_EVENT_FORCES_DESTROYED` of the viewer asks for `MessageArrived` here (frame 306's one sound, after the music part's `music_stop` and `music_category 4` of the match's end, `specs/presentation-music.md`, 4.6), and nothing of them is drawn: the frames have no view, so no message
line and no particle shows, and the `SIM_EVENT_POP_TO_GAME_LAYOUT` pops nothing (no layer is open). A test-mode run that has `after_end` goes on for that many frames, the ENDED frame included (127 in
`frontend-endgame`, so 126 with no view); one without it stops at the ENDED frame's tick and holds none of this.

**What the module sends and calls.** The end screens make no command (`Send`), no `Console`, no `Pause` and no `View`,
`Scroll`, `Select`, `Group` or `Groupsel` call (recorded: the interface log of `frontend-endgame` holds nothing after the
ENDED frame's own records but the three `input` lines of the click, and its command log nothing after tick 30). They call `StartMatch` never: the next
campaign mission is started by the frontend's own screens (4.F.7). They play the sounds named in 4.F.7 with `Play`, and call `StopStream` when the glamour screen takes its key (4.F.6; recorded, frame 257 of `frontend-endmission`) and when the briefing's `Previous` returns to the end mission screen (4.B.6.4; frame 344).

**The sounds of the frames after the match** (`kit:reference/sounds/frontend-endgame.txt`, all stamped 30, volume −585, no position; the frame is the one that
asks, as `scopes.txt` counts it): `MessageArrived` in frames 305 and 306 (above; frame 306 holds the music part's `music_stop` and `music_category 4` before it); `ENDGAMESTATBAR` in frames 334, 345, 356, 367, 378 and 389; `ENDGAMESCORE` in frame 400;
`BIGBUTTON` in frame 421 (the click on `Main Menu`); `Loop BGM` in frame 424 (the main menu's own, 4.A.3.1, as in frame 3 of `frontend-skirmish`). There is
no `StopAll` and no music request after frame 306: the module asks for no music while the end screens show, and leaving the screen asks for none (the change of
the music category to 4 at the close, 4.F.7, asks nothing because the category is already 4 after a match, `specs/presentation-music.md`, 4.6). The names are the sound table's logical names as the log spells them (the lookup of
the sound spec, 4.3, ignores the case: the frontend's own spellings are `EndGameStatBar`, `EndGameScore`, `BigButton`).

`frontend-endmission` (`kit:reference/sounds/frontend-endmission.txt`, the lines stamped 30, volume −585, no position; the frame is the one that asks): `StopStream` in frame 257 (the glamour screen's key);
`ENDGAMESTATBAR` in frames 261, 272, 283, 294, 306 and 317 (the six columns of the first visit; the score column is never reached); `BIGBUTTON` in frame 324 (the click on `Start`);
in frame 344, `StopStream` and then `PREVIOUS` (the briefing's `Previous`, 4.B.6.4); `ENDGAMESTATBAR` in frames 349, 360, 371, 382 and 393 (the first five columns of the reopened screen);
`SKIRMISH` in frame 379 (the click on `Difficulty`); `BIGBUTTON` in frame 394 (the click on `Main Menu`); `Loop BGM` in frame 397 (the main menu's own). No frame between 193 and 256 asks for a sound: the glamour screen
makes none (its sound has no call, 4.F.6), and the fades none. The interface log of the scenario holds, after the ENDED frame's own records, the fourteen `input` lines of the two key presses (`input char 13`) and the four clicks (a move, a press and a release each),
no `Send` and no `Console` call after the ENDED frame.

**Leaving a match early.** The exit menu's "Yes" (interface spec 4.8.4): with the desktop intent it sends
`PLAYERS_LEAVE_GAME` and the run ends. With the main-menu intent the module calls `LeaveMatch` after its `EXIT`, and the
match is left at once and **no** end screen is shown: the frontend goes straight to the main menu (chapter 4.A) with its
screen blanked (the click's frame ends with `clear screen 0 0 640 480 0`, and frame 39 below holds only it: two blank frames). No frame after the call has `PRESENTATION_MATCH_ENDED`: a leave is not an end by play (the kit's `LeaveMatch` comment in `kit:interfaces/presentation.h` and its interface document), so the frontend treats the leave as this paragraph says,
not as 4.F.1's end by the rules. For a campaign match that leave counts as a lost mission: the mission counts as lost, with the status `L` (4.F.7).

**The recorded frames of a leave** (`ui-exit-to-menu`, stored in the kit tags `interfaces-v235` and `reference-traces-v114`: `kit:reference/displaylists`, `sounds`, `ui` and `scenarios`; every count below is the number of lines of the frame in the stored list, the cursor line included: a spawned unit selected by a click, then `F2`, then the exit menu's `Yes` after a `No`; the frame of an input at sub-tick k of tick 11 is 14 + k, the key press of `F2` is in frame 13 and its release, which opens the options menu, in frame 14). In order:

1. **Frame 14** opens the options menu (`ARMOPT.GUI`, over the in-game panel, which is faded). **Frame 18**, the click on its exit entry, draws the options menu once more with `fade ARMOPT.GUI`, then opens the exit menu (`blit EXITMENU.GUI`, `blit SAVE%20UNDER#3`, its items). **Frame 22**, the click on the exit menu's `Exit to Menu`, draws the exit menu's items once more, restores its saved background (`blit screen`), draws the options menu's items again (they stay on screen) and opens the question (`YESORNO.GUI`, `blit SAVE%20UNDER#4`, its items) over the options menu: the exit menu is closed before the question opens, as in the interface spec's 4.8.4. **Frame 26**, the click on `No`, draws the question's items and closes it; **frame 27** draws the options menu alone, with the cursor `cursormove`. Frames 30 and 34 repeat 18 and 22 (the same line counts and kinds; the rows that differ are the top bar's `fill` and `text` rows, with its clock, and, in frame 30 only, the six `outline_lit` rows of the options menu's box, which are at y 225 to 268 (as in frames 22 and 34) where frame 18 has them at y 285 to 328 and one pixel further right (x 8 to 116 where frame 30 has 7 to 115); the box follows the selection, as the interface spec's 4.8.4 (frame 108 of `ui-dialogs`: the box on the button the click selected) says: the click of frame 18 selects the exit entry, whose box is at y 225 to 268 in the frames after).
2. **Frame 38, the `Yes` click.** The question's own items are drawn first (`YESORNO.GUI`, its 73 first lines of the frame); then the question closes (`blit screen 184 190 584 290 SAVE%20UNDER#4 184 190`); then the options menu's background is put back (`blit screen 0 128 128 480 SAVE%20UNDER#2 0 128`) and the options menu draws no item; then the in-game panel `ARMGEN.GUI` is drawn once, as its ordinary redraw, made in this frame because the options menu above it closes (frames 12 and 13, before the menu opens, hold none) (31 lines, the same as the panel redraw of frame 11, which has one line more, `blit screen 0 128 128 480 ARMGEN.GUI`: 17 `sprite`, and 7 `gray` and 7 `fade` pairs, which are the selected unit's disabled buttons) and its background is put back (`blit screen 0 128 128 480 SAVE%20UNDER 0 128`); then the screen is blanked (`clear screen 0 0 640 480 0`, the last item before the cursor). The frame has 109 lines, the cursor `cursornormal` at (312, 255). No frame after the call says `PRESENTATION_MATCH_ENDED` (engine spec, 4.9); the frames that follow the click are those below. After a leave the frontend shows none of the end screens' steps (4.F.1's statistics copy and end-state reset): it goes to the main menu at once, as the paragraph above says; the campaign status `L` is set at the call (4.F.7).
3. **Frame 39** holds `clear screen 0 0 640 480 0` and the cursor `cursornormal` at (312, 255) (2 lines).
4. **Frame 40** is the main menu's opening full draw of 4.A.3.1 frame 2 (38 items, the same as 4.A.3.1's frame 2 in count (the items themselves are in the stored list of `ui-exit-to-menu`, frame 40, and the kit's `kit:reference/display` digest of `frontend-skirmish` frame 2 has 38 items too), the six `outline_lit` of the selection box around the panel among them, which shows that key commands are on at the leave's opening, as the opening of 4.A.3.1 sets them; then the cursor line `cursornormal` at (312, 255): 39 lines), with the game palette still set (the frame line carries it, not the all-zero palette), so the four underlines are colour 2.
5. **Frame 41** holds the backdrop's decode, the main menu's redraw (the box around `SINGLE`), `fade MAINMENU.GUI 0 0 640 480 -24`, and the opening of a message box (4.F.9; the frame line carries the backdrop's palette, `dfd25ad73b99a38e`, 4.A.5; `wrap` 200, `shown` 1, `fit` 1) twice over: a first layer `MSGBOX.GUI` of 372 by 272 at (116, 82), then, once the text is fitted, `MSGBOX.GUI#2` of 227 by 285 at (206, 97), whose text is in the small font (`anims/hattfont11.gaf`); the text is the one string `Warning! The currently installed version of Microsoft<LF>DirectX may not function properly with Total Annihilation.<LF>Please install the version of DirectX included on the<LF>Total Annihilation setup CD.` (`<LF>` a line feed, three of them), and the wrap of 4.F.10 at 200 makes of it the nine lines: `Warning! The currently`, `installed version of`, `Microsoft`, `DirectX may not function`, `properly with Total`, `Annihilation.`, `Please install the version of`, `DirectX included on the`, `Total Annihilation setup CD.`, with the one `OK` button (`hattfont12`, glyph origins at y 252). Frame 41 has 681 lines (one `picture` line, 679 items, the `pixels` line among them, and the cursor line), in this order: `picture` and `pixels` of the backdrop and the backdrop's `blit`; the main menu's redraw (for each of the four buttons its sprite, its glyphs and the underline `line` after the glyph of its quick key, then the `Credits` sprite, then the six `outline_lit` of the box around `SINGLE`); the `fade`; the first layer's opening (`blit MSGBOX.GUI`, `blit SAVE%20UNDER#2`, then its items: 30 `BackTile` sprites, the button's sprite, the glyph `O`, the underline `line`, the glyph `K`, six `outline_lit`); `blit screen 116 82 488 354 SAVE%20UNDER#2 116 82`; the second layer's opening (`blit MSGBOX.GUI#2`, `blit SAVE%20UNDER#3`) and then its items twice (each time: 20 `BackTile` sprites, the button's sprite, the glyph `O`, the underline `line`, 169 glyph sprites (the `K` and the 168 of the text), six `outline_lit`); `blit screen 0 0 640 480 MAINMENU.GUI 0 0` (the main menu layer's copy to `screen`) and `blit screen 206 97 433 382 MSGBOX.GUI#2 206 97` (the box's copy); the box's items a third time; the cursor `cursornormal` at (312, 255). The frame draws no item for the version label, the sparks or `Loop BGM`.
6. **Frames 42 to 59** repeat the box's update: `blit screen 206 97 433 382 MSGBOX.GUI#2 206 97` with the box's items (200 lines: 199 items and the cursor line). The cursor is at the question's `Yes` position (312, 255) until the move of frame 60.
7. **Frame 60** (the move onto `OK`) equals frames 42 to 59 (200 lines) except that the cursor is at (378, 357); **frame 61** (the press) draws the pressed button (`BUTTONS0:21`, 204 lines); **frame 62** (the release) closes the box: the box's own items are drawn once more, the box restores its saved background (`blit screen 206 97 433 382 SAVE%20UNDER#3 206 97`) and the main menu is redrawn, 245 lines in all: the box's copy `blit screen 206 97 433 382 MSGBOX.GUI#2 206 97`, the box's items (20 `BackTile` sprites, the `OK` button pressed `BUTTONS0:21`, its glyph `O` and underline in colour 0, 169 glyph sprites, six `outline_lit`; then the button released `BUTTONS0:20`, its glyph `O`, its underline in colour 2 and its glyph `K`: 203 lines with the copy), the restore `blit screen 206 97 433 382 SAVE%20UNDER#3 206 97`, the backdrop `blit`, the main menu's redraw (39 lines: the four buttons `BUTTONS0:12` each with glyphs and an underline in colour 2, the `Credits` sprite, the four glyphs of the label, six `outline_lit`) and the cursor `cursornormal` at (378, 357). Frames 42 to 59 have the cursor `cursornormal` at (312, 255).
8. **Frames 63 to 84** are the main menu's idle frame (42 lines: the 41 items of 4.A.3.2 and the cursor line); the cursor is at (378, 357) until **frame 84**, the move onto `EXIT`, which is an idle frame with the cursor at (457, 440). **Frame 85** (the press, 48 lines) is the idle frame's 41 items, then `EXIT` pressed (`BUTTONS0:13`, its glyph and underline in colour 0 and three glyphs: 6 lines), then the cursor `cursornormal` at (457, 440). **Frame 86** (the release, 50 lines; `Frame` returns 1 in it, 4.A.3.4) is the copy `blit screen 0 0 640 480 MAINMENU.GUI 0 0`, the backdrop `blit`, the main menu's redraw of 39 lines in which `EXIT` is pressed (`BUTTONS0:13`, its underline in colour 0, the other three buttons `BUTTONS0:12` with underlines in colour 2), then `EXIT` released (`BUTTONS0:12`, its glyph, underline in colour 2 and three glyphs: 6 lines), `blit screen 0 0 640 480 SAVE%20UNDER 0 0`, `clear screen 0 0 640 480 0` and the cursor `cursorhourglass` at (457, 440): the leave from the main menu's `Exit`, which ends the recording.

**The rules behind these frames.**

The short rules below hold for the recorded leave. What the recording does not reach is listed after them, with who decides each point.

- **Frame 38, the click.** The stored list fixes the order of this frame's draws only (the question's items, its closing, the options menu's background, the panel's redraw and its background, the blank), not the place of the sounds or of the call among them (the Unrecorded list below); what follows is a listing of what the module does in that one frame: it plays `EXIT`; makes the music part's change of category to 4 and its stop, right after `EXIT` and before the removal's sounds (`specs/presentation-music.md`, 4.6; `music_category 4`, then `music_stop`); closes the question (its saved background is put back); puts back the saved background of the layer open above the battle's own screen (the options menu in the recording; it draws no item); draws the in-game panel once, as its ordinary redraw, made because the options menu above it closes (frames 12 and 13, before the menu opens, hold none), and puts its background back; plays `xplomed2`, `MessageArrived` and `MessageArrived` (below, "The sounds, by frame"); blanks the screen (`clear screen 0 0 640 480 0`); and calls `LeaveMatch`. In a campaign match the mission counts as lost (4.F.7). The leave sends no `Speed` call (the scenario's ui log holds no `speed` record) and no `Pause` call (the ui log has no record kind for a pause, so no record shows one).
- **The lines of frame 38.** The question's 73 first lines are its redraw (68 lines) and the lines of the released `Yes` button (`BUTTONS0:12`, its underline in colour 2 and three glyphs; the redraw itself carries `Yes` pressed (`BUTTONS0:13`), and the release's lines follow it); the desktop intent's question in `ui-dialogs` frame 124 has 70 first lines (before its `clear` and cursor) because its title is 3 glyphs shorter (4.8.4).
- **The menus' state and the scope.** From the click's frame the module is in the menus' state: it draws the frontend (the main menu's opening and the screens after it) and ignores the view, `matchEvent` and the events of its frames; it draws no end screen and no battle item, and its draw of each frame is the one this section lists. The state ends at the module's own call of `StartMatch` (the player starts a match from the menus): from then on the view, `matchEvent` and events of the frames are used as in any match. A `Load` never clears the state (the load is once per session). In the recording every frame from 38 to 86 is judged in the interface scope (the recording's scopes file): each carries the view of tick 11 as the match left it (`mode` 3, held), `matchEvent` 0, `steps` 0 and no event, and the battle and frontend scopes are empty (an item's scope is the host's, by its clip rectangle, and the clip is the whole surface in every frame of the state, as at the start of any frame: 4.A.1.1). The stored ui log has no `view` record after tick 8.

**Unrecorded points of the leave** (no stored scenario reaches them; each is the module's choice unless it names the host or the core):

- The order, inside frame 38, of the call, the mission's loss, the closings, the sounds and the blank: the frame's list shows only the draws, and the sounds are counted per frame.
- The closings of more than one layer, and of layers of other kinds (a chat, a build menu, a pause title, a dialog, a unit dialog over the question, 4.8.8): one layer is recorded. The module's choice is that every layer open above the battle's own screen closes in the same frame, in an order that is also its choice, and that the in-game panel is redrawn once after the closings, as for the options menu: for a layer of another kind that redraw is Unrecorded. The recording shows the in-game panel's own layer closing after its redraw, its saved background put back (`blit screen 0 128 128 480 SAVE%20UNDER 0 128`); that another page of the panel (the main page with nothing selected, a build menu, an orders page) closes the same way, and what its redraw draws, is the module's choice, Unrecorded.
- A leave in a campaign match, and how the module knows that one is on (for the status `L`); a leave with a dialog open.
- A leave while the match is paused: the module's choice is that the leave sends no unpause, so a paused match stays paused until the next match, which starts unpaused (the leave's closing of the options menu sends no `Pause` either; the module's `StartMatch` calls `Pause(0)` before the call, at every match start: the interface spec's "Words used here"); no frame of a leave says `PRESENTATION_MATCH_ENDED`, paused or not (engine spec, 4.9).
- A frame after the click with no view: the module's choice is that it is drawn the same way (Unrecorded; which frames the core makes after the call is its own, engine spec, 4.9). No frame of a leave carries `PRESENTATION_MATCH_ENDED`: the kit says a leave is not an end by play.
- A close request (kind 11) between the click and the unload: it is delivered only while a battle is on, and whether one still is between the click and the unload is the core's choice (engine spec, 4.11), Unrecorded; what the module does with a request in the state is Unrecorded as well (the interface spec's 4.8.4 rule, that the question opens over the open layers, is the rule of a battle that is on). A second question opened over the first by a second request (4.8.4) has the desktop intent, as every question a request opens has, and the first keeps its own intent (the module's choice, Unrecorded: no stored scenario shows what the reference does).
- A `StartMatch` that the host refuses, as it does while the left match is still loaded: the module does not examine what `StartMatch` answers ("What `StartMatch` answers", 4.C.7) and goes on to the loading frames as if the match had started, so its choice is that the state ends at its call, whatever the host answers.
- The view stream after a leave: whether the module's draws of the opening (the sparks, the menu's redraws) count into it is the module's choice (the ui log writes `view` only at the end of a tick, and no tick follows tick 11).
- The removal's sounds in another match, with another game type, commander setting or number of players, and what decides their order (the tail of `ui-dialogs` is `MessageArrived`, `xplomed2`, `MessageArrived`, against the leave's `xplomed2`, `MessageArrived`, `MessageArrived`).

- **The frames after the click.** Frames 39, 40 and 41 are the main menu's opening frames 1, 2 and 3 (4.A.3.1), made in the three frames that follow the click. The draws of these frames use the colour table the battle left, not the all-zero table of a first opening, and the opening's cursor line is the pointer's position (4.A.2, 4.A.3.6), not frame 1's `cursornormal 320 240` of a session's first opening (not checkable in this kit): so frame 39 and frame 40 carry the battle's palette (their frame lines read `28d82e7e3b99a38e`, as frame 14's does), and frame 40's four underlines are colour 2 where 4.A.3.1's frame 2 has colour 0. Frame 41's frame line carries the backdrop's palette. In a campaign match the mission counts as lost from the click's frame (4.F.7), and no end screen shows a result.
- **Which run asks** (the module's choice, not the reference's behaviour; the spec's inference, from the kit's account of a once-per-run check that the match's own start and the gate's frontend scenarios leave set, is that in a player's own game that starts at the menus 3.1c asks too, at its first opening, but the module cannot tell such a game from the gate's frontend scenarios, which have the same empty map and whose recordings show no box). The module knows a run starts in a match when its first `Load` has `PresentationLoad.map` set (a session that starts in a match, as the load rules of 4.A.6 say). Such a run has made no opening of the main menu, so its first opening makes the checks; a run that starts at the main menu, and a match that the menus start, have had that opening and never ask again (the kit's "the match's own start" is the menus' `StartMatch`).
- **Where the checks sit in the opening.** At the first opening the module makes the DirectX check (`GraphicsRuntimeTooOld`; a 1 opens the box) and the game-data version check (4.A.3.1); in frame 41 the box's items come last, after the items of the opening (the sparks draw no item); the Windows CD player window and the missing sound driver have no input and draw nothing. (Unrecorded: the order of these checks among themselves, and the order of their boxes when both open: the recordings show at most the DirectX box.) Frame 41 therefore holds the opening up to the sparks (the decode, the palette, `loop BGM` asked, redraw 1, the label made active, the sparks made), then the box; it holds no redraw 2 and no step of the sparks: the frame ends with the box's own update. The label is drawn by the redraw that follows: frame 62's redraw has it, and every idle frame after.
- **The sounds, by frame** (the recording's per-frame sound counts at `reference-traces-v119`: 1 in frame 1, the music part's `music_volume 32` (`specs/presentation-music.md`, 4.7), 1 in frame 2, the `stop_all` of tick 0, then 1 in each of frames 18, 22, 26, 30 and 34, 6 in frame 38, 1 in frame 41, 1 in frame 86). In the log's order: `OPTIONS` (frame 18), `OPTIONS` (22), `EXIT` (26, the `No`), `OPTIONS` (30), `OPTIONS` (34); frame 38 holds six: `EXIT` of the `Yes`, the music part's `music_category 4` and `music_stop` (`specs/presentation-music.md`, 4.6), then `xplomed2`, `MessageArrived` and `MessageArrived`; frame 41 holds `loop BGM`, asked by the opening's decode as in 4.A.3.1 frame 3; frame 86 holds the last `EXIT`. The three sounds after `EXIT` in frame 38 are the removal's sounds: the frame holds no event, so what is judged is that the module plays `xplomed2`, `MessageArrived` and `MessageArrived` in that order after `EXIT`, in the click's frame, and plays no sound for the removal's events in the frames after it (they hold none; battle spec 4.D.1). The recording does fix their `Play` arguments: the stored sound log of frame 38 reads volume -585 and no position for `xplomed2` and both `MessageArrived`, as for every menu sound (the gates of the sound spec 4.2 apply). The module replays the three sounds `xplomed2`, `MessageArrived` and `MessageArrived` after `EXIT` in every leave: the stored sound log of frame 38 fixes this order for the recorded leave; for another match nothing recorded decides it (the tail of `ui-dialogs` differs), and replaying the same three is the module's choice, Unrecorded. (Unrecorded: which sounds a leave asks for in another match, with another game type, commander setting or number of players: the one recording is of one match.) The box plays no sound of its own.

The message box of item 5 is the machine check of 4.A.3.1 (the DirectX warning). The rule: at the first opening of the main menu in a run whose first `Load` has a map, the module calls `GraphicsRuntimeTooOld` (since interface 1.17; no argument, returns 1 when the platform's graphics runtime is too old for the game and 0 when it is not; the answer does not change during a run; what makes a live platform's graphics runtime too old is the platform's own check, Unrecorded: only the gate's host, which answers 1, is defined), and when it returns 1 the box opens, with `wrap` 200, `shown` 1 and `fit` 1; the later openings do not ask. When it returns 0 no box opens, and what frame 41 then holds is open: nothing recorded fixes it and the spec gives no rule (the gate's host answers 1, so no stored frame shows it). The gate's host returns 1 in every recording, as the platform of the reference's recordings answers (so no stored frame changes), which is why this recording shows the box; the scenario only reaches the main menu for the first time after the leave. A run that starts at the main menu (every menus session) makes no such check and no check of the other two machine dialogs (a Windows CD player window, a missing sound driver): their recordings show none of them. A match started from the menus has had the opening before it, so it never asks either. In a run that starts in a battle the other two checks have no input behind them and the module draws nothing for them. A run that starts in a battle makes the checks at its first main-menu opening, whether the match ended by a leave or by its rules. (Unrecorded: the first opening after a match that ended by its rules, where the checks sit when a run that started in a battle reaches the main menu again by the reopening of 4.A.3.6, and a leave after a match that the menus started, where the backdrop's first draw may differ from frame 41's (4.A.5.1); no stored scenario reaches either.)
The scenario's sound log, its play lines all stamped tick 11 (after the `stop_all` at 0), lists in order `OPTIONS`, `OPTIONS`, `EXIT`, `OPTIONS`, `OPTIONS`, `EXIT`, `xplomed2`, `MessageArrived` twice, `loop BGM` and a last `EXIT` (the main menu's `Exit` button); their frames are those of the rule above.

#### 4.F.2 What the end screens read, and the gaps

All of it from the ENDED frame's `PlayerView` (`kit:docs/view.md`, "Players, economy and score"; view 3.2) except what is marked. `ViewPlayer.type` is 1, 2 or 3 as the table says (the numbering is the kit's, `kit:interfaces/view.h`; 4.G, Words, uses the same
three values, and whether a player of another machine, type 3, is a human or a computer player is the view's gap, G-Gap 7); gaps 1 to 4 below are what the view lacks (the result byte, the score multipliers, the reject reason and the slot's own index field).

| Fact | Where it is | Gap |
| --- | --- | --- |
| a player's name | `playerNames[i]`, 32 bytes, zero padded; the module uses the first 30 bytes | none |
| `active`, `type` (1 a human on this machine, 2 a computer player, 3 any player of another machine, human or computer; the module tests only for 1, 2 or 3), `color`, `watching` (the lobby's watch setting of the player's setup: a match load does not read it to make a player only watch), `kills`, `losses`, `unitsCreated`, `totalMetalProduced`, `totalEnergyProduced`, `metalWasted`, `energyWasted` | `players[i]` | `kills` and `losses` are read as 16-bit **signed** numbers (the view holds them unsigned): a value above 32767 is negative (never in the stored data). Recorded at frame 305 of `frontend-endgame`: slot 0 `type` 1, `color` 0, `unitsCreated` 1, kills 0, losses 0, produced 1.0 metal and 25.0 energy, wasted 1.0 metal and 25.0 energy; slot 1 `type` 2, `color` 1, kills 0, losses 1, produced 0.7 and 17.5, wasted 0.7 and 16.5; slots 2 and 3 `active` with `type` 0 and `unitsCreated` 0 (no row); the other slots not active |
| the match's length | `tick` of the view: the number of ticks run | none |
| the local player | `controller` | none |
| `gameType` | the view's `gameType` | none |
| the result, "won" | `endFlags` mask 0x20 stands for it (`0x24` at frame 305 of `frontend-endgame`: won). The game keeps a separate result byte (1 won, 0 not), which the view does not hold (`kit:docs/view.md` maps the game's end flags only to `endFlags` masks 0x4, 0x20 and 0x40). The two differ only after a spectator chose "continue watching" (the in-game prompt clears the result byte and leaves the flag), a case that ends a match with the result 0 | **gap 1**: the result byte; mask 0x20 is used |
| the killing and time multipliers of the score | the keys `killmul` and `timemul` of section `GlobalHeader` of the mission's `.ota` file (`maps/<map>.ota`; for game type 1 the campaign's mission file, which chapter 4.B selected), read whole (chapter 4.G, Words, "Reading files"), parsed as a decimal number in double precision and then rounded to a single; absent or empty: 0.0 | **gap 2**: not in the view; read from the file |
| a player's reject reason (a networked player who was refused or lost) and the lobby fact "this match came from a network game" | not in the view | **gap 3**: the module treats every reject reason as 0 and the lobby fact as what its own match setup says (false for a match the module did not start); 4.F.8 says what is lost |
| the slot's own index field (a slot whose field is 10 is skipped) | not in the view | **gap 4**: no slot of the ten has the field 10 in any game; the module never skips |
| the mission file's `nomovie` key (`GlobalHeader`, whole number, absent: 0) and `glamour` key (a file name), `glamoursound` | the mission's `.ota` file | read from the file, as for `killmul` |
| the campaign's mission index, the campaign mission names, the difficulty, the "mission exists" test | chapter 4.B's state | the module's own state |

#### 4.F.3 The statistics

Taken once, on the ENDED frame (4.F.1). Seven columns, in this order: **kills, losses, energy produced, metal produced,
energy wasted, metal wasted, score**. The table has ten rows, one per player slot, all zero at the start of the copy
(the 30 name bytes zero too).

A slot i (0 to 9) has a row when **either**

- `active` is 1, `type` is 1, 2 or 3, and `watching` is 0 (and the slot's index field is not 10: gap 4); **or**
- `unitsCreated` is not 0 (a defeated player who became a watcher keeps his row);

and its reject reason is 0 (gap 3: always). The row then holds:

| Column | Value |
| --- | --- |
| name | the first 30 bytes of `playerNames[i]` (a name with no zero in 30 bytes is read past the row; the stored names are shorter) |
| kills, losses | `kills`, `losses`, as 32-bit whole numbers (sign-extended from 16 bits) |
| energy produced, metal produced, energy wasted, metal wasted | the four doubles, each converted to a 32-bit whole number by dropping the fraction (toward zero) |
| score | t + k, where t = the whole part of (the whole part of tick / 60, as an integer division) × `timemul` and k = the whole part of kills × `killmul`; each product is of two singles (a whole number that fits a single, and a single) and is exact before the fraction is dropped. A sum below 0 becomes 0 |

A row is **shown** when the first byte of its name is not 0: a player whose name is empty has the
numbers but no row on screen.

**The maxima**, the **bar totals**: start at kills 10, losses 10, energy produced 100, metal produced 100, energy wasted
100, metal wasted 100, score 100; each is raised to the largest value of its column over the rows made above (including
rows not shown). They are the totals the seven bars of 4.F.6 scale against.

**The result** ("won"): 1 when `endFlags` has mask 0x20 (gap 1), else 0. For game type 1 the campaign's mission
status byte of the current mission is set (4.F.7).

**Recorded** (`frontend-endgame`, frame 305's view, shown in frames 334 to 420): two rows, slot 0 named `Player` (row y 93) and slot 1 named `Core` (row y 113);
kills 0 and 0; losses 0 and 1; energy produced 25 and 17; metal produced 1 and 0; energy wasted 25 and 16; metal wasted 1 and 0 (the fractions of 17.5, 0.7 and 16.5
dropped); score 0 and 0 (tick 30 gives t = 0 and no player has a kill); every maximum at its start value (kills and losses 10, the other five 100). The result is 1.
The score's arithmetic with a non-zero t or k, and the clamp at 0, are not exercised **(Unrecorded)**.

**Recorded** (`frontend-endmission`, the view of frame 192, shown in frames 261 to 394 and read from the bars' texts: frame 318 draws every value but the score's): two rows again, slot 0 named `Player` (row y 93, colour 0) and slot 1 named `Core` (row y 113, colour 1);
kills 0 and 0; losses 0 and 19; energy produced 5 and 4; metal produced 0 and 0; energy wasted 5 and 4; metal wasted 0 and 0; score 0 and 0 (the first mission's file has `killmul` 50 and `timemul` 0, tick 30 gives t = 0, no player has a kill).
The maxima: kills 10 (its start value), losses 19 (above its start 10), the other five at their start values (100); so the losses bar of the second row is full (width 63 at its target 19) and the other bars of nonzero value are short: the first row's energy produced 5 against 100 has w = 3, the second row's 4 has w = 2 (`fill screen 262 95 266 110 213` and `fill screen 262 115 265 130 213`).
The score column is never drawn by this scenario. The result is 1, and the mission index is 0 (the first mission of the campaign, the list's row 0), whose status byte becomes `W`.

#### 4.F.4 The end-of-game state machine

The module keeps one number, the **end state**, 0 to 8, (the values are the states listed below). It runs on every frame with `view`
null after a match, from the frame after the ENDED frame. Each frame does the step of the current end state and draws
what it says; "frame" below is one `Frame` call, and the steps that end with a screen flip are one frame each
(a flip is a frame line of the list): where one step holds several flips, this chapter lists the frames it makes
and the items of each.

**The end clock.** In these steps the module reads the menu tick of 4.B.1, T(f) = floor(33 × (f − 1) × 30 / 1000) (integer arithmetic, f the frame number) in game
ticks of 1/30 s, which the recorded fades and bars follow. This is the interface spec's "frame clock" (4.5, "The frame clock") in ticks.

**How each run of a step begins.** As on every frontend frame, the top layer, when there is one, is first updated (4.3.13), and the
game's second take of a button event follows (4.A.1.2). The step of the end state comes after both; the items of that update are
the first of the frame. With no layer the update takes and draws nothing.

**The cursor line** of every frame of these screens is the interface spec's rule for a menu (4.3.13 step 6): inside the top
layer's rectangle `cursornormal`, else (and in a frame with no layer) the picture the frame before showed. The steps below say which frames show the hourglass. The mouse starts
where the match's last frame left the pointer. Recorded: `cursornormal` in every frame from 306 to 420 (at 550 445, then at 520 426 from the move of frame 419; frames 306 to 331 have no layer and show the
picture of the frame before, `cursornormal`; frames 332 to 420 have the full-screen layer under the pointer), `cursorhourglass` in frames 421 to 423 (the `Main Menu` handler's), `cursornormal` from 424 (4.A.2.1).

| End state | Entered from | The step (one frame) |
| --- | --- | --- |
| 0 | the ENDED frame | game type 3: see 4.F.8. Otherwise the saved-frame copy is none and the end state becomes 2. Items: none |
| 1 | end state 0 (game type 3 only) | 4.F.8 |
| 2 | end state 0 | the fade starts: 10 steps left, the next fade time is T + 1, not done; the cursor overlay is off (it changes no item: the cursor line is unchanged); end state 3. Items: none |
| 3 | end state 2 | the fade, 4.F.5, until done; then the screen is forced to 640 by 480 (no item at 640 by 480) and the end state becomes 4 |
| 4 | end state 3 | end state 5. Items: none |
| 5 | end state 4 | 4.F.6 (the choice between the movie, the glamour screen and the end mission screen) |
| 6 | end state 5 (the glamour screen) | 4.F.6 |
| 7 | end state 5 or 6, or the frontend (4.F.7) | the bars appear, 4.F.7 |
| 8 | end state 7 | the buttons work |

The cursor overlay is drawn by the host; its setting is not in the list.

**Recorded** (`frontend-endgame`; the first number of each line is the frame, T(f) after it): frame 306 runs end state 0 (T 301); 307 end state 2 (T 302,
the next fade time becomes 303); 308 end state 3 with no fade (T 303 is not above 303); 309 the first fade (T 304); 310 none (T 305 is not above 305); 311 the
second (T 306), and so on, one fade in every second frame to frame 327 (the tenth, T 322, the fade is done); 328 end state 3 again, which
forces 640 by 480 and sets end state 4; 329 end state 4, which sets end state 5; 330 end state 5, which runs the whole opening of 4.F.7 (the frames 330 to 333 are
the one run of the step, each ended by a flip); 334 the first run of end state 7. The ten fades are every second frame, with no longer gap (from frame 306 on the end clock repeats a value only
in frame 402). `view-victory`, `view-defeat` and `endgame-army` agree with frames 306 to 309 shifted to
frames 34 to 37 (their ENDED frame is 33): end state 0 in 34, end state 2 in 35, no fade in 36, the first fade in 37, then 39, 41 and 43.

**Recorded** (`frontend-endmission`, ENDED frame 192; T(f) as above): frame 193 runs end state 0 (T 190); 194 end state 2 (T 191, the next fade time becomes 192); 195 end state 3 with no fade (T 192 is not above 192); 196 the first fade (T 193);
then one in every second frame, except where the clock repeats a value: frames 201 and 202 both have T 198, so the fade of frame 200 (T 197, which set the next fade time to 198) is followed by two frames with no fade
and the next fade is in frame 203 (T 199). The ten fades are in frames 196, 198, 200, 203, 205, 207, 209, 211, 213 and 215 (T 211, the tenth, the fade done); frame 216 (T 212) is end state 3 again, which forces 640 by 480 and sets end state 4; frame 217
(T 213) is end state 4, which sets end state 5; frame 218 (T 214) is end state 5, branch B (4.F.6). Every frame from 193 to 217 has the cursor line `cursornormal 547 447` and the palette hash `28d82e7e3b99a38e` of the ENDED frame.

#### 4.F.5 The screen fade (end state 3)

End state 3 runs once per frame until the fade is done. The fade has 10 steps; **n** is the number of steps left (10 at the
start, then 9, ... , 1), and the next fade time is set by end state 2 to T + 1.

On a frame of end state 3 that is not done:

- when the next fade time is **below** T (strictly): the module draws `fade screen 0 0 640 480 L` with **L = n − 29** (so
  −19 at the first step, then −20, −21, ... , −28 at the tenth: the item's level, `kit:docs/display-log.md`, "Kinds":
  below 0 darker), then sets the next fade time to T + 1 and n to n − 1; when n becomes 0 the fade is done;
- otherwise the frame draws nothing.

On the frame after the one that made it done, end state 3 forces 640 by 480 (nothing) and the state becomes 4. So the fade
is ten `fade` items on ten frames, each on a frame whose T is at least 2 ticks after the T of the frame of the step before
(end state 2's frame for the first), and one more frame for the end of the fade. The end clock moves by 1 tick for almost every
frame (33 x 30 / 1000 is 0.99), so the first `fade` is on the second frame of end state 3 and the items follow every second
frame, with a longer gap whenever the clock repeats a value (about once in a hundred frames; none in the recorded fade). The `fade` is the whole screen: the area is the whole target.

**Recorded** (`frontend-endgame` frames 309, 311, ..., 327; frames 37, 39, 41 and 43 of `view-victory` and `view-defeat` are recorded by their count of one item and their digests only): `fade screen 0 0 640 480 -19`, then `-20`,
`-21`, `-22`, `-23`, `-24`, `-25`, `-26`, `-27` and `-28` in frame 327, each the only item of its frame, on the target `screen`, with the
cursor line `cursornormal` at the pointer (550 445) and the frame's palette unchanged. Frame 328 (the fade done) and 329 hold no item. The fade does not
change the palette: the `fade` item is the whole effect.
`frontend-endmission` records the same ten items (`fade screen 0 0 640 480 -19` in frame 196 to `-28` in frame 215, each alone in its frame, the cursor line `cursornormal 547 447`), with the gap of frame 202 where the clock repeats (4.F.4).

**The palette fade** (end state 6, 4.F.6) is the other fade. It changes only the frame's palette, so its observable effect is the
frame line's palette hash: see 4.F.6.

#### 4.F.6 End state 5: which screen, and the glamour screen

End state 5 takes **one** of three branches, in this order: **A** (the end of the campaign), **B** (the glamour screen) and **C** (the end mission screen). Let `won` be the result (4.F.3), `nomovie` the mission file's key (4.F.2) and `glamour` the mission file's
key `glamour`. (`next`, used from 4.F.7 on, is defined in 4.F.13.)

**The glamour picture.** When game type is 1, `won` is 1 and the mission has a glamour file name: the file is
`bitmaps/glamour/<glamour>.pcx` (the key `glamour` of the mission's `GlobalHeader`; the `.pcx` is added or replaced); when
that file is missing, `bitmaps/glamour/Arm01.pcx`. It is read whole (chapter 4.G, Words, "Reading files") as a picture with its own palette. Otherwise there is no
glamour picture. (The mission-file key may carry a language directory first: chapter 4.B's rule for mission files.)

**The pictures `Outcome1` and `Outcome0`.** End state 5 begins with this request, in every case except the glamour case (below): `bitmaps/Outcome1.pcx` for
game type 1 and `bitmaps/Outcome0.pcx` otherwise (the capitalised names), through the picture cache (4.A.5.1) with no blank, no palette and no
backdrop: the picture is only decoded and kept. The decode makes its `pixels` item, and it is the **first item of that frame**: frame 330 of `frontend-endgame` begins with
`pixels bitmaps\Outcome0.PCX 0 0 640 480 @bitmaps\Outcome0.PCX:640x480:d66d6cfba2c99de6` (recorded; the `picture` line before it gives the 640 by 480
pixels of the file). In the glamour case the module does not read them (recorded: frame 257 of `frontend-endmission`, the first frame of the opening, has no `pixels` item). The screen opened by branch C requests the lower-case names `outcome1` and `outcome0`
(4.F.7), which are other entries of the cache (the cache compares names with their case): the screen's backdrop target is named `bitmaps\outcome1.PCX` or
`bitmaps\outcome0.PCX` (F-Q6) and is decoded again, with its own `pixels` item (hash `d66d6cfba2c99de6` for both spellings of `Outcome0`: the same file). The brightness
setting of the options is held at 1.0 while any end screen shows, and the setting comes back when the screen is left (4.F.7); it changes the palette
values the module passes in `Palette` by the factor the setting gives (a palette entry is its picture's value times the setting, each
limited to 255).

Branch **A**, the end of the campaign: game type 1, `won` is 1, **no mission with index + 1 exists** (chapter 4.B's plain existence test,
which is not the `next` of 4.F.13: `next` is also true after a defeat) and `nomovie` is 0. The ending
movie is played (the Arm side's movie when the first player slot's side is 0, another movie otherwise, when it runs full screen) and returns to the main menu; with no full screen it goes to the main menu at once. The interface has no
video (`kit:docs/presentation-interface.md`, section 5): the module takes the main-menu branch (chapter 4.A)
and draws no end screen. **Gap.**

Branch **B**, the glamour screen: game type 1, `won` is 1, a glamour picture exists (and branch A did not apply). Recorded by `frontend-endmission` (frames 218 to 257). On this
frame (218, T 214) the module:

1. calls `Palette` with all 256 entries zero (the fade starts from black; the frame line's palette hash is then `8421ae126c7ced25`, the hash of 1024 zero bytes, against `28d82e7e3b99a38e` of the frames before) and stores the picture's palette as the fade's goal;
2. draws the picture onto `screen`: `pixels` for the picture's first use, then `blit screen 0 0 640 480 <the picture's
   target> 0 0` (the picture's target is named by its path as the frontend's other backgrounds are:
   `bitmaps\glamour\<glamour>.PCX`, the same rule as `bitmaps\singlebg.PCX` of frame 24 of `frontend-skirmish`);
3. sets the next fade time to T + 1; end state 6.

Recorded: the first mission of the Arm campaign has `glamour=arm01` (and no `glamoursound`, no `nomovie`), so the file is `bitmaps/glamour/arm01.pcx` and the target is named `bitmaps\glamour\arm01.PCX` (the key as the file spells it, with the extension `.PCX`).
The frame's two items, in this order, with nothing before them (the fade is over) and the cursor line `cursornormal 547 447`:
`pixels bitmaps\glamour\arm01.PCX 0 0 640 480 @bitmaps\glamour\arm01.PCX:640x480:6a13827bafd9008d`, then `blit screen 0 0 640 480 bitmaps\glamour\arm01.PCX 0 0`. The picture is not decoded again afterwards (frames 219 to 256 have no item).

The **palette fade**: the fade's goal G is the picture's palette (1024 bytes: four bytes for each of the 256 entries, red, green, blue, 0), the current palette C starts all 0, and the
**amount** by which byte k (k from 0 to 1023, all four bytes of an entry) rises at each step is the same at every step of the fade: G divided by **5** (an integer division, toward zero) and then at least 1 when G is not 0; 0 when G is 0. (The fade only rises from black.) Each step, when the next fade time is **at or below** T: every byte rises by its amount and stops at G (never
past it); the module calls `Palette` with the new C (times the brightness) and sets the next fade time
to T + 1. A frame of end state 6 whose C is not equal to G **when the frame begins** does that step and also sets the **deadline** to T + 30 (the tick rate) and clears
"the glamour sound has started"; this includes the frame whose step brings C to G. A frame whose C equals G when it begins is **done**. Items of these frames: none (the picture stays); only the palette hash moves.
The number of steps is the largest, over the bytes, of the steps a byte needs (G divided, rounding up, by its amount).
**Recorded** (`frontend-endmission`): the steps are in frames 219 (T 215) to 226 (T 222), one in each frame (the end clock moves in each of them); the frame line's palette hashes are `13833ea870339d5f`, `47074caf4d92aead`, `dbbc84abaaf5ad37`, `a8863c290509743d`,
`6200d933d9de1107`, `95bff8fffaf86e5c`, `6fcd823b86028b94` and, in frame 226, `7e811aea440cf8d0`, the hash of the picture's palette itself (G), which the frames after keep. Eight steps: the number of steps is the largest need over the bytes, and a component below 10 has the amount 1 and needs as many steps as its value, a component from 10 up needing at most seven; the smallest nonzero component of this picture's palette is 8 and none is 9, so eight steps (a component of 255 has the amount 51 and needs five). Frame 226 (T 222) sets the deadline 252.

When done (frames 227 on), each frame of end state 6 does, in order:

1. if the glamour sound has not started: it starts (a stream of the file named by the mission's `glamoursound` key in the
   `camps\briefs` directory, after the host's own short delay: since interface 1.18 the module asks for it with `StartNarration` when the key is
   not empty, the delay being the host's, `specs/presentation-music.md`, 4.10; at 1.17 the interface had no call that starts a
   stream, and the module did nothing; mark it started);
2. when the deadline is **below** T: if a key code is taken from the key queue (one per frame; no layer is open, so no update
   takes it first) **or** a mouse button is held:
   `StopStream`, then the end mission screen opens (4.F.7: the same three steps, in the order "open, enable, fill") and the end
   state becomes 7; and
3. when T is above the deadline + 150 (5 seconds): the string `Click to continue.` (translated) is drawn centred, five
   times as five `text` items on `screen`, with the display's current FNT font (the frontend's font `comix` in the
   frontend; after a match it is the font the last in-game draw set): the string's x is (640 − its width) / 2
   with the arithmetic shift, y = 480 − 20 = 460; four items with colour C[0] at (x − 1, y), (x + 1, y), (x, y − 1), (x, y + 1)
   and then one with C[15] at (x, y); each `text screen x0 y0 x1 y1 <font> <fore> <back> -1 x y Click%20to%20continue.`
   (back colour is the colour the font had; the key colour −1 is spelled as the display log spells it). The module draws it
   on every frame of end state 6 after the 5 seconds, including the frame that opens the end mission screen. (Unrecorded;
   `<back>` follows what the display holds.)

**Recorded: the key.** The scenario presses Enter (`input char 13`) in frame 197, during the screen fade, before the glamour screen exists. No frame of 193 to 256 takes it: the queue is emptied by the ENDED frame (4.F.1) and by nothing in the end states 0 to 6 before the
deadline, so the key waits in the queue. Frames 227 to 256 are done frames with the deadline 252 not below T (T 223 to 252): no item, no sound, the palette hash `7e811aea440cf8d0` and the cursor line `cursornormal 547 447`.
Frame 257 (T 253, the first with the deadline below T) takes the key: `StopStream` is asked for in that frame, and the end mission screen's opening begins in it (4.F.7, frame a). The text of step 3 is never reached (the deadline + 150 is T 402). By the rule above, a key pressed in the done frames before T 253 waits in the same way.

Branch **C**, the end mission screen: every other case (game type 2 or 3, a defeat, a victory with a next mission, a
victory of the last mission with `nomovie` 1, a victory with no glamour file). 4.F.7. **Recorded** by `frontend-endgame` (game type 2, won): frames 330 to 333, and, through the glamour screen's key, by `frontend-endmission` (game type 1, won, a next mission): frames 257 to 260;
branch A is not reached by any stored scenario **(Unrecorded)**. In the frame of the request (frame 330) the step goes on at once
with 4.F.7's opening: end state 5 does not wait for a later frame (the opening from the glamour screen begins in the frame that takes the key, frame 257).

#### 4.F.7 The end mission screen (`ENDMSN.GUI`)

**Opening** (the frames, in order; each line is one frame, a frame line and its items; "clear" is `clear screen 0 0 640 480 0`). Recorded by
`frontend-endgame`, frames 330 to 333, for the case the screen is opened by end state 5 with key commands off (a battle's state), `won` 1, game type 2:

| Frame | Items, in order |
| --- | --- |
| a (330) | `pixels bitmaps\Outcome0.PCX 0 0 640 480 @bitmaps\Outcome0.PCX:640x480:d66d6cfba2c99de6` (4.F.6), then `clear`: the screen is blanked and flipped |
| b (331) | `clear` (the screen is filled with 0 and flipped) |
| c (332) | the open of `ENDMSN.GUI` with the **no-background** mode (no dim; with a save-under; position 0, 0 as the file gives; the interface spec 4.3.3 and 4.3.5: `TargetCreate ENDMSN.GUI`, `blit ENDMSN.GUI 0 0 640 480 screen 0 0`, `TargetCreate SAVE%20UNDER`, `blit SAVE%20UNDER 0 0 640 480 ENDMSN.GUI 0 0`; every gadget of the file is inactive at the start and the background is left out by the mode, so nothing else), then `clear`. **When key commands are on** (after the frontend, not after a battle: Unrecorded) the first pass also draws 4.3.3 step 4's six items around the panel: `outline_lit ENDMSN.GUI 0 0 640 480 -1 -1 640 480 31`, then `-2 -2 641 481` row 28, `-3 -3 642 482` row 24, `-4 -4 643 483` row 19, `-5 -5 644 484` row 13, `-6 -6 645 485` row 6, each with the area `0 0 640 480`, before that `clear`. The recorded frame 332 has the three items only |
| d (333) | the background picture and the banner (below), the redraw of the layer (`blit ENDMSN.GUI 0 0 640 480 <the picture's target> 0 0`; every gadget is still inactive); then the filling and enabling (below), which draw nothing |

Frame c's last item, the `clear`, is the blank of the request for the screen's own picture: that request (`outcome1` or `outcome0`, with the blank, the layer's
backdrop and the palette) blanks and flips first, and the decode comes after. Frame d is therefore the first frame that holds the picture's `pixels`
item and the first with its palette. Frame a's `clear` and frame b's are the opening's own two blanks. (When the screen is reopened from the briefing,
below, one `clear` frame comes before frame a's.)

**Opening from the glamour screen** (recorded: `frontend-endmission`, game type 1, `won` 1, `next` true, frames 257 to 261; the cursor line of each is `cursornormal 547 447`). The screen opens in the frame that takes the glamour screen's key (4.F.6) with the
same steps, and end state 5 had asked for no `Outcome` picture, so frame a has no `pixels` item:

| Frame | Items, in order | Palette hash of the frame line |
| --- | --- | --- |
| a (257) | `clear` (and the request `StopStream`, 4.F.1) | `7e811aea440cf8d0`, the glamour picture's |
| b (258) | `clear` | the same |
| c (259) | `blit ENDMSN.GUI 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER 0 0 640 480 ENDMSN.GUI 0 0`, `clear screen 0 0 640 480 0` | the same |
| d (260) | `pixels bitmaps\outcome1.PCX 0 0 640 480 @bitmaps\outcome1.PCX:640x480:51fbd5626e5c3bd5`, `sprite bitmaps\outcome1.PCX 261 13 390 42 anims/igtitles.gaf:igvictory:0 320 28`, `blit ENDMSN.GUI 0 0 640 480 bitmaps\outcome1.PCX 0 0` | `1931539588da8b6f` |
| first run (261) | the redraw below, the copy of the layers, the request `ENDGAMESTATBAR` | `1931539588da8b6f` |

The picture is `outcome1` (`next` is true), whose palette is the same as `outcome0`'s (the hash `1931539588da8b6f` of frame 333 of `frontend-endgame`); the banner is `igvictory`, as for `outcome0`. Frame d ends with the filling and enabling below, as in the table's other recorded run.

The picture is named **`outcome1`** when `next` (4.F.6) is true and **`outcome0`** otherwise; it is read from
`bitmaps/<name>.pcx` with its palette, through the picture cache (4.A.5.1, the lower-case name being an entry of its own). In frame d's first item the picture
is decoded: `pixels bitmaps\outcome0.PCX 0 0 640 480 @bitmaps\outcome0.PCX:640x480:d66d6cfba2c99de6` (recorded, frame 333). It becomes the layer's background picture and the
module calls `Palette` with the picture's palette (times the brightness): frame d is the first with that palette hash (`1931539588da8b6f`, against the battle's `28d82e7e3b99a38e`
in the frames before).

*The banner*: frame 0 of the entry `igvictory` of `anims/igtitles.gaf` when `won` is 1 and the controller's row is not
`watching` (the copy of the ENDED frame; a controller who is not active also gets it), otherwise of `igdefeat`, is drawn with its
origin at (320, 28) **on the picture's target** (not on the layer): `sprite <target> 261 13 390 42 anims/igtitles.gaf:igvictory:0
320 28`, or `sprite <target> 272 15 373 44 anims/igtitles.gaf:igdefeat:0 320 28`. It is drawn before the redraw, so the redraw
copies it, and it stays drawn in the picture's own pixels for every later draw of the same cached picture (F-Q6). Recorded in frame 333: `sprite bitmaps\outcome0.PCX 261 13 390 42
anims/igtitles.gaf:igvictory:0 320 28`, the second item (after the `pixels` item, before the redraw's `blit`); the viewer won (`endFlags` 0x24) and the controller's row is
not `watching`.

*The layer's state after frame d* (what the later frames show):

- `next` true: the mission is selected again in chapter 4.B's data (its glamour and brief come from there); the layer's Enter
  gadget is `Start` (the file's `crdefault`); the list `Missions` is given the mission names (below) with the first shown row and
  the selected row both 0, then the knob `KNOB`'s range becomes its height − its knob size − 3 (= 76 − 10 − 3 = 63), then the
  list's selected row becomes the mission index and is scrolled into view, then the selected row becomes the mission index
  + 1 when `won` is 1 (the next mission; 0 added otherwise) and is scrolled into view; the difficulty button's stage becomes the
  difficulty (0 `Easy`, 1 `Medium`, 2 `Hard`) and the changed flag is set;
- `next` false: the gadget `MainMenu` is the current gadget;
- when the match came from a network game (gap 3), the text of `MainMenu` becomes `OK`;
- the layer's keyboard mode is on; key commands are as the screen before left them (off after a battle and on
  after the frontend; see "Key commands" below).

The module's mission list text: for each of the campaign's missions i (0 to count − 1, at most 25; chapter 4.B gives the name,
translated, of mission i), the row is: when the status byte of mission i is `L` the two bytes 255 and 32, when `W` 254 and 32, when
`U` 253 and 32 (the glyphs 255, 254 and 253 of the large font are 11 pixels wide and 14 to 15 high: a loss, a win and an unplayed
mark), then the name.

**Recorded** (`frontend-endmission`, the first mission of the Arm campaign won): the rows are `1: A Hero Returns` with the mark 254, then `2: CORE Kbot Base, Destroy It!`, `3: Spider Technology` and `4: CORE Contamination Spreads...` with the mark 253 (the game's
mission names, 4.B.4.3, which carry their number: `1: A Hero Returns`), the first four of the list's rows (the list shows 4 rows: its height 73 cut to a multiple of 15, 4.3.5); the difficulty button shows `Medium` (stage 1, the game's default) and its label `Adjust Difficulty`; the list's selected row is 1
(the mission index 0, plus 1 for the win) and the knob is at 0.

**The redraw with `next` true** (recorded in frame 261, 176 items on the target `ENDMSN.GUI`, then the copy `blit screen 0 0 640 480 ENDMSN.GUI 0 0`; the layers' general rules are the interface spec's, 4.3.5 and 4.3.7 to 4.3.9). The items are in the gadget order of the layer, with the counts of the recorded frame:

| Gadget | Items | Count |
| --- | --- | --- |
| the background | `blit ENDMSN.GUI 0 0 640 480 bitmaps\outcome1.PCX 0 0` | 1 |
| `Start`, `LoadGame`, `SaveGame`, `MainMenu` (460 by 315, 341, 368 and 395, frame `BUTTONS0:8`) | the button's `sprite`, then the large font's glyphs of its text, one `sprite` for each letter (the file's text `Load Game` has a space: no item for it), with the quick key's underline `line` (colour 2) after the key's glyph (4.3.7) | 7, 10, 10 and 10 |
| `KNOB` | the track: `SLIDERS:0` at (347, 394), `SLIDERS:1` at 410 and 426, `SLIDERS:2` at 434; the knob (size 10, at the top): `SLIDERS:3` at (350, 397), `SLIDERS:4` at 398, 401 and 403, `SLIDERS:5` at 406 (4.3.8, "A vertical bar"; the slider's top is moved down by the end button's height 10 and its height is 56) | 9 |
| `Missions` | `copy ENDMSN.GUI 16 385 331 458 bitmaps\outcome1.PCX 16 385 330 457 16 385`, the glyphs of the four rows' texts (large font, origin x 18, the rows' origin y 387, 402, 417 and 432), and, after the selected row's glyphs and before the next row's, `fade ENDMSN.GUI 18 402 332 418 30` | 92 |
| `Difficulty` | the stage button `sprite ... anims/commongui.gaf:stagebuttn3:1:0,0 460 442` and the glyphs of `Medium` (origin 463, 445) | 7 |
| `AdjustDiff` | the glyphs of `Adjust Difficulty` in the small font, one plain `sprite` each, from x 475 (the label is centred in its 120 pixels), origin y 423 | 16 |
| the knob's end buttons | `SLIDERS:6` at (347, 384) and `SLIDERS:8` at (347, 450) | 2 |
| the first row's hot spot and name | the `quad` of the colour logo (`textures/logos.gaf:32xlogos`, frame = the colour) and the six `sprite_lit` glyphs of `Player`, then (when the bars are active) the seven bars | 7 |
| the second row's hot spot and name | the `quad`, the four `sprite_lit` glyphs of `Core`, then its bars | 5 |

(1 + 37 + 9 + 92 + 7 + 16 + 2 + 7 + 5 = 176.) With `next` false the gadgets from `Start` to the end buttons are not active and draw nothing but `MainMenu` (4.F.7, "Filling and enabling"). The underlined letters are `S` of `Start`, `L` of `LoadGame`, `a` of `SaveGame` and `M` of `MainMenu`: the recorded frame's four `line` items.

**Filling and enabling** (still in frame d, after the redraw): for each slot i in ascending order whose row is shown
(4.F.3), the module adds nine gadgets (a hot spot, a name label and the seven bars) to the layer after the file's gadgets, in this order (the kit's gadget list:
at most 200 per layer, which 10 rows of 9 and the file's 11 do not reach), with `Y` the row's y (93 for the first shown row,
then 20 more for each next shown row):

| Gadget | Kind | x | y | width | height | Other |
| --- | --- | --- | --- | --- | --- | --- |
| the colour hot spot | hot spot, active, clickable, skipped by the keyboard (`attribs` 0x400) | 16 | Y | 91 | 21 | picture: entry `32xlogos` of `textures/logos.gaf`, frame = the player's `color` |
| the name | label, active, centred (`attribs` 2) | 16 | Y' | 90 | 15 | text: the row's name; light row (`colorf`) 15; `Y'` = floor((20 − H) / 2) + Y with H the small font's line height (12: height of its glyph 73 is 10, plus 2), so Y + 4. The label is drawn in the small font (4.3.9, "Label"). The label keeps its light row 15 (the file's own labels, laid out by the opening's full draw, are plain `sprite` items; interface spec 4.3.3, "Label"), so its glyphs are `sprite_lit` items with that row: `sprite_lit ENDMSN.GUI 45 98 51 108 anims/hattfont11.gaf:Haettenschweiler%20(120):80:0,-1 45 97 15` is the `P` of `Player` (recorded, frame 334; the glyph origins start at x = 16 + floor(90 / 2) − floor(W / 2) with W the name's width in the small font, here 45 for 33) |
| the seven bars, in the column order of 4.F.3 (kills, losses, energy produced, metal produced, energy wasted, metal wasted, score) | progress bar, **inactive** | 112, 186, 260, 334, 408, 482, 556 | Y | 67 | 18 | see below |

A bar gadget: `total` = the column's maximum (4.F.3); `value` 0; target = the player's column value; `text shown` 1;
step interval 1; **step** = the larger of (the target, as a single, times 0.06666667 as a single, in single precision) and
1.0; fill colour (the bar's `colorf`) C[4]; background colour (`colorb`) C[8]. The bar gadget's own width is 67 and height 18, and the gadget is not
active until its column's turn (below), so the redraw of frames 333 and 334 draws none. A bar is drawn (whenever it is active: by a redraw of the layer, and by its growth,
below) as these 12 items, in this order, with (x, y) the gadget's corner, `w` = whole(value / total × 63) (the division in double precision, F-Q7) and the
area of each item the one the item's fields give (colours C[0] = 0, C[4] = 213, C[8] = 90, C[17] = 82, C[20] = 84; recorded for every bar of frames 335 to 420, `T` the layer's target, 4.F.7 "The target of the layer"):

| # | Item |
| --- | --- |
| 1 | `fill T x y x+68 y+19 84` |
| 2 | `line T x y x+68 y+1 x y x+67 y 0` |
| 3 | `line T x y+1 x+67 y+2 x y+1 x+66 y+1 0` |
| 4 | `line T x y x+1 y+19 x y x y+18 0` |
| 5 | `line T x+1 y x+2 y+18 x+1 y x+1 y+17 0` |
| 6 | `line T x+67 y+1 x+68 y+19 x+67 y+1 x+67 y+18 82` |
| 7 | `line T x+66 y+2 x+67 y+19 x+66 y+2 x+66 y+18 82` |
| 8 | `line T x+1 y+18 x+68 y+19 x+1 y+18 x+67 y+18 82` |
| 9 | `line T x+2 y+17 x+68 y+18 x+2 y+17 x+67 y+17 82` |
| 10 | `fill T x+2 y+2 x+66 y+17 90` |
| 11 | `fill T x+2 y+2 x+3+w y+17 213` |
| 12.. | the value as decimal text in the small font (`anims/hattfont11.gaf`), one `sprite` item for each digit (4.3.2), the string's origin at (x + floor(67 / 2) − floor(W / 2), y + floor(18 / 2) − floor(H / 2)) with W the text's width in that font and H = 12 |

For the bar at (112, 93) with value 0 (the first row's kills bar, frame 335): `fill screen 112 93 180 112 84`, ..., `fill screen 114 95 178 110 90`, `fill screen 114 95 115 110 213`,
`sprite screen 142 97 148 107 anims/hattfont11.gaf:Haettenschweiler%20(120):48:0,-1 142 96`. For the second row's losses bar at value 1 against the total 10 (frame 346): w = whole(1 / 10 × 63) = 6,
item 11 is `fill screen 188 115 195 130 213` and the text `1` is at 217 (frame 346: `sprite screen 217 117 222 127 ...:49:0,-1 217 116`, at x = 186 + 33 − 2).
(The interface spec's "progress bar" rule says the same: `colorb` for the inside, `colorf` for the bar.)

Then, in the same frame d, the buttons are enabled (their `active` flag set to 1; setting a slider's activity also sets its
group's buttons): **next true**: `Start`, `LoadGame`, `SaveGame`, `KNOB` (and its two end buttons), `Missions`,
`Difficulty`, `AdjustDiff`, `MainMenu`, and `Missions` becomes the current gadget; **next false**: only `MainMenu`, which is
moved to y = 416 (it is 395 in the file) and becomes the current gadget. The layer is marked dirty and the changed flag is
set, and the end state becomes **7**. Frame d ends here.

The gadgets of the file, which the interface spec's kit draws as it states (4.3.7 to 4.3.9; positions are the layer's): `Start`
(460, 315, 120 by 20, text `Start`, centred), `LoadGame` (460, 341, `Load Game`), `SaveGame` (460, 368, `Save Game`), `MainMenu`
(460, 395, `Main Menu`), all `BUTTONS0` frame base 8 (120 by 20); `KNOB` a vertical slider at (347, 384), 16 by 76 (group 17); `Missions`
a text list at (16, 385), 315 by 73 (group 17, `attribs` 513: rows text left, a double click selects); `Difficulty` a stage
button at (460, 442), `Easy|Medium|Hard` (3 stages), text left, `stagebuttn3`; `AdjustDiff` a centred label at (460, 423),
120 by 15, `Adjust Difficulty`. The quick keys the kit's rule (4.3.11) gives: `Start` S, `LoadGame` L, `SaveGame` a, `MainMenu` M;
`Difficulty` has none (a stage button).

**End state 7**, one frame each. In order:

1. The **first update** of the frame (4.F.4) of the top layer (4.3.13): it takes at most one button event (step 2 there) and one
   key code off the queue (the layer's keyboard mode is on), and acts on the key when key commands are on (4.3.10); it redraws the
   layer when the changed flag is set (a redraw with key commands on and a current gadget sets it again); each bar that is due grows, and each active
   bar below its target is drawn (below); a selected gadget is handled (below). Then the second take of a button event (4.A.1.2).
2. When all bars are complete (every bar gadget of the top layer is active and its `value` is at or above its target; a layer
   with no bar is complete): key commands turn on, the cursor shows `cursornormal`, the cursor overlay is on, the end state becomes 8, and
   the frame ends: no second update, no copy of the layers, no further key.
3. Otherwise a **second update** of the top layer, a plain update with no second take after it, made as the first: one more button event when one waits, one more key code,
   the redraw when the changed flag is set, the bars (a bar that grew in the first update does not grow again, its next time being
   T + 1, but it is drawn again while its value is below its target), a selected gadget. Then the layers are copied to `screen`
   (`blit screen 0 0 640 480 <the layer's target> 0 0` when the layer is dirty, a redraw or a pressed or released button having made it so; interface spec 4.3.5; the
   layer's target is `ENDMSN.GUI` or `screen`, below). A bar's growth does not make the layer dirty.
4. `clicked` is true when **a further** key code is taken off the queue now: it is the third of the frame (a key press makes one
   code, 4.7 "Key codes": so one or two waiting codes go to the updates, and `clicked` needs three; a mouse button never sets it).
   The **skip** is `clicked` with a game type other than 3.
5. When the deadline is **below** T, or on a skip (the deadline is 0 at the module's start; the glamour screen leaves a value
   below T):
   - when `clicked`: every bar of every shown row is set active (the seven columns), and `Play ActivateAllStatBars`;
   - then, whatever `clicked` was, by the number s of starts made before this one (the **step** s; 0 at the start of the screen): s from 0 to 5 sets the bars
     of the columns kills, losses, energy produced, metal produced, energy wasted, metal wasted of every shown row active and plays `EndGameStatBar`;
     s = 6 sets the score bars active and plays `EndGameScore`; s above 6 does nothing;
   - game type 3: two economy packets go to the network (the host's: no module call);
   - the deadline becomes T + 10, and the next start is step s + 1.

   The bars set active here are first drawn by the next frame's first update. The frame ends.

So one column's bars start when the end clock is at least 11 ticks past the last start (the deadline is T + 10 and the step needs it **below** T), and a third waiting key code starts them all at once (and plays two
sounds in that frame: `ActivateAllStatBars`, then the current column's). The sounds are asked for with `Play` at volume −585 and no position
(the sound spec's menu rule 4.7; the log's names are the sound table's logical names).

**Recorded** (`frontend-endgame`): the first run of end state 7 is frame 334 (T 329; the deadline is below it): the kills bars of both rows become active and `ENDGAMESTATBAR` is asked
for in frame 334; then the columns follow every 11 frames (the clock moves 1 tick a frame): losses in frame 345 (T 340), energy produced in 356, metal produced in 367, energy wasted in 378, metal wasted in 389
(each `ENDGAMESTATBAR`), and score in frame 400 (T 395; `ENDGAMESCORE`). At step 7 (frame 412, T 406) the step has nothing to start and plays nothing; it still moves the deadline to T + 10. Each bar made active sets the layer's changed flag (setting a bar active sets it), so a column's start at step 0 to 6 sets it and the next frame's first update redraws the whole layer (frames 335, 346, 357, 368, 379, 390, 401 hold the redraw, with the bars active so far: 2, 4, 6, 8, 10, 12 and 14 bars, all drawn at their current value; a bar of target 0 is complete from its first draw), and the step of frame 412 (step 7), which makes no bar active, sets no flag: frame 412 and every later frame to 418 hold only the growth draws (26 items: the first row's energy wasted bar, drawn twice at 13 items, and no copy), with no redraw. A key press never
reaches the step in the stored run.

**Recorded** (`frontend-endmission`, the first visit; the deadline is below T 257 whether the opening kept the 252 that the glamour screen left or reset it to 0: the stored run does not tell which): the first run of end state 7 is frame 261 (step 0, `ENDGAMESTATBAR`); the columns start in frames 272 (T 268), 283 (T 279), 294 (T 290), 306 (T 301: frame 305 has T 300, which
is not above the deadline 300 that frame 294 left) and 317 (T 312): the kills, losses, energy produced, metal produced, energy wasted and metal wasted columns, each with `ENDGAMESTATBAR`. The score column would start in frame 328 (T 323) and does not:
the click on `Start` ends the screen in frame 324. (The deadline after a start is T + 10 by the rule above: 267, 278, 289, 300 and 311 after the starts of frames 261, 272, 283, 294 and 306, 322 after frame 317.) The redraws of the changed flag are in frames 262, 273, 284, 295, 307 and 318 (the frame after each start), with 2, 4, 6, 8, 10 and 12 bars active (frame 262: 201 items, the 177 of frame 261 and the two kills bars at value 0 with 12 items each; frame 318: 322 items).
Frames 263 to 272 hold no item: the kills bars have the target 0 and are complete from their first draw.
The growth: the second row's losses bar (target 19, the column's maximum 19; the step is 19 × 0.06666667 = 1.2666667, so 1 is added) has the value 1 in frame 273, then 2, 3, ... 15 in the frames 275, 277, ..., 301 (every second frame), 16 in frame 304 (frame 302 repeats the end clock 297 of frame 301, and frame 303's 298 is not above the bar's next time 298), 17 in 306, 18 in 308 and 19 in 310 (drawn once: the first update brings it to its target). The energy produced bars (targets 5 and 4, step 1.0) take the values 1 to 5 of the first row in frames 284, 286, 288, 290 and 292 and 1 to 4 of the second row in 284, 286, 288 and 290;
the energy wasted bars (targets 5 and 4) the same way in frames 307 to 315 and 307 to 313. The metal columns have the target 0 in both rows: no growth.
*The key of frame 292* (`input 30.100`, `char 13`): one key code, so no skip. An update of frame 292 takes it and, key commands being off, it does nothing: frames 291 to 293 hold only the growth draws their bars give (50, 38 and 26 items) and no sound.
*The reopened screen* (frames 349 to 394, "Coming back to the screen" below): its columns start in frames 349, 360, 371, 382 and 393 (T 344, 355, 366, 377, 388): the first start is at once, the deadline (322 if the reopening keeps what the first visit left) being below T 344, and the step number is 0 again (the first sound of the reopened screen is `ENDGAMESTATBAR`, not `ENDGAMESCORE`).
Whether the deadline is reset at the reopening is not shown (322 and 0 both start in frame 349), but the step number is. Its redraws are in frames 350, 361, 372, 383 and 394, and its bars begin again at value 0 and grow as above from their column's start.

*A bar's growth* (during each update, for each active bar whose `value` is below its target and whose gadget is active, in the order of the layer's gadgets: the first row's seven bars, then the second row's):
when T is **above** the bar's next time (0 when the bar is added; a forced full draw of the layer sets the next time of each active bar to the clock plus the bar's interval, 1; a plain redraw and setting a bar active leave it; so the first update after a bar is set active steps at once, T being above 0): `value` grows by the whole part of the step
(toward zero), a value above the target becomes the target and the bar stops, the next time becomes T + 1; and in any case the bar is drawn as above
on the layer's target (so a bar that is active and short of its target draws at each update, besides what a redraw of the layer
draws). A bar whose target is 0 is already complete, so it is never drawn by this path (F-Q7). The bars come after the file's gadgets in the layer's order, and an update's pass ends at the first selected gadget (the interface spec 4.3.13, step 7), so an update that selects a button (`Difficulty`, `Start`, `MainMenu`) neither grows nor draws any bar: recorded in frame 379 (one draw each for the bars of the second update only) and, with the layer closed, in frames 394 and 421 (the redraw of a set changed flag, in 394, comes before the gadgets: 4.3.13, step 5).
**Recorded**: a growing bar is drawn once in each of the frame's two updates, so twice in a frame (frames 346 to 420), but once in the frame whose first update brings the value to the target. The targets of the growing bars are 1 (the losses of the second row, and the metal produced and the metal wasted of the first row: one growth draw each, in frames 346, 368 and 390, after the redraw), 25 and 17 (energy produced),
25 and 16 (energy wasted); their steps (1.0 for the targets of 1, then 1.6666667, 1.1333334, 1.0666667) all add 1 to the value (the whole part), and a bar grows in every second frame (the second frame's T is not above the next time T + 1):
the energy produced of the first row has value 1 in frame 357 and 25 in frame 406. The first update of a frame draws a growing bar after the
redraw of that update, when there is one, in the gadget order; a frame that has no redraw holds only the growth draws (frames 358 to 367 and 369 to 374: 48 items for two bars, 4 draws of 12 items while the values have one digit; frames 375 to
378: 52 items, once a value has two). Growth steps larger than 1 are **(Unrecorded)**.

**The target of the layer** (recorded, F-Q11). The draws of the layer name the layer's own target, `ENDMSN.GUI`, from its open until the first progress bar is
drawn. That first draw is inside the redraw of frame 335 (after the first row's name label): its 12 items are on `screen`, and so is everything after it: the second row's hot spot and label of
that redraw, the redraw's last item (`blit screen 0 0 640 480 screen 0 0`, the copy of the layers) and every draw of the layer in frames 336 to 421, including the background `blit` that starts a redraw
(`blit screen 0 0 640 480 bitmaps\outcome0.PCX 0 0`, frame 346), the button's redraws when the pointer presses and releases it (frames 420, 421) and the bars' growth. So, from frame 335 on, the layer's
target is `screen`: frames 334 and before name `ENDMSN.GUI`, frames 335 to 421 `screen`. The redraw of frame 346 is therefore all of one target; its 84 items are the background `blit`, `Main Menu` (10 items),
the first row's hot spot and name (7 items), its two active bars (24 items), the second row's hot spot and name (5 items), its two bars (24 items), the one growth draw of the losses bar of the second row (12
items, `1`) and the copy `blit screen 0 0 640 480 screen 0 0`. (Frame 346's 84 = 1 + 10 + 1 + 6 + 24 + 1 + 4 + 24 + 12 + 1.)
`frontend-endmission` agrees on both visits: the first visit names `ENDMSN.GUI` in frames 259 to 261 (frame 261's redraw and its copy included) and `screen` from the first bar's draw inside frame 262 to frame 323, including the pressed button of frame 323; the reopened screen starts on
`ENDMSN.GUI` again: every item of frame 349 but the banner sprite, which draws on the picture `bitmaps\outcome1.PCX`, targets `ENDMSN.GUI` (the redraw of its first update included) or is one of the two copies `blit screen 0 0 640 480 ENDMSN.GUI 0 0` (the frontend's and the one that ends the frame), whose target is `screen`, and frame 350 is as frame 262 (the background `blit` and the first items on `ENDMSN.GUI`, the first bar's items and all after them on `screen`).

**End state 8**: each run of its step makes two frames.

- Frame 1: the first update of the top layer and the second take of a button event (4.F.4), then a **second update**, each
  taking its own button event and key code and each handling a selected gadget (the second is a plain update: the second take of 4.A.1.2 follows the first update only). An update redraws the layer whole only when the
  changed flag is set; a redraw with key commands on and a current gadget sets it again (4.3.10), so from the first such redraw
  on, every update redraws (every active gadget as 4.3.5 says, then the selection box). Turning key commands on in end state 7
  sets no flag: after a battle those redraws begin when something first sets it. **No** copy of the layers; the frame ends.
- Frame 2: the layers are copied to `screen` (`blit screen 0 0 640 480 <the layer's target> 0 0` when dirty); the frame ends. No update
  and no input is in it.

The step makes no sound of its own. The screen stays so until a gadget is selected. **(Unrecorded)**: the stored run's click on `Main Menu` is made at
frame 420, while the last bar (the energy wasted of the first row, 21 of 25) is growing; with no click the bars would be complete about eight frames later and end state 8 would follow.

**A selection in end states 7 and 8.** Each state works on whatever layer is on top (a load or save screen opened over the end
screen holds no bar, so end state 7 counts it complete). A selection **leaves the end screens** when it is `Start` or a double click on a row of `Missions` whose mission loads
(the `Start` row of "What the gadgets do" succeeds), or `MainMenu`: the layer closes inside the update that took the selection, and the close's blank (`clear`) ends a frame ("The close" below).
Which update took the selection decides what of the end state's step still runs; a selection that does not leave (`LoadGame`, `SaveGame`, `Difficulty`, a failed `Start`) leaves the step whole.

| Part of the end state's step | The **first** update selects | The **second** update selects (end state 7 or 8) |
| --- | --- | --- |
| the frontend's step | runs at once, in place of the end state's step: its first items open the frame after the close's blank | its first items open the frame after those of the last row |
| end state 7, step 2 (the completeness test, the move to end state 8) | not made; the end state is left as it was (7 or 8) and nothing reads it again before the briefing's PREVIOUS sets it to 7 (4.F.7, "Coming back to the screen") | made before the second update (and found not complete): not made again; the end state stays 7 |
| end state 7, step 3 (the second update) and end state 8, frame 1 (the second update) | none | this is the update that took the selection |
| the copy of the layers (end state 7 step 3; end state 8 frame 2) | none | made on what is on top: with no layer it draws nothing (no `blit`, no item) |
| end state 7, step 4 (the key code taken for `clicked`) | not taken; the frontend's return to the main menu empties the key queue (`MainMenu`; for `Start` the key code is the briefing's: Unrecorded) | taken, as step 4 says (the skip rule included) |
| end state 7, step 5 (the deadline test, `ActivateAllStatBars`, the column's `EndGameStatBar` or `EndGameScore`, the two economy packets of game type 3) | none: no sound, no packet | the whole of it under its own conditions (the deadline below T, or a skip): the sounds are asked for and the packets sent in that step; the bars it sets active are those of the layer on top, so none with no layer |
| the counters and the deadline (the number of starts made, the deadline) | unchanged | changed as step 5 says (the deadline T + 10 and one more start) when its condition held, else unchanged |
| the changed flag | the step sets none | set only by a bar made active on a layer on top, so not set when no layer is on top |
| the frames the end state's step makes | none: the frames are the frontend's (frames 421 and 422 of `frontend-endgame`, for `MainMenu`) | end state 7: one frame after the close's blank, holding the close's `blit screen 0 0 640 480 SAVE%20UNDER 0 0` (the save-under put back, "The close"), the sounds of step 5 and no other item; end state 8: the same frame, ending at the step's first flip, then one more frame with no item (the copy of no layer) |

(Recorded for the first update's column: `MainMenu` (frame 421 of `frontend-endgame` holds the button's draws and the close's `clear`, no growth draw, and no frame of the end state's step follows it; frame 422 holds the save-under's `blit` and the frontend's `clear`; frame 394 of `frontend-endmission` is the same after the redraw its set changed flag asks for first) and `Start` (frame 324 ends with the close's `clear`; frame 325 begins with the save-under's `blit` and goes on with the briefing's opening); and, for a selection that does not leave the screen, `Difficulty` (frame 379: the first update's pass ends at the selected gadget, so its bars do not grow or draw; the second update runs whole and the layers are copied). The second update's column is Unrecorded.)

**Key commands.** The module enters the end screens with key commands as the match left them: **off** (the battle's state, the interface spec 4.3; recorded: no
selection box in frames 332 to 421, and none of the six `outline_lit` items in frame 332; the same in frames 259 to 394 of `frontend-endmission`, whose layer has `Missions` as its current gadget with `next` true: no selection box). End state 7 step 2 turns them on (Unrecorded). The frontend's return to the
main menu turns them on (recorded: frame 423 has the six `outline_lit` items of the main menu's opening, 4.A.3.6). While they are off
the layer is redrawn only when something sets the changed flag (a column's start does, 4.F.7 above; a bar's growth does not), and a bar's growth shows on the screen
because it is drawn on `screen` itself (F-Q7, F-Q11): the frames 358 to 367 hold growth draws only, with no copy.

**What the gadgets do** (the owning handler of 4.3.13 step 9: a selected gadget closes the layer unless it clears itself, below):

| Gadget (selected) | Plays | Effect |
| --- | --- | --- |
| `LoadGame` | `BigButton` | opens the load screen of chapter 4.G; the selection is cleared (the layer stays) |
| `SaveGame` | `BigButton` | opens the save screen; the selection is cleared |
| `Start`, or a double click on a row of `Missions` | `BigButton` | the frontend's next step is the one that follows a mission choice; the cursor overlay turns on and the cursor shows the hourglass. Then the list's selected row is taken as a mission index: when chapter 4.B's selection of that mission succeeds (the loaded mission becomes it): the frontend goes to the main menu as a base (the background picture cleared), the network-game flags get bit 0 off, bit 2 off and bit 3 on, the **end values** (section 3 F) become game type 1 (campaign), result 0 and "match over" flag clear, and the frontend enters the briefing screen (chapter 4.B: the mission's briefing) with the screen mode 2; the layer closes. The statistics copy is not written (its result, mission index and rows stay as the ENDED frame made them: "What is written where", below). The game type is already 1 when `Start` can be selected (`next`, 4.F.13), so only the result and the flag can change. When the selection fails: the selection is cleared (the layer stays, so its update finds the pointer inside it and the frame's cursor line is `cursornormal`, 4.A.2.1 clause 2; Unrecorded). Recorded when it succeeds (`frontend-endmission`, a click on `Start` with the row of mission 2 selected): the cursor line is `cursorhourglass` from the frame of the release (324), and the briefing of the row's mission opens in the next frame (4.F.7, "The click on `Start`" below) |
| `MainMenu` | `BigButton` | the frontend goes to the main menu (chapter 4.A) with screen mode 1; cursor overlay on; the cursor shows the hourglass; the layer closes; the end values become game type 0, result 0 and flag clear when the frontend's step runs (clicked in `frontend-endgame` and `frontend-endmission`; the values are unobservable, no later frame reads them) |
| `Difficulty` | `SKirmish` | the difficulty becomes (difficulty + 1) mod 3 (0 `Easy`, 1 `Medium`, 2 `Hard`) in the module's state and in the saved options; the selection is cleared. Recorded (frames 378 and 379 of `frontend-endmission`, below): `Medium` becomes `Hard`, and the button is drawn again with its new stage in the frame of the release |
| any other (a bar, the hot spots) | none | the selection is cleared |

**Recorded: the click on `Main Menu`** (`frontend-endgame`, input 30.114 to 30.116 at (520, 426), frames 419 to 421; `MainMenu` is at 460 416, 120 by 20):

| Frame | Input | Items, in order | Cursor line |
| --- | --- | --- | --- |
| 419 | mouse move to (520, 426) | the growth draws of the bars (4.F.7), nothing for the pointer on the button | `cursornormal 520 426` |
| 420 | left down | the button pressed: `sprite screen 460 416 580 436 anims/commongui.gaf:BUTTONS0:9:0,0 460 416` and its text one pixel right and down (origin 486 419, the underline in colour 0 after the first glyph: `line screen 486 432 497 433 486 432 496 432 0`), then the growth draws of the first update, those of the second update, and the copy `blit screen 0 0 640 480 screen 0 0` | `cursornormal 520 426` |
| 421 | left up | the button released (`BUTTONS0:8`, text at 485 418 with the underline `line screen 485 431 496 432 485 431 495 431 2`), then `clear`: the selection ends the update, so no growth draw follows; `BIGBUTTON` is asked for | `cursorhourglass 520 426` |
| 422 | none | `blit screen 0 0 640 480 SAVE%20UNDER 0 0` (the layer's save-under is put back), then `clear` | `cursorhourglass 520 426` |
| 423 | none | the main menu opens: its full draw and `clear` (4.A.3.6, frame 2's items with the six `outline_lit` items of the selection box, 38 items with the layer's two targets) | `cursorhourglass 520 426` |
| 424 | none | the main menu's frame 3 (4.A.3.1: `pixels bitmaps\FrontendX.PCX`, the two redraws and the copy, the sparks; 78 items) and the request `Loop BGM` | `cursornormal 520 426` |

Frames 425 to 431 are the main menu's idle frames of 41 items. The end screen asks for no `Play` at its close.

**Recorded: the click on `Start`** (`frontend-endmission`, input 30.130 to 30.132 at (520, 325), frames 322 to 325; `Start` is at 460 315, 120 by 20; the mission list's selected row is 1; every bar of the six columns started is complete):

| Frame | Input | Items, in order | Cursor line |
| --- | --- | --- | --- |
| 322 | mouse move to (520, 325) | none (every bar is complete: no growth draw) | `cursornormal 520 325` |
| 323 | left down | the button pressed: `sprite screen 460 315 580 335 anims/commongui.gaf:BUTTONS0:9:0,0 460 315`, its glyphs one pixel right and down (the first glyph's area starts at 503 319; the underline in colour 0: `line screen 503 331 511 332 503 331 510 331 0`), and the copy `blit screen 0 0 640 480 screen 0 0` | `cursornormal 520 325` |
| 324 | left up | the button released (`BUTTONS0:8`, the first glyph's area at 502 318, `line screen 502 330 510 331 502 330 509 330 2`), then `clear` (the close's blank): `BIGBUTTON` is asked for | `cursorhourglass 520 325` |
| 325 | none | `blit screen 0 0 640 480 SAVE%20UNDER 0 0` (the end screen's save-under put back), then, in the same frame, the opening of the briefing of mission 2 (chapter 4.B.6.2: `blit MSNBRIEF.GUI 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER#2 0 0 640 480 MSNBRIEF.GUI 0 0`, the layer's gadgets, ..., and `clear` last): 35 items | `cursorhourglass 520 325` |

Frame 326 is the briefing's second frame (chapter 4.B.6, its first with the picture) with the cursor line `cursornormal 520 325`. The briefing's frames 325 to 344, opened with key commands off, are described in 4.B.6.3 ("A briefing opened with key commands off"). The click's frames differ from the `Main Menu` click's in the frame after the release: the frontend's next step is the briefing's opening, made in the frame that puts the save-under back (the main menu's opening
follows one frame later, after a `clear` that ends frame 422 of `frontend-endgame`). The end screen plays nothing but `BIGBUTTON` for it, and frames 325 and 326 ask for no sound, `StopStream` included.

**Recorded: the click on `Difficulty`** (input 30.185 to 30.187 at (520, 452), frames 377 to 379; the second visit; `Difficulty` is at 460 442, 120 by 20, shows `Medium`):

| Frame | Input | Items, in order | Cursor line |
| --- | --- | --- | --- |
| 377 | mouse move to (520, 452) | the growth draws of the frame's two updates (three bars below their targets, each drawn in each update; no draw for the pointer on the button) | `cursornormal 520 452` |
| 378 | left down | the button pressed: `sprite screen 460 442 580 462 anims/commongui.gaf:stagebuttn3:4:0,0 460 442` (the stage's frame 1 plus 3) and the glyphs of `Medium` one pixel right and down (the first glyph's area at 464 446), then the growth draws of the first update (the bars after the button in the layer's order), those of the second update, and the copy `blit screen 0 0 640 480 screen 0 0` | `cursornormal 520 452` |
| 379 | left up | the button drawn again at its new stage (`stagebuttn3:2:0,0`, the glyphs of `Hard`, the first glyph's area at 463 445), then the growth draws of the **second** update only (one draw for each bar that is below its target, not two) and the copy; `SKIRMISH` is asked for | `cursornormal 520 452` |

The first update's pass ended at the selected gadget: the bars come after `Difficulty` in the layer's order, so they were not reached in that update (4.3.13, step 7; in frame 378, with only a press, the pass went on to them). The layer stays and is not redrawn: the changed flag is not set (no whole redraw in frame 380, which holds growth draws only).
Every later redraw shows `Hard` (frame 383: `stagebuttn3:2`), and the closing `Main Menu` click's redraw (frame 394) too.

**Recorded: the second click on `Main Menu`** (input 30.200 to 30.202 at (520, 405), frames 392 to 394): as the first, with one difference: a column starts in the frame of the press (frame 393, the energy wasted column, `ENDGAMESTATBAR`), which sets the changed flag, so frame 394's first update redraws the whole layer **before** it
takes the release: 295 items (the layer as in 4.F.7 with the ten bars active at their values, the `Main Menu` button still in its pressed look, `BUTTONS0:9` at 460 395), then the button released (`sprite screen 460 395 580 415 anims/commongui.gaf:BUTTONS0:8:0,0 460 395`, its glyphs, the underline `line screen 485 410 496 411 485 410 495 410 2`; 10 items) and `clear`:
306 items; no copy of the layers, and no growth draw. Frame 393 holds the press (the pressed button, then the first and second updates' growth draws of the second row's losses bar, then the copy: 37 items), and the frames 395 to 397 are as 422 to 424 of `frontend-endgame`
(395: the save-under put back and `clear`; 396 the main menu's opening, 38 items; 397 its frame 3, 78 items, with `Loop BGM`; the cursor lines `cursorhourglass 520 405` in 394 to 396 and `cursornormal 520 405` from 397; the frame line's palette is the outcome picture's until frame 396 and the main menu's `dfd25ad73b99a38e` from 397).

**The close** (handler called with no gadget, by the kit's close, 4.3.4): one frame `clear` (the screen is blanked and flipped: frame 421's last item);
the music category becomes 4 (since interface 1.18 a change of the music part's category, which asks nothing because the category is already 4 after a match, `specs/presentation-music.md`, 4.6; at 1.17 the interface had no call for it); a network session is left (the host's: no
module call); `StopStream` is not called; the brightness setting comes back. Then the kit's close restores the save-under
(`blit screen 0 0 640 480 SAVE%20UNDER 0 0`, the first item of the next frame, 422) and frees the layer's targets. The frame that follows begins the frontend's return to the
main menu (4.A.3.6), whose first `clear` ends frame 422.

**Coming back to the screen from the frontend.** The briefing (chapter 4.B) of the mission chosen with `Start` has a back
button that returns the frontend to the end mission screen: the module opens this same screen again with the *last copy of the
statistics* (rows, maxima, the result, the mission index, the controller's `watching`: the copy as the ENDED frame made it, see below): `clear`, the open as above, the filling, the
enabling, the end state 7, and **no** fade, glamour or new copy. The reopened screen takes its game type from the end values and its result and mission index from the statistics copy (section 3 F: the `next` test of 4.F.13, the banner, the list's selected rows). The frames: one more `clear` frame first (the screen is
blanked once before the open's own blanking), then the open's frames a to d. On this path frame d does not end after the
enabling: it goes on with the frontend's copy of the layers (`blit screen 0 0 640 480 ENDMSN.GUI 0 0`) and then the first
run of end state 7, its first update included, and ends where that run's frame ends. The module keeps the copy until the next match ends.

**Recorded** (`frontend-endmission`, input 30.150 to 30.152 at (535, 404), frames 342 to 349; the briefing's `Previous` is at 475 394, 120 by 20; the briefing's own items are chapter 4.B.6's):

| Frame | Input | What it holds | Cursor line |
| --- | --- | --- | --- |
| 342 | mouse move to (535, 404) | the briefing's steady frame | `cursornormal 535 404` |
| 343 | left down | the briefing with `Previous` pressed (`BUTTONS0:9`) | `cursornormal 535 404` |
| 344 | left up | the briefing with `Previous` released, then `clear` (the briefing's close); `StopStream`, then `PREVIOUS` are asked for | `cursornormal 535 404` |
| 345 | none | `blit screen 0 0 640 480 SAVE%20UNDER#2 0 0` (the briefing's save-under put back), then `clear`: the one more `clear` frame | `cursorhourglass 535 404` |
| 346 | none | `clear` (frame a: no `pixels`, the `outcome1` picture is cached) | `cursorhourglass 535 404` |
| 347 | none | `clear` (frame b) | `cursorhourglass 535 404` |
| 348 | none | the open (frame c): `blit ENDMSN.GUI 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER 0 0 640 480 ENDMSN.GUI 0 0`, `clear` | `cursorhourglass 535 404` |
| 349 | none | frame d and the first run (180 items): the banner again on the cached picture (`sprite bitmaps\outcome1.PCX 261 13 390 42 anims/igtitles.gaf:igvictory:0 320 28`), `blit ENDMSN.GUI 0 0 640 480 bitmaps\outcome1.PCX 0 0`, the frontend's copy `blit screen 0 0 640 480 ENDMSN.GUI 0 0`, the first update's redraw of the 176 items of "The redraw with `next` true" (no bar is active), the copy of the layers `blit screen 0 0 640 480 ENDMSN.GUI 0 0`; `ENDGAMESTATBAR` (the column step 0) | `cursornormal 535 404` |
| 350 | none | as frame 262: the redraw with the two kills bars (201 items) | `cursornormal 535 404` |

The frame line's palette hash is the outcome picture's, `1931539588da8b6f`, throughout 345 to 350 (the briefing sets none of its own). The mission list's selected row of the reopened screen is 1 again (the mission index 0 of the copy, plus 1 for the win), the difficulty `Medium`, the knob 0, and the bars begin at 0: the screen is exactly the one of frame 261, as the statistics copy
makes it. The briefing of mission 2 was for the row that was selected (4.B); the end screen does not read it back.

**What is written where** (section 3 F; the two items are different, and only the end values are written by `Start`):

| Item | After the ENDED frame | After `Start` whose mission loads | After the briefing's PREVIOUS and the reopening |
| --- | --- | --- | --- |
| the statistics copy: the result | the view's, as 4.F.3 | unchanged | unchanged |
| the statistics copy: the mission index | the loaded mission's index (game type 1 only) | unchanged | unchanged |
| the statistics copy: rows, maxima, `watching`, tick | as 4.F.3 | unchanged | unchanged |
| the end values: the game type | the view's | 1 | 1 |
| the end values: the result byte | the result as 4.F.3 | 0 | 0 |
| the end values: the "match over" flag | set | clear | clear |
| the campaign mission status | the current mission's byte set to `W` or `L` (4.F.13) | unchanged | unchanged |
| the loaded mission (4.B.4) | the match's | the mission of the list's selected row | the mission of the copy's mission index (the reopening selects it again, before the list is made, "next true" above) |

The briefing's PREVIOUS itself writes none of them. Because `Start` is live only when the game type is 1, the game type reads the same from either item at the reopening; the result differs (the copy keeps 1 after a win where the end values hold 0), and the end screen shows the copy's.

#### 4.F.8 Game type 3 (multiplayer): the end state 0 and end state 1 differences

**(Unrecorded; all of it is network, which no stored scenario has.)**

- End state 0 with game type 3: the module makes a surface "copy of the last game frame" (a 640 by 480 target named
  `Copy of last game frame`, no item), reports the end of the game to the network (host: no call), sets the end state to 1, and
  when the controller's reject reason is not 0 and not 2 (gap 3: never, the module has no reject reason) it opens the message box
  of 4.F.9 with the reason's text, wrap width 320, `OK` shown, width fitted to the text; the changed flag and the layer's dirty
  mark are set. The texts by reason: 4 `You did not have the correct password`; 3 `The game is closed`; 5 `The game is full`;
  6 `You have lost connection with the game`; 7 `You need a unit you don't have for this game`; 8 `You need a newer version of the game to enter`;
  9 `No watching is allowed for this game`; 10 `The creator has left the game`; any other `You were rejected from the game`.
  The reject reason becomes 0.
- End state 1: while the top layer is named `MSGBOX.GUI` after the frame's first update (4.F.4), each run of the step makes two
  frames. Frame 1: the first update's items, then the copy of the last frame drawn onto `screen` at (640, 480), which is outside
  the screen (**no item**, F-Q2; the copy itself is empty), the message log (the interface spec, 4.7, "The messages": the same
  draw, with the ring as the match left it), a second update of the box (a plain update: one more button event and key code, and no second take), the copy of the
  layers; the frame ends. Frame 2 holds no item. When the top layer is not `MSGBOX.GUI` the end state becomes 2.
- States 7 and 8 in game type 3: a third key code does not bring end state 7's step forward (when the step is due anyway, it
  still starts every bar), and each column step sends two economy packets (host).
- On leaving: the network session is left (host).

#### 4.F.9 The message box (`MSGBOX.GUI`)

A message box is opened by many screens (the table below). It is a layer made as follows, all in the frame of the call, in this
order. **Inputs**: `text` (translated again when drawn: stored runs are English, so the text is as given), `wrap` (a width in
pixels), `shown` (1 or 0: whether `OK` is shown) and `fit` (1 or 0: whether the width is fitted to the text).

1. The layer `MSGBOX.GUI` opens with the **dim** mode only (4.3.3): so the layer below (or the whole `screen` when no layer
   exists) gets `fade <its target> 0 0 w h -24` (`fade screen 0 0 640 480 -24` with no layer), the layer is created from the file
   (panel 372 by 272 at (116, 82), the gadget `OK` at (264, 208), 80 by 42, text `OK`) with a **full draw** at that size: the targets
   `MSGBOX.GUI` and `SAVE%20UNDER`, the first blit and the nine-part tiling of `BackTile` (4.3.6; the file's `panel` is empty),
   and the `OK` button (`BUTTONS0`, base frame 20, 80 by 20: the frame nearest to 80 by 42; so the button is 80 by 20) with its
   text.
2. The first draw is **closed** again (4.3.4: `blit screen 116 82 488 354 SAVE%20UNDER 116 82` and the frees: `TargetFree` of the
   two targets). (Here and below, when another layer's save-under is live, the box's save-under takes the log spelling 4.A.1.1 gives.)
3. The text is **wrapped** to `wrap` (4.F.10) and cut at each line feed into lines; **empty pieces are dropped**: two line feeds in a row
   make no blank line (F-Q3). The cut is made on the first 254 bytes of the wrapped text. Let n be the number of lines (0 when
   the text is empty).
4. For each line, in order, a label is added: name `TEXT`, x 0, y = 20 for the first line and 14 + 5 = 19 more than the line before
   (the step is the height of the display's current FNT font plus 5: **19** with the font `comix` of the frontend; 16 with `console`),
   width = the panel's width (set in step 5), height 15, light row 15, `attribs` 2 (centred; the kit adds 0x10 at the next layout, so 0x12), text
   the line (at most 127 bytes; a line ends with the carriage return that the wrap inserted and that the label does not draw: a byte
   below 32 is skipped by the kit's string draw, 4.3.2).
5. The panel's **width** W = `wrap` when `fit` is 0; when `fit` is 1, W = 20 + the greatest width of a line in the **large GAF font**
   (the sum of its glyphs' widths, 4.3.2; 0 when there is no line). The panel's **height** = 25 × n + the `OK` button's height (20) + 40. The
   panel's x = (640 − W) / 2 and y = (480 − height) / 2 (integer division toward zero, stored as 16-bit). Every label's width is W.
6. `shown` = 1: the `OK` button moves to x = W − 80 − 15, y = height − 20 − 15, and the layer's Enter gadget and Escape gadget are both
   `OK`. `shown` = 0: `OK` is made inactive (no button; the box is closed by the code that opened it).
7. The layer's keyboard mode turns on; the layer is **fully drawn** again at the new size and position (4.3.5: new targets, with
   the screen's pixels under the panel as the first contents, tiling, `OK`, the labels as the kit draws them: small font, centred, with their
   glyphs as plain `sprite` items, never `sprite_lit`: this full draw lays the labels out, which makes a label's flash level 0 whatever light row it was added with (15) (interface spec 4.3.3, "Label",
   and 4.3.9, "Label"; the end mission screen's labels, which no full draw follows, keep row 15 and draw `sprite_lit`, 4.F.7); a panel wider than 640 or higher than 480 is not drawn, 4.3.3); the layer's handler is set; the changed flag is set; **one whole update** of
   the kit is made, input included (a plain update: no second take of a button event follows it, 4.A.1.2; 4.3.13: it takes a waiting button event and key code, makes the redraw the changed flag asks for,
   with the selection box when key commands are on, and sets the cursor and hover; a selection it makes, as by Enter on `OK`, is handled
   in the opener's frame; what the update takes from the key queue is Unrecorded). Its items are in the opener's frame.

**Its controls.** `OK` (selected by a click, its quick key O, Enter and Escape while key commands are on, or Space on it): the layer
closes by the kit's close (4.3.4: with the dim mode, the layer below is redrawn with its background, which removes the fade),
and nothing else: the handler does nothing. A box with `shown` 0 has no control: only the code that opened it closes it (the
`Connecting` boxes of the lobby, table below). The `OK` button's sound is the kit's (none: the stored kit plays none; `ui-watch-notice`, the click of frames 345 and 346, plays nothing).

**The frame's input while a message box is open.** The kit updates only the top layer (4.3.13): the gadgets of the layers below
get no mouse and no key, the keys are taken from the queue by the box (its keyboard mode is on), and quick keys of the layer
below are off. A button press **outside** the box's rectangle is not taken by the box, and no layer sees it: the second take of
the same frame removes it (4.A.1.2). **Quirk F-Q5.** A frame with a view: the box is a layer
like the interface spec's dialogs (4.3.5: a layer over the battle view is blitted every frame).

**Where it is opened** (the opener decides the condition; this table gives the box's inputs). `wrap`, `shown`,
`fit` are the numbers above; the text is English as stored.

| Opener (chapter) | Text | wrap | shown | fit |
| --- | --- | --- | --- | --- |
| skirmish setup, no maps (A) | `There are no skirmish maps to choose from` | 320 | 1 | 1 |
| skirmish start, the map has no terrain (A) | `The terrain for the selected map does not exist.` | 480 | 1 | 1 |
| skirmish start, too many players (A) | `There are too many players enabled for this map` | 480 | 1 | 1 |
| skirmish start, one ally group (A) | `All players may not be in the same allied group.` | 480 | 1 | 1 |
| skirmish start, no opponent (A) | `There must be at least one player and one computer opponent` | 480 | 1 | 1 |
| saved games (chapter 4.G) | `Invalid savegame file` (twice); `There are no saved games to choose from`; `There are no saved lists to choose from` | 320 | 1 | 1 |
| main menu: the CD is missing | `Please insert the Multiplayer CD (Disc 1) and try again` | 200 | 1 | 1 |
| main menu: a movie while not full screen | `Debug:  You must be in full-screen mode to play a movie.` (two spaces after the colon) | 200 | 1 | 1 |
| main menu: the graphics runtime is too old (`GraphicsRuntimeTooOld` returns 1, 4.F.1) | `Warning! The currently installed version of Microsoft<LF>DirectX may not function properly with Total Annihilation.<LF>Please install the version of DirectX included on the<LF>Total Annihilation setup CD.` (the module's own constant text, English as stored; `<LF>` a line feed; no stored run translates it: Unrecorded) | 200 | 1 | 1 |
| main menu: no sound driver | `No sound driver is available for use.` and a line feed | 500 | 1 | 1 |
| the frontend's error text (any screen that sets one, e.g. `An error occurred trying to use this service`) | the text as set (at most 249 bytes) | its width in the large GAF font + 20 | 1 | 1 |
| the lobby, the connection screens, the multiplayer menus | `You must enter a game name`, `You must enter your name` (320 and 200 by screen), `Invalid TCP/IP Address` (200), a reject reason's text (320: the list in 4.F.8), `There are no multiplayer maps to choose from` (320), `Can't add another player when game is closed.` (500), `There are not enough game CDs present to play` (200), `Can not start game with all players on the same team.` (200), `Connecting... press ESC to abort` (250), `Connecting  (ESC to abort)` and `Updating...` (150, **shown 0**), `Unable to initialize scores reporting.` (400, shown 1, **fit 0**), the service failure text: `The <service name> service failed or took`, two line feeds, `too long. Please see the readme`, two line feeds, `file for more information.` (320) | as listed | 1 (0 where listed) | 1 (0 where listed) |
| the network: a player could not be added | `Direct Play failed to add new player.` two line feeds `Recommended you go to previous screen and re-create the game session.` (or `...re-join the game session.`) line feed | 500 | 1 | 1 |
| the battle, `SIM_EVENT_WATCH_MODE_NOTICE` with `args[0]` the controller | `You are placed in watch mode because you are hosting AI players which are still alive.  If you exit, they will be terminated.` | 500 | 1 | 1 |
| main menu: the game data's version (4.A.3.1) | the `Revision.GPF` warning | 480 | 1 | 1 |

(The texts with `<service>` follow chapter 4.E. The texts belong to the opening chapter; this chapter fixes the box.)

#### 4.F.10 Word wrap

The wrapper takes a text, a width limit M and a **measure**: with no font gadget named, the measure is the width of a string in
the **large GAF font** in the layer's current language state (4.3.2: the sum of its glyphs' widths); with a gadget named, the measure
is the width in the FNT font that gadget selects (`fonts/<name>.fnt`, the sum of the font's character widths; the kit's gadget
font rule, 4.3.1 `fontnumber`). 
The output starts empty, with a line start at 0. For each input byte in order, the byte is appended, and when the **next** input
byte is a space, a line feed or a hyphen (`-`):

- let m be the measure of the current line so far (from the line start to the end of the output, the byte just appended included);
- when **M is at most m** the line wraps: going back from the end of the output, the module deletes bytes until the last space or
  hyphen **of the output** is reached; that byte is replaced by a carriage return and a line feed (the space or hyphen is lost),
  the input position is put just after the deleted break byte (the words after it are read again), and the new line starts after
  the line feed. When the line that is to wrap holds
  no space and no hyphen, what 3.1c does is undefined. (Unrecorded) (a choice of this spec: the module traps).

When the byte after the one just appended is a line feed, the next line starts after that line feed. The input ends at its
first zero byte or at the first byte whose value is 255. The output is the string made; it is longer than the input by at most one byte for each wrap. The line feeds stay in the output, and
the carriage returns of wraps stay at the line ends. The last word of a text, with no space, line feed or hyphen after it, is
never measured. (F-Q3: the hyphen of a wrap is lost.)

The callers: the message box (4.F.9: the measure is the large GAF font, M = `wrap`); the mission briefing (4.B.7.1: the measure is
the FNT font of the `TextRegion` gadget, M = its width); and the mission name of the restart dialog (4.D.10: no gadget is named and
the layer's current font is the small GAF font, so the measure is the small GAF font, M = the width of `MISSIONNAME`).

#### 4.F.11 Cutting a text to a width

Given a text, a width limit L, a measure (as 4.F.10) and a flag e (0 or 1): a text whose measure is **below** L is unchanged. Otherwise,
with E the measure of `...` when e is 1 and 0 when e is 0, bytes are deleted from the end of the text until its measure
plus E is at most L or nothing is left; then when e is 1 the three characters `...` are appended. A text whose
measure is **equal** to L with e = 0 is unchanged (the loop deletes nothing); with e = 1 it loses bytes until the dots fit. The
only caller is the cut of every row of a list's text (the multiplayer lobby's lists, chapter 4.E), with measure
= the large GAF font and e = 0, and each row copied into a buffer of at most 100 bytes first.

#### 4.F.12 Other dialogs

No other dialog is reachable from any screen; nothing else is specified.

#### 4.F.13 The mission result and the campaign's next-mission flow

**The mission status bytes.** The module keeps a campaign mission status table of **26** bytes: 25 mission marks and a 0 after them.
A new campaign (chapter 4.B's "new game"), a skirmish start (chapter 4.A's start of a match) and a loaded saved game (the
saved-game screens, chapter 4.G) reset it: 25 bytes of `U` (unplayed) and the 26th 0 (a loaded saved game then writes the file's bytes).
Taking the statistics (4.F.3) in a **campaign** (game type 1) sets the byte of the current mission index to `W` when the result is
1, else `L`. The table is the mission list's marks (4.F.7) and what the saved game keeps (chapter 4.G).

**The flow after a campaign match.**

- Result 1 (won) and a next mission exists: glamour screen when the mission has one (4.F.6 branch B), then the end mission screen
  with `Start` current; the list's selected row is the next mission; `Start` or a double click starts that mission's briefing (4.F.7). Recorded by `frontend-endmission` (the first mission of the Arm campaign won at tick 30): the glamour screen
  (frames 218 to 257), the end mission screen with the first mission marked won (glyph 254) and the three listed after it unplayed (253), the selected row 1, `Start` opening the briefing of mission 2 (frame 325) and the briefing's `Previous` bringing the screen back with the same marks and selected row (frame 349).
- Result 1 and no next mission: the movie and the main menu (branch A) unless `nomovie`, then the end mission screen with only `MainMenu`.
- Result 0 (lost or left): the end mission screen with the lost banner; `next` is true (the campaign goes on from the same mission:
  the "mission exists" test is not asked), so the list is shown with the lost mission selected (row = the mission index), and `Start` plays the
  same mission again.
- In every case the module sends no command: `StartMatch` is made by the briefing's start (chapter 4.B), with the setup the briefing
  chose.

**The tests.** `next` is: game type is 1 and (the result is 0, or a mission with index + 1 exists in the campaign); the game type is the end values', the result and the mission index (the one of "index + 1") are the statistics copy's (4.F.7, "What is written where"). A skirmish
or a multiplayer match never has `next` (it shows `outcome0` and the single `MainMenu` button).

### 4.G The multiplayer battle room, its dialogs, the unit restrictions and the saved-game screens

Every screen of this chapter is **(Unrecorded)** except the control dialog (4.G.4.2), which `ui-share-flag` and `ui-watch-prompt` draw over a battle: no other stored scenario draws one. The scenarios `save-midgame`, `save-targets`, `save-camera`,
`load-midgame`, `load-targets`, `load-camera` and `load-input` (section 4.G.8) save and load a game without opening a menu. The places where a rule rests on an
input the kit does not give are listed under "G-Gaps".

The network (what is sent to the other players, what arrives from them, the host's checks and the sync of the unit
limits) is **out of scope**. Where a control would change the network's state, this chapter says what it
changes in the screen's own state and writes "network: out of scope".


- **The lobby model.** The state of the multiplayer battle room: ten slots numbered 0 to 9 and the local slot L, whose
  fields section 4.G.2 lists. The network fills it and reads it (out of scope); the module has no input that carries it
  (G-Gap 1), so this chapter describes the screens as functions of it.
- **Slot type** (`type`): 0 open, 1 a human on this machine, 2 a computer player on this machine, 3 a remote player (its
  `kind` is 1 for a human and 2 for a computer player), 4 blocked. In a match, `ViewPlayer.type` is 1 for a human on this machine, 2 for a computer player and 3 for any
  player of another machine, human or computer (`kit:interfaces/view.h`): it is the lobby's number, except that a player of another machine, whether human or computer, is 3 and the view does not tell
  which (G-Gap 7).
- **playing(n)**: slot n is `active`, its type is 1, 2 or 3, and it has not left the match (its game index is not 10).
- **watcher(n)**: slot n is `active` and its **watcher flag** is set (it only watches the match; `ViewPlayer.watching` is the player's lobby
  watch setting, and a match load does not read it to make the player only watch, so a slot with the flag set in a match is not known to be left out of the play).
- **local(n)**: `active` and type 1 or 2. **localHuman(n)**: `active` and type 1. **localAi(n)**: `active` and
  type 2. **remoteHuman(n)**: `active`, type 3 and kind 1. **remoteAi(n)**: `active`, type 3 and kind 2.
- **counted(n)**: type 1, 2 or 3, and (`unitCount` is not 0 or `unitsCreated` is 0): the player is still in the match
  (`ViewPlayer.unitCount`, `unitsCreated`).
- **Team of a slot** (`alliance`): 0 to 4 a team, 5 none. **teamSize(a)** is 0 for a = 5, else the number of slots n
  with team a and playing(n), and, when the match is running, also counted(n).
- **The match is running**: in the dialogs opened over a battle, true; in the battle room, false.
- **Reading files.** The module reads files only with the 13 read calls of the files service (`kit:docs/module-abi.md`, section 17).
  - A **whole-file read** of a name: `LengthByName` gives the size n (0: the file is missing or empty, and nothing is read);
    `OpenRead` gives a handle (0: nothing is read); `Read(handle, buffer, n)` fills a buffer of n bytes of the module's own
    memory; `Close` ends it. A **part read** is `ReadAt(name, buffer, position, size)`.
  - A **listing** of a path with a pattern (for example `maps\*.ota`): `FindFirst(path, record, -1, 1)` (state -1, recursive 1:
    the disk's entries that match, then those of the archives, as `kit:interfaces/files.h` says) fills `record` with the first entry
    and gives a search handle, or -1 when there is none; `FindNext(handle, record)` fills the next entry and gives 0, or gives -1
    at the end; `FindClose(handle)` ends the search. The entries come in the order of `kit:docs/files-gate.md`, "The order of a disk
    listing". The module drops entries named `.` and `..`. `CountDirectoryEntries(path, 0)` is the number of entries of
    the listing.
  - A **search record** holds, for each entry, the name, the attributes (bit 0x01 read-only, bit 0x10 directory; a disk entry can carry further bits, 4.C.5), the size
    (the three values of `kit:docs/files-gate.md` for a `find`) and the write time (0 for an entry of an archive); the chapters below use the write time (4.G.7) and the name. The record is the kit's
    (`kit:docs/module-abi.md`, section 17, "The find record"): 280 bytes, the attributes as a 32-bit little-endian integer at offset 0, the last write time (a 32-bit
    integer, in seconds since 1970-01-01 UTC; 0 for an entry of an archive) at offset 12, the size (a 32-bit integer) at offset 16, and the name from offset 20, ended by a 0 byte (at most 259 characters). The words at offsets 4 and 8 are 0.
    The module passes the state -1 and recursive 1, which read the disk and then every archive, and a path of at most 255 bytes.
  - The writing calls (`Create`, `Write`, `Remove`, the bank calls, `MakeDirectoryPath`) are **not available to the module**:
    where a rule below writes or deletes a file, the module does nothing and says so there.
- **Menu tick**: the kit's menu clock in game ticks (30 to the second): the menu time of the frame (33 ms a frame,
  the interface spec, section 4.3.13 step 1, and 4.B.1 of this spec for the menu time of a frame) times 30, divided by 1000, rounded down. It is the only clock these
  screens read.
- **Fit** a text in a gadget of width w: while the text's width in the gadget's font is more than w - 6, drop its
  last character. The font is the small one for a label and for a button with `attribs` 0x8000, else the large one.
- **Fill a list with rows** (a list box that shows text rows): the rows are the strings, in order; the first shown
  row is 0 and the selected row is 0; the row step is the larger of the file's step and LH + 1 (LH of the large font,
  the interface spec 4.3.2); the list gets `attribs` 0x10 (text rows); the greatest first row is the first row whose
  rows, from it to the last, fit the list's height (rows are taken from the last upward while their steps sum to at
  most the height). A slider of the list's group is then active exactly when the rows do not all fit.
- **Slider reading and setting.** A slider's `top` is the value at its last knob position. Reading a value and
  setting a knob from a value are the formulas of the interface spec, section 4.8.6, "A slider's value". The knob that
  setting gives is not limited to `range - 1` (G-Q7).
- **By-name operations.** Setting a gadget's text, stage, status, active mark, grayed mark or name by its name does
  nothing when the layer has no gadget of that name (the first 16 characters compared). A look-up that the screen
  needs (named "required" below) ends the game with the message `Error in GUI layout` when the gadget is missing.
  Grayed on a slider locks it and grays its two end buttons; on a list it adds the grayed bit (no selection
  shading, no keyboard stop); on a button, a label and a picture it is the kit's grayed state.
- **Stays / closes.** A handler that clears the selected gadget keeps the layer ("stays"); a handler that returns
  with the gadget still selected closes the layer, as the interface spec, section 4.3.13 step 9, says. Before a layer
  closes its handler is called once more with no gadget selected, to free what the layer holds; each screen below
  lists what that cleanup does that is visible.
- **The sounds** are `Play` requests of the sound table by logical name, volume -585, no position, the gates of the
  sound spec, section 4.2. The names are as `gamedata/allsound.tdf` spells them: `MULTI` (sound file `butnagr1`),
  `PREVIOUS`, `OPTIONS`, `ALLY` (`butscro1`), `BIGBUTTON`, `SMLBUTTON` (`butmain4`), `SMALLBUTTON` (`butscro2`), `EXIT`, `PANEL`.
  The lookup is case-insensitive (the sound spec, section 4.3), so the spellings `Multi`, `Previous`, `Options`,
  `Ally`, `BigButton`, `SmallButton`, `smlbutton` and `Exit` are the same requests.
- **A message box** is the frontend's message box (`MSGBOX.GUI`, the common rule of the frontend spec) with the text
  given (translated), the wrap width given, a centred `OK` and a height that fits the text.

#### 4.G.1 The layers of this area, and what is common to them

| Screen | Layer file | Open modes (interface spec 4.3.3) | Panel placed at (x, y), w x h | Backing picture | Enter / Escape gadget |
| --- | --- | --- | --- | --- | --- |
| Battle room | `LOUNGE2.GUI` | none | 0, 0, 640 x 480 | `battleroom`, and the screen palette is set from the picture's own 256 colours | `READY<L>` (set by the screen) / `PREVMENU` |
| Map selector | `SELMAP.GUI` | dim, centred, no background | 73, 30, 494 x 420 | `DSELECTMAP2` | `MAPNAMES` / `PREVMENU` |
| Map viewer | `VIEWMAP.GUI` | dim, centred | 155, 45, 330 x 390 | `DVIEWMAP` | `OK` / none (the file's `PREVMENU` names no gadget) |
| Reject question | `YESORNO.GUI` | centred | 120, 190, 400 x 100 | none | the first button whose name begins `OK` or `NEXT`: none / the first beginning `PREV` or `Cancel`: none |
| Control dialog | `CONTROL.GUI` | dim | 214, 78, 212 x 369 | none | `OK` / `OK` |
| Allies dialog | `ALLIES.GUI` | dim | 240, 108, 241 x 339 | none | `OK` / `OK` |
| Unit restrictions | `RESTRICT2.GUI` | dim, no background | 0, 0, 640 x 480 | `UnitRestrict5x` | `OK` / `Cancel` |
| Save a list | `SAVELIST.GUI` | dim, no background | 81, 27, 494 x 420 | `DSaveList` | `LOAD` / `CANCEL` |
| Load a list | `LOADLIST.GUI` | dim, centred, no background | 73, 30, 494 x 420 | `DLoadList` | `LOAD` / `CANCEL` |
| Save a game | `LOADGAME.GUI` | dim, no background | 81, 27, 494 x 420 | `DSAVEGAME2` | `LOAD` / `CANCEL` |
| Load a game | `LOADGAME.GUI` | dim, centred, no background | 73, 30, 494 x 420 | `DLOADGAME2` | `LOAD` / `CANCEL` |

The positions follow the interface spec, section 4.3.3, "Position" (the
panels `CONTROL.GUI` (`xpos` 437, `ypos` -402) and the centred ones move as the rule says: `CONTROL.GUI` x 437 + 212 is
past 640, so x = (640 - 212) / 2 = 214, and y = -402 + 480 = 78). The layer files are read through the files service
from `guis/<name>.GUI`; the same `SELMAP.GUI` is drawn by the skirmish screen (frames 123 to 192 of
`frontend-skirmish`) with the modes dim and no background and no centring, so it sits at 84, 12 there.

**The backing picture** of a layer is the PCX `bitmaps\<name>.PCX` of the table, set right after the layer opens, as for
the skirmish screens (frame 123 of `frontend-skirmish`: `blit SELMAP.GUI 0 0 494 420 bitmaps\DSELECTMAP2.PCX 0 0`;
the picture cache and how the PCX is turned into pictures are the frontend spec's common rule). The picture of each
screen carries the screen's static captions; nothing in this chapter draws a caption.

**The opening sequence of every screen of this chapter** is the kit's: the layer is laid out and fully drawn when it
opens (interface spec 4.3.3 and 4.3.5), the backing picture is set, the screen's own settings below are made, the
layer's keyboard mode is turned on, and one redraw is asked for (the second pass of the frame). `LOUNGE2.GUI` turns
the keyboard mode on in the same way. The screens that turn key commands on are named in their sections (the save and
load lists).

**Gadget tables.** In the tables of this chapter, "attribs" is the file's value, "active" the file's `active` key; `quick
key` letters are not listed: the kit chooses them from the texts (interface spec 4.3.11). A text the file holds is
passed through the language translation table when read (4.3.1); the stored runs show it unchanged.

#### 4.G.2 The multiplayer battle room

The screen the frontend shows between connecting to a game and starting it: the host picks the map and the rules,
every player picks a side, a colour and a team and says when they are ready, and the host starts the match. The frontend
spec's connection screens (chapter 4.E) leave to this screen when a game is joined or created, and return to those screens
from `PREVMENU`.

##### 4.G.2.1 The lobby model

Per slot n (0 to 9): `type`, `active`, game index (10 when the slot is not in the match), `name` (30 characters),
`ready` (the ready flag), `color` (0 to 9, 255 for none), `side`, the watcher flag, `team`, `allied[m]` and `alliedBy[m]`
(for the local slot: whether L allies m and whether m allies L), `ping`, `memory` (megabytes), `width` and `height`
(the display size), `hasCd` (the player has the game CD), `kind`, `versionMajor` and `versionMinor`, `host` (the
slot is the host), `joinTime` (menu tick). Per game, kept in the host's slot and shown to everyone: `commander` (0, 1 or
2), `mapping`, `los`, `losType`, `watching` (watchers allowed), `cheating`, `fixedloc`, `closed` (no more players), `maxUnits`,
`metal` and `energy` (in hundreds), `map` (the mission name), `mapCrc`, `pingLimit`. "The host's slot" is the slot with
the `host` flag; when none has it, the local slot L stands for it in every rule below that reads the host's slot (the
hosting machine before its record exists).

**Where a slot's `name` comes from.** The network gives the other slots' names (out of scope). L's `name` is the nickname in force when L was added to the game: the text of `NICKNAME` on the game list screen at `Join` or `Watch` (4.E.7; at most 10 characters) or on the new game screen at `Next` (4.E.8; at most 16), which is the stored nickname when the player did not change it. Neither screen lets an empty nickname through.
It is in L's record before the room's first frame, so every rule that shows L's name (the text of `PLAYER<L>`, the lists' rows, the allies and control dialogs, a reject question's title) reads that same string. A computer slot that the host adds is named `AI:` followed by L's name, cut to 16 characters in all.

##### 4.G.2.2 Opening

In this order, in the frame the frontend enters the room:

1. The screen is marked dirty (section 4.G.2.5). The local slot's `width` and
   `height` are the display size of the saved settings; its `hasCd` is 1; when the local slot is the host, the
   game's `maxUnits` is the saved settings' maximum.
2. `LOUNGE2.GUI` opens (4.G.1) and the backing picture `battleroom` is set with the palette (the colour table C is
   not made again, 4.A.1.5).
3. `MESSAGE` (a text input; the file's `maxchars` is 63): its character limit is set to 127.
4. When the local slot is not the host: `MAP` gets `attribs` 2 and the text `View Map`.
5. The game's rules in the local slot's record come from the saved settings when the local slot is the host: `mapping`,
   `los`, `losType`, `fixedloc` and `commander` of the multiplayer settings (an online lobby's configuration, when the
   game's online service has loaded one, overrides `maxUnits`, the lock, `commander` (its value minus 1, when 0 to 2),
   `metal` and `energy` (1000 each unless the configuration gives a value), `los` (1: on, true; 2: on, circular;
   3: off), `cheating` (2 allowed), `fixedloc` (1 fixed), `mapping` (1), `watching` (2 allowed) and the map:
   the online service is out of scope).
6. When the local slot is not the host, or the game is locked, the seven option buttons `COMMANDER`, `MAPPING`, `LOSTYPE`, `WATCHING`, `CHEATING`,
   `FIXEDLOC` and `GAMEOPEN` are grayed (and `MAXUNITS`, `ENERGY` and `METAL` in step 12).
7. The seven option buttons take their stages from the host's slot (section 4.G.2.4, R2).
8. `OUTPUT` is filled with 0 rows (a list that holds the chat lines, section 4.G.2.4, R1) and gets the grayed bit.
9. `MEMx` (the template of the memory label) is given the text `<memory of L>` and its `colorb` 12 (a `fill` in C[12], 4.A.1.5) when the memory
   is below the map's tier (R7), else 0 (no fill).
10. `START` is made active exactly when all players are synced (network:
    out of scope; false on a first frame), and grayed unless the local slot is the host, everyone is ready and all are
    synced. `RESTRICTIONS` is not grayed.
11. `METALTEXT` and `ENERGYTEXT` are set to `0`.
12. `METAL` is bound with top 10001 and the value 1000 (online configuration: its `metal`), `MAXUNITS` with top
    `maxUnits` - 20 and the value `maxUnits` - 20, `ENERGY` with top 10001 and the value 1000 (its `energy`). "Bound"
    means: the slider's top, its change rule and its knob are set (the knob from the value, 4.G.1) and the change rule
    is run once, so the texts follow: `METAL`: `METALTEXT` is the value read from the knob, divided by 100 and multiplied
    by 100 (integer, so the text is a multiple of 100), and the local record's `metal` is that number divided by 100;
    `ENERGY` likewise with `ENERGYTEXT` and `energy`; `MAXUNITS`: `MAXUNITSTEXT` is the value read plus 20, and the
    local record's `maxUnits` is that number (the host's slot's `maxUnits` is read instead when it is another slot
    and exists). When the local slot is not the host, or the game is locked, `MAXUNITS`, `ENERGY` and `METAL` are
    grayed. Slider geometry (4.3.8): each of the three has the file's width 120; the kit
    narrows it to 120 - 2 x 9 = 102, its knob is 10 wide and its range 102 - 10 - 4 = 88. With the defaults,
    the knob of `METAL` is 9, reads 1034 and shows `1000`; `MAXUNITS` at 200 has top 180, knob 87, reads 180 and shows
    `200`.
13. The map: the map list for the game is refreshed for multiplayer (the first **listed** map of the unsorted list of 4.C.5, not the first row of the selector's sorted list, becomes the current map, whichever map was current; "Listed and loadable" in 4.C.5), and, for the host with an online
    configuration naming a map, that map is loaded. The room goes on with that map's name whether or not the load succeeded (a listed map can fail to load: 4.C.5). When no map is listed at all, so that the current map's name is empty, the game ends with the message
    `Could not find the multiplayer map!!`. The local record's `map` is the current map's name and `mapCrc` its checksum (4.G.2.6).
14. `MESSAGE` takes the keyboard focus (the caret at the end of its text, the key queue emptied).
15. The ten slot templates (`PLAYERx`, `READYx`, `LOGOx`, `SIDEx`, `PINGx`, `MEMx`, `RESx`, `ALLYx`, `CDx`,
    `TEAMICONSx`) are made inactive, the slot gadgets are built (4.G.2.3), the team icons (4.G.2.7) and the rows
    (R1 to R8) are in place, and every label gets the shadow bit (no visible effect with GAF fonts).
16. On `LOUNGE2.GUI`: the hot spot `battlestart` takes the GAF entry `battlestart` of the layer's panel archive
    (`anims/lounge2.gaf`, 9 frames of 128 x 31), index 0, clickable, and becomes active.
17. The keyboard mode is on and one redraw is asked for.

##### 4.G.2.3 The slot gadgets

After the file's gadgets (the gadgets of the file plus the six end buttons that the kit adds to the three
sliders) the room appends, for each slot p from 0 to 9 in turn, one copy of each template in the order
`PLAYERx`, `READYx`, `LOGOx`, `SIDEx`, `PINGx`, `MEMx`, `RESx`, `ALLYx`, `CDx`, `TEAMICONSx`. The copy keeps the
template's kind, size, attribs, pictures and texts; its name has its last character `x` replaced by the digit p; its y
is the template's plus 20 p; its group is 0; it is active. Then, by template:

| Template | Change in the copy of slot p |
| --- | --- |
| `PLAYERx` | p = L: if it is a button it becomes a label (its text fitted, its y + 2, `attribs` 0x10), then its `attribs` are 1. Otherwise `attribs` 0x8000 is added (small font) and it stays a button |
| `READYx` | p other than L: grayed, status 0. |
| `LOGOx` | inactive unless active(p) and type 1 or 2 |
| `SIDEx` | grayed unless active(p) and type 1 or 2; then inactive |
| `PINGx`, `MEMx` | none (labels) |
| `RESx` | p other than L and it is a button: it becomes a label as `PLAYERx` does (without the `attribs` change). Inactive when slot p is active and of type 2 |
| `ALLYx` | inactive when p = L |
| `CDx` | none (a picture) |
| `TEAMICONSx` | inactive; its stage is 10 |

Then, for the local slot: if `PLAYER<L>` is a button it becomes a label as above; `READY<L>` gets the quick key `r` and
becomes the layer's Enter gadget. Building can run again later (4.G.2.5); it first drops every slot gadget it made.

The gadgets of the file, with the coordinates relative to the layer (the panel is at 0, 0):

| # | kind | name | x, y | w x h | attribs | active | notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | panel | lounge2.GUI | 0, 0 | 640 x 480 | 0xcdcd |  |  |
| 1 | text | MESSAGE | 21, 441 | 294 x 20 | 0x0 | 1 | maxchars 63 |
| 2 | label | MEMx | 397, 69 | 34 x 17 | 0x12 | 0 | text `0M` |
| 3 | button | READYx | 479, 71 | 16 x 16 | 0x8a | 0 |  |
| 4 | list | OUTPUT | 21, 342 | 414 x 96 | 0x1 | 1 | group 1 |
| 5 | button | PREVMENU | 510, 416 | 120 x 20 | 0x10002 | 1 | text `Previous Menu` |
| 6 | button | START | 522, 437 | 96 x 31 | 0x10002 | 1 | text `Start Game` |
| 7 | label | PINGx | 435, 69 | 34 x 18 | 0x12 | 0 | text `0` |
| 8 | button | MAP | 327, 306 | 120 x 20 | 0x2 | 1 | text `Select Map` |
| 9 | hotspot | LOGOx | 179, 71 | 16 x 16 | 0x82c2 | 1 | clickable |
| 10 | button | RESx | 293, 69 | 90 x 20 | 0x2 | 0 | text `1600 X 1200` |
| 11 | button | SIDEx | 127, 69 | 44 x 20 | 0x1 | 0 | stages 3 |
| 12 | button | ALLYx | 202, 69 | 38 x 20 | 0x1 | 0 | stages 4 |
| 13 | slider | METAL | 510, 24 | 120 x 16 | 0x1 | 1 | range 106; group 30 |
| 14 | label | RESCTEXT | 510, 12 | 41 x 16 | 0x11 | 1 | text `Metal`; link `METAL` |
| 15 | slider | ENERGY | 510, 58 | 120 x 16 | 0x1 | 1 | range 106; group 20 |
| 16 | label | TEXT | 510, 46 | 57 x 18 | 0x11 | 1 | text `Energy`; link `ENERGY` |
| 17 | label | ENERGYTEXT | 578, 46 | 37 x 12 | 0x14 | 1 | text `#` |
| 18 | label | METALTEXT | 578, 12 | 37 x 13 | 0x14 | 1 | text `#` |
| 19 | button | PLAYERx | 9, 69 | 96 x 20 | 0x2 | 0 | text `Player` |
| 20 | button | COMMANDER | 510, 94 | 120 x 20 | 0x1 | 1 | text `Continues/Game ends/Deathmatch`; stages 3 |
| 21 | button | MAPPING | 510, 175 | 120 x 20 | 0x4001 | 1 | text `Unmapped/Mapped`; stages 2 |
| 22 | button | LOSTYPE | 510, 215 | 120 x 20 | 0x1 | 1 | text `True/Circular/Permanent`; stages 3 |
| 23 | button | CHEATING | 510, 255 | 120 x 20 | 0x4001 | 1 | text `Disallowed/Allowed`; stages 2 |
| 24 | button | FIXEDLOC | 510, 134 | 120 x 20 | 0x1 | 1 | text `Random/Fixed`; stages 2 |
| 25 | button | WATCHING | 510, 295 | 120 x 20 | 0x4001 | 1 | text `Disallowed/Allowed`; stages 2 |
| 26 | label | MAPNAME | 110, 308 | 191 x 13 | 0x11 | 1 | text `Map Name` |
| 27 | slider | MAXUNITS | 510, 374 | 120 x 16 | 0x1 | 1 | range 106; group 60 |
| 28 | label | MAXUNITSTEXT | 590, 362 | 24 x 14 | 0x14 | 1 | text `#` |
| 29 | label | TEXT | 510, 362 | 86 x 14 | 0x11 | 1 | text `Max Units`; link `MAXUNITS` |
| 30 | button | GAMEOPEN | 510, 335 | 120 x 20 | 0x4001 | 1 | text `Closed/Open`; stages 2 |
| 31 | button | RESTRICTIONS | 510, 396 | 120 x 20 | 0x2 | 1 | text `Build Restrictions` |
| 32 | label | HELPTEXT | 9, 456 | 447 x 20 | 0x12 | 1 |  |
| 33 | label | TEXT | 510, 80 | 117 x 14 | 0x11 | 1 | text `Dead Commander`; link `COMMANDER` |
| 34 | label | TEXT | 510, 120 | 117 x 17 | 0x11 | 1 | text `Location`; link `FIXEDLOC` |
| 35 | label | TEXT | 510, 160 | 122 x 16 | 0x11 | 1 | text `Mapping Mode`; link `MAPPING` |
| 36 | label | TEXT | 510, 201 | 120 x 16 | 0x11 | 1 | text `Line of Sight`; link `LOSTYPE` |
| 37 | label | TEXT | 510, 241 | 114 x 17 | 0x11 | 1 | text `Cheat Codes`; link `CHEATING` |
| 38 | label | TEXT | 510, 281 | 114 x 16 | 0x11 | 1 | text `Watching`; link `WATCHING` |
| 39 | label | TEXT | 510, 321 | 119 x 17 | 0x11 | 1 | text `Game Status`; link `GAMEOPEN` |
| 40 | button | SYNCHING | 522, 437 | 96 x 31 | 0x12 | 1 | text `Synching`; grayed |
| 41 | hotspot | battlestart | 508, 437 | 125 x 30 | 0x0 | 0 | clickable |
| 42 | picture | CDx | 105, 71 | 16 x 16 | 0x0 | 0 |  |
| 43 | button | TEAMICONSx | 248, 69 | 38 x 20 | 0x1 | 0 | stages 12 |

Slot p's row sits 20 p lower than the template's y: `PLAYER<p>` at 9, 69 + 20 p (96 x 20); `CD<p>` (picture
`CDx` of `anims/lounge2.gaf`, 1 frame) at 105; `SIDE<p>` (44 x 20, 3 stages; the entry `SIDEx` of `anims/lounge2.gaf` has
5 frames) at 127; `LOGO<p>` (hot spot, 16 x 16, the picture frame `color` of the entry `32xlogos` of
`textures/logos.gaf`, 10 frames of 32 x 32, drawn as the kit draws hot spot pictures, 4.3.9) at 179; `ALLY<p>` (38 x 20,
4 stages, entry `ALLYx`) at 202; `TEAMICONS<p>` (38 x 20, 12 stages, entry `TEAMICONSx`) at 248; `RES<p>` (90 x 20) at 293;
`MEM<p>` (label 34 x 17) at 397; `PING<p>` (label 34 x 18) at 435; `READY<p>` (check box 16 x 16, `attribs` 0x8a) at 479.
The stages of `ALLY<p>` are `alliedBy[p]` x 2 + `allied[p]` (0 none, 1 L allies p, 2 p allies L, 3 both); the stages of
`TEAMICONS<p>` are 2 x team when the team has two or more members, 2 x team + 1 when it has one, and 10 when the team is
5 or empty; the stages of `SIDE<p>` are the side's index, and 2 for a watcher.

##### 4.G.2.4 The rows (a refresh)

A refresh is made when the screen is dirty (4.G.2.5) and at opening. It does, in this order:

- **R1 chat.** The chat ring (30 lines; head and tail positions; network: out of scope) is read: when the number of
  lines from head to tail exceeds floor(96 / (LH + 2)) (LH of the large font: 14, so 6), head advances by one (to 0
  after 29). The lines from head to tail, in order, are the rows of `OUTPUT`; its row count is their number.
- **R2 options.** From the host's slot: `COMMANDER` stage = `commander`; `MAPPING` stage = 1 when `mapping` is 0, else 0;
  `LOSTYPE` stage = 2 when `los` is 0, else 0 when `losType` is 1 and 1 when it is 0; `WATCHING` stage = `watching`;
  `CHEATING` = `cheating`; `FIXEDLOC` = `fixedloc`; `GAMEOPEN` stage = 1 when `closed` is 0, else 0.
- **R3 map name.** When no map is chosen: `MAPNAME` gets `colorb` 12 (a `fill` in C[12]) and the text `NOT SELECTED`. Otherwise, with
  N the current map's translated name: let "differs" be that N is not the text `MAPNAME` holds. If it differs: when the map
  viewer is the top layer, its texts are refreshed (4.G.3.3), else the current map is loaded again by its mission name.
  If the map's checksum does not match the host's (4.G.2.6): `MAPNAME`'s `colorb` is 12 when floor(menu tick / 30)
  is odd, else 0; when it differs, the chat line `does not have this map` is sent (network: out of scope), L's
  `ready` is cleared and `READY<L>`'s status is 0; when L is not the host, `MAP` is grayed. When the checksums match:
  `colorb` is 0 and `MAP` is not grayed. Then `MAPNAME`'s text is N.
- **R4** every slot n with local(n) takes L's `ready`.
- **R5** For every slot n: when L's `commander` is 2 and slot n is a computer player (localAi or remoteAi), that
  player is removed (network: out of scope). When a host's slot exists, its `watching` is 0 and slot n is active and
  its watcher flag is set: the flag is cleared, `side` is 0 (network: out of scope).
- **R6** The mutual alliances and the team icons are as 4.G.2.7 gives them.
- **R7 rows**, for each slot n:
  - when not playing(n) and not watcher(n): `CD<n>` inactive and not grayed. `PLAYER<n>`: the text `UNUSED`, or
    `[BLOCKED]` for type 4 (the word translated), cut to 30 characters and fitted; grayed when L is ready.
    `LOGO<n>`, `SIDE<n>`, `TEAMICONS<n>`, `RES<n>`, `PING<n>` and `MEM<n>` inactive; `ALLY<n>` inactive when n is not L;
    `READY<n>` grayed, status 0, inactive.
  - otherwise: `CD<n>` active when (localHuman(n) or remoteHuman(n)) and `hasCd`, not grayed. `LOGO<n>`: active unless
    `color` is 255 and L is not ready; clickable when L is not ready; its picture frame is `color`. `PLAYER<n>`: the name
    (30 characters), fitted; grayed when L is ready. `SIDE<n>`: stage = 2 when watcher(n), else `side`; active; grayed
    unless local(n) and L is not ready. `ALLY<n>`: stage `alliedBy[n]` x 2 + `allied[n]`, active unless localHuman(n),
    watcher(n), localAi(n), remoteAi(n) or watcher(L); grayed when L is ready. `TEAMICONS<n>`: active unless
    watcher(n); grayed unless local(n) and L is not ready. `RES<n>`: the text `n/a` unless the slot is a human
    player, else `<width>x<height>`; for localHuman(n) grayed when L is ready, otherwise active. `PING<n>`: for
    remoteHuman(n) the ping in decimal, followed by `:s` when the local slot is the host and the unit sync lists the player
    as synced (network: out of scope), active, and the lowest ping of all such players is kept as `minimum ping`; for the others the
    text `n/a`, active. `MEM<n>`: the text `n/a` unless the slot is a human player, else the memory in decimal; `colorb`
    12 (a `fill` in C[12]) when the memory is below the map's tier (4.G.2.6), else 0; active. `READY<n>`: status `ready(n)`, active, grayed
    unless localHuman(n).
- **R8** The changed flag is set. When L is the host and `minimum ping` is below `pingLimit`: `pingLimit` becomes `minimum ping`
  (network: out of scope).

##### 4.G.2.5 Each frame

Each frame of the room, after that frame's copy of the layers and the kit's update and draw of the top layer, and before the frame ends (4.A.1.1), in this order:

1. The network's packets are handled (out of scope); if any state changed, the
   screen is dirty. Otherwise, if the map's checksum does not match the host's, the screen is dirty.
2. When L's reject reason is not 0 (the host rejected the local player: network): the frontend goes to the
   connection screens (chapter 4.E) and the top layer closes; nothing else of this frame is done.
3. When `LOUNGE2.GUI` is the top layer: the light row of `PLAYER0` is set to 24.
4. When the screen is dirty:
   a. When the slot gadgets have not been built since the room opened (or since a close), they are built (4.G.2.3).
      Otherwise the slots are compacted: the playing slots move to the front (blocked slots, type 4, stay), as whole
      records; each vacated slot becomes open and not active; all slots' game indices are renumbered (slot i's own
      number when it is playing, else 10). The compaction does not change the number L.
   b. When the number of players has changed since the last time, the game info is updated (network: out of scope).
   c. When L is not the host and a host's slot exists: if the top layer is `LOUNGE2.GUI`, the current map is loaded by the
      host's `map`, the sliders `MAXUNITS`, `METAL` and `ENERGY` are set to the host's values (`maxUnits` - 20,
      `metal` x 100, `energy` x 100) and their texts and L's record are refreshed (4.G.2.2, step 12); if the top layer is
      `VIEWMAP.GUI` and the current map's name is not the host's `map`, the map is loaded and the viewer's texts
      refreshed (4.G.3.3) and the layer marked dirty.
   d. The screen is no longer dirty.
   e. On `LOUNGE2.GUI` and when L is the host: the start animation (4.G.2.9). Then, whether or not L is the host,
      the rows refresh (4.G.2.4) and the changed flag is set.
5. On `LOUNGE2.GUI`, every frame whether dirty or not: the small font is made current and, for each slot n with type
   neither 0 nor 4, the string `<versionMajor>.<versionMinor>` (decimal) is drawn on `screen` (a `sprite` item for each
   glyph, with the clip the whole screen) centred on the rectangle of `LOGO<n>` of the layer: x = floor((left + right - w) / 2) and
   y = floor((top + bottom - h) / 2) with the rectangle's left, right, top and bottom the gadget's (x, y) to
   (x + 15, y + 15), w the string's width and h the small font's line height (LH of 4.3.2); the string is limited to
   its own width. The large font is made current again. These items follow the frame's copy of the layers, and a later frame's copy of the layer covers them. (Unrecorded.)
6. The unit sync is processed and, every 60 menu ticks, the heartbeat is sent (network: out of scope).

##### 4.G.2.6 The map checks

- **The map's memory tier** `tier` is 16 when the size in bytes of the map's TNT file (`maps/<map>.tnt`, through
  `LengthByName`) is below 0x3e6666, 24 below 0x600000, 32 below 0x800000, 48 below 0xa00000, 64 below 0xc00000, else 128.
- **The checksums match** when: a map is chosen and its TNT file exists, and either the host's slot is missing or
  the host's version is neither 2 or later nor 1.2 or later, or the checksum of the local map equals the host's
  `mapCrc`. The local map checksum is the exclusive or of the header checksum (the value the map's `.ota` file's
  `GlobalHeader` record gives, G-Gap 5) and a checksum of the TNT file: the exclusive or of the checksum (below) of its first 0x40
  bytes, of its plot data (`width x height x 4` bytes from the plot offset the header gives) and, when the map has features, of its
  feature data (`features x 0x84` bytes from the feature offset); a TNT file that is missing, or whose first field is not 0x2000, makes the whole map checksum 0. The bytes are read with `ReadAt`. The
  checksum of n bytes d is four bytes: a = sum of the bytes mod 256; b = their exclusive or; c = the sum of (i exclusive
  or d[i]) mod 256, i the index; e = the exclusive or of (i + d[i]) mod 256; the result is e x 2^24 + c x 2^16 + b x 2^8 + a.

##### 4.G.2.7 Alliances in the room

- **Team icons**: for each slot n with playing(n), type other than 4 and, when the match is
  running, counted(n) and `color` not 255: the gadget is `TEAMICONS<k>`, k = the count of such slots before n when the match
  is running, else n; its stage is as 4.G.2.3 says (team = 5: 10; teamSize 0: 10; 1: 2 x team + 1; more: 2 x team).
  The screen is marked dirty.
- **Mutual alliances**: for each slot n with active, type 1, 2 or 3 and game index not 10: every slot k of
  the same team (type not 0, same team, team not 5, or k = n) gets `allied[k]` = 1 and `alliedBy[k]` = 1
  in n's record and the allied-victory flag is set in both records. When teamSize(team of
  n) is below 2, n's allied-victory flag is cleared.
- **Cycling a team** (clicking `TEAMICONS<n>`): the slot's allies of its old team are cleared (every other playing slot with the
  same team: the alliance is removed, network: out of scope; the slot's allied-victory flag is cleared), the team becomes
  (team + 1) mod 6, the change is broadcast (out of scope); the mutual alliances and the icons follow the new teams as above.

##### 4.G.2.8 The controls

In this table, "dirty" means the screen is marked dirty (a refresh runs next frame) and "broadcast" a send to the other
players (network: out of scope). A click that is not listed does nothing. After every handled click except `PREVMENU` and a successful `START`,
the gadget is cleared (the screen stays). For all slots the click also marks the screen dirty
unless the number of players is 10.

| Gadget | Sound | Effect |
| --- | --- | --- |
| `LOGO<i>`, local(i) | `MULTI` | `color` of L becomes (the clicked slot's own `color` + 1) through the lobby's colour allocation (the rule that skips used colours is the network side's: out of scope; the request names no slot, so it acts on L, whichever local slot was clicked); dirty; broadcast |
| `PLAYER<i>`, i not L | `MULTI` | by the slot's type, with "host" meaning the local slot is the host: (a) type 0 and host: the slot becomes blocked (type 4, id -1, one fewer free slot); (b) type 2, active, and the join was more than 30 menu ticks ago: the computer player is removed (type 0); (c) type 3, active, host: the reject question for slot i opens (4.G.4.1); (d) type 4, or type 0 and not host: a blocked slot becomes open (type 0, one more free slot); then if the host's record has `closed` set the message box `Can't add another player when game is closed.` (width 500) opens, slot i becomes open (type 0), the screen is dirty and nothing else is done; else if the host's `commander` is not 2 and no computer player of this machine exists, a computer player is created in slot i (type 2) with colour the lowest of 0 to 9 that no playing slot has (colours 9 and above count as 9; 0 when none is free). Other types: nothing. Then dirty; update the game info and broadcast |
| `SIDE<i>` | `MULTI` | when slot i is active and watcher: the watcher flag is cleared and `side` is 0. Otherwise `side` goes up by 1; at the number of sides: `side` is 0 and, when the host's `watching` is 1 and slot i is active and type 1, the watcher flag is set; else the stage of the button is set to 0 and the button redrawn. Dirty; report event 4 (the score service: out of scope); broadcast |
| `ALLY<i>` | `ALLY` when the toggled `allied[i]` is 1, else `MULTI` (G-Q1) | `allied[i]` of L is toggled; the alliance with slot i is set (network: out of scope); when L's team equals slot i's team (and is not 5), L's other allies of the team are cleared, L's team becomes 5 and is broadcast; the chat line ` allied with <name of i>` (or ` broke alliance with <name>`), the words translated, is sent (network: out of scope); dirty; broadcast |
| `TEAMICONS<i>` | `ALLY` | the team of slot i is cycled (4.G.2.7); broadcast |
| `RES<i>`, localHuman(i) | `MULTI` | the display size of the local human is set to the next entry (the previous with the right button) of this machine's display modes (sorted) after the one equal to (`width`, `height`) (wrapping), the saved display size is set to it, `width` and `height` are changed and broadcast (G-Gap 6), and when no mode equals the current size nothing changes; dirty; the gadget is cleared |
| `READY<i>`, localHuman(i) | `MULTI` | when the checksums match (4.G.2.6): `ready(i)` becomes the check box's status; when L is the host the Enter gadget becomes `START` and the current gadget `START`; every local slot takes L's `ready`; dirty; broadcast. Otherwise the check box's status is set to 0 |
| `PREVMENU` | `PREVIOUS` | every local slot leaves the game (network: out of scope); the frontend goes to the connection screens (chapter 4.E). The layer closes. Its cleanup drops the chat rows, clears the slot-built state and syncs the mutual alliances |
| `MESSAGE` (Enter) | none | when the text is not empty: if it equals `+syncerr` without regard to case, the sync status text is added to the message log as a line of kind 4 with an age of 10 (network: out of scope); else the text is sent as a chat line (network: out of scope) and the queue of sends is flushed; the screen is dirty; the text is emptied; then the input takes the focus again |
| `COMMANDER` | `MULTI` | L's `commander` goes up by 1, 2 to 0; the game info is updated; broadcast; dirty |
| `LOSTYPE` | `MULTI` | L's (`los`, `losType`): (0, any) becomes (1, 1); (1, 1) becomes (1, 0); (1, 0) becomes (0, any unchanged); broadcast; dirty |
| `WATCHING` | `MULTI` | L's `watching` is toggled; when it is now 0 and L is active and its watcher flag is set, the flag is cleared; broadcast; dirty |
| `CHEATING`, `FIXEDLOC` | `MULTI` | L's `cheating` (`fixedloc`) is toggled; broadcast; dirty |
| `MAPPING` | `MULTI` | L's `mapping` becomes 1 when the button's stage (after the kit advanced it) is 0, else 0; the game info is updated; broadcast; dirty |
| `GAMEOPEN` | `MULTI` | L's `closed` becomes 1 when the button's stage (after the kit advanced it) is 0, else 0; the game info is updated; broadcast; dirty |
| `RESTRICTIONS` | `OPTIONS` | the unit restrictions open (4.G.6); the gadget is cleared |
| `MAP` | `MULTI` | when L is the host the map selector opens (4.G.3.1), else the map viewer (4.G.3.3) |
| `START` | `BIGBUTTON` | the checks of 4.G.2.9; on success the match starts (4.G.2.10) and the layer stays until the frontend leaves the room |

`MAPNAME` is a label that is not clickable (`attribs` 0x11): no click rule applies to it. No
handler plays a sound for `OUTPUT`, the sliders (the kit's end buttons and knob change `METAL`, `ENERGY` and `MAXUNITS`
through the change rules of 4.G.2.2 step 12, with no sound) or the check box state change itself.

##### 4.G.2.9 Start

When L is the host (the animation) and on a click of `START`:

- **The animation** (each frame the screen is dirty, and L is the host): `SYNCHING` is grayed. With `all ready` meaning
  every playing slot has `ready` (network's count; out of scope) and `synced` the unit sync's all-synced (out of scope): when
  `battlestart`'s index is above 0 and the room's start clock is below the menu tick: when the index is below 8 it goes up
  by 1 and the layer is changed and dirty; the start clock goes up by 4; when the index is now 4, `PANEL` plays. When the index is
  not 0 and below 8 the screen stays dirty. When `all ready`: the screen is dirty; when the index is 0 it becomes 1, the
  start clock becomes the menu tick, and `OPTIONS` plays; `battlestart` is not clickable; the light row of `START` becomes (menu tick and
  31) (the layer changed when it differs from the last). `START` is grayed unless `all ready`; `START` is active exactly
  when `synced`; `SYNCHING` is active exactly when not `synced`. `battlestart` (508, 437, 125 x 30) draws frame `index` of
  its entry as a sprite at its rectangle.
- **The checks of a click**, in this order, each leaving the screen open and clearing the selection: (1) the number of
  human players (local or remote) that have `hasCd` is below 1, or below 2 when there are more than 3 human players,
  or below 3 when there are more than 6: the message box `There are not enough game CDs present to play` (width 200).
  (2) Some team 0 to 4 has teamSize equal to the number of computer players plus human players (everyone on one team): the
  message box `Can not start game with all players on the same team.` (width 200). (3) No map is chosen: `MULTI` plays and
  the map selector opens (4.G.3.1). Otherwise the room starts the match (4.G.2.10).

##### 4.G.2.10 What the room prepares (the match)

On a successful `START`: when `watching` is 0 in L's record, every active remote slot whose watcher flag is set is
removed (network: out of scope); the frontend goes on to the match start; L's `started` is 1 (network); and the
game's settings are set from L's record: `lineOfSight` = `los`, `losType`, `commanderDeath` = `commander`, `fixed start locations`
= `fixedloc`, `mapping`; they are saved; `difficulty` is 2. The `PresentationMatch` that `StartMatch` takes is built so:

| Field | Value |
| --- | --- |
| `gameType` | `PRESENTATION_GAME_TYPE_MULTIPLAYER` (3) |
| `campaign` | not read |
| `map` | the current map's name (the file name the list gives, without the extension) |
| `difficulty` | 2 |
| `commanderDeath` | `commander` of L: 0 continues, 1 the match ends when a commander dies, 2 deathmatch (the setup log's `commander_death` takes 0 to 2) |
| `mapping`, `lineOfSight`, `losType` | `mapping`, `los`, `losType` of L |
| `startPositions` | `PRESENTATION_START_POSITIONS_FIXED` when `fixedloc` is 1, else `_RANDOM` |
| `playerSlots`, `localPlayer` | the number of slots and L |
| `players[n]` | for each slot: `controller` human for type 1 or a remote human, `ai` for a computer player (type 2, or a remote one with kind 2), open otherwise; `side` the side's name (its index in `gamedata/sidedata.tdf`'s order), `team`, `color`, and `metal` = `metal` x 100 and `energy` = `energy` x 100 of the host (every player starts with the host's) |

The record has no field for: the maximum units (`maxUnits`), the cheat codes (`cheating`), whether watchers are
allowed, the game status (`closed`), the unit restrictions (4.G.6) or which slot is a remote player: kit gap G-Gap 2.

#### 4.G.3 The multiplayer map selector and the map viewer

##### 4.G.3.1 The selector (`SELMAP.GUI`)

Opened by `MAP` when L is the host, and by `START` when no map is chosen. The gadgets (the same layer file the skirmish
screen draws, with this screen's controls: 4.C.5, "One layer file, two screens"):

| # | kind | name | x, y | w x h | attribs | active | notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | panel | Selmap.GUI | 84, 12 | 494 x 420 | 0xcdcd |  | crdefault `MAPNAMES`; escdefault `PREVMENU`; defaultfocus `MAPNAMES` |
| 1 | list | MAPNAMES | 60, 86 | 230 x 193 | 0x1 | 1 | group 1 |
| 2 | button | PREVMENU | 356, 360 | 96 x 20 | 0x2 | 1 | text `Cancel` |
| 3 | button | LOAD | 357, 325 | 96 x 20 | 0x2 | 1 | text `Select Map` |
| 4 | slider | SLIDER | 305, 75 | 16 x 203 | 0x2 | 1 | range 197; group 1 |
| 5 | hotspot | MAPPIC | 347, 147 | 125 x 125 | 0x400 | 1 | clickable |
| 6 | label | DESCRIPTION | 60, 300 | 235 x 31 | 0x11 | 1 | text `Description` |
| 7 | label | SIZE | 60, 330 | 235 x 18 | 0x11 | 1 | text `Size` |

Opening:

1. The current map's name is remembered as the **old map**.
2. The map list for the game is refreshed for the full list: every entry of the listing of `maps\*.ota` (Words, "Reading files";
   each file is read whole) whose `GlobalHeader` has a sub-section `Schema 0`, `Schema 1`, ... (4.C.5, "The map list") whose `type` is `Network 1`, `Network 2`,
   `Network 3` or `Network 4` (case-insensitive) is a map of the list (it is **listed**; whether it loads is another test, which also needs a `StartPos` section in such a schema: 4.C.5, "Listed and loadable"). Its entry is the language table's translation of
   the lower-cased file name when that differs from it, else the file name without its extension. The entries are
   sorted without regard to case (a stable sort on a case-insensitive comparison). When no map is chosen, or when the
   list of maps is empty, the message box `There are no multiplayer maps to choose from` (width 320) opens instead and nothing
   else happens.
3. `SELMAP.GUI` opens (4.G.1) and `MAPNAMES` is filled with the entries. The list's change rule is set (below).
4. The first entry equal (case-sensitive) to the old map becomes the first shown row (its row selected too, by the
   kit's rule that a list's selection follows its first row when the slider moves: the selected row is the first
   shown row).
5. The change rule runs once for the selected row: the map is loaded; when that fails `MAPPIC` is made inactive, else
   `MAPPIC` is active and the map's texts are shown (4.G.3.2).
6. The keyboard mode is on and one redraw is asked for.

**The list's change rule** (a click, key or slider move that changes the selected row): the map named by the selected
row is loaded (4.G.3.2); if that fails `MAPPIC` is inactive; else `MAPPIC` is active and the texts are refreshed.

**Controls.**

| Gadget | Sound | Effect |
| --- | --- | --- |
| `MAPNAMES` selected (a list: a double click when `attribs` has 0x200, the Enter key) or `LOAD` (`Select Map`) | `MULTI` | the map of the selected row is loaded; L's record gets `map` = the mission name (the selected row's name, also when the load failed) and `mapCrc` = the map checksum (4.G.2.6; also when the load failed); broadcast, game event 5 reported and the game info updated (network: out of scope); then every slot that is not (active and type 1 or 2) has its ready flag cleared. The layer closes |
| `PREVMENU` (`Cancel`) | `PREVIOUS` | the old map is loaded again; broadcast. The layer closes |
| any other | none | stays |

Cleanup on close: the map's picture and the lists are freed, the old map's name is dropped. No sound is played by the
list's own selection change.

##### 4.G.3.2 The map's texts and picture

For the current map, on the top layer, the texts are set: `MAPNAME` (when the layer has one; the viewer has) the
map's translated name; `SIZE` the text `<memory>  Players: <numplayers>` (two spaces; `Players` translated; `memory` and
`numplayers` are the strings of the keys `memory` and `numplayers` of the `GlobalHeader` of `maps/<map>.ota`, empty
when missing); `MAPPIC` the map's picture; `DESCRIPTION` the key `missiondescription` of the same record (default
`No description available`), lower-cased and looked up in the language table, the original when the lookup returns the lower-cased
text itself. The changed flag is set. The map's picture is the one this spec's 4.C.6, "The map's
picture", builds from `maps/<map>.tnt`, and then resized to the width and height of `MAPPIC` (125 x 125) with the
picture's own scroll as its offset times 16, as frame 123 of `frontend-skirmish` shows (`picture @RADARPIC:125x125`,
`quad RADARPIC ...`); the hot spot draws it by the kit's rule (4.3.9; `MAPPIC` of `SELMAP.GUI` is not clickable
(0x400), the viewer's is `attribs` 0).

##### 4.G.3.3 The map viewer (`VIEWMAP.GUI`)

Opened by `MAP` when L is not the host: backing picture `DVIEWMAP`, then the texts of 4.G.3.2 (`MAPNAME`, `SIZE`,
`MAPPIC`, `DESCRIPTION`), the keyboard mode on, one redraw.

| # | kind | name | x, y | w x h | attribs | active | notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | panel | HEADER | 141, 24 | 330 x 390 | 0xcdcd |  | escdefault `PREVMENU` |
| 1 | button | OK | 191, 336 | 96 x 20 | 0x2 | 1 | text `OK` |
| 2 | hotspot | MAPPIC | 46, 114 | 125 x 125 | 0x0 | 1 | clickable |
| 3 | label | DESCRIPTION | 49, 269 | 235 x 20 | 0x1 | 1 | text `Description` |
| 4 | label | SIZE | 49, 288 | 235 x 20 | 0x1 | 1 | text `Size` |
| 5 | label | MAPNAME | 50, 71 | 242 x 19 | 0x1 | 1 | text `mapname` |

`OK`: `MULTI` plays and the layer closes. Any other selection stays. While it is the top layer, the frame update of the room
(4.G.2.5 step 4c) reloads it when the host changes the map.

#### 4.G.4 The reject question and the control dialog

##### 4.G.4.1 The reject question (`YESORNO.GUI`)

Opened for slot i by a click on `PLAYER<i>` (host, a remote active player) and by the control dialog's player buttons.
Modes: centred. The gadgets:

| # | kind | name | x, y | w x h | attribs | active | notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | panel | HEADER | 112, 118 | 400 x 100 | 0xcdcd |  |  |
| 1 | button | CHOICE1 | 80, 55 | 95 x 20 | 0x2 | 1 | text `Yes` |
| 2 | button | CHOICE2 | 225, 55 | 95 x 20 | 0x2 | 1 | text `No` |
| 3 | label | TITLE | 25, 25 | 350 x 20 | 0x2 | 1 | text `Title` |

`CHOICE1` is given the text `Yes`, `CHOICE2` the text `No`, `TITLE` the text `Reject <name of slot i>?` (the word
`Reject` translated, one space, the name, `?`; centred in its width). The keyboard mode is on, one redraw. `CHOICE1`:
slot i is rejected (network: out of scope; the layer closes). `CHOICE2`: the layer closes, no sound. Any other
selection stays. No sound is played by either button.

##### 4.G.4.2 The control dialog (`CONTROL.GUI`)

Opened over a battle by the tab menu's `CONTROL` (the interface spec, section 4.8.5), which plays `BIGBUTTON`. The
tab menu says when it is active (the host, game not locked). Nothing opens when the local slot's watcher flag is set.

| # | kind | name | x, y | w x h | attribs | active | notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | panel | control.GUI | 437, -402 | 212 x 369 | 0xcdcd |  | crdefault `OK`; escdefault `OK`; defaultfocus `OK` |
| 1 | button | OK | 70, 317 | 96 x 31 | 0x2 | 1 | text `OK` |
| 2-5 | button | PLAYER0..PLAYER3 | 62, y 31, 54, 77, 100 | 120 x 20 (first) | 0x2 | 1 | text `BUTTON NAME` |
| 6-10 | button | PLAYER4..PLAYER8 | 61, y 123, 147, 170, 193, 215 | 120 x 20 (first) | 0x2 | 1 | text `BUTTON NAME` |
| 11-19 | hotspot | LOGO0..LOGO8 | 36, y 32, 55, 78, 101, 123, 146, 169, 192, 215 | 20 x 20 (first) | 0x0 | 1 | clickable |
| 20 | label | REJECTTEXT | 51, 13 | 129 x 17 | 0x12 | 1 | text `Reject Player:` |
| 21 | button | WATCHING | 59, 255 | 120 x 20 | 0x4001 | 1 | text `No Watching/Watching OK`; stages 2 |

Opening: the dim mode; the list of players (below) is made with the local slot left out; `WATCHING`'s stage is L's
`watching` (0: `No Watching`, 1: `Watching OK`); the game's "game open" state is read as `GAMEOPEN` (no such gadget
here); changed; keyboard mode on; one redraw.

**The player list** (the allies screen's list, with the local slot left out, 4.G.5.2): the first nine slots n
in order that qualify get the gadgets `PLAYER<k>` and `LOGO<k>`, k = 0, 1, 2 ... counted over the qualifying slots only;
every other `PLAYER<m>`, `LOGO<m>` of the file is inactive. `PLAYER<k>` is renamed `LIVEPLYR<n>` (n the slot's number),
is active, and its text is the slot's name (up to 127 characters, at most 0x80 bytes). `LOGO<k>` is active, not
clickable, and shows frame `color` of the entry `32xlogos` of `textures/logos.gaf` (a 20 x 20 hot spot).

| Gadget | Sound | Effect |
| --- | --- | --- |
| `LIVEPLYR<n>` | none | the reject question opens for slot n (4.G.4.1); the control dialog's layer closes |
| `WATCHING` | `OPTIONS` | L's `watching` is toggled and the button shows it; broadcast (network: out of scope); stays. Over a battle (game type 3) the module sends `PRESENTATION_COMMAND_PLAYERS_SET_WATCHING` (`PlayersSetWatching`, `kit:interfaces/players.h`: `player` the view's `controller`, 0 to 9 (the dialog opens only in a game type 3 match, where the controller is one of the lobby's ten slots, 4.G "The lobby model"); `watching` 1 when the controller's `ViewPlayer.watching` is 0 and 0 when it is 1), so that the event sets the flag to the value the button then shows; the route is synchronous, the flag is stored and the record sent to the other machines before the next tick, and a run from `commands.txt` sets it too. The view of the frame of the click does not hold the new flag (the next frame's does), so the button shows the value the module sent, in the frame of the click |
| `OK` | `OPTIONS` | the game info is updated (network); when L's `watching` is 0, every active remote slot (type 3) whose watcher flag is set is removed (network: out of scope). The layer closes |
| any other | none | stays |

**Recorded in a match** by `ui-share-flag` and `ui-watch-prompt` (a game of type 3: the local slot, slot 0, is the host; slot 1 is a remote human and slot 2 a computer player). Tab opens the tab menu in frame 9; the click on its `CONTROL` plays `BIGBUTTON` (sound log, tick 10) and the
dialog opens in frame 14: `fade TABMENU.GUI 0 0 510 33 -24`, `blit CONTROL.GUI 0 0 212 369 screen -214 -78`, `blit SAVE%20UNDER#2 0 0 212 369 CONTROL.GUI 0 0`, a full draw (the file's `BUTTON NAME` on the nine player buttons, the nine hot spots as `fill` items of colour 85, `Reject Player:`,
`No Watching` as `stagebuttn1:0`, the box around the whole panel) and a redraw with the list: the buttons `Player 1 First` and `Player 2 First` at (62, 31) and (62, 54) (slots 1 and 2; the local slot is left out), the logos as `quad` items of `textures/logos.gaf:32xlogos`, frames 1 and 2, at (36, 32) and (36, 55),
the label `Reject Player:`, `WATCHING` at (59, 255) with `No Watching` (the host's `watching` is 0) and the box around `OK`. A click on `WATCHING` (frames 18 to 22) plays `OPTIONS` (tick 17), draws `stagebuttn1:3` pressed (frames 20 and 21) and then `stagebuttn1:1` with `Watching OK` (frame 21, after the pressed draw; frame 22 on); the dialog stays.
A click on `OK` (frames 23 to 26) plays `OPTIONS` (tick 22): in frame 26 the layer closes (`blit screen 214 78 426 447 SAVE%20UNDER#2 214 78`) and the tab menu is the top layer again. The click on `WATCHING` sends `PLAYERS_SET_WATCHING` (`18 PLAYERS_SET_WATCHING unit - player 0 watching 1` in the commands list of `ui-share-flag` and of `ui-watch-prompt`, stamped one more than the tick of the click's sound); no other click of the dialog sends a command, and the four commands of the share dialog in `ui-share-flag` are stamped 63.

The option is not a slot's watcher flag: with `Watching OK` set the share dialog (the key `h`, tick 30) still lists the two players (frame 34 of `ui-share-flag`: `Player 1 First` and `Player 2 First`, `fade SHARE.GUI 41 61 173 77 30` on the first row) and its `OK` still sends the transfers, the Peewee and the map
(interface spec 4.8.6). With the option set, a host whose commander is lost while a remote player is in the game and no computer player lives is asked whether to keep watching (the interface spec's 4.8.7; `ui-watch-prompt`): in frame 363 (tick 360; `steps` 1, the game goes on) `YESORNO.GUI` opens with the dim mode
(`fade ARMMAIN2.GUI 0 0 128 352 -24`, `blit YESORNO.GUI 0 0 400 100 screen -120 -190`), its full draw showing the file's `Title` and its redraw `You're out!  Continue Watching?`, with no selection box; the click on `No` (392, 254, ticks 380 to 382) plays `BIGBUTTON` (tick 382) and sends
`PLAYERS_LEAVE_GAME` (stamped 383). The stored display list ends at frame 378, before that click. With the option unset and a computer player alive (`ui-watch-notice`) the notice of 4.F.9 opens instead, in frame 333 (tick 330; `steps` 1): `fade ARMMAIN2.GUI 0 0 128 352 -24`, the box's first draw
(`blit MSGBOX.GUI 0 0 372 272 screen -116 -82`, closed by `blit screen 116 82 488 354 SAVE%20UNDER 116 82`) and then the box at (59, 185), 522 by 110, in two lines (the break after `which`) with `OK` at (427, 75); no sound and no command. The click on `OK` (525, 270; ticks 340 to 342) draws it pressed in frame 345
(`BUTTONS0:21`) and closes the box in frame 346 (`blit screen 59 185 581 295 SAVE%20UNDER#2 59 185`, then the side panel redrawn), with no sound. The event also sets the watch flag of the speed page (4.D.4; `ui-watch-speed` has the same game setup as `ui-watch-notice`, with other seeds).

#### 4.G.5 The allies dialog

##### 4.G.5.1 Opening

Opened over a battle by the tab menu's `ALLIES` (`BIGBUTTON`). Modes: dim. The gadgets:

| # | kind | name | x, y | w x h | attribs | active | notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | panel | allies.GUI | 240, 108 | 241 x 339 | 0xcdcd |  | crdefault `OK`; escdefault `OK`; defaultfocus `OK` |
| 1-10 | hotspot | LOGO0..LOGO9 | 10, y 12, 35, 58, 82, 104, 127, 150, 173, 196, 219 | 130 x 20 (first) | 0x0 | 1 | clickable |
| 11 | label | PLAYER0 | 14, 14 | 120 x 15 | 0x1a | 1 |  |
| 12 | label | PLAYER1 | 15, 36 | 120 x 16 | 0x1a | 1 |  |
| 13 | label | PLAYER2 | 16, 60 | 116 x 17 | 0x1a | 1 |  |
| 14 | label | PLAYER3 | 18, 84 | 116 x 15 | 0x1a | 1 |  |
| 15-18 | label | PLAYER5..PLAYER8 | 15, y 129, 152, 176, 200 | 120 x 16 (first) | 0x1a | 1 |  |
| 19 | button | OK | 79, 297 | 96 x 31 | 0x2 | 1 | text `OK` |
| 20 | label | PLAYER4 | 14, 106 | 120 x 15 | 0x1a | 1 |  |
| 21 | label | TEXT | 64, 250 | 106 x 17 | 0x12 | 1 | text `Allied Victory` |
| 22 | button | VICTORY | 69, 268 | 120 x 20 | 0x1 | 1 | text `Off/On`; stages 2 |
| 23 | button | ALLYx | 145, 12 | 38 x 20 | 0x1 | 1 | stages 4 |
| 24 | button | ALLYx | 145, 35 | 38 x 20 | 0x1 | 1 | stages 4 |
| 25 | button | ALLYx | 145, 59 | 38 x 20 | 0x1 | 1 | stages 4 |
| 26 | button | ALLYx | 145, 82 | 38 x 20 | 0x1 | 1 | stages 4 |
| 27 | button | ALLYx | 145, 104 | 38 x 20 | 0x1 | 1 | stages 4 |
| 28 | button | ALLYx | 145, 127 | 38 x 20 | 0x1 | 1 | stages 4 |
| 29 | button | ALLYx | 145, 150 | 38 x 20 | 0x1 | 1 | stages 4 |
| 30 | button | ALLYx | 145, 173 | 38 x 20 | 0x1 | 1 | stages 4 |
| 31 | button | ALLYx | 145, 196 | 38 x 20 | 0x1 | 1 | stages 4 |
| 32 | button | ALLYx | 145, 219 | 38 x 20 | 0x1 | 1 | stages 4 |
| 33 | button | TEAMICONSx | 193, 12 | 38 x 20 | 0x1 | 1 | stages 12 |
| 34 | button | TEAMICONSx | 193, 35 | 38 x 20 | 0x1 | 1 | stages 12 |
| 35 | button | TEAMICONSx | 193, 59 | 38 x 20 | 0x1 | 1 | stages 12 |
| 36 | button | TEAMICONSx | 193, 82 | 38 x 20 | 0x1 | 1 | stages 12 |
| 37 | button | TEAMICONSx | 193, 104 | 38 x 20 | 0x1 | 1 | stages 12 |
| 38 | button | TEAMICONSx | 193, 127 | 38 x 20 | 0x1 | 1 | stages 12 |
| 39 | button | TEAMICONSx | 193, 150 | 38 x 20 | 0x1 | 1 | stages 12 |
| 40 | button | TEAMICONSx | 193, 173 | 38 x 20 | 0x1 | 1 | stages 12 |
| 41 | button | TEAMICONSx | 193, 196 | 38 x 20 | 0x1 | 1 | stages 12 |
| 42 | button | TEAMICONSx | 193, 219 | 38 x 20 | 0x1 | 1 | stages 12 |
| 43 | label | PLAYER9 | 15, 224 | 120 x 14 | 0x1a | 1 |  |

(The ten `ALLYx` and ten `TEAMICONSx` buttons have the file's y of the matching `LOGO<n>` row; `ALLYx` are at x 145,
`TEAMICONSx` at x 193; the names are made `ALLY0` to `ALLY9` and `TEAMICONS0` to `TEAMICONS9` in file order when the
layer opens.)

1. The "allies dialog open" flag of the game's interface is set (cleared when the layer closes).
2. The player list (4.G.5.2) with the local slot included.
3. The ally buttons' stages (4.G.5.3), then the team icons (4.G.2.7, the match is running).
4. `VICTORY`'s stage is L's allied-victory bit; it is grayed when teamSize(team of L) is above 1 (L is not alone) or L's
   watcher flag is set.
5. The keyboard mode is on and one redraw is asked for.

##### 4.G.5.2 The player list (rows)

For slot i from 0 to 9: `PLAYER<i>`, `LOGO<i>`, `ALLY<i>` and `TEAMICONS<i>` are made inactive. Then, with n the number
of rows made so far (0 at first), slot i **qualifies** when: not watcher(i), playing(i), (i is not L, or the list is made
for the control dialog: then L is left out, else L qualifies), when the match is running counted(i), and `color` is not
255. A qualifying slot makes row n:

- `PLAYER<n>` is given the slot's name and made active, then renamed `LIVEPLYR<i>`. (A one-stage button's second stage
  repeats the name; not used here.)
- `ALLY<n>` becomes active only when: slot i is playing, type 3 and not kind 2 (a remote human), counted, and L is
  active, type 1, 2 or 3, still in the match and counted. It is renamed `LIVEALLY<i>`, whether active or not; it is grayed
  when slot i's team equals L's team and is not 5.
- `TEAMICONS<n>` is made active; it is grayed unless slot i is active with type 1 or 2 and the match is not running (so
  grayed in every dialog opened over a battle).
- `LOGO<n>` is active, not clickable, showing frame `color` of `32xlogos` (the hot spot draws it stretched over its
  130 x 20 rectangle by the kit's rule, 4.3.9).
- n goes up.

##### 4.G.5.3 The controls

| Gadget | Sound | Effect |
| --- | --- | --- |
| `LIVEALLY<i>`, slot i playing | `OPTIONS` | L's `allied[i]` is toggled and the alliance set (network/sim: out of scope, G-Gap 3); the chat line ` allied with <name of i>` or ` broke alliance with <name of i>` (translated words) is sent as a message of kind 4 (network: out of scope); the ally buttons' stages are set again (below); the clicked button is redrawn; stays |
| `VICTORY` | `OPTIONS` | stays |
| `OK` | `OPTIONS` | L's allied-victory bit becomes `VICTORY`'s stage; when it changed it is broadcast (out of scope); the layer closes |
| any other | none | stays |

**The ally buttons' stages** (when `ALLIES.GUI` is the top layer): for each slot i other than L that is active, not
watching, type 1, 2 or 3, still in the match and counted, and with `color` not 255: `LIVEALLY<i>`'s stage is
`alliedBy[i]` x 2 + `allied[i]` (of L's record). The changed flag is set.

Cleanup on close: the "allies dialog open" flag is cleared.

#### 4.G.6 The unit restrictions (`RESTRICT2.GUI`)

Opened by `RESTRICTIONS` (4.G.2.8, sound `OPTIONS`). It lists every unit type that may be limited, with a limit that the
host sets for each, and reads and writes lists of limits as files (4.G.7).

| # | kind | name | x, y | w x h | attribs | active | notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | panel | restrict2.GUI | 0, 0 | 640 x 480 | 0xcdcd |  |  |
| 1 | slider | SCROLLSLIDER | 447, 50 | 16 x 399 | 0x2 | 1 | range 400; group 1 |
| 2 | list | PICLIST | 39, 57 | 36 x 385 | 0x1 | 1 | group 1 |
| 3 | button | OK | 480, 381 | 120 x 20 | 0x2 | 1 | text `OK` |
| 4 | button | Cancel | 479, 423 | 120 x 20 | 0x2 | 1 | text `Cancel` |
| 5 | button | Load | 478, 202 | 120 x 20 | 0x2 | 1 | text `Load List` |
| 6 | button | Save | 479, 254 | 120 x 20 | 0x2 | 1 | text `Save List` |
| 7 | list | DESCLIST | 80, 57 | 213 x 387 | 0x1 | 1 | group 1 |
| 8-19 | slider | SLIDER0..SLIDER11 | 293, y 66, 97, 130, 162, 193, 225, 258, 290, 322, 353, 386, 419 | 90 x 16 (first) | 0x1 | 1 | range 106; group 11 |
| 20-31 | label | COUNT0..COUNT11 | 385, y 67, 100, 131, 163, 194, 227, 259, 292, 324, 355, 387, 421 | 50 x 15 (first) | 0x12 | 1 | text `count0` |
| 32 | button | Reset | 479, 306 | 120 x 20 | 0x2 | 1 | text `Reset List` |

(`COUNT<k>` is at the x of the slider plus 92; the sliders' ranges in the file are overridden by the kit's layout: each
slider is 90 wide, becomes 72 wide with a 10 wide knob and the range 58.)

##### 4.G.6.1 The rows

The unit definitions are the files of the listing of `units\*.fbi` (Words, "Reading files"; each file is read whole): the
definition's index is its position in that listing plus 1 (G-Gap 4).
A definition makes a row unless its `norestrict` flag (the FBI key `norestrict`, bit 15 of the definition's second flag
word) is set. The row's text is `<name>\r<side> <metal cost>M  <energy cost>E`: `name` the
FBI key `name` translated through the language table (32 characters), `\r` the character 13, `side` the FBI key `side` translated, `metal cost` the key
`buildcostmetal` and `energy cost` `buildcostenergy` (integers). The rows are sorted by byte-wise, case-sensitive comparison of
the whole text. Each row holds: the definition's index, the limit `max`, `peer flag` (see
below), and the limit `max` when the dialog opened (`old`). A row's initial `max` is the unit sync's limit for the
unit, or 101 when that is -1 ("no limit"; the sync is out of scope: with no network the limit is "none", so 101),
and `peer flag` is the sync's flag (1 when no network).

##### 4.G.6.2 Opening

1. `RESTRICT2.GUI` opens (4.G.1); the per-frame callback of the layer is set (below); the portrait counter is 0.
2. `DESCLIST` (rows made as above) gets the change rule of 4.G.6.5, the grayed bit (0x100, so no selection shading) and the row step 32
   (0x20, so its rows are two-line wrapped texts: the text's carriage return is a line break, 4.3.2 "Wrapped text"). `PICLIST`
   shares its flags and its step; it gets the picture-rows bit with the grayed bit (0x180).
3. The twelve sliders `SLIDER0` to `SLIDER11` get the top 101 and the change rule of 4.G.6.4. `SCROLLSLIDER` is bound with top
   210 and the value 0 with the change rule "set the twelve sliders" (4.G.6.3), which runs once.
4. `DESCLIST` is filled with the n row texts (4.G.1). `PICLIST` is given n picture rows, all empty (zero-sized
   pictures with no pixels).
5. The twelve sliders are set (4.G.6.3).
6. `ENERGYTEXT` and `METALTEXT` are set to the energy and metal cost of the selected row's definition (the layer has no such gadgets: no effect).
7. `Load`, `Save` and `Reset` are grayed when the local slot is not the host.
8. One redraw; the keyboard mode is on.

##### 4.G.6.3 The sliders follow the list

With base = the first shown row of `DESCLIST` and i from 0 to 11 (row base + i; rows past the last have `max` 0 and peer flag
0): `SLIDER<i>`'s value is the row's `max`, or 101 when that is -1; the knob is set from it; the slider is grayed when the
local slot is not the host or the row's `peer flag` is 0; then its change rule runs (4.G.6.4). The rule runs again whenever the
list scrolls (the list's first row changes, by its slider `SCROLLSLIDER`, the keys or the wheel of the kit) and after
each of `Reset` and a load of a list.

##### 4.G.6.4 A slider's change rule

For `SLIDER<n>`: the value v is read (4.G.1); when v is above 100 the text `No Limit` (translated) is shown and the
row's `max` is -1, else the decimal text is shown and `max` is v. `COUNT<n>` gets the text. The unit sync is told
the new limit (network: out of scope). The row's flag byte is (`peer flag` is 0 ? 1 : 0) + (`max` is 0 ? 2 : 0).

**Row flags are drawn:** text rows of `DESCLIST`: a row whose flag byte is exactly 1 is drawn without its first two characters when they are `&G`
(not here) and faded -19, -20, -21 and -22 over the row's rectangle; flag byte 2 or 3 gets no fade (G-Q4). `PICLIST`'s rows: each row k from the first shown row, while
its top is above the list's bottom edge and rows remain, at yy = list top + 2 + step x (k - first row), with step 32: the row's
picture is one `quad` onto (left + 2, yy), (right, yy), (right, yy + 31), (left + 2, yy + 31) from the source rectangle
(1, 1)-(w - 1, h - 1) of the picture, when the row has pixels; then, for flag bit 0: `fade` -20 over the
quad's rectangle; else for flag bit 1: four `line` items in C[12], (x0 + 1, y1 - 1)-(x1 - 2, y0 + 1),
(x0 + 2, y1 - 1)-(x1 - 1, y0 + 1), (x0 + 1, y0 + 2)-(x1 - 1, y1 - 2), (x0 + 2, y0 + 2)-(x1 - 2, y1 - 2), the
rectangle's left, top, right and bottom the quad's corners x0, y0, x1, y1 (a cross through the portrait). No row is shaded as selected
(grayed list).

##### 4.G.6.5 Portraits and the selected row

- Each time the menu tick is above the room's portrait clock, the clock becomes tick + 2 and **one portrait is loaded**: the
  next row index r (starting at 0, counting rows in the sorted order up to the number of definitions): when the row's definition
  is not `norestrict` (every row's is), the PCX `unitpics/<unitname>.PCX` is loaded (a missing file is no error);
  the picture is stored as the next unused picture row of `PICLIST` (G-Q3); a file that loads gives a picture row of the file's size, a missing one a row 36 wide (the list's
  width) and 32 high with no pixels. The changed flag is set.
- **The selected row's costs** (the list's change rule): `ENERGYTEXT` and `METALTEXT` are set (no such gadgets in this layer).
- **Network changes** (out of scope): a limit changed by another player updates the row's `peer flag` and `max`, the sliders and the flags.

##### 4.G.6.6 The controls

| Gadget | Sound | Effect |
| --- | --- | --- |
| `Load` (host only) | `OPTIONS` | the load list dialog opens (4.G.7); stays |
| `Save` (host only) | `OPTIONS` | the save list dialog opens (4.G.7); stays |
| `Reset` (host only) | `OPTIONS` | every row's `max` becomes 0 when its definition's `wacky` flag (bit 16 of the second flag word) is set, else 100 (G-Q5); the unit sync gets the changed limits (out of scope); the sliders are set (4.G.6.3); changed; stays |
| `OK` | `OPTIONS` | the layer closes |
| `Cancel` | `PREVIOUS` | the unit sync gets each limit as it was when the dialog opened (network: out of scope); the layer closes (G-Q6) |
| `SLIDER<n>` and `SCROLLSLIDER` | none | the kit's slider |

Cleanup on close: the portraits, rows and lists are freed. When the local slot is the host, each row's unit is
disallowed in the unit sync when its `max` is 0 and allowed otherwise (network: out of scope).

What the dialog prepares: the per-unit limits (-1 none, 0 to 100) and the allowed set; no field of `PresentationMatch` carries them (G-Gap 2).

#### 4.G.7 The limit lists: the save and load dialogs

Both are opened from `RESTRICT2.GUI` (4.G.6.6), the layer below, and operate on the saved lists in the directory
`SAVEGAME` (relative to the game directory), files `SAVEGAME\<name>.LST`. The file names of the directory are listed
with `SAVEGAME\*.LST` (the listing of Words, "Reading files"), sorted by the
files' write time, newest first, ties in the listing's order (the write time is the record's field at offset 12, Words, "Reading files"; a file in an archive has 0). The list rows are the file names with the text from the last `.` on cut off.

##### 4.G.7.1 The save dialog (`SAVELIST.GUI`)

| # | kind | name | x, y | w x h | attribs | active | notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | panel | LoadList.GUI | 81, 27 | 494 x 420 | 0xcdcd |  | crdefault `LOAD` |
| 1 | list | GAMES | 65, 71 | 242 x 170 | 0x1 | 1 | group 1 |
| 2 | button | LOAD | 353, 325 | 96 x 20 | 0x2 | 1 | text `OK` |
| 3 | button | CANCEL | 353, 360 | 96 x 20 | 0x2 | 1 | text `Cancel` |
| 4 | slider | SLIDER | 317, 63 | 16 x 184 | 0x2 | 1 | range 178; group 1 |
| 5 | text | GAMENAME | 111, 275 | 230 x 20 | 0x0 | 1 | text `Name Of List To Save`; maxchars 20 |
| 6 | button | DELETE | 368, 208 | 96 x 20 | 0x2 | 1 | text `Delete List` |

Opening: the directory `SAVEGAME` is not made (writing is not available to the module: G-Gap 4); `GAMES` is filled with the rows (when there are none:
`DELETE` is inactive and the list is empty); `GAMES`' change rule is "copy the selected row's text to `GAMENAME`" (empty when
none); `GAMENAME` gets the bit 2 (only letters, digits, `_`, space and `'`), its text is the selected row's, it takes the
keyboard focus; the labels get the shadow bit; the gadget `LoadGame` is made inactive (no such gadget); key commands
turn on; the keyboard mode is on; one redraw.

| Gadget | Sound | Effect |
| --- | --- | --- |
| `GAMES`, `LOAD` (`OK`) or `GAMENAME` (Enter) | `OPTIONS` | the limit list is **not written** (not available to the module: G-Gap 4; the file of 4.G.7.3 is not created); the layer closes |
| `DELETE` | `SMLBUTTON` | no file is deleted (not available to the module: G-Gap 4); the list is refilled (selected row 0) from the listing, so it is unchanged; `GAMENAME` takes the first row's text; stays. |
| `CANCEL` | `PREVIOUS` | the layer closes |
| any other | none | stays |

Cleanup: the lists are freed, the "descriptions" flag is cleared.

##### 4.G.7.2 The load dialog (`LOADLIST.GUI`)

| # | kind | name | x, y | w x h | attribs | active | notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | panel | LoadList.GUI | 81, 27 | 494 x 420 | 0xcdcd |  | crdefault `LOAD` |
| 1 | list | GAMES | 86, 82 | 242 x 170 | 0x1 | 1 | group 1 |
| 2 | button | LOAD | 353, 325 | 96 x 20 | 0x2 | 1 | text `OK` |
| 3 | button | CANCEL | 353, 360 | 96 x 20 | 0x2 | 1 | text `Cancel` |
| 4 | slider | SLIDER | 339, 76 | 16 x 183 | 0x2 | 1 | range 178; group 1 |
| 5 | text | GAMENAME | 111, 275 | 230 x 20 | 0x0 | 1 | text `Name Of List To Save`; maxchars 20 |
| 6 | button | DELETE | 368, 208 | 96 x 20 | 0x2 | 1 | text `Delete Game` |

Opening: the list is read as above; when there is no file the layer just opened is closed and the message box `There are no saved lists to choose from` (width 320)
opens. Otherwise `GAMES` is filled, `DELETE` and `GAMENAME` are inactive, the change rule is as the save dialog's, the
gadget `SaveGame` is made inactive (none), key commands on, keyboard mode on, one redraw; "list dialog open" is noted.

| Gadget | Sound | Effect |
| --- | --- | --- |
| `GAMES` or `LOAD` | `OPTIONS` | the list file `SAVEGAME\<selected row's file name>` is read (4.G.7.3), which sets the `max` of the matching rows; the rows' sliders of the restrictions dialog are set again (4.G.6.3); the layer closes |
| `CANCEL` | `PREVIOUS` | the layer closes |
| any other | none | stays |

##### 4.G.7.3 The list file

Little-endian 32-bit integers. The file is read whole (Words, "Reading files"). A file holds: a count c = (number of definitions - 1), then for each definition index
k = 1 to c, when a row holds it: its unit checksum (below) and its `max` (-1 none, or 0 to 100; 101 when never touched).
A definition without a row (`norestrict`) has no record, so a file may have fewer records than its
count says. The module never writes the file (not available to the module: G-Gap 4); it reads it so: the count, then that many pairs (checksum, value): for each pair, the definition with that
checksum is found (indices 1 up) and its row's `max` set to the value; pairs that match no definition, and a missing
file's reads (past the end), change nothing. The unit checksum of a definition is the checksum of 4.G.2.6 over the
whole bytes of its `.fbi` file (an override file `units/<name>.OVR` is a saved-game bank, whose calls are not available to the
module: the module never reads one, G-Gap 4).

#### 4.G.8 The saved game screens and the scenarios that save and load

The F2 options menu's `SAVEGAME` and `LOADGAME` (the interface spec, section 4.8.2), the campaign menu and the end-of-game screens open
`LOADGAME.GUI` (their code is counted to the `game` subsystem, but they are screens). They share one layer.

| # | kind | name | x, y | w x h | attribs | active | notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | panel | HEADER | 81, 27 | 494 x 420 | 0xcdcd |  | crdefault `LOAD` |
| 1 | list | GAMES | 65, 71 | 242 x 176 | 0x1 | 1 | group 1 |
| 2 | button | LOAD | 353, 324 | 96 x 20 | 0x2 | 1 | text `OK` |
| 3 | button | CANCEL | 353, 359 | 96 x 20 | 0x2 | 1 | text `Cancel` |
| 4 | slider | SLIDER | 317, 63 | 16 x 184 | 0x2 | 1 | range 178; group 1 |
| 5 | text | GAMENAME | 111, 275 | 230 x 20 | 0x0 | 1 | text `Name Of Game to Load`; maxchars 20 |
| 6 | label | GAMETYPE | 162, 315 | 147 x 15 | 0x21 | 1 | text `Game type:` |
| 7 | label | MISSION | 162, 346 | 157 x 18 | 0x21 | 1 | text `Mission/Map:` |
| 8 | label | TIME | 162, 378 | 155 x 15 | 0x21 | 1 | text `Time elapsed:` |
| 9 | label | SIDE | 162, 330 | 157 x 18 | 0x21 | 1 | text `text` |
| 10 | hotspot | RADAR | 348, 71 | 121 x 113 | 0x402 | 1 | clickable |
| 11 | label | DIFF | 162, 362 | 155 x 16 | 0x21 | 1 | text `Difficulty` |
| 12 | button | DELETE | 367, 207 | 96 x 20 | 0x2 | 1 | text `Delete Game` |
| 13 | picture | SaveGame | 48, 17 | 56 x 12 | 0x2 | 1 |  |

**The list.** The directory is `SAVEGAME`, the files `SAVEGAME\*.SAV`, listed newest first (4.G.7). A saved game holds a summary (its description and the items below) in a bank that only the bank calls read; those calls are not available to the module, and
the kit gives no byte layout of the file (G-Gap 4). The module therefore reads no summary, so no file is left in the list. A load opens the message box `There are no saved games to choose from` (width 320) and closes the layer; a save
shows an empty list with `DELETE` inactive. The rest of this section describes the screen for a list that has rows (**Unrecorded**: the module has none).

**What the selected row shows** (the list's change rule and at opening): when a row is selected and the summary opens: `GAMENAME` the description; the
`RADAR` hot spot the picture of the summary's box `Radar Image` (active when it loads); `GAMETYPE`: with `Players` the
item of that name: when it is 0 the text `???`; else `Single` when item `Gametype` is 1, else `Skirmish (<Players> players)`; `MISSION`:
item `Mission` for game type 1, else item `Map`; `TIME`: item `Game Time` as `%02d:%02d:%02d` (t divided by 108000, t divided by 1800 mod 60, t divided by 30 mod 60);
`SIDE`: the name of the side whose index is item `Side`, in the order of the side list of `gamedata/sidedata.tdf`
(`???` when no list); `DIFF`: `Easy`, `Medium` or `Hard` by item `Difficulty`. When nothing is selected or the summary is
missing: `GAMENAME`, `SIDE`, `DIFF`, `MISSION`, `GAMETYPE` and `TIME` are empty (`RADAR` as it was). The texts are translated; `CAMPAIGN` and `CAMPTEXT` are gadgets
of other layers (none here).

**Load**: modes dim, centred, no background, picture `DLOADGAME2`; `SaveGame` made inactive; `DELETE` and
`GAMENAME` inactive. `LOAD`/`GAMES`: the file's item `Gametype` must be 1 or 2, else the message box `Invalid savegame file`
(width 320) opens and the layer stays; the same message opens when the file cannot be opened, its `Mission` item is missing or empty, or the mission fails to load. Otherwise: sound `SMLBUTTON`; the match is loaded from the file (the menus are
left, the loading screen runs): **no output of the interface can ask for this** (the kit says a load from the menus is
not a call: G-Gap 6). `CANCEL`: `PREVIOUS`, closes.

**Save**: modes dim, no background, picture `DSAVEGAME2`; `GAMENAME` only letters, digits, `_`, space and `'`, takes the focus; `SaveGame` (the title picture
of `anims/loadgame.gaf`) stays visible; key commands on. `GAMES`, `LOAD` or `GAMENAME` (Enter): `SMLBUTTON`; with a non-empty name no game is written (not available to the module: G-Gaps 4 and 6); the layer closes. `DELETE`: `SMALLBUTTON`, no file is deleted (not available to the module: G-Gap 4), the list is shown again,
the texts are refreshed; stays. `CANCEL`: `PREVIOUS`, closes.

**The scenarios.** `save-midgame`, `save-targets` and `save-camera` have a `save` line (at tick 900, 150 and 100): the harness writes `savegame\harness.sav` after the
step of a tick; `load-midgame`, `load-targets`, `load-camera` and `load-input` have a `load` line (`save-midgame`, `save-targets`, `save-camera` and `save-camera`): the run starts the match from that file "as the
game's load screen does" (`kit:docs/scenario-format.md`, section 5). `load-input` also has `input` lines (the F2 key, a click on the in-game options menu's Resume, a mouse move), which the in-game interface takes in the frames after the load. None opens a layer of this area: the display lists of
the seven have only the three frames of the loading screen with no view (frames 1 to 3: 1, 6 and 4 items in each `save-*`,
1, 5 and 4 in each `load-*`; the frontend spec's loading screen, whose frame 2 in a `load-*` draws the picture `bitmaps\loadgame2bg.PCX`, 4.A.6.2) and then the battle frames; no item names
`LOADGAME.GUI`, `SAVELIST.GUI` or `LOADLIST.GUI`. The stored saves are in `kit:reference/saves/` (`save-midgame.sav`, 21116 bytes; `save-targets.sav`,
20922 bytes; `save-camera.sav`, 20004 bytes); their format is not specified by the kit.

**What these scenarios reach of 4.G.7 and 4.G.8.** None: no stored scenario opens `LOADGAME.GUI`, the save or load dialog of the limit lists or the saved-game list, so every
rule of 4.G.7 and 4.G.8 (the lists of `SAVEGAME\*.LST` and `SAVEGAME\*.SAV`, the sorting by write time, the summary texts, the messages `Invalid savegame file` and `There are no saved games to choose from`, the save and the delete) is Unrecorded. What the seven scenarios reach is outside the screens: a session that starts in a saved game is a match session, and its frames 2 and 3 are the loading frames of 4.A.6, where the last radar snapshot of the load's frame carries the restored units (section 2, "What the frontend reads").

#### 4.G.9 Screens the game never opens

The module has no screen for these (nothing in the game opens them): the logo
selection dialog (`LOGOSEL.GUI`), the display-mode dialog, the end-of-multiplayer screen (`ENDMULTI.GUI`, picture
`Mission02WinBW`, its `RESULT` label `Victory` or `Failure`, its `OK` button playing `BIGBUTTON`), the stand-alone map
viewer opener, the copy of the save-name field, the swap of two slots and the team tests and the team cycle that no screen asks for. The room's own `LOGO<i>` click (4.G.2.8) is the logo change the room offers.

## 5. Exactness

### A The frame, the main menu and the loading screen

- **View stream.** One draw: `state := state * 214013 + 2531011` (mod 2^32), value `(state >> 16) & 0x7fff` (0 to 32767), the battle spec's 4.D.2. The stream is seeded once with `viewSeed` and continues across the menus, the match and the next menus; the module counts every draw (`View`'s count is the total).
- **The view-stream draws of this part**, all of them:
  - the menu sparks, in each step of 4.A.4.1: an active spark draws once when it takes a new direction, an inactive spark twice, or four times when it becomes active;
  - the mission briefing: two draws at its opening (4.B.6.2, step 5) and two on each frame in which the wind countdown reaches 0 or below (4.B.8.1, step 1);
  - a match that the menus started: up to two draws (4.A.6.4).

  No other rule of this spec draws.
- **Sparks.** Arithmetic of 4.A.4.1: x and y signed 16 bits; dx and dy signed 8 bits (only -3, 0, 3 occur); life and fuel unsigned 8 bits, `life := life - 1` and `life := (draw + 1) mod 256` wrap in 8 bits; `draw mod 640` and `draw mod 220` of a non-negative value; `D[p] AND 15` and `0xaa` are palette indices of the backdrop's palette.
- **Text.** Width of a string = sum of the glyph frames' widths of the font's first entry (`anims/hattfont12.gaf` or `hattfont11.gaf`), a glyph's y offset = its file offset - height of frame 73; label x = 320 - trunc(width in `hattfont12` / 2).
- **Pixels items.** The decodes': 4.A.5.1; hashes are HB of the picture's bytes, row by row.
- **Palette bytes.** 4.A.1.5.

### B The single player menu, the campaign screens and the mission briefing

- **Widths.** Pixel positions are 16-bit signed in the layer; the wind, the gravity and the mission indices are signed 32-bit. `floor` of a negative quotient does not occur in 4.B.2.3 (all operands are non-negative); the planet's centring divides non-negative integers.
- **Menu tick** T: 99 times (the frame's number (from 1) minus 1) divided by 100, rounded down (unsigned 32-bit); all comparisons with T are on 32-bit values; the panorama's next tick starts at 0 and its test is signed (`next < T`), T being below 2^31.
- **Draws of the view stream** (4.D.2): the briefing makes 2 draws at its opening (4.B.6.2 step 5, in order: the wind, then the countdown) and **2 draws on each frame the countdown reaches 0 or below** (4.B.8.1 step 1, in order: the wind step, then the countdown). No other rule of this chapter draws. The draws are counted in `interface.View` as 4.D.2 says.
- **Draw scalings.** All of them are `draw mod k` on the non-negative draw: `mod |max - min + 1|` (32-bit signed operands, 4.B.6.2), `mod 64`, `mod 5`, `mod 63`. They are not `scale(n)`.
- **Gravity text:** the double product `gravity x 0.008928571428571428` printed with `%.1f`; `1/112` is that constant to the double's precision.
- **Blink words:** single-precision float arithmetic: `float(30) x PA + float(T)`; the comparison `next < float(T)` in single precision. T above 2^24 loses precision (not reached).
- **List rows:** a row is a NUL-terminated string; the sorted names, the campaign list and the mission names are lists of such strings; `Campaign`'s selected row text is the name used (4.B.5.8).
- **Panel and list geometry of the any-mission variant** in 4.B.5.3 step 3 are set before the layout; with the common archive's `SLIDERS` entry the two vertical sliders of 15 by 48 and 15 by 74 take the width of frame 0 and are shortened by 2 x the height of frame 6 (4.3.8); that is the kit's rule, not this chapter's.
- **The Core rule's unconditional parts** and the Arm rule's differ only in the campaign list refill of the simplified layout (4.B.5.6), which no reachable path hits.
- **The first gadget of the keyboard's order at the opening of the new game screen** (4.B.5.3 step 4): the keyboard's order sorts the gadgets it reaches by the 32-bit integer key x + 5000 y, least first, and the box goes round the first: `Arm` 209 + 5000 x 250 = 1,250,209, then `Core` 1,250,456, `Difficulty` 1,635,461, `PrevMenu` 1,860,461, `Start` 2,080,486; the box's rectangle is the gadget's after layout, 209 to 304 by 250 to 269 (the picture of `BUTTONS0:12` is 96 by 20), grown by k = 1 to 6 on each side: the item's area runs from (209 - k, 250 - k) to (305 + k, 270 + k) and its rectangle to (304 + k, 269 + k).
- **The lists of the any-mission variant** (4.B.5.3 step 3): `Campaign` (34, 308), 318 by 48, three rows at y 310 + 15 i; `Missions` (34, 386), 318 by 62 (**not** 48), four rows at y 388 + 15 i; a row is drawn when its glyph rows end inside the rectangle (row 3 ends at 446 below 448).
- **MOREBAR** (4.B.7.2): x = 47 + floor(370 / 2) - floor(W / 2) in signed integers with W the width of the string in the small GAF font (hattfont11: `M` 7, `O` 6, `R` 6, `E` 5, `.` 3), y = 437; the `text` item's area is (x, 437) to (x + w, 437 + 11) with w the width of the string in `smlfont` (36 for `MORE...`).
- **The two rules of the briefing** (4.B.8, menu tick T = floor(99 (frame - 1) / 100)): the planet's sequence has the frames-left counter 3 at the opening (every stock `...Rotate` frame lasts 3) and steps once per frame (`left < 2`: next index, `left := 3`; else `left := left - 1`); the panorama's scroll goes up when `next < T` and then `next := T + 2`, so by 1 every 3 ticks; its frame index (T div 3) mod 4 and the planet's index reach the kit's draw **one frame later**. The hot spots' frame offsets are set to 0 by the rules (persistent for the layer's life), the scroll and `next` are the session's (4.B.8.1). All of these were recomputed over frames 98 to 158 of `frontend-endmission` and equal the stored list.
- **The wind countdown** (4.B.6.2 step 5, 4.B.8.1 step 1): the opening's `d2 mod 64` is 60 in `frontend-endmission`: the rule of frame 98 makes it 59, that of frame 98 + k - 1 makes it 60 - k, so it reaches 0 at the rule of frame 157, which changes the wind (1997 to 1998, `d1 mod 5` being 3) and draws the next two numbers of the view stream.
- **Blink words** (4.B.7.3): `next = float(30) x PA + float(T)` with T the frame's tick, constant while a briefing is open (0 before a match, 30 in the briefing after the match of `frontend-endmission`): the word is added at that tick, so its next toggle is above T and no word leaves phase 0.
- **Item counts** of the frames recorded in `frontend-endmission` (without the cursor line): frame 56, 527 (1 + 61 + 16 + 224 + 1 + 224); frames 57 to 95, 225; frame 96, 232 (the pressed `Start`: 7 items more); frame 97, 273; frame 98, 97 (1 + 43 + 1 + 43 + 9); frames 99 to 157, 53; frame 158, 60; frame 159, 52; frame 160, 2; frame 161, 7; frame 162, 4; the briefing after the match (key commands off, 4.B.6.3): frame 325, 35; frame 326, 85 (1 + 37 + 1 + 37 + 9); frames 327 to 342, 10; frame 343, 20; frame 344, 12.

### C The skirmish screen, the map selector and the match setup

- **5.C.1 Rows**: `step = trunc(200 / N)`, `y0 = trunc((180 - (N - 1) * step) / 2) + 79`, in 32-bit signed integers. For N = 3 to 10, the `y` of slot `i`: 
  N 3: 103, 169, 235; 4: 94, 144, 194, 244; 5: 89, 129, 169, 209, 249; 6: 86, 119, 152, 185, 218, 251; 7: 85, 113, 141, 169, 197, 225, 253; 8: 81, 106, 131, 156, 181, 206, 231, 256; 9: 81, 103, 125, 147, 169, 191, 213, 235, 257; 10: 79, 99, ..., 259 (step 20).
- **5.C.2 Texts**: a button's text is drawn by the kit (4.3.7: centred in the rectangle of the gadget at its file or frame size; the quick key's underline in C[2], or C[0] when pressed). For the rows the rectangle
  is that of the table (45 by 112; 286 by 46; ...), e.g. `Start` G (502, 430) to (597, 460): `x = floor((597 - 37 - 502) / 2) + 502 + 1` = 532, y = `floor((460 - 14 - 430) / 2) + 430` = 438, width of `Start` 37.
  A `Metal<i>` text is the value's decimal digits (a `-` first for a negative value, not reachable).
- **5.C.3 Metal and energy**: 32-bit signed. Left (mode 1): `v = min(v + 500, 10000)`, then `if v == 700 then v = 500`. Right (mode 2): `v = max(v - 500, 200)`. From 1000: left 1500, 2000, ..., 10000 (then stays); right 500, 200 (stays),
  then left from 200: 700, which becomes 500, then 1000 (500 + 500). The values reachable by clicks from 1000 are 200 and the multiples of 500 from 500 to 10000; other values can only come from the stored settings.
- **5.C.4 The map list**: the comparison of 4.C.5 folds both bytes from `A`-`Z` to `a`-`z` (no other change, no locale) and compares them as unsigned; the first difference decides, a prefix is smaller.
- **5.C.5 The list and slider numbers**: 4.C.5 (all by 32-bit integer truncation; `knob = trunc(q * (h - 3))` with `q` the double-precision quotient `V / n` taken first (a real number, as 4.C.5 says): 0.1212... * 180 = 21.8 to 21;
  knob position = `trunc(range * first / largest first row)` in double precision: 21.93 to 21).
- **5.C.6 The picture**: 4.C.6's formula. The products are below 2^31 (`MH * 252` is below 2^23 for 1000-cell maps). The `>> 16` of non-negative values. Only rows `0..123` and columns `0..123` of the 125 by 125 picture are drawn (C-Q2).
- **5.C.7 The schema's count of `StartPos`**: a sub-section counts when `specialwhat` begins with the eight characters `StartPos`, case-insensitive.
- **5.C.8 Wrapped labels**: the kit's wrap (interface spec 4.3.2) with M = the label's width: the width tried at a break byte leaves that byte out, so a space that follows a word which fits never makes the line too wide (the `Weak` line of 4.C.5 is 234 wide against M 235); a line that is too wide ends at the previous break byte, which is not part of it, and the next line starts after it; the next line is LH + 2 lower (14 for the small font whose LH is 12).

### D The options screens, the settings and the help, briefing and game settings dialogs

- **Knob from a value** (every slider of this chapter): the interface spec 4.8.6 rule. With `top` the page's maximum, `R` the slider's range after the kit's layout and `v` the value limited to `top`:
  `f = single(single(v × (R - 1)) × recip)`, `recip` the single nearest to `1 / top` (so 0.015625 exactly for 64, 0.05 for 20), the knob is the integer part of `f`, plus 1 when `f` is not a whole number. The screen size slider
  uses `single(single(i / top) × (R - 1))` instead (i the index of the size), then the same.
- **Value from a knob**: `trunc(single(single(knob / (R - 1)) × top))`, 0 when `R` is 1 or less.
- **Range of a horizontal slider** after the kit's layout (interface spec 4.3.8) with the common archive's `SLIDERS` entry: the bar is the file's width minus 18 (two end buttons of 9, frames 16 and 18), the knob is 10 wide (frame 15), `R` = file width - 18 - 10 - 4. So
  `R` is 89 for the 121-wide sliders of the frontend pages (`GAME`, `SCREEN`, `TXTSCROL`, `MAXLINES`, `FXVOL`, `MUSICVOL`, `VIDSLDR`), 90 for `GAMMA` (122 wide) and 88 for the 120-wide in-game sliders (`SPEEDSRT.GUI`'s four, `VISUALRT.GUI`'s `GAMMA`); in a match
  `FXVOL` (122 wide) has 90 and `MUSICVOL` (121) 89. `SELVMODE.GUI`'s `VIDSLDR` (162 wide) would have 130.
- **Default knobs.** frontend: `GAME` 42, `SCREEN` 44, `TXTSCROL` 44, `MAXLINES` 30, `FXVOL` 38, `MUSICVOL` 44, `GAMMA` 54. In a match: `GAME`, `SCREEN`, `TXTSCROL`, `MAXLINES` of the speed page 42, 43, 44, 30; `FXVOL` 38, `MUSICVOL` 44, `GAMMA` 53.
- **Round trip.** For every `top` of this chapter (up to 65) and every value from 0 to `top`, the value read back from the knob of the value is the value (`R - 1` is at least `top`). So the change rules the opening runs change no value: only the game speed 21, which the
  game speed rule limits to 20.
- **Message lines text.** The counter label of the message lines shows `None` for 0 and the decimal number otherwise; the text scroll counter `<n> secs`. (No gadget shows them, 4.D.4; kept for a file that has one.)
- **View-centred panel** (the interface spec's table): x = (640 - 128 - w) / 2 + 128 and y = (480 - h) / 2, integer halves. `EXITMENU` 150 by 155 gives (309, 162), `HELP` (138, 30), `GAMEOPTIONS` (249, 64), `RESTART` (258, 129).
- **Float widths.** All the arithmetic above is on singles; the module has no double in this chapter.
- **Sound gates.** Every `Play`, `Loop` and `PlayFile` here goes through the sound spec's gates (effects volume above 0 and sound mode above 0), so a sound made while the mode is 0 is not asked for; `StopAll` is not gated.
- **The tiling of a merged page's full draw** (4.D.3, "A page's opening"): 80 `BackTile` sprites of 64 by 64, row by row; column `c` (0 to 9) at x = 64 c, row `r` (0 to 7) at y = 64 r for r below 7 and 416 for r = 7 (a tile past the bottom edge is moved up to end on it); the frame is `b + k`, with `b` = 0, 3, 6 for the first, the middle and the last row and `k` = 0, 1, 2 for the first, the middle and the last column. The sprite's box is the tile's rectangle cut to the layer.
- **The music page's values** (4.D.5): what the page shows, the update's comparison and the clicks are exact integer rules over the selected track, the current track, the locked track, the play order and the categories; example 7.D.3 recomputes every frame of `frontend-menu-settings` from them. `TRACKTYPE`'s stage is the category modulo 5 after a click, the stage buttons' text is by stage, and a category is not changed by any other rule than the click and the restore of 4.D.6 (shifted by one track, D-Q4).
- **The panel's frames** (4.D.3): the item counts of 7.D.4 are sums of the parts named there: the opener's blits, 81 items for a full draw of the panel (75 of the eight buttons and 6 rings of the selection box), 82 for its redraw and for the save-under's blit with its full draw, 216 for the merged music page's save-under blit with its full draw (the 80 tiles included) and 137 or 132 for its redraw with the backing picture's blit.

### E The multiplayer menus: connecting, choosing and creating a game

### The message box (shared)

`MSGBOX.GUI` is opened with
the dim mode. The text is translated and wrapped to the given width in the large font (explicit line feeds break lines; a line
ends at the last space before the word that would pass the width). One `TEXT` label is added for each line: x 0, y 20 for the first
and each next one the line step of 4.F.9 lower (the height of the display's current FNT font plus 5), width
the panel width, height 15, centred (attribs 2), `colorf` 15 (light row 15, which the full draw that follows the adding makes 0: the glyphs are plain `sprite` items, 4.F.9). The panel's width is the widest line's width + 20 (all uses here pass
"fit the text"), its height `25 * lines + h(OK) + 40` (h(OK) the height of `OK` after layout), and it is centred on the screen:
`x = (640 - width) / 2`, `y = (480 - height) / 2` (division toward zero). With `OK` shown it is placed at
`x = width - w(OK) - 15`, `y = height - h(OK) - 15`, and it is the Enter and the Escape gadget; without it `OK` is inactive and
the box stays until the module closes it. Keyboard mode is on, the layer is redrawn and the kit's update runs once.

### The game list rows

Each entry of the game list has: a game name (up to 16 characters), a map name (the next 15 characters of the 32-byte name field;
trailing spaces trimmed), `players` (0 to 15, 4 bits), `players maximum` (an integer), a flags word F, a version word V (only its low
byte V8 is used), and the 16-bit values `memory`, `metal`, `energy`, `pingLimit` and the 2-bit `mode`. Flags: `lock` is bit 15 of
F, `playing` bit 4, the watch bit 7, `black` bit 8, `nocmd` bit 9, `mode` bits 11 and 12. The strings (the map column, status, commander, map seen and line of sight go through the
translation; the game name and players columns and the numbers do not):

| Column (list) | String |
| --- | --- |
| game name (`GAMENAME`) | the first 16 characters of the name field, cut |
| players (`PLAYERS`) | `players` `/` `players maximum`, as `%d/%d` |
| map (`MAPNAME`) | the 15 characters, trailing spaces trimmed; when the game's preferred language is set and is not `english` (case-insensitive), the trimmed text is lowered to lower case and translated, and the result is cut to 127 characters (E-G7) |
| status (`STATUS`) | when V8 >= 3: `Lock` when `lock`, else `Play` when `playing`, else `Open`; when V8 < 3: `VER!` |
| metal (`METAL`) | `metal * 100` as `%d` (an int) |
| energy (`ENERGY`) | `energy * 100` as `%d` |
| ping (`PING`) | `pingLimit` as `%d` |
| commander (`COMMANDER`) | `mode` 0: `No`; 1: `Yes`; 2 or 3: `DM` |
| map seen (`FULLMAP`) | `black`: `Blk`, else `Gray` |
| line of sight (`LOS`) | `nocmd`: `No`, else `Yes` |

The `memory` value is formatted as `%d` into an eleventh column that no list shows.

The two enabling rules of 4.E.7 are exact: the grayed bit of `JOINGAME` is `L or P or (V8 < 3) or (n = 0)` and of `WATCH` that or
`not W`, with L, P, W the bits 15, 4 and 7 of F.

### Accounts and numbers

An account is a record of 258 bytes: a name of 129 bytes, then a number of 129 bytes (each a C string); the stored blob
`MODEMNUMBERS` is 20 records, 5160 bytes. The names of the list are the 20 names, each followed by a 0 byte, in a 2560-byte buffer.
The list rows `UNUSED` of an empty store are the English text as spelled.

### Texts and maxima

| Input | File's `maxchars` | Set by the handlers |
| --- | --- | --- |
| `NEWMULTI.GUI` `GAMENAME` | 63 | 16 |
| `NEWMULTI.GUI` `NICKNAME` | 10 | 16 |
| `NEWMULTI.GUI` `PASSWORD` | 10 | 10 |
| `SELGAME.GUI` `NICKNAME`, `PASSWORD` | 63 | 10 |
| `TCP.GUI` `ADDRESS` | 63 | none |
| `MODEM.GUI` `NAME`, `NUMBER` | 63 | none |

The stored strings are read from the settings with these sizes: `Nickname` and `Game Name` 17 bytes (16 characters), `Password` 11
bytes (10 characters). A password copied from a screen is at most 10 characters.

### The provider buttons

The `j`-th added service button has `y = y0 + j * (h + 1)` with `y0` and `h` read from `SERVICEX` in `SELPROV.GUI` (`ypos`,
`height`), and its other fields those of `SERVICEX`. In the stock file that is 221 + 21 j, x 81, 321 by 20.

### F The end of a game, and the generic dialogs of the frontend

- The end clock T(f) = floor(33 × (f − 1) × 30 / 1000), 32-bit unsigned.
- The score: t = trunc(floor(tick / 60) × timemul), k = trunc(kills × killmul), the products exact (single × single, truncated toward zero),
  the sum a 32-bit signed integer, below 0 → 0. `kills` is the 16-bit signed value.
- The energy and metal totals: double to 32-bit signed, truncated toward zero.
- A bar grows at most once for each value of T: the second update of a frame grows no bar that the first grew (recorded: a growing bar steps in every second frame, 4.F.7).
- A column of bars starts when the deadline is **below** T; the deadline is set to T + 10 at each start, so two starts are at least 11 ticks apart (recorded: frames 334, 345, ..., 400 of `frontend-endgame`; 261, 272, 283, 294, 306 and 317, then 349, 360, 371, 382 and 393 of `frontend-endmission`, where the end clock's repeat at frame 302 puts 306 and not 305 after 294).
- The comparisons with T are all strict except one: a screen fade step is made when the next fade time is **below** T, a bar steps when T is **above** its next time, a column starts when the deadline is **below** T, the glamour screen accepts a key when its deadline is **below** T; a palette-fade step is made when the next fade time is **at or below** T.
- The progress bar's 12 or more items, the layer's target name (`ENDMSN.GUI`, then `screen`) and the gadget order of the layer decide the order of a frame's items (4.F.7).
- The bar's step: the single 0.06666667 times the target (as a single), the product rounded to single, at least 1.0f; the growth adds
  trunc(step); a 32-bit integer.
- The bar's width: trunc(value / total × 63) in double precision (the interface spec 4.3.9 rule), at most 63 for value at most total.
- Divisions in the layout are integer divisions toward zero; the panel position and size are stored as 16-bit signed values.
- The fade level: n − 29 (a 32-bit signed integer), for n from 10 down to 1.
- The palette fade's amount is the same at each step: G / 5 with G the goal's unsigned byte, the division toward zero, then at least 1 for a nonzero G; each step adds it and stops at G. The hashes of the steps (4.F.6) are the display log's `HB` of the 1024 bytes
  (red, green, blue, 0 for each entry); the step count is the largest ceil(G / amount) over the bytes (a byte below 10 needs as many steps as its value, a byte from 10 up at most seven: eight for the picture of `frontend-endmission`, whose smallest nonzero byte is 8 and which has no 9).
- A palette-fade frame whose current palette is not the goal at its start sets the deadline T + 30, the frame that reaches the goal included (frame 226, T 222: the deadline 252; the first frame with it below T is frame 257, T 253).
- The frame an `input <tick>.<n>` of a run with `after_end` is made in is the ENDED frame's number plus n (frame 197 for `30.5`, frame 322 for `30.130` of `frontend-endmission`, whose ENDED frame is 192).

### G The multiplayer battle room, its dialogs, the unit restrictions and the saved-game screens

- Panel positions: 4.G.1.
- Slider geometry: width 120 becomes 102; knob 10; range 88 (the frame widths of `SLIDERS` of `anims/commongui.gaf`: frame
  16 is 9 wide, frame 15 is 10 wide). `METAL` and `ENERGY`: top 10001, shown value = floor(read value / 100) x 100,
  stored as shown / 100; default 1000 gives knob 9, read 1034, shown `1000`. `MAXUNITS`: top `maxUnits` - 20,
  count = read + 20. Restriction sliders: width 72, range 58, top 101: value 0 is knob 0; 100 and 101 are knob 57 and read
  101 (so the text `No Limit` appears at the last two knob positions; knob 56 reads 99).
- Integer arithmetic of the texts: `%02d:%02d:%02d` of the game time uses integer division of a signed 32-bit tick count.
- The memory tier and the map checksum: 4.G.2.6. The checksum arithmetic is on bytes (mod 256) and the result is a 32-bit integer.
- Sorting: map names are a stable case-insensitive sort (equal keys keep their order), unit rows a byte-wise sort of the whole row text; lists of files by write time
  newest first.
- Strings: names are cut to 30 characters (players) and 31 (units); GAMENAME to 20 (`maxchars`).
- Menu tick: floor(menu time in ms x 30 / 1000) (the test runs' menu time is the kit's).

## 6. Quirks

### A The frame, the main menu and the loading screen

- **A-Q1. The sparks are invisible in every display list.** They change the layer's pixels, never an item; only the `View` count of tick 1 shows them (942 draws before the match's first tick) and the later draws depend on it. The module has to make exactly the draws of 4.A.4.1.
- **A-Q2. A frame does not end where an update ends.** The copy of the layers is at the start of the next frame (4.A.1.1); the main menu's opening takes two blanks; the click on `SINGLE` and the opening of `SINGLE.GUI` share frame 23.
- **A-Q3. Frame 2 draws with an all-zero palette and colour table** (line colour 0), and the label is added after redraw 1 (so frame 3 has two redraws, the second with the label).
- **A-Q4. The main menu redraws at every update**, so the idle frame always has the 40 items.
- **A-Q5. The ARMMAIN2.GUI background sprite of frame 274** exists only when the match was started from the menus (the changed flag is set in that frame).
- **A-Q6. The module proceeds with the loading frames after the Start click and does not examine the result of `StartMatch`** (4.A.6.1, 4.C.7).
- **A-Q7. The label `DebugString`'s width is that of the large font and its glyphs are of the small font**, and it is a plain `sprite` although its `colorf` is 15.

### B The single player menu, the campaign screens and the mission briefing

- **B-Q1: New Campaign opens the any-mission screen.** The NEW CAMPAIGN button and the any-mission button open the same variant of the new game screen (two lists, `bitmaps/playanygame4.PCX`). The campaign variant (4.B.5.9) is unreachable.
- **B-Q2: the wind countdown modulus.** At the opening the countdown is `mod 64`, afterwards `mod 63`.
- **B-Q3: an unreadable campaign file ends the campaign list.** It and every campaign name that sorts after it are missing from the list.
- **B-Q4: the Arm rule refills the campaign list in the simplified layout, the Core rule does not** (unreachable).
- **B-Q5: the briefing's colour table is made against the battle palette**, not the briefing picture's palette that the screen shows.
- **B-Q6: a wrap at a hyphen loses the hyphen** (it is replaced by the line break).
- **B-Q7: highlighted words are drawn twice**, once in the line's ordinary text and once as a blinking word at the same place.
- **B-Q8: a mission without a planet name shows the Green planet;** a planet name is matched exactly (case-sensitive).
- **B-Q9: the sound of a side click is followed by `SMLBUTTON`** when the campaign list is refilled (every Arm click, every Core click outside the simplified layout): two sounds are asked for.
- **B-Q10: the `DRDEATH` cheat is read from the last seven untaken keys of the layer**; other keys may precede it.
- **B-Q11: a campaign match is started under the settings' map name.** `StartMatch` carries the map of the skirmish settings (`Canal Crossing` after a fresh start), not the mission's name, and no player; the `terrain` items of the match carry that name too while the cells are the mission's file's (4.B.9).
- **B-Q12: the new game screen's first draw puts the selection box on `Arm`**, the first gadget of the keyboard's order, and no box follows while `Missions` (a list) is the current gadget (4.B.5.3 step 4).
- **B-Q13: `MOREBAR` is centred by the width of the small GAF font** though its text is drawn in `smlfont` (4.B.7.2).
- **B-Q14: the briefing's blink words never blink** in the menus (their clock is the frame's tick, constant while a briefing is open: 0 before a match, 30 after the one of `frontend-endmission`), and the narration stage button never drops to stage 0 by itself in a recorded briefing (4.B.8.2 step 1).
- **B-Q15: the Core click draws the released `Side0` at once and `Side1` only in the next frame** (lit, 4.B.5.6).
- **B-Q16: a later briefing's panorama continues where the first one left off**: its scroll (20 at the end of the first briefing's frame 158, so frame 326 of `frontend-endmission` draws at x = 24 after its first step) and its step timing carry over (4.B.8.1), while the hot spots' frame offsets start again as the file's (frame 326 draws `GreenRotate:0 131 71` as frame 98 does).
- **B-Q17: a second release that leaves a screen shows the hourglass only if a screen has opened since the first** (4.A.2.1, "The exception"): the NEW CAMPAIGN release of frame 289 of `frontend-menu-settings`, which follows the OPTIONS release of frame 55 with only the options panel opened and closed between, shows `cursornormal`.

### C The skirmish screen, the map selector and the match setup

- **C-Q1. No `pixels` item for the two backing pictures.** The recorded list holds no `pixels` item for `bitmaps\Skirmsetup4x.PCX` and `bitmaps\DSELECTMAP2.PCX`, though the main menu's and the single menu's backdrops
  have one. A module makes the targets but never calls `Pixels` for them, in these screens.
- **C-Q2. The last row and column of the 125 by 125 picture stay 0.** (4.C.6.)
- **C-Q3. A human slot is `PRESENTATION_CONTROLLER_HUMAN` (2) and a computer slot `PRESENTATION_CONTROLLER_AI` (1) in the `PresentationMatch`**, so a slot's kind passes to the record with 2 for the human and 1 for the computer, not the other way.
- **C-Q4. `Start` compares the map's start positions with the number of computer slots plus 1**, not with the number of human and computer slots; the two differ only if the stored settings give two humans (which no click can).
  The last human slot is the local player.
- **C-Q5. Only frame 0 of `TEAMICONSx` has its offsets zeroed** when the screen is set up (not every frame), so the icon of team 0 with two or more members (frame 0) is drawn as
  `sprite SKIRMISH.GUI 241 <y> 279 <y+20> anims/skirmish.gaf:TEAMICONSx:0:0,0 241 <y>` while the others keep the file's offsets (244, 173); the recorded frames use only frame 10. (Unrecorded: given from the game, not from the list.)
- **C-Q6. The cheat clears its record only for 3, 4, 8, 9 and 10** (5, 6 and 7 are prefixes of longer codes), and the cheat applies even when N does not change.
- **C-Q7. 700 becomes 500** in the metal and energy steps (4.C.2): there is no value 700.
- **C-Q8. `MapName` is the list's text, not translated back**: with a translation table, the options' map name could differ from the file name; the match's `map` would then not name the file. (English: no effect.)
- **C-Q9. Typing the cheat also uses the kit's hot keys** (4.C.3).
- **C-Q10. The colour can be -1** (every colour 0 to 9 is held by a slot below N when a slot becomes non-open: only with N of 10 slots): the row's colour picture is then frame -1 (Unrecorded, no behaviour is given).

### D The options screens, the settings and the help, briefing and game settings dialogs

- **D-Q1. Undo of the sound page and Cancel restore the speech switch from the build effects flag.** The speech switch takes the value of the backup's build effects flag, not of the backup's speech switch (the build effects flag is a value no screen shows and no other chapter reads; it is on from
  the first values and from every Restore, and only Undo and Cancel copy it). Observable: after Undo or Cancel the speech switch is on, whatever it was at the panel's opening.
- **D-Q2. The page's stage buttons run before the page's handler.** The stage of `MODE`, `SPEECH`, `UNITCHAT` and `LEFTCLICK` has already advanced when the handler reads it (the kit, interface spec 4.3.7), so the handler uses the new stage.
- **D-Q3. The counters have no gadget.** The writes to `MAXLINESTEXT`, `TEXTSCROLLTEXT` (and `GAMETEXT`) find no gadget in any `.GUI` file of the install: nothing is drawn (this corrects the interface spec 4.8.3's table for `MAXLINES` and `TXTSCROL`, whose
  effect on the option stands).
- **D-Q4. The track categories are restored one place off.** The backup copies the categories from track 0; the restore writes them from track 1 (tracks 1 to the player's number of tracks since interface 1.18, `specs/presentation-music.md`, 4.7), so track 0's category is never restored. Observable with no disc: `ui-options-music-page`, frames 60 and 80 (`TRACKTYPE` stepped from `Battle` to `Victory` stays `Victory` after `UNDO`; frame 81 as well). The effect on the other tracks is recorded in the frontend: `frontend-menu-settings`, track 1 is stepped to `Battle` (frame 129, it held `Building` at the panel's opening), and the page's `UNDO` (frame 199) shows `Battle` for track 1, the backup's category of track 0, where a faithful restore would show `Building`.
- **D-Q5. `RESTORE` and `UNDO` of the frontend's panel with no page open do nothing but stay pressed.** The panel's rule has no case for them (only the pages handle them), and plays no sound; the button's pressed state remains until another button of its group is pressed.
- **D-Q6. Restore of the visual page keeps the dithered fog in a match** but turns it off in the frontend; Undo and Cancel restore it in both. Recorded in a match: `ui-options-visual-restore`, frames 68 and 165 (the dithered fog is on before and after `RESTORE`); the frontend's half is Unrecorded.
- **D-Q7. Every selection redraws the frontend panel at once.** The pressed state, a full redraw and the blit of the layers end the frame of the selection; the button's sound and effect come in the next frame.
- **D-Q8. The restart dialog's `Difficulty` button plays `OPTIONS` twice**: `OPTIONS` plays twice for `Difficulty` and once for every other gadget of the dialog.
- **D-Q9. The sound page's `MODE` plays `OPTIONS` last**, after the `StopAll` and the `Loop`: with the mode set to 1 the `BGM` loop precedes the click sound.
- **D-Q10. The settings dialog shows the skirmish menu's slot values.** The starting metal and energy are those of the local slot of the match set-up, not what the players hold now.
- **D-Q11. In a match the music page shows track 1 for one frame after `Repeat`; in the menus it shows `NO DISC` for one frame at the opening.** In a match `Repeat` selects the locked track, 1, and the update's comparison puts the current track, 0, back one update later. In the menus, where the current track is 1 (4.D.2), the page opens with the selected track 0 and the comparison puts track 1 in one update later: frames 97 and 98 of `frontend-menu-settings` show `NO DISC` and `Battle`, frame 99 shows `1` and `Building`; `Repeat` then shows no change (4.D.5, "The selected track and what the page shows").
- **D-Q12. A page's `UNDO` and `RESTORE` make no pressed redraw and no copy of the panel** (unlike D-Q7): the page closes and opens again in the frame of the release and the frame ends after the reopening; the sound `OPTIONS` is that frame's (`frontend-menu-settings`, frames 199 and 215).
- **D-Q13. The panel's `CANCEL` with a page open redraws the panel under the page.** The page closes, then the panel layer below it is redrawn with `CANCEL` pressed while `MUSIC` stays pressed and the selection box stays on `MUSIC` (frame 257); the sound `PREVIOUS` and the close come in the next frame, which holds nothing else (frame 258).
- **D-Q14. The opening of the options panel ends its frame with no update, and the hourglass stays for that frame** (frames 55 and 56 of `frontend-menu-settings`); the first update is the next frame's.

### E The multiplayer menus: connecting, choosing and creating a game

- **E-Q1. A text input that becomes current while too long is emptied.** Every path that makes a text input current (the keyboard's
  navigation, a handler's "make current", the opener's focus) empties its text when its length is above its maximum
  (`maxchars`). Cases: a stored nickname of 11 to 16 characters when it is made current on the game list screen (maximum 10); a
  `TCPADDR` of more than 63 characters on the TCP/IP screen; an account name of more than 63 characters on the modem screen (the `NUMBER` field only through the keyboard's navigation, not by Enter in `NAME`).
  The interface spec's section 4.3.9 does not say it (widget kit gap).
- **E-Q2. Names the files do not have.** `SELGAME.GUI` has no `JOIN` and no `PASSWORDTEXT`; the opener's "gray `JOIN`" and the
  selection rule's "activate `PASSWORDTEXT`" find nothing and do nothing (a lookup by name that finds nothing is silent here,
  compared on the first 16 characters). `JOINGAME` is therefore enabled at the opening only by the selection rule, and `PASSWORD` is
  active until the selection rule has run.
- **E-Q3. Locked and playing games.** `Join`, `Watch` or a list selection on a locked or playing entry whose version byte is 3 is refused with the
  sound `PREVIOUS` and no message (an entry of another version byte gets the error line of 4.E.7 and no sound), though the selection rule had already grayed the buttons (only the keyboard, Space on a list, can
  get here). A game of a **newer** version leaves both buttons enabled and fails at the click with the error line of 4.E.7.
- **E-Q4. Clicking a row does not join.** No list of the game list screen has the click-selects bits, so a click only selects a
  row; Space on a current list joins (or the buttons).
- **E-Q5. The modem names.** The names the host gives are written one after the other into the buffer, but the place of the
  next one is found from the **first** name only: the first name goes to the start, the second after it, and the third and later
  overwrite the second's place. The list then reads `count` strings from the start of the buffer, so with three names it shows
  the first, the third (when it is at least as long as the second; otherwise the tail of the second shows) and an empty row; with `Modem1`, `Modem22`, `Mdm` it shows `Modem1`, `Mdm`, `m22`. The connection attempt takes the first name of the buffer whatever row of `MODEMS` is selected.
- **E-Q6. Account edits are lost on a row change.** The change rule of `ACCOUNTS` loads the other account into `NAME` and
  `NUMBER` without committing the typed text to the old one.
- **E-Q7. After `Dial` the box and the modem screen stay.** The message box's open clears the hot gadget, so the modem screen is not
  closed; the connection stage runs with both layers under, and the game list screen is opened on top of them.
- **E-Q8. `TCP.GUI`'s Enter gadget is `HOST`**, which the file does not have; Enter does something only with `ADDRESS` focused
  (it selects the input: connect). `Enter` with `ADDRESS` focused connects as **host** (the host flag is set): the screen has no
  way to say "join".
- **E-Q9. The Enter gadget of the modem screen changes.** After Enter in `NUMBER` it is `JOIN` (`Dial`), so Enter then dials
  instead of answering.
- **E-Q10. The error line of a failed modem or service is shown late.** Only the game list stage shows the error line; a failure
  that goes back to the provider screen leaves the text until the frame in which the game list screen opens, where it is shown (4.E.7, opening step 9); later frames show it once per idle frame (4.E.1).
- **E-Q11. The score reporting screen is unreachable.** The service's count is 0 whenever the service loads (4.E.9), so
  nothing opens, for a join or for a new game, on any provider.
- **E-Q12. The cursor after `MULTI`.** The main menu's `MULTI` shows the busy cursor (the hourglass picture). Nothing in this chapter shows the
  normal picture before the game list opens except the score reporting rule and a service button, so a pointer outside a
  layer's rectangle (the three address screens are 501 by 154, at (70, 97)) shows the busy cursor (Unrecorded; the cursor line
  rule is chapter 4.A's and the interface spec's section 4.3.13, step 6).
- **E-Q13. `SELECT` with no provider.** With no row, `SELECT` still takes the host's entry 0.

### F The end of a game, and the generic dialogs of the frontend

- **F-Q1** The fades, the deadlines and the bars' steps are timed by the end clock T (4.F.4), not by a wall clock.
  Recorded by `frontend-endgame` (frames 309 to 421).
- **F-Q2** The "copy of the last game frame" in a multiplayer match is made by drawing the screen at (640, 480) in a surface of that
  size, which is off the surface: the copy is empty, and the draw back onto the screen is at (640, 480) too, off the screen. Neither makes an item.
- **F-Q3** The word wrap replaces the break byte by a carriage return and a line feed (a hyphen is lost), leaves the carriage return
  at the line's end, and the message box's cut by line feed drops empty lines: a text with two line feeds in a row shows no blank line.
  Only the first 254 bytes of the wrapped text are used.
- **F-Q4** The message box's lines are placed 19 pixels apart (the FNT font's height + 5, the line's width measured in the GAF font) and its panel
  is 25 pixels high for each line, so a long text's last lines are close to the panel's bottom edge.
- **F-Q5** A button press outside a layer that does not fill the screen is lost: the layer does not take it, and the frame's second
  take removes it (4.A.1.2).
- **F-Q6** The `Outcome` picture is read by its capitalised name first (its decode makes a `pixels` item, frame 330, and nothing else is drawn from it), and then by its lower-case name
  (a second decode of the same file, with its own `pixels` item, frame 333); the
  victory or defeat banner is drawn into the cached background picture itself, so it stays in that picture: the reopened end mission screen of `frontend-endmission` (frame 349) draws the banner again, as an item, on the picture it keeps, with no `pixels` item. Recorded. After the glamour screen there is no capitalised read: the first decode is the lower-case `outcome1`'s (frame 260).
- **F-Q7** A bar with target 0 is never drawn by its own growth; a bar's growth is not marked as a change of the layer, and it draws on `screen` itself (F-Q11), so it shows with key
  commands off without a copy of the layers (frames 358 to 367 hold growth draws and no copy). The module computes the bar's width in double precision, as the interface spec does. Recorded.
- **F-Q8** Leaving a campaign match from the exit menu marks the mission `L` (4.F.1).
- **F-Q9** One or two waiting key codes do not skip end state 7's bars: the frame's two updates take them. Only a third in the same
  frame starts every bar, and then `ActivateAllStatBars` and the current column's sound are both asked for.
- **F-Q10** A name of 30 bytes or more has no end byte in the row, so the name label reads into the row's numbers; the stored names are shorter.
- **F-Q11** The items of the end mission screen name the target `ENDMSN.GUI` until the first progress bar's first item and `screen` from that item on, the background `blit` of the redraws from frame 346 and the
  copy of the layers included (`blit screen 0 0 640 480 screen 0 0`): frames 332 to 334 and the first 18 items of frame 335 against the rest of frame 335 and frames 336 to 421 of `frontend-endgame`. The copy of the layers onto
  itself is an item of the list. A layer opened again (the briefing's back button) starts on `ENDMSN.GUI` again and moves to `screen` at its first bar draw, as the first one did (frames 349 and 350 of `frontend-endmission`). Recorded.
- **F-Q12** A column of bars starts 11 ticks after the last one, not 10: the deadline is set to T + 10 and the step needs it below T. The last column's start (`Score`, `ENDGAMESCORE`) is followed by a step that starts nothing and
  plays nothing, 11 ticks later (frame 412, T 406).
- **F-Q13** The glamour screen takes its key 31 ticks after the last step of its palette fade (frame 226, T 222, whose step still moves the deadline to T + 30; the key is taken in frame 257, T 253), and a key pressed before (frame 197, during the screen fade) waits in the queue and is not lost.
  Recorded by `frontend-endmission`.
- **F-Q14** The end mission screen opened again from the briefing starts its columns again from the first (step 0: its first sound is `ENDGAMESTATBAR`, and its bars begin at value 0), and the first column starts in the opening's first run (frame 349). Recorded.
- **F-Q15** An update's pass ends at the first gadget it selects, and the progress bars come after the file's gadgets, so the update that takes the release of `Difficulty` neither grows nor draws a bar (the second update does: one draw each, frame 379), and the one that takes the release of `Main Menu` draws none. Recorded.
- **F-Q16** A redraw that the changed flag asks for comes before the gadgets of the same update, so the layer is redrawn with the button still pressed and the release's draws follow it (frame 394, after the column's start in frame 393). Recorded.

### G The multiplayer battle room, its dialogs, the unit restrictions and the saved-game screens

- **G-Q1** `ALLY<i>` in the room plays `ALLY` exactly when the toggled `allied[i]` is 1, otherwise `MULTI`, whether or not
  slot i has allied with L.
- **G-Q2** The dead logo selection dialog lists only colours above every colour in use (not modelled).
- **G-Q3** Portraits fill the picture rows in the order they load, one per row.
- **G-Q4** A row flag byte of 3 (not enabled for peers and limit 0): the text row is not faded (only exactly 1 is), the
  picture row is faded (bit 0 wins over the cross of bit 1).
- **G-Q5** `Reset` sets 100 (a limit), not "no limit" (101), for every unit but the `wacky` ones, which get 0.
- **G-Q6** `Cancel` restores the limits, but the close's allow and disallow pass uses the edited values.
- **G-Q7** Setting a slider's knob from a value does not limit it to `range - 1`: `MAXUNITS` with top 480 sets knob 88 of
  87, which reads 485 (count 505).
- **G-Q8** The start check for CDs counts only human players with the CD flag; a game of computer players and one human
  with `hasCd` 0 cannot start.
- **G-Q9** The list of limits file writes `count` = definitions - 1 but only the rows' records.
- **G-Q10** `LOGO<i>`'s click acts on L's colour whichever local slot was clicked.

## 7. Examples

Every example is a frame of `frontend-skirmish` (or of the loading frames); frames 1 to 274 of `frontend-still-mouse` are the same frames, and 7.A.10 gives what its frame 275 and the loading of a saved game add.

### A The frame, the main menu and the loading screen

The examples cover frames 2, 3, 4, 10, 20, 22 and the main-menu part of 23, and the sparks of 4.A.4.1 on the real backdrop with `viewSeed` 3122 (7.A.7) and 3498 (7.A.7b). Counts are `fc` unless said (4.A.1.3).

**7.A.1 Palettes (frames 1, 3, 273).** HB of 1024 zero bytes is `8421ae126c7ced25` (frames 1, 2); HB of the `FrontendX.PCX` palette (768 bytes widened to 4) is `dfd25ad73b99a38e` (frames 3 to 272); HB of `palettes/PALETTE.PAL` is `28d82e7e3b99a38e` (frames 273 to 276).

**7.A.2 Frame 2** (38 items): `blit MAINMENU.GUI 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER 0 0 640 480 MAINMENU.GUI 0 0`, `sprite MAINMENU.GUI 139 393 235 413 anims/commongui.gaf:BUTTONS0:12:0,0 139 393`,
`sprite MAINMENU.GUI 166 396 174 408 anims/hattfont12.gaf:Haettenschweiler%20(120):83:0,-1 166 395`, `line MAINMENU.GUI 166 408 174 409 166 408 173 408 0`, ..., `sprite MAINMENU.GUI 280 440 360 480 anims/mainmenu.gaf:Credits:0 570 659`,
`outline_lit MAINMENU.GUI 0 0 640 480 -1 -1 640 480 31` to `... -6 -6 645 485 6`, `clear screen 0 0 640 480 0`; cursor `anims/cursors.gaf:cursornormal 320 240`.

**7.A.3 The text of `SINGLE`.** W("SINGLE") in `hattfont12` = 8 + 5 + 8 + 8 + 6 + 7 = 42; G is 139 393 to 234 412; x = floor((234 - 42 - 139) / 2) + 0 + 139 + 1 = 26 + 140 = 166; y = floor((412 - 14 - 393) / 2) + 0 + 393 = 395. The first glyph (code 83, width 8, height 12, y offset 11 - 12 = -1) is `sprite MAINMENU.GUI 166 396 174 408 ...:83:0,-1 166 395`;
the underline is from 166 to 166 + 8 - 1 = 173 at row 395 + 14 - 1 = 408: `line MAINMENU.GUI 166 408 174 409 166 408 173 408 2` (colour C[2] = 2 from frame 3).

**7.A.4 The label.** W("v3.1") in `hattfont12` = 8 + 7 + 5 + 6 = 26, x = 320 - 13 = 307; glyph origins 307, 313, 319, 322 (widths 6, 6, 3 of `hattfont11`) at y 300: `sprite MAINMENU.GUI 307 303 313 311 anims/hattfont11.gaf:Haettenschweiler%20(120):118:0,-3 307 300` and three more; `:46:-1,-8` gives the area `320 308 323 311` for origin 319.

**7.A.5 Frame 22 (press).** The idle frame's 41 items, then `sprite MAINMENU.GUI 139 393 235 413 anims/commongui.gaf:BUTTONS0:13:0,0 139 393`, the glyph `S` at the text origin 166 + t, 395 + f = 167 396: `sprite MAINMENU.GUI 167 397 175 409 anims/hattfont12.gaf:Haettenschweiler%20(120):83:0,-1 167 396`,
`line MAINMENU.GUI 167 409 175 410 167 409 174 409 0` (row 396 + 13, colour C[0] = 0) and the five glyphs `I N G L E` at 175, 180, 188, 196, 202; 49 items in all (`fc`).

**7.A.6 The first items of frame 4.** The module's items of frame 4 are `blit screen 0 0 640 480 MAINMENU.GUI 0 0` and the 40 items of the redraw: `fc` 41. Frame 24 has `fc` 128.

**7.A.7 Sparks, the first call (frame 3), `viewSeed` 3122.** The first draws are 10233, 9812, 22045, 23846, 12, 15815, 26109, 2837. Spark 0 is inactive: x = 10233 mod 640 = 633, y = 9812 mod 220 = 132, p = 633 + 640 x 132 = 85113; the backdrop pixel there has low nibble 15 (> 12), so it activates:
life = (22045 + 1) mod 256 = 30 (even), fuel = (23846 AND 31) + 1 = 7, dx = -3 (x is odd), dy = 0. The same call's sparks 1 to 3 activate too (x 12, 211, 120 and y 195, 125, 143); frame 3's step makes 338 draws (100 sparks x 2, 69 activations x 2). The total after frame 23 is 942.

**7.A.7b Sparks, the first call (frame 3), `viewSeed` 3498** (`frontend-endgame`). The first draws are 11461, 20749, 21534, 27684, 11668, 17706, 16743, 16294. Spark 0 is inactive: x = 11461 mod 640 = 581, y = 20749 mod 220 = 69, p = 581 + 640 x 69 = 44741; when the backdrop pixel there has a low nibble above 12 the spark activates with life = (21534 + 1) mod 256 = 31 (odd), fuel = (27684 AND 31) + 1 = 5, dy = -3 (y is odd) and dx = 0, and spark 1 starts at the draw 11668; otherwise only two draws are made and spark 1 starts at 21534. The 21 steps make 862 draws in all; the stored `1 view 863` is these and the speech draw.

**7.A.8 Loading frames.** Frame 274's items of the module: `pixels RADAR%20MAPPED 93 0 116 16 @RADAR%20MAPPED:23x16:54f54a2f4c6094f8`, `pixels bitmaps\loadgame2bg.PCX 0 0 640 480 @bitmaps\loadgame2bg.PCX:640x480:9503c8e587528606`, `pixels RADAR%20PICTURE 0 0 126 71 ...b81ae3a62bbdff8a`, `pixels RADAR%20FINAL 93 0 116 16 ...997b073e96a51748`,
`pixels ARMMAIN2.GUI 0 0 128 352 @ARMMAIN2.GUI:128x352:471347fa79a62c47`, `sprite ARMMAIN2.GUI 0 0 128 352 anims/commongui.gaf:ARMPAN2:0 0 0`, `clear screen 0 0 640 480 0` (7 items, `fc` 7; the RADAR items are the battle spec's 4.E.9 to 4.E.14 for the viewer of `frontend-skirmish` on the map Coast To Coast, 23 by 16 and 126 by 71).
Frame 275: `clear screen 0 0 640 480 0`, `sprite screen 129 0 640 32 anims/armint.gaf:PANELTOP:0 130 0`, `sprite screen 129 448 640 480 anims/armint.gaf:PANELBOT:0 129 415`, `sprite screen 0 0 129 480 anims/armint.gaf:PANELSIDE:0 0 0` (4 items, `fc` 4).

**7.A.9 Glyphs of the examples.** The glyphs are the frames, indexed by character code, of the first entry (`Haettenschweiler (120)`) of
`anims/hattfont12.gaf` (large) and `anims/hattfont11.gaf` (small). Each cell is width x height, then the offsets as an item writes
them: the frame's x offset, and its y offset less the height of frame 73 (12 large, 10 small). The line heights are 14 and 12.

| Character (code) | large | small |
| --- | --- | --- |
| `S` (83) | 8 x 12, 0,-1 | 6 x 10, 0,-1 |
| `I` (73) | 5 x 12, 0,-1 | 3 x 10, 0,-1 |
| `N` (78) | 8 x 12, 0,-1 | 7 x 10, 0,-1 |
| `G` (71) | 8 x 12, 0,-1 | 6 x 10, 0,-1 |
| `L` (76) | 6 x 12, 0,-1 | 5 x 10, 0,-1 |
| `E` (69) | 7 x 12, 0,-1 | 5 x 10, 0,-1 |
| `M` (77) | 11 x 12, 0,-1 | 7 x 10, 0,-1 |
| `U` (85) | 8 x 12, 0,-1 | 6 x 10, 0,-1 |
| `T` (84) | 8 x 12, 0,-1 | 6 x 10, 0,-1 |
| `R` (82) | 7 x 12, 0,-1 | 6 x 10, 0,-1 |
| `O` (79) | 8 x 12, 0,-1 | 6 x 10, 0,-1 |
| `X` (88) | 9 x 12, 0,-1 | 6 x 10, 0,-1 |
| `v` (118) | 8 x 10, 0,-3 | 6 x 8, 0,-3 |
| `3` (51) | 7 x 12, 0,-1 | 6 x 10, 0,-1 |
| `.` (46) | 5 x 4, 0,-9 | 3 x 3, -1,-8 |
| `1` (49) | 6 x 12, 0,-1 | 5 x 10, 0,-1 |

**7.A.10 The pointer in frame 275, and the loading frames of a saved game.**
- `frontend-still-mouse`, frame 275: the four items of 7.A.8 (`fc` 4), the frame line with the palette of `palettes/PALETTE.PAL` (HB `28d82e7e3b99a38e`), and the cursor line `anims/cursors.gaf:cursorhourglass 385 155` (the input event of the frame is the move to 385 155); its two digests are `7add1c7a00928cf4` and `1423c48ad4c49169`.
- `load-input` (`load save-camera`; map `The Pass`, side 0, `viewSeed` 7007): frame 1 is the `clear` at tick 0 with the cursor line `cursorhourglass 320 240` (digest `fa6341a9644554aa`). Frame 2 (tick 100, palette HB `28d82e7e3b99a38e`, `fc` 5): `pixels bitmaps\loadgame2bg.PCX 0 0 640 480 @bitmaps\loadgame2bg.PCX:640x480:9503c8e587528606`,
  `pixels RADAR%20PICTURE 0 0 126 53 @RADAR%20PICTURE:126x53:70beeb2f346f3b79`, `pixels RADAR%20FINAL 18 7 22 11 @RADAR%20FINAL:4x4:4dc5cb0be36680b2`, `pixels ARMMAIN2.GUI 0 0 128 352 @ARMMAIN2.GUI:128x352:471347fa79a62c47`, `clear screen 0 0 640 480 0` (the digest `78d817089200f51e`, the same as `load-camera`'s frame 2); frame 3 (tick 100, `fc` 4): the `clear` and the three Arm light bars of 7.A.8 (digest `856f44f546990271`).
  Frame 4 has a view (tick 101, `PRESENTATION_MATCH_LOADED`) and no item of the `frontend` scope, nor has any frame after it.

### B The single player menu, the campaign screens and the mission briefing

All lines are lines of the display list of the reference run of `frontend-skirmish` (not in the kit; the kit holds its digests). The examples cover frames 23, 24, 25 (frames 26 to 70 equal frame 25), 72 and 73.

**B-E1: the New Campaign button, frames 25 to 71 (rule 4.B.2.3, `NewCamp`).** x = 447, y = 136, frame base 8 (the 120 by 20 frame); W("New Campaign") = 92; x_t = floor((119 - 92) / 2) + 447 + 1 = 13 + 448 = 461; y_t = floor((155 - 14 - 136) / 2) + 136 = 2 + 136 = 138. The items:

```text
sprite SINGLE.GUI 447 136 567 156 anims/commongui.gaf:BUTTONS0:8:0,0 447 136
sprite SINGLE.GUI 461 139 469 151 anims/hattfont12.gaf:Haettenschweiler%20(120):78:0,-1 461 138
line SINGLE.GUI 461 151 469 152 461 151 468 151 2
sprite SINGLE.GUI 469 141 476 151 anims/hattfont12.gaf:Haettenschweiler%20(120):101:0,-3 469 138
```

(`N`: frame 78, width 8, y offset 11 - 12 = -1: area (461 - 0, 138 + 1) to (469, 151); the underline is at y_t + 13 = 151 from 461 to 468; `e`: frame 101, width 7, height 10, yo = 9 - 12 = -3: area (469, 141) to (476, 151).)

**B-E2: the selection box of a steady frame** (around `NewCamp`, gadget rectangle (447, 136) to (566, 155)): `outline_lit SINGLE.GUI 446 135 568 157 446 135 567 156 31` and, for k = 6, `outline_lit SINGLE.GUI 441 130 573 162 441 130 572 161 6`.

**B-E3: the opening, frame 23** (the part after the main menu's close): `blit SINGLE.GUI 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER#2 0 0 640 480 SINGLE.GUI 0 0`, then the tiling `sprite SINGLE.GUI 0 0 64 64 anims/commongui.gaf:BackTile:0:0,0 0 0`,
`sprite SINGLE.GUI 64 0 128 64 ...BackTile:1:0,0 64 0`, ..., `sprite SINGLE.GUI 576 0 640 64 ...BackTile:2:0,0 576 0`, the next rows (at y 64, 128, 192, 256, 320, 384, each with base 3 and the frames 3, 4, 5 for its first, middle and last column), the last row `sprite SINGLE.GUI 128 416 192 480 ...BackTile:7:0,0 128 416`
and `sprite SINGLE.GUI 576 416 640 480 ...BackTile:8:0,0 576 416` (the row at y 416 is the one drawn at h - th = 480 - 64), the five buttons, six `outline_lit SINGLE.GUI 0 0 640 480 -k -k (639+k) (479+k) r`
(`-1 -1 640 480 31` ... `-6 -6 645 485 6`), `clear screen 0 0 640 480 0` and `cursor anims/cursors.gaf:cursorhourglass 188 402`. 145 items from the first `blit` to the `clear`, then the cursor line.

**B-E4: the picture, frame 24:** `pixels bitmaps\singlebg.PCX 0 0 640 480 @bitmaps\singlebg.PCX:640x480:eb879bc57f8f1697` (`HB` of the 307,200 decoded palette indices is `eb879bc57f8f1697`); the frame holds `fc` 128 items (counted without the `picture` and cursor lines): the picture's `pixels` item, the redraw (63 items), `blit screen 0 0 640 480 SINGLE.GUI 0 0` and the redraw again (63 items); it ends with `cursor anims/cursors.gaf:cursornormal 188 402`.

**B-E5: the click on SKIRMISH, frames 72 and 73.** The pressed button at x_t = 478 + 1, y_t = 180 + 1 (4.3.7): `sprite SINGLE.GUI 447 178 567 198 anims/commongui.gaf:BUTTONS0:9:0,0 447 178`, `line SINGLE.GUI 479 194 487 195 479 194 486 194 0`. Frame 72 holds `fc` 74 items: the 64 of a steady frame and the 10 of the pressed button (the sprite, 8 glyphs, the underline). Frame 73 holds `fc` 76 items (the steady frame's 64 with `Skirmish` drawn pressed in its place, the 10 of the released button, the close and the blank) and ends with `sprite SINGLE.GUI 447 178 567 198 anims/commongui.gaf:BUTTONS0:8:0,0 447 178`, its glyphs, `line SINGLE.GUI 478 193 486 194 478 193 485 193 2`,
`blit screen 0 0 640 480 SAVE%20UNDER#2 0 0`, `clear screen 0 0 640 480 0` and `cursor anims/cursors.gaf:cursorhourglass 506 187`; the sound log line `0 play SKIRMISH -585 - - -` belongs to frame 73.

**B-E6: the campaign start's record and log (4.B.9), `frontend-endmission` frame 160.** The record: `gameType` 1, `campaign` `Arm Campaign`, `map` `Canal Crossing` (the settings' default: the first map of the unsorted list), `difficulty` 1, `localPlayer` 0, every player open. The log of `kit:docs/scenario-format.md`, 3.6: `# bt-setup 1`; `game_type 1` (not the default 2); `campaign Arm Campaign`; `map Canal Crossing`; no `difficulty` (1 is the default), no `local_player` (0), no `player_slots`, no slot. That is the stored `kit:reference/setup/frontend-endmission.txt`, so the host answers 0. With `map` `1: A Hero Returns` or with `players[0]` human the log differs and the host answers 1.

**B-E7: `MOREBAR` (4.B.7.2), frames 98 to 159.** W = 7 + 6 + 6 + 5 + 3 + 3 + 3 = 33, x = 47 + 185 - 16 = 216, y = 437: `text MSNBRIEF.GUI 216 437 252 448 smlfont 51 254 254 216 437 MORE...` (the width in `smlfont` is 36, the height 11).

**B-E8: the box of the opening (4.B.5.3 step 4), frame 56.** The keys: `Arm` 209 + 5000 x 250 = 1,250,209 is the least above the panel's 0. The first item: area (209 - 1, 250 - 1) to (305 + 1, 270 + 1) = 208 249 306 271 with the rectangle 208 249 305 270 and the light row 31; the sixth: 203 244 311 276 203 244 310 275 6. Frame 56's items: 1 `pixels`, 61 of the full draw (the 3 `blit` at 1 to 3, the gadgets, the box at 56 to 61), 16 of the two sliders, 224 + 1 + 224, and the cursor line `cursornormal 506 145`.

**B-E9: the rules over frames 98 to 101 (4.B.8).** Frame 98: T = floor(99 x 97 / 100) = 96; the planet's counter 3 becomes 2 (index 0, `GreenRotate:0:0,0 1 0`); `next` 0 < 96: scroll 1, `next` 98, `GreenPan:0:0,0 44 130`; the panorama frame index (96 div 3) mod 4 = 0. Frame 99 (T 97): counter 1; `next` 98 < 97 is false. Frame 100 (T 98): the counter 1 is below 2: index 1, counter 3 (`GreenRotate:1:0,0 1 0`). Frame 101 (T 99): `next` 98 < 99: scroll 2, x 43, `next` 101; the kit's draw of frame 101 is `GreenRotate:1:0,0 0 0` (the index of frame 100), and that of frame 102 is `GreenPan:1:0,0 45 130` ((99 div 3) mod 4 = 1, of frame 101).

### C The skirmish screen, the map selector and the match setup

1. **Frame 75, the `Start` button.** G = (502, 430), 96 by 31, text `Start`, quick key `S`. Items (contiguous in the frame):
   `sprite SKIRMISH.GUI 502 430 598 461 anims/commongui.gaf:BUTTONS0:24:0,0 502 430`;
   `sprite SKIRMISH.GUI 532 439 540 451 anims/hattfont12.gaf:Haettenschweiler%20(120):83:0,-1 532 438`; `line SKIRMISH.GUI 532 451 540 452 532 451 539 451 2`;
   the glyphs `t` (540, 438), `a` (547, 438), `r` (554, 438), `t` (562, 438). Text width 8 + 7 + 7 + 8 + 7 = 37, `x = floor((597 - 37 - 502) / 2) + 503 = 532`.
2. **Frame 75, slot 0's `Player0`.** `sprite SKIRMISH.GUI 45 94 157 114 anims/skirmish.gaf:skirmname:0 310 266` (offsets 265, 172), then `Player` at (80, 96), the `a` underlined: `line SKIRMISH.GUI 92 109 99 110 92 109 98 109 2`.
   Slots 1, 2, 3: `Computer` (underline under `o`), `Open` (under `n`), `Open` (none).
3. **Frame 75, slot 0's other gadgets.** `sprite SKIRMISH.GUI 163 94 207 114 anims/skirmish.gaf:SIDEx:0 393 294`; `quad SKIRMISH.GUI 214 94 234 114 textures/logos.gaf:32xlogos:0 214,94 233,94 233,113 214,113 1,1,31,1,31,31,1,31`;
   `sprite SKIRMISH.GUI 241 94 279 114 anims/skirmish.gaf:TEAMICONSx:10 485 267`; `sprite SKIRMISH.GUI 286 94 332 114 anims/skirmish.gaf:skirmmet:0 323 303`, `1000` at (294, 96); `sprite ... 337 94 383 114 ... 374 303`, `1000` at (345, 96).
   Slot 1: the same at y 144 with `SIDEx:1` and `32xlogos:1`.
4. **The row positions** for N = 4: 94, 144, 194, 244 (5.C.1).
5. **Frame 123, the list.** 99 maps, sorted; `Canal Crossing` is row 12 of the sorted list; `V` 12, `largest first row` 87, first row 12, knob 21, range 159, position 21; the 12 rows `Canal Crossing` at (62, 88) to `Crystal Maze` at (62, 253), with
   `fade SELMAP.GUI 62 88 291 104 30` after the first. The slider: bar `SLIDERS:0` (305, 85), `SLIDERS:1` from 101 to 245, `SLIDERS:2` at 252; knob `SLIDERS:3` (308, 109), `SLIDERS:4` at 110, 113, 116, 119, 122, 125 and 126, `SLIDERS:5` (308, 129).
6. **Frame 172, the click on a row.** (190, 167) gives row 16 `Coast To Coast`: `fade SELMAP.GUI 62 148 291 164 30`.
7. **The pictures.** `Canal Crossing`: header cells 514 by 552, `MW` 8192, `MH` 8704, `dwx` 117, `dhy` 125, `sw` 237, `sh` 252, `ox` 4, `oy` 0, `dty` and `rs` below; the 125 by 125 picture equals, pixel for pixel, the stored picture
   `@RADARPIC:125x125:33a8fc8b4d4e91d2`. `Coast To Coast`: 210 by 126 cells, `MW` 3328, `MH` 1888, `dwx` 125, `dhy` 70, `sw` 252, `sh` 142, `ox` 0, `oy` 27; equals `@RADARPIC:125x125:8e779bc73dbf608c`. In both the 252 by 252 picture is the TNT's minimap bytes.
8. **Frames 123 and 193, the labels.** `16 mb  Players: 2, 4, 8` at (60, 330) and the description in the lines `16 X 17  Four land masses separated by` (60, 300), `canals.` (60, 314) for `Canal Crossing`;
   `7 X 4  Water between two coasts. Weak` and `tides.`, `16 mb  Players: 2` for `Coast To Coast` (frame 193).
9. **Frames 222 and 224, the help texts.** (42, 330), small font: `Terrain elevations affect a unit's view.` while hovering `True`; after the release `Terrain elevations do not affect a unit's view.` with the stage `Circular` (`stagebuttn3:2`).
10. **The match of `frontend-skirmish`.** The record of 4.C.7 gives, by `kit:docs/scenario-format.md` 3.6, exactly the lines of `kit:reference/setup/frontend-skirmish.txt`.
11. **Frames 122 and 123, `Select Map`.** Frame 122 ends with the pressed button `BUTTONS0:9` and the text shifted; frame 123 holds the released button and then `fade SKIRMISH.GUI 0 0 640 480 -24`.
12. **Frames 291 and 579, the new game screen after the skirmish screen.** The session side and difficulty are read again at the skirmish screen's entry (4.C.4): the list of frame 579 (225 items: `Side0` at frame 1, `Side1` at frame 0, `Medium`) is the list of frame 291, the first visit's, item for item, and so are the frames 292 to 329 and 580 to 617 pairwise. The second visit, which `PrevMenu` left after `Core` and `Hard` (frames 410 and 411), shows them again.

### D The options screens, the settings and the help, briefing and game settings dialogs

**D.1 The knobs of the in-game speed page** (rules: Exactness; the rest of the interface spec 4.8.3 for the layer). The knob rule, the range rule and the kit's bar rule (the bar starts at the gadget's x plus 9; the knob
sprite is at min(knob + x + 3, x + width - 1 - 10 - 2)) give the four knobs of `SPEEDSRT.GUI` for the first values (game speed 10, scroll speed 32, text scroll 10, message lines 10).
`SPEEDSRT.GUI`'s sliders are 120 wide, placed at x = file x + 128: `GAME` and `SCREEN` and `TXTSCROL` at 141 (bars from 150), `MAXLINES` at 140 (bar from 149); the range is 88.

| Slider | v, top | f (single) | knob | knob sprite x | `ui-dialogs` frame 36 |
| --- | --- | --- | --- | --- | --- |
| `GAME` | 10, 21 | 41.43 | 42 | 195 | `sprite SPEEDSRT.GUI 195 28 205 38 anims/commongui.gaf:SLIDERS:13:0,0 195 28` |
| `SCREEN` | 32, 65 | 42.83 | 43 | 196 | `... 196 67 206 77 ...:SLIDERS:13:0,0 196 67` |
| `TXTSCROL` | 10, 20 | 43.5 | 44 | 197 | `... 197 184 207 194 ...:SLIDERS:13:0,0 197 184` |
| `MAXLINES` | 10, 30 | 29.000002 (the single nearest to 1/30 is above 1/30, so `f` is not whole) | 30 | 182 | `... 182 146 192 156 ...:SLIDERS:13:0,0 182 146` |

The four knob x positions equal those of the second pass of frame 36 (195, 196, 197, 182).

**D.2 View-centred positions.** The view-centred rule of Exactness applied to the panel sizes of the files gives the stored `EXITMENU.GUI` at (309, 162) and `YESORNO.GUI` at (184, 190) (`blit EXITMENU.GUI 0 0 150 155 screen -309 -162`, `blit YESORNO.GUI 0 0 400 100 screen -184 -190`
in frame 96 and frame 108 of `ui-dialogs`) and `RESTART.GUI` at (258, 129) (`blit RESTART.GUI 0 0 252 221 screen -258 -129`, frame 32 of `ui-restart-dialog`), and gives `HELP.GUI` (138, 30) and `GAMEOPTIONS.GUI` (249, 64), which no scenario shows.


**D.3 The music page of the frontend, frame by frame** (`frontend-menu-settings`; rules 4.D.5, 4.D.6, 4.D.2). The state at the panel's opening: the selected track 0, the current track 1, the locked track 1, the play order 4, CD music on, the categories 1 (Battle) for track 0 and 0 (Building) for tracks 1 to 16. The values the list shows (`TRACKTYPE` stage text, `TRACKNUM`, `TRACKMODE`) and their cause:

| Frames | `TRACKTYPE` | `TRACKNUM` | `TRACKMODE` | Cause |
| --- | --- | --- | --- | --- |
| 97, 98 | `Battle` | `NO DISC` | `Custom` | the opening's write for the selected track 0; with the order 4 it stores its category (1) back |
| 99 to 128 | `Building` | `1` | `Custom` | the comparison of frame 98's update: `NO DISC` reads 0, the current track is 1, so the selected track is 1 and the page shows `1` and track 1's category 0 |
| 129 to 140 | `Battle` | `1` | `Custom` | the click on `TRACKTYPE` (order 4, CD music on): stage 1, the category of track 1 := 1 |
| 141 to 152 | `Battle` | `1` | `Play All` | the click on `TRACKMODE`: order 1; `TRACKTYPE` grayed from frame 142 |
| 153 to 164 | `Battle` | `1` | `Random` | order 2 |
| 165 to 198 | `Battle` | `1` | `Repeat` | order 3: the selected track := the locked track 1; the page shows `Battle` and `1`, the comparison finds 1 equal to 1; the click of frames 185 to 187 on the grayed `TRACKTYPE` changes nothing |
| 199 to 230 | `Battle` | `1` | `Custom` | `UNDO` (frame 199) puts the order back to 4 and gives track 1 the category the backup holds for track 0 (1, D-Q4); the reopened page's opening shows track 1; `RESTORE` (frame 215) sets the order 4 again and leaves the categories |
| 231 to 256 | `Battle` | `1` | `Play All` | the click on `TRACKMODE` of frames 229 to 231 |

**D.4 The item counts of the options panel's frames** (`frontend-menu-settings`; 4.D.3, 4.D.5, 4.D.6). The eight buttons are 75 items, the selection box 6, so a full draw of the panel is 81 items, and a redraw with the backing picture is 82 and so is the save-under blit with a full draw. Frame 56: 1 (`pixels FLIPSURFACE`) + 1 (the backup's blit) + 1 (the layer's blit to `screen`) + 82 + 82 = 167. Frame 57: 2 copies + 82 = 84; frames 58 to 95: 1 + 82 = 83.
Frame 96: 1 + (82 + 7, the pressed `MUSIC`) + 82 + 1 = 173. Frame 97: (1 + 82) + 1 (the merge's restore of the screen) + 1 + 216 (the page's save-under blit and its full draw, the 80 tiles among them) + 137 + 1 (the backup's blit) = 439. Frame 98: 1 + 137 = 138. Frame 199: 1 + 147 + 1 (the close) + (1 + 82) + 1 + 1 + 216 + 132 = 582, and frame 215 with a redraw of 148, 583. Frame 257: 1 + 143 + 1 + 82 + 1 = 228; frame 258: 1.

### E The multiplayer menus: connecting, choosing and creating a game

None (Unrecorded): no stored scenario enters the multiplayer menus. 

### F The end of a game, and the generic dialogs of the frontend

The frames of this section are frames of `frontend-endgame` (the examples of the other chapters are `frontend-skirmish`'s) except where `frontend-endmission` is named (the glamour screen, the campaign's end mission screen with its list, `Start`, `Previous`, `Difficulty`); the message box (4.F.9) is shown only by `ui-watch-notice` (4.G.4.2).

- **Frame 305** (the ENDED frame): 124 items, a battle frame (`fc` 0); its `cursor` line `cursornormal 550 445`; one request, `MessageArrived`.
- **Frames 306 to 308**: no item (`frame 306 30 0 28d82e7e3b99a38e`, then `cursor anims/cursors.gaf:cursornormal 550 445`); 306 asks for `music_stop`, `music_category 4` (`specs/presentation-music.md`, 4.6) and `MessageArrived`, in that order.
- **Frame 309**: `fade screen 0 0 640 480 -19` and the cursor line; frame 310 none; frame 311 `fade screen 0 0 640 480 -20`; the last, frame 327, `-28`.
- **Frame 330** (`frame 330 30 0 28d82e7e3b99a38e`): `pixels bitmaps\Outcome0.PCX 0 0 640 480 @bitmaps\Outcome0.PCX:640x480:d66d6cfba2c99de6`, `clear screen 0 0 640 480 0`.
- **Frame 331**: `clear screen 0 0 640 480 0`.
- **Frame 332**: `blit ENDMSN.GUI 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER 0 0 640 480 ENDMSN.GUI 0 0`, `clear screen 0 0 640 480 0`.
- **Frame 333** (`frame 333 30 0 1931539588da8b6f`): `pixels bitmaps\outcome0.PCX 0 0 640 480 @bitmaps\outcome0.PCX:640x480:d66d6cfba2c99de6`,
  `sprite bitmaps\outcome0.PCX 261 13 390 42 anims/igtitles.gaf:igvictory:0 320 28`, `blit ENDMSN.GUI 0 0 640 480 bitmaps\outcome0.PCX 0 0`.
- **Frame 334** (24 items, all on `ENDMSN.GUI` but the last): `blit ENDMSN.GUI 0 0 640 480 bitmaps\outcome0.PCX 0 0`; the button `sprite ENDMSN.GUI 460 416 580 436 anims/commongui.gaf:BUTTONS0:8:0,0 460 416`,
  the glyphs of `Main Menu` with the underline of `M`; `quad ENDMSN.GUI 16 93 107 114 textures/logos.gaf:32xlogos:0 16,93 106,93 106,113 16,113 1,1,31,1,31,31,1,31` and the six `sprite_lit` glyphs of `Player`
  (the first `sprite_lit ENDMSN.GUI 45 98 51 108 anims/hattfont11.gaf:Haettenschweiler%20(120):80:0,-1 45 97 15`); the second row's `quad` (`32xlogos:1`, at 16 113) and the four glyphs of `Core`;
  `blit screen 0 0 640 480 ENDMSN.GUI 0 0`. One request: `ENDGAMESTATBAR`.
- **Frame 335** (48 items): the same redraw to the first row's name (18 items on `ENDMSN.GUI`), then the first kills bar (12 items, the first `fill screen 112 93 180 112 84`, the text `0` at 142), then the second row's
  hot spot and name (5 items) and its kills bar (12), all on `screen`, then `blit screen 0 0 640 480 screen 0 0`. No sound.
- **Frame 346** (84 items, all on `screen`): the redraw with the four bars of kills and losses, then the growth of the second row's losses bar to 1 (`fill screen 188 115 195 130 213`, text `1`), then the copy of the layers. Frames 336 to 345 have no item.
- **Frame 357** (144 items): the redraw with six bars, then the four growth draws of the two energy produced bars (value 1 against the maximum 100, so w = 0: `fill screen 262 95 263 110 213` and `fill screen 262 115 263 130 213`, each twice, once in each update; the text `1`), then the copy.
- **Frame 358**: the four growth draws only (48 items).
- **Frame 420** (37 items): the pressed button (with the underline in colour 0), the two growth draws of the first row's energy wasted bar (value 21), `blit screen 0 0 640 480 screen 0 0`.
- **Frame 421**: the released button, `clear screen 0 0 640 480 0`; cursor `cursorhourglass 520 426`; `BIGBUTTON` asked for.
- **Frame 422**: `blit screen 0 0 640 480 SAVE%20UNDER 0 0`, `clear screen 0 0 640 480 0`; cursor `cursorhourglass 520 426`.

The frames of `frontend-endmission` (the cursor line is `cursor anims/cursors.gaf:cursornormal 547 447` from frame 193 to 321):

- **Frame 196** (`frame 196 30 0 28d82e7e3b99a38e`): `fade screen 0 0 640 480 -19`; frames 197 none; 198 `-20`; 200 `-21`; 201 and 202 none; 203 `-22`; 205 to 215 `-23` to `-28` in every second frame; frames 216 and 217 none.
- **Frame 218** (`frame 218 30 0 8421ae126c7ced25`, the palette all zero): `pixels bitmaps\glamour\arm01.PCX 0 0 640 480 @bitmaps\glamour\arm01.PCX:640x480:6a13827bafd9008d`, `blit screen 0 0 640 480 bitmaps\glamour\arm01.PCX 0 0`.
- **Frames 219 to 226**: no item; the frame line's palette `13833ea870339d5f` (219), `47074caf4d92aead`, `dbbc84abaaf5ad37`, `a8863c290509743d`, `6200d933d9de1107`, `95bff8fffaf86e5c`, `6fcd823b86028b94` (225), `7e811aea440cf8d0` (226 and every frame to 259). Frames 227 to 256: no item.
- **Frame 257** (`frame 257 30 0 7e811aea440cf8d0`): `clear screen 0 0 640 480 0` and the request `StopStream`; frame 258 `clear`; frame 259 `blit ENDMSN.GUI 0 0 640 480 screen 0 0`, `blit SAVE%20UNDER 0 0 640 480 ENDMSN.GUI 0 0`, `clear`.
- **Frame 260** (`frame 260 30 0 1931539588da8b6f`): `pixels bitmaps\outcome1.PCX 0 0 640 480 @bitmaps\outcome1.PCX:640x480:51fbd5626e5c3bd5`, `sprite bitmaps\outcome1.PCX 261 13 390 42 anims/igtitles.gaf:igvictory:0 320 28`, `blit ENDMSN.GUI 0 0 640 480 bitmaps\outcome1.PCX 0 0`.
- **Frame 261** (177 items, all on `ENDMSN.GUI` but the last): the redraw of "The redraw with `next` true" (176 items: the background `blit`, the four buttons, the knob's 9 items, the list with `copy ENDMSN.GUI 16 385 331 458 bitmaps\outcome1.PCX 16 385 330 457 16 385` and `fade ENDMSN.GUI 18 402 332 418 30`, `Medium`, `Adjust Difficulty`,
  `sprite ENDMSN.GUI 347 384 363 394 anims/commongui.gaf:SLIDERS:6:0,0 347 384` and `SLIDERS:8` at 347 450, the two rows' hot spots and names), then `blit screen 0 0 640 480 ENDMSN.GUI 0 0`; the request `ENDGAMESTATBAR`.
- **Frame 262** (201 items): the redraw of 261 with the two kills bars at value 0 (the first row's `fill screen 112 93 180 112 84` ..., `fill screen 114 95 115 110 213`, `sprite screen 142 97 148 107 anims/hattfont11.gaf:Haettenschweiler%20(120):48:0,-1 142 96`, all on `screen`), and `blit screen 0 0 640 480 screen 0 0` last. Frames 263 to 272: no item.
- **Frame 273** (249 items): the redraw with four bars, then two growth draws of the second row's losses bar at value 1 (`fill screen 188 115 192 130 213`, the text `1` at 217 117), then the copy. **Frame 274**: the two growth draws only (24 items), the same value. **Frame 310**: the draw of that bar at 19, in the first update only (`fill screen 188 115 252 130 213`).
- **Frame 318** (322 items): the redraw with twelve bars (kills 0 and 0, losses 0 and 19, energy produced 5 and 4, metal produced 0 and 0, energy wasted 5 and 4, metal wasted 0 and 0), then the copy; frames 319 to 322 no item.
- **Frames 323, 324, 325**: the click on `Start` (4.F.7: 8 items; 8 items ending with `clear`, `cursorhourglass 520 325` and `BIGBUTTON`; the save-under's `blit` and the briefing's opening, 35 items).
- **Frames 345 to 349**: `blit screen 0 0 640 480 SAVE%20UNDER#2 0 0` and `clear` (345), `clear` (346), `clear` (347), the open of `ENDMSN.GUI` (348), the first run of the reopened screen, 180 items, with `ENDGAMESTATBAR` (349).
- **Frame 378, 379**: the click on `Difficulty`: `sprite screen 460 442 580 462 anims/commongui.gaf:stagebuttn3:4:0,0 460 442` (378), `...stagebuttn3:2:0,0 460 442` (379, `Hard`; `SKIRMISH`).
- **Frame 394** (306 items, the last `clear screen 0 0 640 480 0`; `BIGBUTTON`), **395** (`blit screen 0 0 640 480 SAVE%20UNDER 0 0`, `clear`), **396** (the main menu's opening, 38 items), **397** (`frame 397 30 0 dfd25ad73b99a38e`, 78 items, `Loop BGM`).

### G The multiplayer battle room, its dialogs, the unit restrictions and the saved-game screens

None: no stored scenario draws these screens.

### Not covered by any recording

Of the interface's slots, every stored recording calls `Load`, `Frame` and `Shutdown`: no slot is left uncalled. The
outcomes no recording covers follow, by chapter.

### A The frame, the main menu and the loading screen

- **The MULTI path** (4.A.3.4): its two branches, the multiplayer screens it opens, and the message box.
- **INTRO and Credits**: the full-screen test (a window shows `Debug:  You must be in full-screen mode to play a movie.` in a `MSGBOX.GUI` of wrap width 200 and stays on the menu; the stored host does not say whether it is windowed), the movie (`Data/<n>.zrb`, `1.zrb` to `5.zrb`; no call exists for video) and the return.
  When it has no video the module plays the sound, sets the hourglass, closes the main menu and opens it again (4.A.3.6). A held Shift key before the INTRO's selection repeats the movie (a host key state the module has no input for).
- **EXIT**: the frontend scenarios never select it; the click is recorded once, in `ui-exit-to-menu` (4.F.1, frames 84 to 86; 4.A.1.6, 4.A.3.4).
- **Keys and the right button** on the main menu: Tab, Enter, Space, quick keys, the one extra key a frame discards, and a right-button press (the kit's "Pressing" lets either button press a button).
- **The three opening dialogs** (Windows CD player, DirectX, sound driver), and the check of the game's version (4.A.3.1; the DirectX box of a run that starts in a battle is recorded once, in 4.F.1 "The recorded frames of a leave"; the version check and the other two dialogs draw nothing): it is made once, at the first opening of the main menu, and draws nothing in the recording (version `v3.0`, case-insensitive, or no file).
- **The other branches of the main-menu opening**: a lobby launch opens a different screen, and a flag sends the opening to another screen. The module never takes them.
- **Re-opening the main menu** (4.A.3.6) from any screen but the end mission screen, and with a backdrop that the picture cache still holds (the recorded return draws the `pixels` item of `FrontendX` again, 4.A.5.1).
- **The hourglass's animation** (its frame and timing between frames) and the cursor when the pointer is outside a dialog smaller than the screen over a menu (recorded only for the loading screen's `ARMMAIN2.GUI`, which keeps the hourglass with the pointer outside the layer: 274 to 276 of `frontend-skirmish`, 832 to 834 of `frontend-menu-settings`, 160 to 163 of `frontend-endmission`; 4.A.2.1).
- **The loading screen with progress** and a refusal of `StartMatch` (4.C.7, "The result of `StartMatch`").
- **`PRESENTATION_MATCH_ENDED`** (4.A.7): recorded by `frontend-endgame`, by `frontend-endmission` (a campaign mission) and by the three scenarios with `after_end` that start in a match (4.F.0); the rest of the end (4.F: a defeat, game type 3, the exit menu) is listed in 4.F's own "Not shown by any stored scenario".
- **Music and narration.** Since interface 1.18 the module also asks for the music's category, its tracks and the narration (`specs/presentation-music.md`), which replaces what this bullet says of them; the rest of this bullet is the statement at 1.17. The only music request of this chapter is the looping table sound `BGM` (`Loop`, frame 3, 4.A.3.1). The sound calls (`kit:interfaces/presentation.h`, `SoundCalls`) are `Play`, `Loop`, `PlayFile`, `Wav`, `WavLoop`, `WavFile`, `StopAll` and `StopStream`, and the sound spec (`specs/presentation-sound.md`, 4.9) gives the module
  no call that starts or changes a music track or a narration stream: `StopStream` stops one, `PlayFile` asks for a sound file from disk (the sound spec uses it for unit speech and for the options screen's test), and neither starts a stream. The module can therefore ask for the menus' `BGM` loop and for stops, and cannot ask for another track of music or for a narration; no frontend screen of this chapter plays one in the stored run.
- **Sparks and a message box above the main menu**, and a spark that reaches a button or the label (none does in the stored run).
- **The text of a translated game**: all texts here are the English strings.

### B The single player menu, the campaign screens and the mission briefing

Rules that no stored scenario reaches (the scenario that would show each is a `frontend 1` scenario that clicks the named controls):

- **U-B1** the new game screen (4.B.5): the campaign variant (4.B.5.9; both stored scenarios open the any-mission variant, B-Q1) and the any-mission button's own opening; a click on the `Arm` side button (the recorded clicks are on `Core`: its mirror is assumed); the lists' contents with a campaign other than `Arm Campaign` and a mission other than the first; the start branch's failure.
- **U-B2** the any-mission toggle (4.B.2.6; a scenario typing `DRDEATH` on the single player menu) and the active `AnyMsn` button's pictures.
- **U-B3** `LoadGame` of the single player menu (4.B.2.4): its sound and its cursor; the screen it opens is another chapter's. (`Options` is recorded: `frontend-menu-settings`, frame 55, 4.D.3, 4.A.2.1.)
- **U-B4** the briefing (4.B.6 to 4.B.8): recorded by `frontend-endmission` for the first mission of `Arm Campaign` (frames 97 to 159, and the next mission's briefing after the match, 4.F); not covered: `PrevMenu` from a briefing opened from the new game screen (the briefing opened from the end mission screen is recorded, frames 343 to 350), a briefing with more than one page or with blink words that change phase (the blink clock is the frame's tick, which does not change while a briefing is open), a mission without narration, a mission without briefing text, and whether a narration stops by itself.
- **U-B5** the campaign's start (4.B.9): recorded for the first mission of `Arm Campaign` (frames 159 to 163 of `frontend-endmission`); not covered: a failed mission load, and a start from another campaign or mission.
- **U-B6** languages: the key prefixes and the `camps-<language>`, `maps-<language>` directories, the Spanish quick key of SKIRMISH.
- **U-B7** a campaign file that cannot be read (B-Q3), a mission that cannot be loaded, a mission without a briefing, a planet that is not in the table, a word wider than a briefing line.

Not specified at interface 1.17: **B-G1** the narration stream (the interface gave no call to start one, and the module started none); since 1.18 it is `specs/presentation-music.md`, 4.10. The error boxes of 4.B.4.3 are the host's own.

### C The skirmish screen, the map selector and the match setup

Rules of the screen that no stored scenario reaches, each with the scenario that would show it:

- Cycling a slot's kind, side, team, colour, metal and energy; the right button; `CommanderDeath`, `StartLocation` and `Mapping` toggles; `Difficulty`; the second `Open` row's missing quick key moving when texts change;
  the ally icons other than 10 (a scenario `frontend-skirmish-slots` with clicks on `Player1`, `Player2`, `Allies0`, `Allies1`, `Color0`, `Side0`, `Metal0`/`Energy0` with both buttons).
- `PrevMenu`, Enter and Escape on both layers, the list's keys, mouse-wheel-like scrolling, a drag of the slider, a click on a slider end button (`frontend-skirmish-keys`).
- The cheat text (`frontend-skirmish-cheat`: keys `*`, `I`, `V`, ...).
- The refusals: no computer, no human, too many players for the map, all in one team, a map the files lack; the message boxes' drawing (the shared dialog, chapter 4.F).
- A refusal of `StartMatch` in a live host (4.C.7, "The result of `StartMatch`"); a match started with more than 4 slots, random start positions, teams (the `player<N>.team` keys), a human other than slot 0.
- A map whose TNT has no minimap; a minimap not 252 by 252; maps whose OTA lacks a `GlobalHeader`; maps with several schemas; the translation table.
- The "no skirmish maps" box.
- `TEAMICONSx` frame 0's names with offsets 0,0 (C-Q5).
- What the module does for the unsorted list when files change between uses.
- The frames in which a message box opens, a refused `Start` among them: such a frame holds the drawing of the release (the sound `BIGBUTTON` asked for first), then the box's steps 1 to 7 of 4.F.9; the selection is cleared and the layer stays.

### D The options screens, the settings and the help, briefing and game settings dialogs

Recorded in the frontend (`frontend` scope, `frontend-menu-settings`, frames 55 to 258): the options panel opened from the single player menu (4.D.3), the music page and its controls (`MUSIC`, `TRACKTYPE`, `TRACKMODE`, `UNDO`, `RESTORE`) and the panel's `CANCEL` (4.D.5, 4.D.6); the page shows `NOTRAK` and `MUSICVOL` at their opening values only. Recorded in a match (`interface` scope, kit v187): the options panel and its four pages by `ui-options-speed-undo`, `ui-options-sound-pages`, `ui-options-music-page` and `ui-options-visual-restore` (4.D.3 to 4.D.6, the `...RT.GUI` pages), and the speed page of a controller in watch mode by `ui-watch-speed` (4.D.4), and the restart dialog by `ui-restart-dialog` (4.D.10, up to its `CANCEL`).
Unrecorded: the frontend's sound, speed and visual pages (`SOUNDS.GUI`, `SPEEDS.GUI`, `VISUALS.GUI`; frames with no view, 4.D.4 to 4.D.6), the panel's `OK` (`PREV`) and its buttons `SPEEDS`, `VISUALS` and `SOUND`, the music page's disc buttons (`CDPREV`, `CDSTOP`, `CDPLAY`, `CDNEXT`) in the menus, where the player has tracks (4.D.2, 4.D.5; recorded only in a match, with no track), the clicks on `NOTRAK` and `MUSICVOL` of the frontend's music page (recorded only in a match), the help, the briefing and the game settings dialogs (4.D.7 to 4.D.9), and the `Difficulty` and `RESTART` buttons of the restart dialog. What would show them: a frontend scenario that opens the other pages from the panel
(the `frontend` scope), an `ui-dialogs`-like scenario that clicks `HELP` and `MISSION` in `gameType` 1 and 2, and a restart dialog that clicks `Difficulty` and `RESTART`. No recording exists for these: the quick keys the kit chooses on the files of the pages not recorded, every value of 4.D.6 for those pages, the panel's `CANCEL` of a player in watch mode (4.D.4), and the speed page's `RESTORE` outside watch mode (4.D.6).

Things not specified:

- **Whether `MUSIC` is grayed** on a host: not grayed (4.D.3 step 7), as every stored panel draws it (`ui-options-music-page`, frames 11 and 12, and `frontend-menu-settings`, frame 56).
- **The display size list** on a host with a screen of 1280 by 1024 or larger (4.D.5), and fullscreen hosts, whose list comes from the display driver.
- **Restart**: no interface call (4.D.10); the in-match briefing dialog asks for no narration (4.D.8). **The exit to the main menu** calls `LeaveMatch` (4.F.1, "Leaving a match early").
- **The briefing text and its paging, colour markup and blink words**: the mission briefing screen's rules (chapter 4.B); this chapter gives only the dialog.
- **The match record of a match the module did not start** (the settings and restart dialogs: its difficulty is `PresentationLoad.difficulty`, the other fields the scenario defaults, unchecked), the lobby's host settings in `gameType` 3 (the settings dialog), and the controller's watch mode when it is not set by a notice or prompt event of the match (4.D.4).
- **The palettes of the `bitmaps\...PCX` pictures** of these screens: they are not set, and the pictures show in the frontend's palette.
- **Gamma and volumes on the host**: the module has no call for them; they are options only (4.D.2).

### E The multiplayer menus: connecting, choosing and creating a game

Everything in this chapter. A scenario that would show it: a menu-start run (`frontend 1`) that clicks `MULTI`, a provider, `OK` of
the TCP/IP screen, then `New` and `Next` with the host's lists and results stored in the run (the kit gives none of them, so the
host would have to record them).

**What the module needs and the interface does not give.**

- **E-G1. Providers and connections.** No slot gives a list of connection providers (names, kinds TCP/IP, IPX, modem, serial or other),
  nor the connection attempt's result, nor the online services (names, ids, a button's result and message), nor the fact that the
  game was started from a lobby, nor the command line's `-n` provider (1 to 4) and its direct TCP/IP address, nor `-h` (host a
  game with a name). Without them the module behaves as if no switch was given, no service exists and no lobby started it.
- **E-G2. The list of games and the refresh.** No slot lists games (up to 20 entries with the fields of "The game list rows"), asks
  for a refresh, aborts it with Esc, or gives its failure. The module does not block a frame for a refresh.
- **E-G3. The settings.** No slot reads or writes the settings (`Nickname`, `Game Name`, `Password`, `TCPADDR`, `SERBAUD`, `SERPORT`,
  `MODEMNUMBERS`). The interface gives no settings call; the module therefore reads every key as absent and keeps a written value in its memory for the session.
- **E-G4. The modem names.** No slot gives the names of the host's modems, or says the modem service cannot be opened.
- **E-G5. The user's names.** The lobby player name of an online configuration, and the host's user name.
- **E-G6. The local player's join state.** Its password, its watching flag and its reject reason (the join attempt's result).
- **E-G7. The language and the score reporting service.** The preferred language's name (compared with `english`), and the reporting
  service's count and answer; with none the module acts as in 4.E.9.
- **E-G8. The connection attempt itself, the creation and the join of a game, and the battle room that follows**: the interface has
  no call that makes or observes them (`StartMatch` starts a skirmish or a campaign only).
- **E-G9. The cursor picture** the host keeps (E-Q12).

**Unrecorded and not stated further:** the exact items of each screen's opening beyond the kit's rules (the full draw, the fades and
the blits, in the order of 4.E.3 to 4.E.8); what a list with zero rows reads; how many frames the stage changes take beyond the frame
rule of 4.A.1.1 (a stage that a handler asks for runs in the next step of the frontend); the host's view of `Esc` during a refresh; the
results of `ReportError` and the report screen's `OK` beyond what 4.E.9 says.

### F The end of a game, and the generic dialogs of the frontend

Recorded by `frontend-endgame` (frames 305 to 431; 4.F.0 lists them by frame): the ENDED frame and the frames after it, the screen fade, the end mission screen's opening (end state 5, branch C, game type 2, a win), the bars and their sounds,
the click on `Main Menu` and the return to the main menu. `frontend-endmission` (frames 193 to 461; 4.F.0 lists them by frame) shows the campaign variant: a first mission won with `+iwin`, the glamour screen, the end mission screen, `Start` with the briefing of the next mission and its `Previous`, `Difficulty` and `Main Menu`. **Not shown by any stored scenario**: a defeat, game type 3,
the skip by a third key code, end state 8, the exit menu's paths (4.F.1) and the frontend's message boxes (the one stored box is the watch mode notice of a battle, `ui-watch-notice`, 4.G.4.2). A scenario that clicks `Start` with fewer than two players in the skirmish setup (`There must be at least one player and one computer opponent`)
would show 4.F.9; `ui-dialogs`, whose run ends by its exit menu's `Yes`, would show the exit paths if the run went on.

Not settled by the stored data:

- **The score's arithmetic** (4.F.3) with a non-zero time or kill count: both recorded scores are 0.
- **The ENDED frame's own closes** (4.F.1, 2): the items of closing a layer that has a save-under; the stored battle's layers close with no item (frame 306 has none), and the position of any such item (the ENDED frame or the next) is taken from the order of the steps.
- **End state 8, key commands on at the end of the bars, and the skip**: the stored click comes while the last bar is growing.
- **Branch A** of end state 5 (the movie) and a defeat's banner `igdefeat`: the glamour screen (branch B) and the banner `outcome1` are recorded by `frontend-endmission` (frames 218 to 260, 4.F.6, 4.F.7).
- **The current FNT font after a match**: `comix` (height 14) or `console` (height 11), which sets the message box's line step
  (19 or 16, 4.F.9) and the font of the `Click to continue.` string.
- **The glamour sound and the ending movie**: the interface has no call to play a video; the glamour sound is `StartNarration` since interface 1.18 (`specs/presentation-music.md`, 4.10).
- **The mission status's other writers** (chapter 4.G), the mission names, the mission list's selection: chapter 4.B.
- **The reject reason's paths are dead in the module.** The kit gives no reject reason (gap 3, E-G6): the module holds every reject reason as 0, so the rules that act on a reason other than 0 never run: the message box of 4.F.8 (end state 0; end state 1 then finds no `MSGBOX.GUI` on top and goes to end state 2 at once), the message box of the game list screen's step 8 and the reason's reappearance after a failed attempt (4.E.7), the return to the connection screens by the room's step 2 (4.G.2.5) and the reset of the reason when the room is left, with the table of reason texts (4.E.10, 4.F.8). They are written for the rules of the game, and no frame of the module shows them.

### G The multiplayer battle room, its dialogs, the unit restrictions and the saved-game screens

Everything in this chapter. Scenarios that would show it: a scenario of `game_type 3` that starts at the lobby (the kit
runs skip it; `kit:docs/scenario-format.md`, section 3.3), a `frontend` scenario that enters the multiplayer screens, one with
the tab menu's `ALLIES` button clicked (`display-tab-menu` stops at the menu; `ui-share-flag` clicks `CONTROL`, 4.G.4.2), one that opens `RESTRICT2.GUI` from the room, and
`input` scenarios that open the F2 menu's `LOADGAME` and `SAVEGAME`. The seven scenarios `save-midgame`, `save-targets`, `save-camera`, `load-midgame`, `load-targets`,
`load-camera` and `load-input` reach none of the rules of 4.G.7 and 4.G.8: they save and load without a menu (4.G.8, "The scenarios"). The kit's own account of what its scenarios cover has no multiplayer lobby (`kit:docs/scenario-format.md`, section 3.5). Not specified: what the colour request and the colour
allocation do; how the display modes are sorted; the `.OVR` files; the text that `RES<i>` shows for a non-human slot of the
local machine (`n/a`).

### Where each chapter starts in the stored list, and what the chapters need of each other

### A The frame, the main menu and the loading screen

**This chapter needs:**

- the widget kit (interface spec 4.3): layers, the full draw, the redraw, the buttons' pictures and texts, the selection box, the update's steps and the colour table;
- the interface spec's 4.5 ("The light bars", frame 275) and 4.6 (the minimap, which hands its items to the battle spec's 4.E.9 to 4.E.14, "The load's events: the frame before the first view": the minimap pictures of frame 274);
- the sound spec 4.2 (the gates of a menu sound) and 4.8 (the `StopAll` of the load at frame 274);
- the battle spec 4.D.2 (the view stream the sparks draw from, and the `View` count) and 4.E.14 (the loading frames' minimap);
- the chapters of the screens the main menu opens (`SINGLE.GUI`, the multiplayer screens, the movies' replacement), for their openings and blanks.

**This chapter provides:**

- the **frame line's palette** rule (4.A.1.5), the **cursor line** rule (4.A.2.1) and the rule of where a frame ends (4.A.1.1);
- the **picture cache** and the **backdrop** (4.A.5) for the screens that load `singlebg` and others;
- the **loading frames** (4.A.6), the match start and the end of a match (4.A.7);
- the view-stream draws of the sparks before a match and of a match the menus start (4.A.4, 4.A.6.4).

**Where each screen starts in the display list of the reference run of `frontend-skirmish`** (not in the kit; frame numbers of that list; the clicks are the left presses and releases of `kit:reference/scenarios/frontend-skirmish.txt`, `input 0.N` being delivered to frame N + 1):

| Screen | Opening draws in frame | First idle frame | Last frame holding its items | The click that follows it |
| --- | --- | --- | --- | --- |
| main menu `MAINMENU.GUI` (this chapter) | 2 (first draw), 3 (backdrop) | 4 | 23 | move 188 402 (frame 21), press 22, release 23: `SINGLE`, sound `BIGBUTTON` at 23 |
| `SINGLE.GUI` | 23 (its opening draws, then the blank), 24 (backdrop `singlebg`) | 25 | 73 | move 506 187 (71), press 72, release 73: sound `SKIRMISH` at 73, hourglass at 73 |
| `SKIRMISH.GUI` | 74 | 75 | 273 (its items stay under `SELMAP.GUI` from 123 to 193, dimmed by `fade -24` at 123) | move 322 388 (121), press 122, release 123: opens `SELMAP.GUI`, sound `SKIRMISH` at 123 |
| `SELMAP.GUI` (494 by 420 at 84 12, over `SKIRMISH.GUI`) | 123 (the opening draws, the second save-under, the map pictures) | 124 | 193 | move 190 167 (171), press 172, release 173: no sound (a list row); move 485 346 (191), press 192, release 193: closes it, sound `SMALLBUTTON` at 193 |
| `SKIRMISH.GUI` again | 193 | 194 | 273 | move 500 276 (221), press 222, release 223: sound `SKIRMISH` at 223; move 550 445 (271), press 272, release 273 (`Start`): sound `BIGBUTTON` at 273 |
| the loading (this chapter) | 273 (blank), 274, 275 | | 275 | none |
| the match | 276 (tick 1, steps 1, `matchEvent` LOADED) | | | |

The sounds of `frontend-skirmish` by frame: 3 `Loop` `BGM`, 23 `BIGBUTTON` (this chapter), 73 `SKIRMISH`, 123 `SKIRMISH`, 193 `SMALLBUTTON`, 223 `SKIRMISH`, 273 `BIGBUTTON` (the Start, this chapter's frame), 274 `StopAll` (this chapter's frame).
The cursor is the hourglass in frames 23, 73 and 273 to 276 only.

**The scenarios that follow the single player menu's other buttons** (the lists of the other chapters give the details): `frontend-menu-settings` opens the options panel at frame 55 (4.D.3), the music page at frame 97 and closes the panel with its `CANCEL` at frame 257 (4.D), opens the new game screen at frames 290, 410 and 578 (4.B.5), and starts a match from the skirmish screen at frame 831 (4.A.6.2); `frontend-endmission` opens the new game screen at frame 56, the briefing at frame 97 and releases the briefing's `Start` at frame 159, whose match loads in frame 161 (4.B, 4.A.6.2), and ends its match with the screens of 4.F from frame 193.

### B The single player menu, the campaign screens and the mission briefing

**Needs from other chapters:**

- **4.A (the main menu and the frontend's frame):** the SINGLE button's rule (frame 23: its sound `BIGBUTTON`, the hourglass, the close of the main menu layer `blit screen 0 0 640 480 SAVE%20UNDER 0 0`) and the opening of the single player menu in that frame; the rule for the frontend's backing picture of a layer (4.B.2.2 item 1, 4.B.6.2); the palette and colour table at the frontend's start;
  the loading screen's frames after `StartMatch`; the main menu's opener, which the single player menu's PREVIOUS MENU returns to; the view stream's draws of the main menu's sparks (the stream is one: section 5).
- **4.C (the skirmish menu):** the opener of the skirmish menu, which blanks the screen (`clear screen`, which ends frame 73) and draws frame 74; the skirmish menu's entry reading the saved side and difficulty (4.B.3).
- **The widget kit (the interface spec, 4.3):** the button, list, slider and label rules; the selection box; the kit's close of a layer; the hot spot callbacks run at each update; the key record and the layer's text rule.
- **The sound part (`specs/presentation-sound.md`):** the request of a named sound at -585 (4.8), its gates (4.2).

**Provides:**

- the single player menu's frames (4.B.2), the **session values** (4.B.3) that the skirmish menu and the end-of-mission screens read, the **campaign and mission data** of 4.B.4 that the new game screen and the briefing read, the **`PresentationMatch` of a campaign mission** (4.B.9), and the functions of 4.B.11.

### C The skirmish screen, the map selector and the match setup

**Needs from other areas / specs:**

- The kit (interface spec 4.3): the layers' opening and closing, the full draw, the dim, the save-under, the buttons, stage buttons, labels, hot spots, lists, sliders, wrapping, quick keys, the keyboard (4.3.10), the update and hover help.
  This chapter states in addition the **backing picture** (4.C.1), the list's **`copy` from the backing picture** (4.C.5) and the recorded **vertical slider** (4.C.5).
- The frontend frame (chapter 4.A): the order within a frame (cursor, layers' blit, update), the cursor line (`cursornormal` or `cursorhourglass`, the one rule of 4.A.2.1), the screen blanking (a `clear screen` item that ends a frame), the picture cache, the loading screen (frames 274 and 275), the screens entered and left (the single menu's `Skirmish` click calls the entry, `PrevMenu` returns to it).
- The shared message box (chapter 4.F, generic dialogs): the six boxes named in 4.C.5 and 4.C.7 (the text and the width in each).
- The sound spec: the gates and the exact requests (sections 4.8, 7 example 8).
- The files service, the read calls only (`kit:docs/module-abi.md`, section 17): `FindFirst`, `FindNext`, `FindClose` for the map list; `OpenRead`, `Length`, `Read`, `Seek`, `Close` for the TDF reading and the TNT; the TDF reading; `gamedata/sidedata.tdf`; `anims/skirmish.gaf`, `anims/commongui.gaf`, `textures/logos.gaf`.

**Provides:**

- The map's information and picture (4.C.6) and the map list (4.C.5), used by any other screen that shows a map (the multiplayer's map list and its view-map dialog use the same picture and the same labels).
- The skirmish `StartMatch` (4.C.7) and the stored settings (4.C.4).
- The translation lookup (the identity in the stored runs).

### D The options screens, the settings and the help, briefing and game settings dialogs

Needs:

- the interface spec 4.3 (every kit rule used: layers, merging, sliders, labels, buttons, selection box, quick keys, dim, view-centred, save-under, the changed flag), 4.8.2 to 4.8.4 (the menu, the panel, the pages, the exit menu, the question);
- the sound spec 4.2 (the gates), 4.8 (`StopAll`, `Loop` of `BGM`, `PlayFile` of `explode.wav`) and its section 3 (the sound options, whose values this chapter changes);
- the battle spec (the kept pictures, `B-Opt-1`, `B-Opt-2`, the units' shadow option): this chapter changes them;
- chapters 4.B and 4.E: the `Options` and `SETTINGS` buttons, their sounds and cursor; the frontend's cursor; the picture and palette rules of a menu's backing picture;
- chapter 4.B: the briefing text rules (4.D.8), the side the campaign menu chose (the font of the briefing);
- chapter 4.G: `LOADGAME` and `SAVEGAME` of the options menu;
- `StartMatch`'s record: kept for 4.D.9 and 4.D.10 (State, below).

Provides:

- the option values of 4.D.2 (message lines, text scroll, scroll speed, interface type, unit chat levels, the sound options, the visual options), read by the interface spec 4.7, the sound spec and the battle spec;
- the options panel of the frontend, the pages, the dialogs of 4.D.7 to 4.D.10 and the sounds each plays.

### E The multiplayer menus: connecting, choosing and creating a game

**Needs from other areas.**

- **Chapter 4.A (the main menu).** `MULTI`'s sound, cursor, `maps/multiplay.tdf` check and message, and the step that asks for the provider
  stage (4.E.2); the backing picture rule (the blank-first and palette options of setting a picture, and the line `blit <layer> 0 0 640 480
  bitmaps\<name>.PCX 0 0`); the frame rule for a stage that a handler asks for; the cursor rule outside a layer; the main menu that
  the provider screen's `Previous Menu` returns to.
- **The widget kit** (interface spec, 4.3): everything about layers, gadgets, keys, the selection box, the help text. This chapter
  states the emptying of a too-long text input made current (E-Q1) and the list rules of 4.E.1 (set rows, select row, the slider's
  activity).
- **The options chapter**: the options panel the provider screen's `Options` opens over itself.
- **The settings**: the three stored strings are read as absent at `Load` and are not saved (E-G3).
- **The lobby and the battle room's chapter**: everything after the game is created or joined, and the reject reasons.
- **The message box**: one definition for all chapters (the "shared" box of Exactness).
- **The sound spec**: the gates of its 4.2 for every sound named here.

**Provides.** The names and texts of the multiplayer screens, the stored strings and the message boxes of 4.E.10 for the other
chapters; nothing the gate judges.

### F The end of a game, and the generic dialogs of the frontend

**Needs from other areas:**

- Chapter 4.B (campaign menus): the campaign's mission names and count, the "mission with index n exists" test, the mission index and its
  selection, the state-13 briefing and its back button (which reopens 4.F.7), the difficulty option, the `glamour`, `glamoursound` and
  `nomovie` keys' file rules, the new-campaign reset of the mission status table.
- Chapter 4.A (the main menu): the main menu the end screens go to, the frontend error text, the main menu's message boxes.
- Chapter 4.G (saved-game screens): `LoadGame` and `SaveGame` of 4.F.7; the mission status table in a saved game.
- The widget kit (interface spec 4.3): every rule named above.
- The sound spec 4.7: the menus' sound rule (`Play` at volume −585, no position).

**Provides:**

- To every chapter: the message box (4.F.9), the word wrap (4.F.10) and the width cut (4.F.11).
- To chapter 4.B: the statistics copy's result and mission status writes (4.F.13), and the end mission screen as the back target of the
  briefing.
- To the interface spec: the ENDED frame's duties (4.F.1: the copy and the closing of the layers).
- To the kit: gaps 1 to 4 (4.F.2), and the missing calls to stream a sound, to play a video and to set the music category (the narration stream and the category are calls since interface 1.18, `specs/presentation-music.md`).

### G The multiplayer battle room, its dialogs, the unit restrictions and the saved-game screens

Needs: the widget kit (the interface spec, 4.3: layers, lists, sliders, text inputs, hot spots, key commands, the
update); the frontend spec's common rules (backing pictures, the message box, the loading screen, the opening sequence,
the main state machine that enters and leaves the room, the skirmish selector's map picture); the tab menu (4.8.5); the sound
spec (4.2, 4.3: names and gates); `StartMatch` and `PresentationMatch`. Provides: the multiplayer room's match record
(4.G.2.10), the map list rule (4.G.3.1), the player-list rule (4.G.5.2), the limit-list file (4.G.7.3), the saved game list rows (4.G.8).

### G-Gaps: what the interface lacks

1. `PresentationFrameInput` carries no slots, chat lines, pings, ready flags or network events; the module therefore describes the room as a function of the lobby model.
2. `PresentationMatch` has no field for `maxUnits`, cheat codes, watchers allowed, game closed, per-unit limits, the allowed unit set or which slot is remote; the module therefore prepares none of them for the match.
3. The interface has no command or call for the allies dialog (set and clear an alliance, allied victory), the control dialog's reject a player, the room's team, side and colour changes, or chat to other players (`Console` takes only `+` lines); the module therefore changes only its own screen state for them.
4. The module's files imports are the 13 read calls (`OpenRead`, `Close`, `Seek`, `Tell`, `Read`, `Length`, `LengthByName`, `ReadAt`, `MatchWildcard`, `FindFirst`, `FindNext`, `FindClose`, `CountDirectoryEntries`). The interface gives no call that writes or deletes a file, makes a directory or reads a saved-game bank, and no byte layout of a saved game; the module therefore writes no limit list and no saved game, deletes no file, makes no directory, reads no saved-game summary (the saved-game lists are empty) and no `.OVR` override, and takes the order of the unit definitions from the listing of `units\*.fbi`.
5. The map's header checksum (4.G.2.6) is a field of the parsed `.ota` record that the kit does not describe; the module therefore reads it as the value the record gives.
6. The interface gives no display modes the host offers and no call that changes the display size, no loading of a saved game from the menus (the kit's `kit:docs/presentation-interface.md`, section 5, says it is not a call) and no saving of the game; the module therefore does not specify them.
7. `ViewPlayer` lacks the team (`alliance`, the lobby's team number 0 to 5), `alliedBy` (who has allied with the viewer), the kind of a remote player (its `type` 3 is any player of another machine, human or computer, which the view numbers as 3) and the game index. It has `allied` (1 when the player is allied to the viewer) and `controllerAllied` (1 when the controller, who is not the viewer, is allied to the player): the allies dialog is opened over a battle and its `allied[i]` half (4.G.5.3) is the view's `allied`, `alliedBy` being the half the view lacks; the room is drawn with no view, and no screen of this part reads `controllerAllied`. The module therefore uses the lobby model's numbering for a slot of the room (the values 1, 2 and 3 of `type` are the kit's, `kit:interfaces/view.h`, and the module uses them as the lobby's numbers).
8. The kit states the menu clock as 33 milliseconds for each frame drawn, and gives for its three timers of the interface the reading 33 x (f - 1) x 30 / 1000 rounded down at frame f of a run (`kit:docs/display-log.md`, "Three timers of the interface"). The frontend's own timers (the briefing's, the room's and the restrictions' clocks) are not among the three, and the briefing's own clocks, before and after a match, are judged only by the panorama and planet of `frontend-endmission` (frames 98 to 158 and 326 to 343, 4.B.1) while no stored frame judges the room's and the restrictions' clocks; the module therefore reads them as the same frame clock, the menu tick of 4.B.1 (recorded for the end screens, 4.F.4), which fixes the frame offset of the room's and the restrictions' clocks (section 2, "Kit gaps").

## 8. Kit version

Kit `interfaces-v235` and `reference-traces-v114`.

The music and the narration (the requests of `MusicCalls`, `kit:interfaces/presentation.h` 1.20, and the draws of its picks) are stated at `interfaces-v249` and `reference-traces-v119` in `specs/presentation-music.md`; where a passage of this spec points there, that spec's rule replaces what this one says. The start of the table of track categories (4.D.2, its row in the table of the options' first values) and the number of tracks in 4.D.2, "The music player's tracks", are stated at that pair too. The pin above holds for the rest of this spec.

What a click on a side picture draws (4.B.5.6) is stated at `interfaces-v252` and `reference-traces-v120`.

The NaNs rule of section 2 is stated at `interfaces-v237`, the first kit that has the canonical-NaN rule (ABI section
3.3). The pin above holds for the rest of this spec.

The gate judges this part, as amended by the leave and the graphics-runtime call, against `interfaces-v235` and `reference-traces-v114`; its other statements were written and checked against `interfaces-v197` and `reference-traces-v101`, and the amendment changes none of them:
`kit:interfaces/presentation.h`, version 1.17 (the interface of the module is `presentation` 1); `kit:interfaces/view.h`, version 3.2 (`kit:docs/view.md`), which the manifest asks for as `view` 3;
`kit:interfaces/files.h`, version 3.0 (`files` 3); `kit:interfaces/host.h`, version 3.2, for the scope name of 4.D.2; and `kit:interfaces/sim_events.h`, version 1.0, for the kinds of sim event named in section 2. The frontend sends one
command, the control dialog's `PLAYERS_SET_WATCHING` (4.G.4.2), whose payload struct `PlayersSetWatching` is in `kit:interfaces/players.h`, version 5.5.

**What the stored recordings hold of this spec.** The recorded parts are those of the `frontend` scope (section 2, "What the frontend scope needs"):

- the three loading frames of each of the 152 recordings of `kit:reference/presentation`, whose items are the interface spec's minimap pictures and light bars and, in the recordings that start at the menus, the frontend's (4.A.6);
- `frontend-skirmish`, frames 1 to 275: the main menu, the single player menu, the skirmish screen, the map selector and the start of a match (chapters 4.A, 4.B.2, 4.C);
- `frontend-still-mouse`, frames 1 to 275: the same menus with the same input but one move, whose frame 275 has the pointer at 385 155 (4.A, "The three menu scenarios"); its frames 276 to 304 are a battle of 30 ticks (the battle spec's and the interface spec's), and the run stops there;
- `frontend-endgame`, frames 1 to 275 (the same menus, to a skirmish of two players that `iwin` ends at tick 30), the battle's frames 276 to 305 (the battle spec's and the interface spec's), and frames 306 to 431, the end of the game: the fade,
  the statistics screen, a click on `Main Menu` and the main menu (chapter 4.F);
- `frontend-menu-settings`, frames 1 to 862: the single player menu's options panel and its music page (frames 55 to 258, chapter 4.D), the new game screen opened three times, with clicks on its side and difficulty buttons and `Previous Menu` (frames 290 to 367 and 410 to 451, 4.B.3, 4.B.5), its third visit (frames 578 to 619), which opens with `Arm` and `Medium` again after the skirmish screen was entered (4.C.4), the skirmish screen itself (frames 494 to 535, 662 to 703 and 767 to 831; the map selector is open in frames 703 to 767), the load of the match after the options panel was opened (frame 832, 4.A.6.2) and the match's first 29 frames, frames 834 to 862 (the battle spec's and the interface spec's);
- `frontend-endmission`, frames 1 to 192: the menus to the first mission of `Arm Campaign`, the new game screen, the briefing, the campaign start (4.B.3 to 4.B.10, 4.A.6) and its 30-tick battle (the battle spec's and the interface spec's), then frames 193 to 461, the end of the mission: the fade, the glamour screen, the end mission screen with the briefing of the next mission, `Difficulty` and `Main Menu` (chapter 4.F, 4.A.7);
- the frames after the end of `endgame-army`, `view-victory` and `view-defeat`, matches that start with no menus (chapter 4.F);
- `ui-watch-speed`, a match with no menus (game type 3, the setup of `ui-watch-notice`): the watch mode notice in frame 333 and its `OK` in frames 343 to 346 (4.G.4.2, 4.F.9), which set the watch flag, and frames 348 to 375, the in-game options panel's speed page for a controller in watch mode: its opening, the slider, `UNDO`, `RESTORE` and `PREV` (4.D.4, 4.D.6; the other items of these frames are the battle spec's and the interface spec's).

Chapters 4.E and 4.G, and the screens of 4.B and 4.D that these scenarios do not open, are Unrecorded. No recording opens a layer of the saved-game screens (4.G.8).

**The other specs of the module** this spec cites by file name: `specs/presentation-interface.md` (ozgb/btm main, pinned `interfaces-v191` and `reference-traces-v98`) for the widget kit
and the in-game dialogs, `specs/presentation-battle.md` (ozgb/btm main, pinned `interfaces-v180` and `reference-traces-v91`) for the view stream and the minimap,
and `specs/presentation-sound.md` (ozgb/btm main, pinned `interfaces-v148` and `reference-traces-v76`, `kit:interfaces/presentation.h` version 1.4) for the sound table, its gates and the sounds of the match load.
