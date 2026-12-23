# presentation-interface

This is the part of the `presentation` module that runs the in-game interface: the widget kit that the `.GUI` panels
are drawn and driven by, the side panel and the build menu, the top bar and the bottom panel, the score panel, the
minimap, selection, the cursor, the keys, the chat line, the dialogs drawn over the battle (the tab menu, pause, the
options panel, the exit menu and the share dialog), and the commands the interface sends. It is one of the
specs that fill in the one `presentation` module by section (`kit:docs/presentation-interface.md`, section 1): the battle
view's items, its particles, its camera follow and shake and its draws from the view stream are in
`specs/presentation-battle.md`; the frontend's screens, and the dialogs of frames with no view, are in `specs/presentation-frontend.md`;
what is heard is in `specs/presentation-sound.md`, and the music and the narration (interface 1.18) in `specs/presentation-music.md`. Where this spec says "the battle spec", "the frontend spec" or "the sound spec" it means
those files: the battle spec (ozgb/btm main, `specs/presentation-battle.md`, pinned `interfaces-v180` and `reference-traces-v91`), the sound spec (ozgb/btm main) and the frontend spec
(ozgb/btm#110, not merged).

A reference to "section 4.3" (or any other number) means that section of this spec; "the battle spec's 4.E.6 'Input: what moves the
camera'" means that section of `specs/presentation-battle.md` (ozgb/btm main), named by its
number and title there so that the title still finds it when the battle spec is renumbered. "(Unrecorded)" marks a rule that no stored scenario reaches: no gate
judges it, and it is stated so that the module behaves as the reference does all the same. Each is the reference's
behaviour, taken from the reference and not guessed, in cases that the stored scenarios do not reach. The exceptions are
the module's own choices, named as such where they are stated: a text input's Insert and Ctrl+V keys, the Ctrl+F9
and `~` keys, the gamma and volume options in a match, the `RESTART` of the restart dialog (section 4.8.4), what the build site test reads in a cut view (section 4.4.7),
and three about input passes: the second pass in the first frame of a run of frames with `steps` 0, the pass that takes
an event of an `input t.f` line between two frames that run ticks, and the pass that takes an event of an `input t` line
in the frame that ends such a run (section 4.1, "Input passes"). Section 7, "Not covered by any recording", lists them
among the rest. "(decided in ozgb/byte-tactics-moddable#N)" marks a value the module takes for a fact the kit does not give,
or for a call that the host does not take a tick for, as the maintainer decided in that closed issue (section 2, "Kit gaps").

## 1. Role

In a match the interface turns the player's raw input into the game's commands and draws what the player uses to give
them. For each frame it reads the view, the sim events and the input of the frame (`kit:docs/presentation-interface.md`,
section 2), keeps its own state (the selection, the control groups' last recall, the order mode, the open panels and
dialogs, the camera's scroll as input moves it, the minimap's pictures, the panels' last drawn values), and gives:

- the display items of the panels, the minimap, the menus drawn over the battle and the cursor, which the gate
  judges in its `interface` scope (`kit:docs/presentation-gate.md`, "The four scopes");
- the records of the UI log that are the interface's (`select`, `group`, `groupsel`, and `scroll` as input moves the
  camera), through the `interface` calls;
- the commands of `kit:docs/commands.md`, section 8, through `Send`, and a `+` chat line through `Console`;
- the sounds its buttons and orders ask for, through the `sound` calls.

It never writes the state block and calls no slot of another subsystem.

## 2. Interface

### Slots (`kit:interfaces/presentation.h`, version 1.17)

| Slot | When the core calls it | This spec's part |
| --- | --- | --- |
| `Load` | once, before the first frame | the interface's state is set as section 3 says, from `PresentationLoad`'s `interfaceType`, `debugKeys`, `side`, `fromSave` and the page bits (`pageBitCount`, `pageBits`); nothing is drawn |
| `Frame` | once for each frame the run draws | section 4: the frame's timeline (4.1), and each part's items, records, sounds and commands |
| `Shutdown` | once, after the last frame | nothing observable |

`Frame` returns 0 in every frame this spec describes but one: the frame that handles the `Yes` of the exit question
with the intent "to the desktop" ends the game and returns 1, the module being done (`kit:interfaces/presentation.h`;
section 4.8.4). The frontend spec says when else it returns 1.

### The manifest entry

The kit's entry (`kit:wasm/modules.json`, the entry named `presentation`) is the module's entry, and this spec follows it
exactly; `kit:docs/module-abi.md`, section 17, states it in full. The battle spec's section 2, "The manifest entry", lists
the imports with their kinds at `kit:interfaces/presentation.h` 1.9; version 1.10 adds two (versions 1.11 to 1.14 add no call; 1.14 adds a command kind, section 2, "Commands"; 1.15 adds the frame's `frameTime`; 1.16 adds `LeaveMatch` and 1.17 `GraphicsRuntimeTooOld`, the last two calls of the `interface` group; 1.18 adds the group `music`, its `majors` entry `music` 1 and its five calls, making six groups and 80 calls, and 1.19 four more calls of that group, making 84, which `specs/presentation-music.md`, section 2, "The manifest entry", states):
`display.PictureFromTarget`, `[linear linear int int int int] -> void`, the 41st display call, and
`interface.RestoreSpeed`, `[int] -> void`, the tenth interface call:

- `name` and `interface`: `presentation`.
- `majors`: `presentation` 1, `display` 1, `sound` 1, `interface` 1, `commands` 1, `files` 3, `view` 3.
- `data_base` 688128 and `table_base` 528; `data` is empty; `blocked`, with no `fuel_budget` and no `size_budget`.
- `exports`, in this order: `Load` (`[linear] -> int`), `Frame` (`[linear] -> int`), `Shutdown` (`[] -> void`).
- `imports`: `env.memory`, `env.__indirect_function_table`, and the five groups of section 17, each call as a
  function, and nothing else (the host refuses any other import before the module's code runs,
  `kit:docs/presentation-interface.md`, section 4). That is 75 calls (41, 8, 12, 1 and 13), as the manifest's entry lists
  them:
  - `display`: all 41 calls of `DisplayCalls`, by the names and kinds of the entry. This part makes `FrameBegin`,
    `FrameEnd`, `Palette`, `TargetCreate`, `TargetFree`, `Target`, `Clip`, `Picture`, `PictureFromTarget`, `Cursor`,
    `Sprite`, `SpriteLit`, `Quad`, `Blit`, `Clear`, `Fill`, `Fade`, `Gray`, `OutlineLit`, `Line`, `Text` and `Pixels`;
    the others are the battle spec's or the frontend spec's.
  - `sound`: all 8 calls of `SoundCalls`. This part asks for its sounds with `Play` (section 4.4, "interface sound"),
    and queues a unit's select speech, which the sound spec plays with `PlayFile` (its 4.6); it makes no other sound
    call.
  - `interface`: all 12 calls of `InterfaceCalls`. This part makes `Select`, `Group`, `Groupsel`, `Console`, `Pause`
    (section 4.8), `LeaveMatch` (section 4.8.4), `Speed` (`[int] -> void`, sections 4.7 and 4.8.3) and `RestoreSpeed` (`[int] -> void`, section
    4.8.3); `Scroll` and `View` are made by the battle spec (its 4.E.15 "The interface records"), which owns the camera
    and the count of draws from the view stream, and `StartMatch` and `GraphicsRuntimeTooOld` by the frontend spec.
  - `commands`: `Send`.
  - `files`: the 13 read calls of section 17. This part opens the `.GUI` files, the GAF files whose frames it measures,
    the units' 3DO models,
    the side data, the unit, weapon and feature definitions, the palettes and the map's file (section 4.2, "Files").
- Memory, from the manifest's top level (`kit:docs/module-abi.md`, section 2.1): the window of 32768 bytes from `data_base`;
  `scratch` `[720896, 327680]`, where the host puts the load record and each frame's input with its arrays; the `view`
  region, where it puts the frame's view; and `presentation_memory` `[354025472, 67108864]`, the module's own.
- The fuel counter is set before each `Frame` to the host's value, 2147483647 (`kit:docs/presentation-gate.md`, "Running a
  module").
- NaNs: the module keeps the canonical-NaN rule, version 1 (ABI section 3.3, in the kit from `interfaces-v237`). Its
  build runs the kit's canonical-NaN pass, or one written from the rule, on the linked module, before or after the
  fuel pass, and last the kit pass's `--check` on the module as it ships, which must exit 0 (`specs/TEMPLATE.md`,
  section 2, "NaNs", gives the tool, its exit status and why the order does not matter). The engine's loader refuses a
  module that breaks the rule, and the module cannot count on the engine to rewrite it at load
  (`specs/engine-core.md`, section 4.9).

### What a call carries

- **Items.** Each display call carries the fields of its kind's row in `kit:docs/display-log.md`, "Kinds", in that order;
  the host writes the item's area from the call and the clip (`kit:docs/presentation-interface.md`, section 3). This
  spec writes each item as the display log shows it, `kind target x0 y0 x1 y1 fields`, with the area included so
  that a rule can be checked against a stored list; the module makes the call, and the area follows. A name passed to
  a display call is spelled as `kit:docs/display-log.md`, "Names", spells it (a space as `%20`).
- **The clip decides the scope.** An item on `screen` whose clip rectangle lies inside `128 32 640 448` (`128 32 W H-32` at another size, section 4.11) is judged
  in `battle`, every other item of a frame with a view in `interface` (`kit:docs/presentation-recordings.md`, "The
  rule"). Every item below therefore names the clip it is drawn with: "the whole screen" is `0 0 640 480`, "the
  battle view" is `128 32 640 448` (`0 0 W H` and `128 32 W H-32` at another size, section 4.11). In a frame with a view the frame line and the cursor line are not items: `ic`
  does not count them, but `io` and `is` hash them (the frame line first, the cursor line last; same doc, "scopes.txt"),
  so a frame with a view and no interface item has `ic` 0 and `io` = `is` = HB of those two lines, not
  `cbf29ce484222325` (`view-overlays`, frames 214 to 218). The module makes both lines: the frame line with
  `FrameBegin` and the palette it last gave with `Palette` (section 4.1, "The order of one frame"), the cursor line with
  `Cursor` (step 7); the host writes them from those calls (`kit:docs/presentation-interface.md`, section 3, the table of
  `display` calls).
- **Commands.** `Send(event, size)` takes the payload struct of the kind, with `size` its `sizeof`: `AiSetSquad` 12
  bytes, `LosRadarShareMap` 12, `OrdersCancel` 12, `OrdersQueueBuild` 44, `OrdersGroupCommand` 112 (for
  `ORDERS_GROUP_COMMAND` and `ORDERS_GROUP_BUILD`), `PlayersGiveUnit` 48, `PlayersSetStore` 24, `PlayersSetWatching` 16,
  `PlayersTransfer` 28, and the 8-byte headers `PlayersEventHeader` and `UnitsEventHeader` for `PLAYERS_COMPACT_RANKS`,
  `PLAYERS_LEAVE_GAME` and `UNITS_FORGET_ATTACKER`. The kind is the first field: 226 `AI_SET_SQUAD`, 136
  `LOS_RADAR_SHARE_MAP`, 296 `ORDERS_CANCEL`, 289 `ORDERS_QUEUE_BUILD`, 297 `ORDERS_GROUP_COMMAND`, 298
  `ORDERS_GROUP_BUILD`, 192 `PLAYERS_GIVE_UNIT`, 196 `PLAYERS_TRANSFER`, 197 `PLAYERS_SET_STORE`, 202
  `PLAYERS_LEAVE_GAME`, 205 `PLAYERS_COMPACT_RANKS`, 206 `PLAYERS_SET_WATCHING` (kit v189), 398 `UNITS_FORGET_ATTACKER`. Every field the payload struct has
  is given; a field this spec does not name is 0. `PlayersSetWatching` is the header (the unit 0) and `player`, `watching`: the control dialog's
  Watching button sends it (the frontend spec's 4.G.4.2); the player's flag is stored, and its record sent to the other machines, before the next tick.
- **A unit in a payload** (`h.unit`, `target`, a `PlayersOwnershipRecord`'s unit) is a ref: "the ref of unit `i`"
  is `3315584 + 280 * i`, with `i` the unit's `ViewUnit.id`, and "no unit" is 0 (`kit:docs/commands.md`, section 2, "A
  unit ref written by a presentation module"). It encodes the unit's index and is not an address; the host writes the line `units 3315584 280` in every run that plays a module, whether or not the menus started the match. A decoded record of `kit:reference/commands` shows the unit's index
  (section 7, example 7.5, has one).
- **The UI records.** `Select(count, units)`, `Group(n, count, units)` and `Groupsel(n, count, units)` take unit
  indices; the host writes them in ascending order and stamps them with the frame's tick. `Speed(speed)` asks the
  driver for a game speed; the host writes the `speed` record from it, stamped with the frame's tick
  (`kit:docs/ui-log.md`). `RestoreSpeed(speed)` gives the driver back a speed the options menu held; the host writes no
  record for it and no line follows it (`kit:docs/presentation-interface.md`, "`Speed`"). The `input` record is the host's.

### What the interface reads

- **The load record** (`PresentationLoad`): `interfaceType` (the interface type the session starts with), `debugKeys`
  (whether debug keys are allowed at the start: section 4.7, "The debug keys"), `side`
  (the viewed player's side, for the panels' layer and the light bars of section 4.5), `fromSave` and the page bits
  (`pageBitCount`, `pageBits`) of a loaded saved game (section 4.4.1).
- **The frame input** (`PresentationFrameInput`): `frame`, `tick`, `steps`, the input events (`kit:docs/ui-log.md`,
  "Scripted input"; each a `PresentationInputEvent`, `PRESENTATION_INPUT_INTERFACE_TYPE`, `PRESENTATION_INPUT_DEBUG_KEYS` and `PRESENTATION_INPUT_CLOSE` included), the sim events
  (`PresentationEvent`), `view`, `matchEvent`, and the radar snapshots (`radarCount`, `radar`), which the battle
  spec's minimap draws (its 4.E.9 "The minimap: events, snapshots, geometry and targets") and whose hot spots this part reads (section 4.6).
- **The view** (`kit:docs/view.md`): `viewer`, `controller`, `gameType`, `sightOptions`, `endFlags`, `maxUnits`,
  `mapWidth`, `mapHeight`, `gridWidth`, `gridHeight`, `seaLevel`, `playWidth`, `playHeight`, `gameSpeed`,
  `players` (`active`, `type`, `side`, `color`, `allied`, `controllerAllied`, `rank`, `kills`, `losses`, `commanderKills`,
  `commanderLosses`, `unitsCreated`, `unitCount`, `firstUnit`, `unitSlots`, the metal and energy capacities of
  every player, the `metal` and `energy` of the viewer's row and of the controller's, and the viewer's incomes, usages,
  `shareMetal`, `shareEnergy` and `displayTimer`), `playerNames`, `units` (every field, `bank` and `relation` included,
  with `VIEW_RELATION_UNSEEN`: section 4.7, "Words used"), `unitsMore` (the weapon slots' `reload`,
  `flags` and `stockpile`, `firstOrder2`, `orderCount2`), `orders` (`count` included), `orderFlags`, `cells`,
  `blips`, `features`, `projectiles` and `sight` (a `ViewSight` in the bits `VIEW_SIGHT_STATE_MASK`, and
  `VIEW_SIGHT_CONTROLLER_EYE` while the controller is not the viewer: section 4.4.7). Each part of section 4 says which it reads.
- **The sim events** of the frame: `SIM_EVENT_MESSAGE`, `SIM_EVENT_UNIT_SPEECH`, `SIM_EVENT_FORCES_DESTROYED`,
  `SIM_EVENT_PLAYER_TOOK_LEAD` and `SIM_EVENT_PLAYER_LEFT` (the message log), `SIM_EVENT_SCORE_FLASH` (the score
  panel), the kinds section 4.4 names for the side panel (`SIM_EVENT_POP_TO_GAME_LAYOUT` among them),
  `SIM_EVENT_DESELECT_IF_INELIGIBLE` and `SIM_EVENT_FOCUS_COMMANDER` (section 4.7, "What deselects") and
  `SIM_EVENT_WATCH_PROMPT` and `SIM_EVENT_WATCH_MODE_NOTICE` (section 4.8.7). The arguments are `kit:docs/sim-events.md`'s.
- **Watch mode** is a player's info flag 0x40 (`kit:docs/sim-events.md`), which the view does not hold
  (`ViewPlayer.watching` is another flag, the lobby's watch setting, which the control dialog's Watching button sets through `PLAYERS_SET_WATCHING` (above) and which no other rule of this part reads: with the local slot's option on, the share dialog opens, lists the players and sends as with it off, recorded by `ui-share-flag`, kit v187, section 4.8.6). It is never set
  in a match of game type 1 or 2; in game type 3 the module takes it as clear in every rule of this part (a gap, the battle spec's A-U19), except the speed page's, which the frontend spec's 4.D.4 decides with the flag its watch-mode events set (recorded by `ui-watch-speed`). A rule
  of this part that names watch mode is therefore stated as the reference's and is (Unrecorded).
- **The files**, read through the `files` imports: section 4.2.

### Events

None. The module records no sim event; the kinds it reads are listed above, with their arguments in the kit's
`kit:docs/sim-events.md`.

### Kit gaps

The kit does not give four facts of the host: the figures of the debug info panel (section 4.5), whether a match came from
the multiplayer lobby (section 4.8.4), whether the host has a music device (section 4.8.3) and the option values the player
had stored when a session starts outside a test-mode run (section 4.8). None is game logic and no stored result depends on
any of them. The maintainer decided (ozgb/byte-tactics-moddable#1632, closed) that the module takes a value of its own for
each, which is the module's choice and not the reference's behaviour, stated where each is read: 0 for each of the panel's
figures that the kit lacks, no lobby, a music device, and the option values of a test-mode run's start. "(decided in
ozgb/byte-tactics-moddable#1632)" marks the rules they decide.

And one thing cannot be said to the host: no sound, command, speed or console call takes a tick, so those of a pass before
step 1 in the frame that ends a run of frames with `steps` 0 are stamped later than the reference's (section 4.1, "Input
passes"). The maintainer decided (ozgb/byte-tactics-moddable#1633, closed) that the host stays as it is: the difference is
the module's choice, and no stored run sends a command or asks for a speed there (Unrecorded). The gate accepts a sound
line stamped with the frame's tick or the tick before it, or with the tick of the first frame at or after its stored stamp,
or with the tick of the first frame strictly after it (`kit:docs/presentation-gate.md`, "Known gaps of the recording", "Sound
stamps"); the last is what takes the five `view-steps-pieces` speech lines (section 4.1, "The sound column and stamp of an
input").

The battle spec's gap on watch mode (its A-U19; section 2, "What the interface reads") decides rules of this part, which
no stored scenario reaches.

### What else the interface scope needs

The gate's `interface` scope judges, besides this part's items, the `view` and `scroll` records (whose values the
battle spec's view stream, camera follow and shake decide), the minimap's items (the battle spec's 4.E "Chapter E: the camera and the minimap") and the
layers of every item, which count the battle items an interface item overlaps or copies
(`kit:docs/presentation-recordings.md`, "scopes.txt"). A module is `equal` in `interface` only with the battle spec's part
in place too. In turn the battle spec reads this part's state for some of its items (the selection, the drag box, the
placement box, the hovered unit, the order mode): section 4.9 gives each value it reads.

## 3. State

The module keeps its state in its own memory (`kit:docs/presentation-interface.md`, section 1); nothing of it is in the
state block, and no trace row hashes it. What this part keeps between frames, by section:

| State | Section |
| --- | --- |
| The layer stack and, per layer, its name, modes, keyboard mode and current gadget; each layer's target and saved copy (the `blit` items of opening and closing, sections 4.3.4 and 4.3.5) and whether it is dirty (blitted to `screen` in the frame, section 4.3.5); and per gadget its position and size after layout, its text (shortened as section 4.3.7 says), status, stage, grayed and active marks, quick and hot keys, list first row and selection, slider knob, range and size, and flash level | 4.3 |
| The widgets' focus (whether a key goes to a text input), hot and hover gadgets, caret, point and held buttons (section 4.3.13, step 2), drag (its start point and knob), changed flag (whether the top layer is redrawn at the next update), key commands, menu clock, and the count of a held slider end button with the menu clock of the pass that last counted (section 4.3.7) | 4.3 |
| The side panel's page of each unit of the viewer, the focus unit, the order mode, the order bits of the selection, and whether a panel refresh is pending (the side panel's layer changes at the next refresh, section 4.4.2) | 4.4 |
| The top bar's last drawn record and the frame of each player's last `displayTimer`, the bottom panel's last snapshot, the score panel's slide, flashes, flash mark and panel ranks | 4.5 |
| The selection, the control groups' last recall, the hover unit and feature, the cursor mode and its picture, the box in progress, the pending keys, the held keys and buttons, the pointer, the cursor position, the mouse queue and the current mouse event, the chat line, the last `select` value, and the frame before's `steps`, tick and view | 4.1, 4.7 |
| The build site's cell, validity and height of section 4.4.7 | 4.4.7, 4.9 |
| The speed held; the option values of the in-game dialogs, and their backup while the options panel is open | 4.7, 4.8.3 |
| The interface type (0 or 1): `PresentationLoad.interfaceType` at `Load`, then set by each `PRESENTATION_INPUT_INTERFACE_TYPE` input event (a scenario's `+iface` console line) and by the options panel | 4.7, 4.8.3 |
| Whether debug keys are allowed: `PresentationLoad.debugKeys` at `Load`, then set by each `PRESENTATION_INPUT_DEBUG_KEYS` input event (a scenario's console line with the cheat code) | 4.7, 4.8.2 |

Each value is listed because an output depends on it: the section named states the items, records, sounds or commands
it decides. The module may keep them in any form that gives the same outputs.

The camera, the minimap's targets, its hot spots and its screen copy, and the message log's ring are the battle spec's
state (its section 3), kept by the same module.

**Between matches.** `Load` sets every part to its start. A match's first frame (`PRESENTATION_MATCH_LOADED`) sets the
parts that section 4 says a match load resets; the others keep their values from the session's earlier match.
(No stored run holds two matches: what a second match keeps (Unrecorded).)

**What the view does not hold.** The selection is the module's: the view clears bit 0x10 and the selection state
bits of `ViewUnit.flags` (`kit:docs/view.md`, "What is not sim"). So are the build menu's page bits (section 4.4.1: set
when the module first sees a unit, and from `PresentationLoad.pageBits` in a loaded saved game), the hover unit, the
order mode and the interface type.

## 4. Behaviour

Within one `Frame` call, only the order of the calls is observable: the display calls make the display list in the
order they are made, the sound calls the sound log, the interface calls the UI log, and `Send` the command log. The
gate judges the order of every item, not only of the items that depend on each other: each scope's `ordered` digest
(`io` for the `interface` items, the frame line first and the cursor line last) hashes its items in the order they are
drawn and is compared as it is (`kit:docs/presentation-recordings.md`, "scopes.txt"; `kit:docs/presentation-gate.md`, "The four
scopes"), and the `display` digest does the same for the whole frame (`kit:docs/display-log.md`, "The digest"). "Which
orders count" (`kit:docs/display-log.md`) gives only the layers of the `set` digests.

### 4.1 The frame

This part states, for one `Frame` call, what the module does with the frame's input events and in what order, so that
each record, command and sound lands at the tick where the stored logs have it. Every other part of section 4 says
what its own step does; this one says when.

Words used in this part and in section 4.7:

- **The frame's tick** t is `PresentationFrameInput.tick`; **its view** is `view` (the end of tick t).
- **This frame's events** are `inputs`. The recording gives the events of an `input t` line to the frame whose tick is
  t (`kit:docs/presentation-recordings.md`, "The input events"): `ui-click-select` frame 14 (tick 11) holds the left press
  of `input 11`, frame 15 (tick 12) its release. A frame's events are in the order the recording gives them. A host event
  (`PRESENTATION_INPUT_INTERFACE_TYPE`, `PRESENTATION_INPUT_DEBUG_KEYS`) has no `input` line: it comes from a scenario's
  `console` line, in the frame that follows the line's tick, and sets the state of section 4.7, "Words used", which no key
  or mouse event of its frame reads (Unrecorded: no stored frame with one holds another). `PRESENTATION_INPUT_CLOSE` is a host event too, from the window's close request and not from a scenario: no run scripts one (section 4.8.4). No stored frame holds more than
  one key or mouse event; frame 4 of seven recordings holds two host events (`ai-react`, `ai-squads`, `los-radar-cloak`,
  `ui-held-timers`, `ui-score-panel`, `view-bars-builds`, `view-overlays`).
- **Held keys**: the module keeps, from `PRESENTATION_INPUT_KEY_DOWN` and `_KEY_UP`, whether Shift (16), Ctrl (17), Alt
  (18), the four arrows (37 to 40) and Space (32) are down, and, from the mouse events, whether each button is down.
  The held states take every event of a frame before step 1 of that frame ("The order of one frame" below), for the
  events of an `input t` line and of an `input t.f` line alike, though the events themselves are handled where "Input
  passes" below places them (step 6, or a pass before step 1).
  So every rule of steps 1 to 7 that reads a held state ("Shift held", "Space held", "with Alt held"), the draw of
  step 5 included, reads it as the frame's last event leaves it. `view-overlays`: Shift goes down at tick 78 (frame 81),
  and frame 81's own list holds the order overlays (the battle spec's 4.A.6 "The order overlays (markers)", 423 `line` items against 6 in frame 80);
  Shift goes up at tick 104 (frame 107), and frame 107 has none (its 4 `line` items are a build footprint). `view-speed`: Space goes down at tick 15 (frame 18),
  and frame 18's own list holds the score panel at L 609 (section 4.5) and the status panel's `LIGHTBAR` at y 437 (the
  battle spec's 4.A.8 "Hit point bars, group digits and the other stage items"); `view-overlays` frame 474 likewise.
  An event's **Shift**, **Ctrl** and **right button** (those a mouse event carries) are those held states as the
  frame's events up to and including that one leave them.
- **The pointer** is the window position of the last `move` event: the battle spec's current mouse event (its 4.E.6
  "Input: what moves the camera", "The mouse events", which also gives its value before any move). A button event
  does not change it, and neither does the mouse-scroll's putting of the cursor.
- **(mx, my)** is the position of the pass's mouse event ("Which mouse event", section 4.7): a button event's own
  position, wherever the pointer is, or, for a move, the pointer. The cursor's ground point P, the tests for the
  battle view and the minimap, the hover unit and the build site (its view test and, through P, its cell) use
  (mx, my). It is what the battle spec's 4.A.5 "Selection boxes, the drag box and the placement box" and 4.E.8 "The
  ground under the pointer" call the pointer (mx, my) of the frame, the position of its mouse event. The widgets have
  their own point (section 4.3.13, step 2), which "the pointer" means in their rules (section 4.3). None of these
  reads the cursor position. In order mode 14 no stored pass tells (mx, my) from the pointer (Unrecorded).
- **The cursor position** is what the cursor line shows: 320 240 at the start, then the position of each mouse event,
  move or button, as the frame's events reach it, and the places the mouse-scroll puts the cursor (the battle spec's
  4.E.6 "Input: what moves the camera", "The mouse-scroll" and "The cursor's position"). `view-fog-edges`: the cursor
  line is `320 240` in frames 13, 14, 16, 18 and 19 (the scroll's centre), `300 200` from frame 21 (the scroll's end
  puts it at the press), while the pointer stays at the move `280 200` of tick 14 until the move of tick 40.
- **Pending keys**: the key codes that the key and character events make (section 4.7, "Key codes") and that the
  gadgets of section 4.3 did not take, kept oldest first. A code made in step 6 waits for step 4 of the next frame. A
  code made by a pass before step 1 ("Input passes" below) is pending already in step 4 of the same frame, after the
  codes older than it. A press's code takes its **Ctrl** from the held state that the events of the frame that lists the press leave
  (that frame's Ctrl events after the press included). When the next frame has `steps` 0, the code takes its Ctrl from the state that the
  next frame's events leave instead. A next frame with `steps` above 0 does not count. The frames with `steps` 0 after the next frame (frames 36 and 37 after the press listed in frame 34, and frame 50 after the press listed in frame 48, of `ui-ctrl-window`) list no Ctrl event and leave the code as it is; the Ctrl of a character event's code, a Ctrl event in such a frame, a Ctrl event in the next frame of a press that is itself listed in a `steps` 0 frame (frame 49 lists none), and an `input t.f` event in the window, are Unrecorded. Alt is read as section 4.7 says. `ui-ctrl-window`: Ctrl goes down at tick 20 (frame 23); frame 34 (tick 31,
  `steps` 1) lists the press of `1`, and frame 35 (tick 31, `steps` 0) Ctrl's release, so the code is the plain `1` (49), which makes no
  group: the stored UI log holds `31 input key down 49`, `31 input key up 17`, `31 input key down 19` and no `group` line, and no `CREATESQUAD` or
  `AI_SET_SQUAD` is stored at 31 or 32. Frame 47 (tick 41, `steps` 1) lists Ctrl's press and frame 48 (tick 41, `steps` 0) the press of `2`:
  its pass before step 1 makes the code with Ctrl held (frame 49 lists no Ctrl event), the group is made in step 4 of frame 48 (`41 group 2 2,3`, `41 play CREATESQUAD`, and the commands
  `42 AI_SET_SQUAD unit 2 squad 2` and `unit 3 squad 2`). `ui-dialogs`: Pause goes down at tick 10 (frame 13's record) and step 4 of
  frame 14 handles its code 248, so the title of section 4.8.1 shows from frame 14; Pause goes down again at `11.5`
  (frame 19's record) and step 4 of frame 19 handles it, so frame 19 has no title (it is in frames 14 to 18) and tick 12
  runs in frame 20. `view-overlays` (`210.5`: frame 218, title in 213 to 217, tick 211 in frame 219) and
  `view-pause-pieces` (`166.5`: frame 174, title in 169 to 173, tick 167 in frame 175) likewise.

#### The order of one frame

A frame with a view (tick t, `steps` s) does these steps in this order. A frame drawn while no tick runs (`steps` 0)
does them with s = 0, and makes step 6 only as "Input passes" below says.

The frame opens with `FrameBegin(frame, tick, steps)` from `PresentationFrameInput`, before anything else, the events
of an `input t.f` line included; `screen` is then the current target, with its whole surface as the clip. It closes
with `FrameEnd`, right after the cursor line of step 7. These are the calls of the frontend spec's 4.A.1.1 "What a
`Frame` call draws" (items 1, 2 and 7), and the battle spec's section 2, "Arguments that are not in the block". The
palette of the frame line is the frontend spec's (its 4.A.1.5 "The frame line"): the 1024 bytes of
`palettes/PALETTE.PAL`, given with `Palette` in frame 1 of a session that starts in a match, or at the start of the
loading of a match started from the menus. Nothing in a frame with a view changes it, so the module makes no `Palette`
call in such a frame, and the host writes those bytes in its frame line: every frame line of the stored lists ends
`28d82e7e3b99a38e`.

1. **The ticks.** For each of the s ticks the frame ran, in order (tick t − s + 1 to t): the battle spec's step of
   that tick (its camera step and `Scroll` call, 4.E.4 "The per-tick step of the camera" and 4.E.15 "The interface records", its view-stream draws and its `View` call),
   and the **minimap composition** of that tick's radar events: the items they make on `RADAR MAPPED` and `RADAR FINAL`,
   in the order of the events (the battle spec's 4.E.12 "The unit and projectile items (`RADAR FINAL`)", and its 4.E.11
   "The mapped picture (`RADAR MAPPED`)" for the `pixels` item). `view-steps`, frame 6 (three ticks): three runs of
   `blit RADAR%20FINAL` and its `radlogo`s, then the `terrain`.
2. **The selection record.** In a frame with `steps` above 0, when the selection (the controller's selected units that
   are live) differs from the last `Select` call, call `Select` with it; the host stamps it with t. The first frame with
   a view calls `Select` (empty) whatever it holds (its stamp in a frame of several ticks: section 4.1, "The first frames"). A frame with `steps` 0 makes no call: a selection changed while no
   tick runs is reported by the next frame with `steps` above 0, and not at all when it is by then as the last call
   gave it (Unrecorded: no stored run changes the selection while no tick runs).
3. **Deselect** the units that are no longer selectable (section 4.7, "What deselects").
4. **The pending keys** (those step 6 of the frame before made, those this frame's pass before step 1 made, and any
   left over: "Pending keys" above), one code per frame, oldest first (section 4.7, "The game keys"), against this
   frame's view and the hover unit as the last input pass left it. Their `Group` and `Groupsel` calls are stamped t,
   their `Send` events t + 1 and their sounds t. Codes left over stay pending. While the options flag (section 4.8) is
   on, this step handles no code and drops none: the top layer's update takes them instead, at most one each update,
   besides the codes the rules before it remove (section 4.8.2, "Keys while the options flag is on"). The items of this step come after the
   minimap composition of step 1 and before the draw of step 5: `ui-dialogs` frame 29 (F2 down at tick 20) holds the
   composition (`blit RADAR%20FINAL`, `radlogo`, `radlogohigh`, two `circle`s), then the opening of `ARMOPT.GUI`
   (section 4.8.2: `fade ARMCOM1.GUI 0 0 128 352 -24`, `blit ARMOPT.GUI 0 0 128 352 screen 0 -128`,
   `blit SAVE%20UNDER#2`, the tiles and both full draws), then the `terrain`. Frame 92 (F2 at tick 60) and
   `display-tab-menu` frame 14 (`TABMENU.GUI`) are alike.
5. **The draw** (below), with the cursor picture that the mode had at the end of the frame before, or, in a frame with
   a pass before step 1, as that pass left it. In a frame whose step 1 opens the watch mode notice (section 4.8.7), it
   is the picture as that box's opening update left it (section 4.3.13, step 6) (Unrecorded: `ui-watch-notice` (kit v187), frame 333, draws `cursornormal` at 560 400, as the frame before does).
6. **This frame's events**, in a frame that makes an input pass here ("Input passes" below). The gadgets of section 4.3
   see each event first. Then the battle view handles one mouse
   event (section 4.7, "Which mouse event"), against this frame's view and the scroll as steps 1 to 5 of this frame
   leave it, in this order: the cursor's ground point P and the hover feature (section 4.7, "The cursor's ground
   point"); the site values in order mode 14 on the battle view (section 4.4.7), else the hover unit and the cursor
   mode; then, while a minimap drag is on, the drag's end or centring, else while the mouse-scroll is on, its step (the
   battle spec's 4.E.6 "Input: what moves the camera"), else the clicks, boxes and orders. The pass of this step is the
   start of the battle spec's next frame, the one that handles the event (its 4.E.6, "Which frame handles an input"), so
   the battle spec's "before the rules of 4.E.6 and the frame's ticks, with the scroll and #1288's box as the frame
   before left them" (its 4.E.8 "The ground under the pointer") is this step, after steps 1 to 5; a pass before step 1 is
   the start of the battle spec's frame of the same number. A scroll change of
   steps 1 to 4 is seen by this frame's P; one of step 6 is seen first by the next pass's (Unrecorded: no stored
   command with a position, and no build site, comes from a frame whose scroll changed). Its `Send` events are stamped
   t + 1, its sounds t, and the selection it changes is the one step 2 of the next frame with `steps` above 0 reports.
   The key and character events become key codes; the gadgets take theirs now (the quick keys of section 4.3.11, among
   them the order buttons' keys of section 4.4.3: `ui-keys`, `s` at tick 50 selects `ARMSTOP`, whose sound is stamped 50
   and whose `Send` is stamped 51) and the rest become pending.
7. **The cursor line**: `Cursor` with the picture of step 5 and the cursor position: the position of the last mouse event
   (move or button) that this frame lists, else the position the frame before left, which is the last place the mouse-scroll
   put it (the battle spec's 4.E.6 "Input: what moves the camera", its paragraphs "The mouse-scroll" and "The cursor's
   position"). A put that step 6 of this frame makes (the one that starts the scroll, a frame of it, the one that ends it) is
   the battle spec's put of the next frame, the one that handles the event ("Which frame handles an input"): the line of this
   frame does not show it, the next frame's line does, and a mouse event that the next frame lists replaces it there.
   `view-fog-edges`: frame 11 lists the right press with Ctrl held at 300 200, step 6 starts the scroll, and the line is
   `300 200`; frame 12 lists the move to 340 260 and shows `340 260`, frame 13 lists none and shows the put, `320 240`;
   frame 15 (the move to 280 240) shows `280 240`, frame 16 `320 240`; frame 20 lists the right release at 320 200, which
   ends the scroll in step 6, and shows `320 200`; frame 21 shows the end's put, `300 200`.

#### Input passes

An **input pass** is what step 6 does: the gadgets' update (section 4.3.13), the battle view's handling of one mouse
event, and the key and character events. Wherever a part of this spec says step 6, a pass before step 1 does the same,
unless it says otherwise. The events listed in a frame F are handled by the pass of step 6 of F, except when F has
`steps` 0, or the frame before F has a view and `steps` 0: then by a pass before step 1 of F (the battle spec's 4.E.6,
"Which frame handles an input"). The passes each frame with a view makes:

| `steps` of the frame | `steps` of the frame before | Pass before step 1 | Pass in step 6 |
| --- | --- | --- | --- |
| above 0 | above 0, or no view | none | one, events or none |
| above 0 | 0, with a view | one, events or none | one, with no events |
| 0 | 0, with a view | one, events or none | none |
| 0 | above 0 | one only when the frame lists events | none |

So a run of frames with `steps` 0 makes one pass for each frame drawn: the first frame's is step 6 of the frame before
it, each later one's comes before its step 1, and the frame that ends the run makes the run's last pass before its step
1 and then its own in step 6. A run's first frame that lists events of its own makes the pass of the last row besides.
That second pass is the module's choice, not the reference's behaviour: the reference makes one pass there, which has
before it the events that step 6 of the frame before handles and the events that the first frame lists, together. In the
stored runs the first frame lists the Pause key's release alone, which does nothing, and the second pass changes nothing
(`ui-dialogs`, frame 15; `view-overlays`, frame 214; `view-pause-pieces`, frame 170). Whatever it changes otherwise is
Unrecorded: it handles any other event listed there apart from those of the pass before; it moves a minimap drag, the
mouse-scroll, a slider drag and a held slider on once more, and a held slider end button can count in it; it takes one
mouse event more, so one waiting in the queue is handled a pass early; with the options flag on its update takes one
pending code more; and it takes a page request (section 4.4.6) apart from those of the pass before.

The items the pass of step 6 draws come first in the next frame's display list, before the items of that frame's step 1
(`ui-click-select` frame 17: the 17 `ARMCOM1.GUI` items of the update's redraw, section 4.3.13, then the minimap
composition), and the sounds it asks for are in the next frame's sound column (`sc sh`,
`kit:docs/presentation-recordings.md`).

A pass before step 1 reads the view and the tick of the frame before (the same as this frame's when this frame ran no
tick) and the scroll as that frame left it. In the frame that ends a run of frames with `steps` 0 it is the same: the
pass is made before the frame's own ticks, so it reads the view of the last frame of the run, not the view of the
frame itself (which has the frame's ticks in it), and the tick of that frame, the frame's `tick` minus its `steps`.
(Unrecorded: the eleven stored frames that end a run, frames 20 and 53 of `ui-dialogs`, 148 of `ui-message-keys`, 298 of
`ui-score-panel`, 219 of `view-overlays`, 175 of `view-pause-pieces` and 52 of `view-anti-alias-off`,
`view-picture-again`, `view-shading-off`, `view-shadow-again` and `view-shadows-off`, all have `steps` 1, and their
passes take the release of the Pause key or of a click on a button of a menu; the cursor line of each equals the
frame before's, so no stored cursor line tells the two views apart, and no stored run has `steps` above 1 there.) The items
it draws come first in its own frame's list, after those of step 6
of the frame before, its sounds are in its own frame's sound column, and the codes it makes are pending in its own
frame's step 4. No sound call, `Send`, `Console` or `Speed` takes a tick: the host stamps the pass's sounds and `speed`
record with this frame's tick, and its `Send` events and what a `Console` line publishes with that tick plus 1. In a
frame with `steps` 0 those are the reference's stamps. In the frame that ends a run of frames with `steps` 0 the
reference stamps them with the tick of the frame before, and its events with that tick plus 1: the module's stamps are
later, and a command sent there is applied after the tick the reference applies it in (decided in
ozgb/byte-tactics-moddable#1633) (no stored run sends a command or asks for a speed there: Unrecorded). A stored sound
line there holds the earlier tick, which the gate accepts (`kit:docs/presentation-gate.md`, "Sound stamps").

In scripted input an event of an `input t.f` line comes in the record of the frame after frame f
(`kit:docs/presentation-recordings.md`, "The input events"). When that frame or frame f has `steps` 0, a pass before step 1
takes it. When both have `steps` above 0, as for a `t.1` line in a running game, the reference handles it before that
frame's tick, in the pass that is step 6 of frame f; the record does not tell it from an event of an `input t` line, and
the module handles it in step 6 of its own frame, the module's choice, not the reference's behaviour (Unrecorded). In a
frame that ends a run of frames with `steps` 0, the reference handles an event of an `input t` line of that frame's own
tick in step 6, which the record does not tell from the others: the module handles every event listed there before step
1, for such an event the module's choice, not the reference's behaviour. The stored cases of such an event are the Pause
key's release (`ui-dialogs`, frame 20; `view-overlays`, frame 219; `view-pause-pieces`, frame 175), which does nothing
(any other event of an `input t` line there: Unrecorded).

`ui-dialogs`: frame 30, the first with `steps` 0 of its run and with no event, makes no pass, and its cursor line is
still `cursorselect 384 240`; frame 31 lists the move to 61 248, whose pass comes before step 1, and its cursor line is
`cursornormal 61 248`; frame 40's left down gives the update's full redraw of `SPEEDSRT.GUI`, then `stagebuttn2:3`,
both before the battle's items of frame 40's list; frame 53, tick 22, holds the release of `21.24`, whose stored sound
line is stamped 21, where the host stamps the module's 22 (decided in ozgb/byte-tactics-moddable#1633).

A select speech (section 4.7, "The left button") is queued in step 6 too, at the same point as that step's sounds and
with the same tick counter t; like them it belongs to the next frame's sound order, where it is queued after that
frame's speech step (the sound spec's 4.1 "The order within a frame", step 3 after step 1, and its 4.6 "Unit speech",
"Queueing a line", whose tick counter is then t). So the line is played, if it is played, by the speech step of the
frame after that: two frames after the frame of the release, stamped with that frame's `tick` minus `steps` (the sound
spec's 4.7 "Requests of the interface", paragraph "The frame of an input's request"). `ui-click-select`: the left
release of tick 33 (frame 36), made with Shift held, queues the line with counter 33, frame 37 reports
`34 select 2,3`, and frame 38 (tick 35) plays it: `34 play_file servtny2.WAV`, the `sc` of frame 38.
`ui-groups`: the release of tick 32 (frame 35) gives
`33 play_file servtny2.WAV` in frame 37. `ai-squads`: the release of tick 46 (frame 49) gives
`47 play_file servtny2.WAV` in frame 51 (tick 48). A line queued by a pass before step 1 takes the tick that pass reads as its
tick counter, belongs, like that pass's sounds, to its own frame's sound order and plays in the next frame
(Unrecorded).

Checked against the stored logs:

| Input | Step | Stored |
| --- | --- | --- |
| `ui-click-select`, release at tick 12 | 6 of frame 15 (tick 12), `Select` in step 2 of frame 16 | `13 select 1` |
| `ui-drag-select`, release at tick 15 | 6 of tick 15 | sound `15 play SelectMultipleUnits`, `16 select 2,3,4` |
| `ui-groups`, right press at tick 71 | 6 of tick 71 | command `72 ORDERS_GROUP_COMMAND` |
| `ui-groups`, Ctrl and `1` at tick 21 | 4 of tick 22 | sound `22 play CREATESQUAD`, `22 group 1 2,3`, commands `23 AI_SET_SQUAD` |
| `ui-groups`, Alt and `1` at tick 61 | 4 of tick 62, `Select` in 2 of tick 63 | `62 groupsel 1 2,3`, `63 select 2,3`, sound `62 play SELECTSQUAD` |
| `ui-keys`, Ctrl and `d` at tick 81 | 4 of tick 82 | command `83 ORDERS_GROUP_COMMAND ... type 38` |
| `ui-debug-keys`, `=` at 45, `]` at 51 | 4 of ticks 46 and 52 | commands `47 PLAYERS_SET_STORE`, `53 UNITS_FORGET_ATTACKER` |
| `ui-scroll-groups`, minimap drag moves at 152 to 154 | 6 of each, `Scroll` in 1 of the next | `153 scroll 1435 189`, `154 ...`, `155 scroll 2563 1088` |
| `ui-scroll-groups`, `n` at tick 210 | 4 of tick 211 sets the target, 1 of tick 212 steps | `212 scroll 2243 768` |
| `ui-click-select`, press at tick 11 | 6 of frame 14 starts a box and sets the normal cursor | frame 14 `cursorselect 384 240`, frame 15 `cursornormal 384 240` |

**The sound column and stamp of an input.** The sound an input asks for has the stamp and the sound column below in the stored
logs (the column is the frame whose `sc` of `scopes.txt` counts the line, `kit:docs/presentation-recordings.md`). F is the frame whose
record lists the input, t its `tick`.

| Input | Where it is handled | Stored stamp | Column | Stored |
| --- | --- | --- | --- | --- |
| a gadget's press or release, a quick key (section 4.3.11), the mouse press of a build site, the release of a box | step 6 of F, `steps` above 0 | t | F + 1 | `ui-build-place`, release of frame 25 (tick 22): `22 play ADDBUILD` in frame 26; button-down of frame 35 (tick 32): `32 play OKTOBUILD` in frame 36; `ui-keys`, `a` of frame 23 (tick 20): `20 play IMMEDIATEORDERS` in frame 24; `ui-drag-select`, release of frame 18 (tick 15): `15 play SelectMultipleUnits` in frame 19 |
| a key code that no gadget took (a game key, section 4.7) | step 4 of F + 1 | t + 1 | F + 1 | `ui-groups`, `1` down in frame 24 (tick 21): `22 play CREATESQUAD` in frame 25; `ui-score-panel`, `.` of frame 203 (tick 200): `201 play NEXTBUILDMENU` in frame 204 |
| a gadget's press or release in a frame whose pass is before step 1 (`steps` 0) | before step 1 of F | t | F | `ui-dialogs`, release of frame 33 (tick 21): `21 play OPTIONS` and `21 play PANEL` in frame 33; press of frame 36: `21 play OPTIONS` in frame 36 |
| the same, in the frame that ends the run of frames with `steps` 0 | before step 1 of F | t − `steps` (`steps` is 1 in every stored case) | F | `ui-dialogs`, release of frame 53 (tick 22): `21 play OPTIONS`; `ui-message-keys` frame 148 (tick 122): `121`; `ui-score-panel` frame 298 (tick 272): `271` (the module's stamp is t, decided in ozgb/byte-tactics-moddable#1633) |
| the select speech a click or a box queued (section 4.7) | queued in step 6 of F, played by the speech step of F + 2 | t + 1 (that frame's `tick` minus `steps`) | F + 2 | `ui-click-select`, release of frame 36 (tick 33): `34 play_file servtny2.WAV` in frame 38 |

No sound call carries a tick: the host stamps the module's call, and the gate accepts a line stamped with the frame's tick or the
tick before it (`kit:docs/presentation-gate.md`, "Sound stamps"), so a stamp of a row that is one below the host's is no difference.
Every stored interface sound of the scenarios of this part has the stamp and the column of its row.

Within one frame's column the order is the sound spec's 4.1: the speech step's line, then the request that a row counts a frame after
its input (a box release's `SelectMultipleUnits`, a build site's `oktobuild`), then the frame's sim events, then the request of step 4's key
code, then the draw's. `ui-big-selection-b`: the box released at tick 35 is handled in step 6 of frame 38 and the pass of frame 39 (tick 36)
counts its `35 play SelectMultipleUnits` after that frame's speech line, `35 play_file count2.WAV`. The order of a gadget's request, which section 4.7 counts a frame after its input, against the speech line is Unrecorded (the sound spec's 4.1).

In a frame of several steps the speech step's stamp, `tick` minus `steps` (the sound spec's 4.6 "Unit speech"), is the tick of
the frame before, `steps` below the host's stamp. With `steps` 1 that is the tick before the frame's, which the gate accepts.
With `steps` 3 it is three below, which the gate accepts as the tick of the first frame strictly after the stored stamp (`kit:docs/presentation-gate.md`, "Sound stamps"): `view-steps-pieces` holds five
lines, `36 play_file count2.WAV` (frame 16, tick 39), `66 ... count3.WAV` (frame 26, tick 69), `96 ... count4.WAV` (frame 36, tick
99), `126 ... count5.WAV` (frame 46, tick 129) and `156 ... count6.WAV` (frame 56, tick 159), each in the sound column of the
frame named and stamped with the tick of the frame before it. The module plays each in that frame, as the sound spec's 4.6
says, and the host stamps it with that frame's tick, so the gate accepts the host's stamp for it, and the module does nothing more. Every other stored sound line of the two scenarios of three steps a frame (the 99 of `view-steps` that are in frames, its other 3 being the
tail's, which the gate leaves out, and the 5 of `view-steps-pieces`: `stop_all` and four explosions) is stamped with the frame's tick, the tick before it or a tick after the frame before's and before
the frame's own, and is accepted.

#### The first frames

- Frames 1 to 3 of a match that starts the session have no view: tick 0 (frames 2 and 3 have the saved tick in a loaded
  saved game: 100 in `load-camera`). The load screen is the frontend spec's. Their cursor line is
  `cursor anims/cursors.gaf:cursorhourglass 320 240`.
- Frame 4 is the first with a view (`matchEvent` `PRESENTATION_MATCH_LOADED`): tick 1, or 3 in `view-steps` (three
  ticks a frame), or the saved tick plus 1 (101 in `load-camera`). Its step 1 sets the camera to the start position or
  the saved game's (the battle spec's 4.E.3 "The start camera") and makes the battle spec's first `Scroll` (`1 scroll 304 32` in
  `ui-click-select`); step 2 calls `Select` with no units, which the host stamps with the frame's tick (`1 select -` in `ui-click-select`,
  `901 select -` in `load-midgame`). In `view-steps` and `view-steps-pieces` the frame's tick is 3 and the stored record is
  `1 select -`, a tick with no frame: the gate compares the stored list with the stamp of the first frame at or after its
  own, `3 select -` (`kit:docs/presentation-gate.md`, "Known gaps of the recording", "The stamp of a unit list"), so the call
  needs nothing different there. In all 137 stored scenarios the first `select` record is `select -`, and with that rule its
  stamp is the tick of the first frame with a view (frame 4, or frame 276 in the two frontend scenarios). Its cursor
  line is still the hourglass, and its step 6 sets the cursor mode to normal.
- From frame 5 on the cursor line shows the mode (`ui-click-select`, frame 5: `cursor anims/cursors.gaf:cursornormal
  320 240`).

#### The draw, by part

**The frame's list.** A frame with a view holds its items in this order:

1. those of step 6 of the frame before, and those of this frame's pass before step 1: among them the `blit` that puts
   the side panel's saved pixels back when a clear of the selection in that pass closes its page (section 4.7, "Clear
   the selection"; `ui-click-select` frame 26 and `view-bars-builds` frame 88 begin with `blit screen 0 128 128 480
   SAVE%20UNDER 0 128`, before the minimap composition);
2. step 1's minimap composition;
3. the items of steps 2 to 4 and of the side panel's refresh (section 4.4.2, which runs after step 4): a layer that a
   key opens, and a page that the refresh opens, each with its full draw (`ui-click-select` frame 16, `ARMCOM1.GUI`),
   and the `blit` to `screen` of a layer that the refresh closes (`ui-click-select` frame 37 and `ui-scroll-groups` frame
   305, after the minimap composition and before `ARMGEN.GUI`; a layer that a clear of the selection closed in an input pass is item 1's);
4. step 5's draw, from its `terrain` on.

Every layer's gadgets are drawn in 1 or 3, never in step 5. Step 5 draws on `screen` alone: no frame of the stored
lists has an item on another target after its `terrain`.

**Which spec owns the order.** This spec owns the order of items 1 to 3 above, which come before the battle spec's
stage 0 (its 4.A.2 "The order of the items of a battle frame" gives the `blit`s to `screen` among them to the panels
and dialogs), and the order of the items inside each part it states; the items of item 2, and their order within a
tick, are the battle spec's 4.E.11 and 4.E.12. The order of step 5's parts is the battle spec's 4.A.2: its stage 4 is
this spec's top bar, bottom panel and minimap copy, in the order of the table below; its stage 19 is the score panel
and its stage 25 the layers' copies to
the screen. The table below is that order with the battle spec's stages grouped. It leaves out stages 2 and 3 (the
map debug overlay and the cursor cross, between the terrain and the top bar), 14 (the order overlays while Shift is
held, after the units) and 16 (the goal drawing, before the fog), and stage 26's profile bars (before the options
light bar).

Step 5 draws the parts in this order, each only in the frames its own section says it draws (`ui-click-select`,
frame 17; `ui-scroll-groups`, frame 30; `display-chat-dither`, frame 29; `display-debug-overlay`, frame 20;
`ui-dialogs`, frames 14 to 52):

| Part | Target and clip | Spec |
| --- | --- | --- |
| the terrain | `screen`, the battle view | the battle spec |
| the top bar | `screen`, the whole screen | section 4.5 |
| the bottom panel | `screen`, the whole screen | section 4.5 |
| the minimap's screen copy and outline | `screen`, the whole screen | the battle spec (4.E.13 "The items on the screen: the picture and the view rectangle"); section 4.6 |
| the battle's items: features, selection boxes, units, shots, explosions | `screen`, the battle view | the battle spec; section 4.7, "What the selection draws" |
| the hit-point bars and group digits | `screen`, the battle view | the battle spec (4.A.8 "Hit point bars, group digits and the other stage items") |
| the fog | `screen`, the battle view | the battle spec |
| the placement box or the drag box | `screen`, the battle view | the battle spec (4.A.5 "Selection boxes, the drag box and the placement box"), from section 4.9's values |
| the score panel (game types 2 and 3) | `screen`, the whole screen | section 4.5 |
| the status panel, the network stats | `screen`, the battle view | the battle spec (4.A.8 "Hit point bars, group digits and the other stage items") |
| the messages | `screen`, the battle view | the battle spec (4.A.7 "The message log") |
| the debug text | `screen`, the battle view | the battle spec (4.A.9 "The debug text") |
| the paused title, victory or defeat, the clock, the lag mark | `screen`, the battle view | the battle spec (4.A.8 "Hit point bars, group digits and the other stage items"); sections 4.8.1, 4.9 |
| the layers' copies to the screen: the side panel, the dialogs, the chat line | `screen`, the whole screen | sections 4.3, 4.4, 4.8 |
| the options light bar | `screen`, the whole screen | section 4.8.3 |
| the cursor line | | step 7 |

### 4.2 Files, colours and words

**Files.** Every name is looked up through the `files` imports, case-insensitively, as the files service finds it
(`kit:docs/files-gate.md`), loose files over the archives. A path is given to the files service with `\` between its directory names
(`guis\talk.gui`, `gamedata\sidedata.tdf`): that spelling is found on the disk and in an archive alike, while `/` is
found on the disk only, an archive's names being separated by `\` only and a `/` being an ordinary character there
(`kit:docs/module-abi.md`, section 17, "What a search reads"; the `lookup` vectors of `kit:reference/files`, `separators` and
`by_name`: `units\core.fbi`, held by an archive, is found and `units/core.fbi` is not, while `units/arm.fbi` and
`units\arm.fbi`, a loose file, are both found). Every path of this spec is written with `/`, as the tables below write
them, and the module gives it to the service with `\`. The names of pictures in the display list keep `/`
(`anims/armint.gaf:PANELTOP:0`, `cursor anims/cursors.gaf:cursornormal 320 240`; `kit:docs/display-log.md`, "Names").
This part reads:

| File | Read for | Section |
| --- | --- | --- |
| `guis/<name>.gui` | the layers: the side panel's pages, the menus | 4.3.1, 4.4.1 |
| `anims/<layer>.gaf`, `anims/commongui.gaf`, `anims/hattfont12.gaf`, `anims/hattfont11.gaf` | the gadgets' pictures and the GAF fonts | 4.3.2 |
| `fonts/<font>.fnt` | the side's panel font (`console` in the stock data) and `comix`: the width of a `text` item's string | 4.5 |
| `gamedata/sidedata.tdf` | the side data | 4.5 |
| `gamedata/translate.tdf` | the translation lookup | 4.2 |
| `anims/<intgaf>.gaf` | the panel tiles | 4.5 |
| `textures/logos.gaf` | the players' logos | 4.5 |
| `anims/cursors.gaf` | the cursor pictures | 4.7 |
| `maps/<map>.tnt` | the cell heights (byte 0 of each cell's 4-byte attribute record, the records row by row, as the battle spec's 4.A.2.1 "The visible list and the unit rows" reads them) of the build site test and of the visible list's bottom; `<map>` is the battle spec's map file of 4.B.2, which for a campaign mission is the mission's file, not one named after the mission's name | 4.4.7, 4.7 |
| `gamedata/moveinfo.tdf` | the movement class values of the build site test | 4.4.7 |
| `palettes/PALETTE.PAL`, `palettes/guipal.pal` | the palette and the colour table | 4.3.2 |
| `units/<unit>.fbi`, `download/*.tdf`, `weapons/*.tdf`, `features/**/*.tdf` | the loaded definitions the view names by index (`kit:docs/view.md`, "Loaded data"), the FBI's `Category` included (section 4.7, "Select a category") | 4.4, 4.5, 4.7 |
| `objects3d/<objectname>.3do` | a unit type's model (the FBI's `objectname`, its `UnitName` when the key is absent): the root piece's box for the screen hull, and the model height `H` for the pick size and the visible list, read as the battle spec reads them (its 4.A.5 "Selection boxes, the drag box and the placement box" and 4.C.3 "The fields of a model item", its paragraph
"The model height `H`") | 4.7 |

The byte layouts of these formats are not this spec's; each is given where it is first read: the archives and the
files service in `kit:docs/files-gate.md` ("Running a loader"); the TDF files (the `.gui` files, the FBI files and every
`.tdf` above) in `kit:docs/files-gate.md`, "Running a loader", its paragraph "The TDF reading"; GAF and 3DO in
`kit:docs/files-gate.md`, "COB, GAF and 3DO"; FNT in the frontend spec's 4.A.5.4 "The FNT files"; the `.tnt` cell heights
in the battle spec's 4.B.9 "The map's height grid"; `palettes/PALETTE.PAL` and `palettes/guipal.pal` in the frontend
spec's 4.A.1.5 "The frame line" (its paragraph "The colour table C"). A picture is named in an item by its GAF file, entry and frame
(`kit:docs/display-log.md`, "Names"), and its rectangle is the frame's size placed by the frame's own offsets, so the
module reads each frame's width, height and offsets from the GAF file.

**The game data.** The kit holds none of these files. The glyph widths, the pictures' sizes and offsets, the palettes
and so the colour table, and every `.GUI` layout are read by the module at run time from the game directory the host
gives it (`kit:docs/presentation-gate.md`: a presentation is given the recording and the game's data files). The figures
this spec writes from them (a picture's width, a gadget's position, a `C[n]`) are the stock data's, as examples; a
replay of the stored lists needs that game directory. A build is checked by running it under the gate, whose host
answers the module's `files` calls from the game directory the gate is given (`--game-dir`, `kit:docs/presentation-gate.md`;
`kit:docs/module-abi.md`, section 17, "The `files` calls"), so no part of this spec is checked without the game's files.

**What each stored scenario reads.** The files that this part's items need in each stored scenario. They come from the
stored lists (the `.GUI` targets and the pictures drawn on them and by this part), and they leave out the battle spec's
items (the minimap among them, though the `interface` scope judges it) and the loading frames; `igtitles` is listed
all the same, for the pause title, whose state is this part's.

| Scenarios | `.GUI` files | GAF files (`anims/`) | Other |
| --- | --- | --- | --- |
| Every scenario with a view | `<P>MAIN2.GUI`: `CORMAIN2.GUI` for every scenario whose viewer's side is 1 (Core) in its recording's header (`side`): `duel-coast-to-coast`, `duel-pass-dark`, `orders-air-fights`, `orders-air-repair`, `orders-attack-nomove-range`, `quad-two-continents`, `six-painted-desert`, `ten-ring-atoll`, `trio-etorrep-glacier`, `ui-antinuke-range`, `view-acid-plants`, `view-mars-burn`, `view-steps`; else (`side` 0, Arm) `ARMMAIN2.GUI`. A run that starts at the menus has `side` 0 in its header and takes its side from its match's start (the frontend spec's 4.A.6.2 "The frames after the Start frame", item 6) | `armint` or `corint` (the side's `intgaf`), `cursors`, and `textures/logos.gaf` | `fonts/console.fnt`, `gamedata/sidedata.tdf`, the two palettes; the unit, weapon, feature and download definitions (the bottom panel, the hover); the map's `.tnt` and the units' `.3do` models (the hover pick) |
| `ui-build-menu` | `ARMLAB1.GUI` | `armlab1`, `commongui`, `hattfont12` | |
| `ui-click-select` | `ARMCOM1.GUI`, `ARMGEN.GUI` | `armcom1`, `commongui` | |
| `ui-download-pages` | `ARMLAB1.GUI`, `ARMDL.GUI` (the page `ARMDL`) | `armlab1`, `commongui`, `hattfont12`, `armwar_gadget`, `armflea_gadget` | `download/ARMWAR.TDF`, `download/ARMFLEA.TDF` (the unit pack `AFlea.ufo` holds the second), the listing of `download\*.TDF`, `units/ARMWAR.FBI`, `units/ARMFLEA.FBI`, `units/ARMLAB.FBI` |
| `ui-debug-keys` | `ARMCOM1.GUI` | `armcom1`, `commongui` | |
| `ui-dialogs` | `ARMCOM1.GUI`, `ARMOPT.GUI`, `PREFS.GUI`, `SPEEDSRT.GUI`, `EXITMENU.GUI`, `YESORNO.GUI` | `armcom1`, `armopt`, `commongui`, `hattfont11`, `hattfont12`, `igtitles` | |
| `ui-unit-info` | `UNITINFOx.GUI` (the file `guis/Unitinfox.GUI`), `ARMLAB1.GUI`, `TALK.GUI` | `commongui`, `hattfont11`, `hattfont12` | `units/ARMPW.FBI`, `units/ARMLAB.FBI`, `unitpics/ARMPW.PCX`, `unitpics/ARMLAB.PCX` |
| `ui-unit-info-picture` | `UNITINFOx.GUI`, three times at once | `commongui`, `hattfont11`, `hattfont12` | `units/ARMCK.FBI`, `units/CORAK.FBI`, `units/ARMPW.FBI`, `unitpics/ARMCK.PCX`, `unitpics/CORAK.PCX`, `unitpics/ARMPW.PCX` |
| `ui-scroll-groups` | `ARMCOM1.GUI`, `ARMGEN.GUI`, `ARMLAB1.GUI` | `armcom1`, `armlab1`, `commongui`, `hattfont12` | |
| `ui-share-chat` | `ARMGEN.GUI`, `SHARE.GUI`, `TALK.GUI` | `commongui`, `talk`, `hattfont11`, `hattfont12` | |
| `ui-antinuke-range` | `CORFMD1.GUI` | `corfmd1`, `commongui`, `hattfont12` | |
| `display-chat-dither` | `TALK.GUI` | `talk`, `commongui`, `hattfont12` | |
| `display-tab-menu` | `TABMENU.GUI` | `commongui`, `hattfont12` | |
| `view-bars-builds` | `ARMCA1.GUI`, `ARMGEN.GUI` | `armca1`, `commongui` | |
| `view-follow-held-shot`, `view-follow-structure` | `ARMGEN.GUI` | `commongui` | |
| `view-overlays` | `ARMCOM1.GUI`, `ARMGEN.GUI`, `TALK.GUI` | `armcom1`, `talk`, `commongui`, `hattfont12` (also the score panel's), `igtitles` | `gamedata/moveinfo.tdf` (the placement box) |
| `view-speed` | | `hattfont12` (the score panel) | |
| `view-pause-pieces` | | `igtitles` (the pause title) | |
| `view-shadow-again`, `view-shadows-off`, `view-shading-off`, `view-anti-alias-off`, `view-picture-again` | `ARMOPT.GUI`, `PREFS.GUI`, `VISUALRT.GUI` | `armopt`, `commongui`, `hattfont11`, `hattfont12`, `igtitles` | |
| `ui-held-timers` | `SHARE.GUI` | `commongui`, `hattfont11`, `hattfont12` (also the score panel's) | |
| `ui-build-place` | `ARMCOM1.GUI` | `armcom1`, `commongui` | `gamedata/moveinfo.tdf` (the build site test) |
| `ui-message-keys` | `ARMCOM1.GUI`, `ARMOPT.GUI`, `PREFS.GUI`, `SPEEDSRT.GUI` | `armcom1`, `armopt`, `commongui`, `hattfont11`, `hattfont12`, `igtitles` | |
| `ui-score-panel` | `ARMCOM1.GUI`, `ARMCOM2.GUI`, `ARMCOM3.GUI`, `ARMGEN.GUI`, `ARMOPT.GUI`, `PREFS.GUI`, `SPEEDSRT.GUI` | `armcom1`, `armcom2`, `armcom3`, `armopt`, `commongui`, `hattfont11`, `hattfont12` (also the score panel's), `igtitles` | |
| `ui-view-place` | `ARMCOM1.GUI` | `armcom1`, `commongui`, `corint` (the viewer's bars, frames 23 to 51) | `gamedata/moveinfo.tdf` (the build site test) |
| `ai-squads`, `commander-respawn`, `los-radar-cloak`, `ui-drag-select`, `ui-groups`, `ui-keys`, `ui-left-click-orders`, `ui-right-click` (selections, no list) | the pages their selections open (section 4.4.2): the kit does not name them | each page's `anims/<layer>.gaf` and `commongui` | |

Every other stored scenario with a view (`ai-react` and `save-camera` among them: they select nothing) needs only the
first row.

**The colour table.** The colours the interface names by number, "colour n" below, are the entries `C[n]` of the
colour table of section 4.3.2. In the stored battle palette: `C[0]` 0, `C[4]` 213, `C[10]` 233, `C[12]` 211, `C[14]` 194,
`C[15]` 255. A colour given as a plain palette index (the bottom panel's 83) is that index.

**The translation lookup.** A text this spec calls translated is the frontend spec's translation lookup of its key
(its 4.C, the words defined at its start, "The translation lookup"): the text of the key's section of
`gamedata/translate.tdf` under the column of the game's language, or the key itself when the file has no such section
or its text there is empty. The
stored runs are English and the file has no English column, so every lookup gives its key (Unrecorded for another
language).

**The text of a `text` item.** Its fields are the font, the fore colour, the back colour, the key colour, the position
and the string; the back and key colours of every `text` item of this part are 254 (the text key colour). The area is
the string's box, which the host computes from the font: from (x, y) to (x + w, y + h), the right and bottom edges
excluded as in every area, where w is the string's width (below) and h the font's line height, byte 0 of its `.fnt`
file. A string whose box is not inside the clip is not drawn and is no item (`kit:docs/display-log.md`, "Kinds"); inside
means that x + w and y + h are themselves columns and rows of the clip, so on the whole 640 by 480 screen a box whose
x + w is 640 is not drawn (W at W by H, the same rule on that screen's columns). The width w, which a rule that centres or right-aligns a string also uses, is the sum of the
widths of its characters' glyphs in the `.fnt` file up to the string's end or its first line feed, a character below
the file's first code or without a glyph adding 0 (the frontend spec's 4.A.5.4 "The FNT files", which gives the
layout). `view-overlays`, frame 482: `text screen 464 344 470 355 console 255 254 254 464 344 1` (`1` is 6 wide in
`console`, whose line height is 11) and `text screen 131 32 182 46 comix 255 254 254 131 32 FRATE:%2030%0A` (line
height 14; the line feed ends the width).

**Glyphs outside the clip.** A string of a GAF font (section 4.3.2, "Drawing a string") is one `sprite` or
`sprite_lit` call for each glyph it draws, whatever the clip. A glyph whose picture lies wholly outside the clip changes
no pixel and is no item (`kit:docs/display-log.md`, "Draws that change no pixel"): the module may make that call or leave
it out, and the list is the same. A glyph the clip cuts in part is an item with its area cut to the clip. `view-speed`,
frame 18 (the score panel at L 609, section 4.5): `Kills` ends with the glyph `634 35 640 45`, and `Losses`, wholly
past x 640, has no item.

### 4.3 The widget kit

Every panel of the interface is a **layer** built from a `.GUI` file: the side panels (`ARMMAIN2.GUI`, the build
menus such as `ARMLAB1.GUI`, `ARMGEN.GUI`), the in-battle dialogs (`ARMOPT.GUI`, `EXITMENU.GUI`, `YESORNO.GUI`,
`TABMENU.GUI`, `SHARE.GUI`, `TALK.GUI`) and the frontend menus. This section states the widget kit (**the widgets** below; "the kit" in this spec is always the data kit): how a layer is read,
laid out, drawn into its own target, blitted to `screen`, and driven by the input. What a particular layer does
when a gadget is selected (its sounds, its commands, which layer it opens, which texts and states it sets) is the
**layer's handler**, stated by the section that owns that layer. The widgets themselves make no sound call, no `Send`
and no interface call, and read no field of the view.

Words used in this section:

- A **gadget** is one record of a `.GUI` file. Gadget 0 is the **panel**; the others are numbered 1, 2, ... in
  file order (their **index**). "Before" and "after" between gadgets mean lower and higher index.
- The **gadget rectangle** G of a gadget is from (x, y) to (x + w - 1, y + h - 1), both corners included, in the
  layer's own pixels; for the panel it is (0, 0) to (w - 1, h - 1). An item drawn over a rectangle has the area
  `left top right+1 bottom+1`.
- Colour k is `C[k]`, entry k of the **colour table** (section 4.3.2).
- LH is the **line height** of the current font (section 4.3.2).
- A layer **is dirty** when its target has changed since it was last blitted to `screen`.
- The **changed flag** is one flag of the widgets: when set, the top layer is redrawn in full at the start of the
  next update (section 4.3.13).
- **Key commands** is one flag of the widgets: when on, the keyboard moves between gadgets and the current gadget wears
  the selection box. It is off in battle until a dialog's opener turns it on, and the dialogs' close turns it off
  (sections 4.4 and 4.8 say when).
- Each layer has a **keyboard mode** (off when opened; the opener may turn it on), a **current gadget** (the one
  the keyboard acts on, or none), and the widgets have one **focus** (the gadget that took the last button-down, or the
  text input being typed into, or none), one **hot** gadget (the gadget just selected, or none) and one **hover**
  gadget.

#### 4.3.1 The .GUI file

A `.GUI` file is read from `guis/<name>.GUI` (the extension is forced to `GUI`) as a TDF. Each top-level section is
one gadget, in file order, whatever the section names; the first is the panel. A layer holds at most 200 gadgets
after the panel. The number of gadgets is the number of sections minus one (the panel's `totalgadgets` key is not
used). Within a section, the keys below `[COMMON]` are common to every kind; the kind's own keys are in the
section itself. A missing key reads as 0 or the empty string. Every text key (`help`, `text`) is passed through
the translation lookup (section 4.2) when read.

Common keys:

| Key | Meaning |
| --- | --- |
| `id` | the gadget's **kind** (table below) |
| `assoc` | the gadget's **group**: buttons of one group are a radio group; a list, its slider and its text input are linked by their group. Group 0 is no group: a button whose `assoc` is 0 has no other button to release, wherever a rule says "the other pressed buttons of its group are released" (section 4.3.7, section 4.4.3: `ARMGEN.GUI` has `ARMFIREORD`, `ARMMOVEORD`, `ARMONOFF` and `ARMCLOAK` in group 0, `ARMORDERS` and `ARMBUILD` in group 8, `ARMMOVE` and the other order buttons in group 1) |
| `name` | up to 16 characters; gadgets are found by name comparing the first 16 characters, case-sensitive |
| `xpos`, `ypos` | position; for the panel, its screen position (section 4.3.3); for the others, relative to the panel's top left |
| `width`, `height` | size |
| `attribs` | bits per kind (below) |
| `colorf`, `colorb` | two colour numbers, used per kind (16 bits each) |
| `fontnumber` | n selects the n-th (from 0, in file order) gadget of kind 7 as the gadget's FNT font; none: the default font |
| `active` | an integer cut to 8 bits; 0: the gadget is not drawn and not hit-tested; any other value: it is active (a panel's `-51` reads as 205). A missing key reads 0, so a gadget without the key is off (Unrecorded: every gadget section of the game's `guis/*.GUI` files has the key). The key's 0 in a file is drawn off: `RESTART` of `EXITMENU.GUI` and `CANCEL` of `TABMENU.GUI` have `active` 0 and are not drawn until an opener makes them active (`ui-dialogs`, frame 96, first pass; `display-tab-menu`, frame 14) |
| `commonattribs`, `texturenumber`, `gaffile` | `gaffile` bit 0: the gadget's pictures come from `anims/<name>_gadget.gaf`, entry `<name>`; `commonattribs` 4 (0x4) marks a build button and 8 (0x8) a stockpile button of a side panel page (section 4.4.5), and its other bits and `texturenumber` change nothing |
| `help` | help text (section 4.3.13, "Help text") |

Kinds and their own keys:

| `id` | Kind | Own keys |
| --- | --- | --- |
| 0 | panel | `panel` (the background entry's name), `crdefault` (the gadget Enter selects), `escdefault` (the gadget Escape selects), `defaultfocus` (the first current gadget); a `[VERSION]` section is ignored |
| 1 | button | `status` (pressed state), `text` (stage strings separated by `|` when `stages`), `quickkey` (a letter: that character; otherwise a number, taken as a character code; the button's quick key until section 4.3.11 chooses one from its text), `grayedout` (bit 0), `stages` (number of stages; 0 for a plain button) |
| 2 | list box | `itemheight` (the row step; 0: LH + 1) |
| 3 | text input | `maxchars` (above 128 reads as 128, and is then limited to 127), `text` |
| 4 | slider | `range`, `knobpos`, `knobsize`, `thick`, `text` (`range` and `knobsize` are kept where layout does not set them, section 4.3.8; `knobpos` and `thick` are not used) |
| 5 | label | `text` (up to 127 characters), `link` (the name of the gadget the label selects) |
| 6 | hot spot | `hotornot` (bit 0: clickable) |
| 7 | font | `filename`: the FNT font `fonts/<filename>.FNT` |
| 8 | surface | `filename` (nothing drawn) |
| 10 | line | `nuttin` (ignored) |
| 11 | sub-panel | none (a background like the panel's) |
| 12 | picture | none (the picture is found by the gadget's name) |
| 13 | progress bar | none (set by the layer's handler) |

Bits of `attribs` the widgets read:

| Kind | Bits |
| --- | --- |
| button | 1 text left, 2 text centred, 4 text right, 0x20 text centred at the bottom, 8 flip on release, 0x10 radio, 0x40 toggle, 0x80 check box, 0x100 cycle, 0x400 skipped by the keyboard, 0x800 and 0x1000 slider end (more, less), 0x2000 repeats while held, 0x4000 single-stage stage button, 0x8000 small font, 0x10000 no quick key |
| list box | 1, 2, 4 row text left, centred, right; 0x10 text rows; 0x20 and 0x80 picture rows; 0x40 a click selects; 0x100 grayed; 0x200 a double click selects |
| text input | 1 filled background; 2 only letters, digits, `_`, space and `'` |
| slider | 1 the knob's hit rectangle is horizontal; 4 value text; 8 value text is knob + 1; 0x10 disabled |
| label | 1 width shrinks to the text; 2 centred; 4 right; 8 shadow (FNT only); 0x10 not clickable unless it has a hot key |
| line | 1 horizontal, 2 vertical, 4 diagonal |

#### 4.3.2 Fonts, pictures and colours

**GAF fonts.** The widgets have two GAF fonts: the **large font** `anims/hattfont12.gaf` and the **small font**
`anims/hattfont11.gaf`, each the file's first entry (`Haettenschweiler (120)`); the glyph of character code c is
frame c. When the widgets load a font they lower every frame's y offset by the height of frame 73 (`I`) of that font;
x offsets are kept. The display list therefore names glyphs with those offsets
(`anims/hattfont12.gaf:Haettenschweiler%20(120):82:0,-1`, `...:101:0,-3`; `ui-dialogs`, frame 29). The large font
is the **current font**, except while a label, a progress bar or a button with `attribs` 0x8000 is drawn or
measured: then the small font. LH = height of frame 73 of the current font + 2 (14 for the large font: `ui-dialogs`,
frame 29, example 7.1). A glyph's **width** is the `width` field of its frame in the GAF file (`kit:docs/files-gate.md`,
"COB, GAF and 3DO"), and its height and offsets are the frame's `height`, `x` and `y` (the y offset lowered as above).
The width is also the glyph's advance: drawing moves on by it (below), so an unclipped glyph item is exactly as wide as
its advance. The width of a string is the sum of its bytes' glyph widths, every byte counted, those below 32 included
(a byte without a frame counts 0). `view-overlays`, frame 482 (the score panel at L 526, section 4.5): the
controller's kills `1` is `sprite screen 535 69 541 81 anims/hattfont12.gaf:Haettenschweiler%20(120):49:0,-1 535 68`,
6 wide, and the other row's losses `1`, right-aligned at L + 117 = 643, starts at 643 - 6 = 637.

**Drawing a string** at (x, y) with an optional width limit M and a light row R (0 for none): for each byte in
turn, a byte below 32 is skipped; a byte without a glyph is skipped; if there is a limit and the glyph is wider than
M, the string stops; a byte other than space draws its glyph as `sprite` with its origin at (x, y), or as `sprite_lit`
with row R when R is not 0; with a limit, M decreases by the glyph's width and the string stops when M becomes
negative; x increases by the glyph's width. **Wrapped text** (labels and tall list rows) is cut into lines at its
spaces and carriage returns (bytes 32 and 13), with the limit M. A line starts at a byte S (the string's first byte, or
the byte after the break that ended the line before) and the walk that finds its end tries, in order, each **break
byte** E at or after S (a space or a carriage return; the end of the string is one too). The **width** tried at E is the
sum of the glyph widths (the width of a string, above) of the bytes from S up to E, **E's own byte not counted**: a
space after a word that fits does not make the line too wide, however wide it is. Then:

- When that width is greater than M, the line ends at the last break byte the walk passed before E, and that byte is not
  part of the line; the next line starts at the byte after it. When the walk has passed none since S (the first word
  alone is wider than M), the line is empty (it draws no glyph and still takes its height) and the next line starts one
  byte after S, so the first byte of that word is lost.
- Otherwise, when E is a carriage return or the end of the string, the line ends at E and the next line starts at the byte
  after a carriage return (a carriage return that ends the string makes no further line).
- Otherwise E is a space that fits: the walk goes on to the first break byte after E.

So two spaces in a row stay in the line (each counts its width), and a second space that ends the line is the first byte of
the next one (drawn as a gap, as a space is). A line is drawn as above from S to its end, with the limit M, at (x, y);
the next one is LH + 2 lower. The height given is used up: after each line it is lessened by LH + 2, and no line is drawn
once it is 0 or less (the first line is always drawn). Stored: the label `DESCRIPTION` of `Coast To Coast` in
`frontend-skirmish` (M 235, small font) breaks `7 X 4  Water between two coasts. Weak` (234 wide, ending at x 294, the
last glyph of `Weak` from 288 to 294) from `tides.`: the space after `Weak` would make it wider than 235 and does not
count; the line ends there, not before `Weak`. (The FNT fonts of kind 7 draw `text` items instead, only where a rule below says FNT
(Unrecorded).)

**Where a gadget's pictures come from.** A name is looked up, case-insensitively, in this order: the gadget's own
GAF when `gaffile` bit 0 is set (section 4.3.1); the **panel archive** `anims/<layer name without extension>.gaf`
(`anims/armlab1.gaf`, `anims/armopt.gaf`, `anims/talk.gaf`); the **common archive** `anims/commongui.gaf`. A button with `gaffile` bit 0 takes only the first of these and no picture when it has none (section 4.4.5, step 2).

**The colour table.** When the game sets the palette of a screen (the frontend's start, the battle's loading
screen), the widgets make `C[0..255]`: for each entry i of `palettes/guipal.pal` (256 entries of red, green, blue and a
fourth byte), `C[i]` is the index j of the current palette that makes |r_i - R_j| + |g_i - G_j| + |b_i - B_j|
least, the lowest j on a tie. In the stored battle palette `C[0]` = 0, `C[2]` = 2, `C[9]` = 9 (`ui-dialogs`,
frame 96; `ui-share-chat`, frame 54).

#### 4.3.3 Opening a layer

The opener (the owning section) names a file and chooses any of these **open modes**:

| Mode | Effect |
| --- | --- |
| dim | the layer below is darkened first, and redrawn when this one closes |
| no save-under | no save-under target |
| no background | the panel's background is not drawn |
| centred | the panel is centred on the screen |
| view-centred | the panel is centred in the battle view: x = (screen width - 128 - w) / 2 + 128, y = (screen height - h) / 2 |
| merge | the file's gadgets join the top layer instead of a new layer (section 4.3.3, "Merging") |
| deferred | nothing is laid out or drawn yet |

Opening, in this order, all in the frame of the call:

1. Dim: if there is a layer, `fade <its target> 0 0 w h -24` over its whole target, and it is dirty
   (`ui-dialogs`, frame 29; `display-tab-menu`, frame 14; `ui-share-chat`, frames 19 and 54). Without a layer the
   whole `screen` is faded by -24 (Unrecorded).
2. The new layer goes on top of the **layer stack** and is dirty. Its keyboard mode is off. The focus is cleared.
3. The layer's **name** is the given file name without any directory, at most 16 characters, as given (for
   example `ARMLAB1.GUI`). The name compares case-insensitively when the owning sections ask "is the top layer X".
4. Unless deferred, the layer is laid out and given a **full draw** (section 4.3.5). During this draw the new
   layer's current gadget is the panel itself, so when key commands are already on, the selection box is drawn
   around the panel: six `outline_lit` items over the whole target (`ui-dialogs`, frame 96: `outline_lit
   EXITMENU.GUI 0 0 150 155 -1 -1 150 155 31` down to `-6 -6 155 160 6`; frame 108, `YESORNO.GUI`).
5. The **Enter gadget** is the `crdefault` gadget, or, when that key is empty, the first button whose name begins
   with `OK` or `NEXT`; the **Escape gadget** is the `escdefault` gadget, or the first button whose name begins with
   `PREV` or `Cancel` (both prefixes compared case-insensitively).
6. The current gadget comes from the panel's `defaultfocus`. When the key is missing (it reads as the empty string,
   section 4.3.1) or empty, the current gadget is the gadget the keyboard's "next" step (section 4.3.10) reaches from
   the panel itself; so a layer whose file has no key, such as `ARMLAB1.GUI`, `ARMGEN.GUI`, `ARMCOM1.GUI` and
   `YESORNO.GUI`, starts on that gadget, not on none (Unrecorded: no stored selection box shows it for a file without
   the key; the opener of `YESORNO.GUI` sets its own current gadget, section 4.8.4). When the key is not empty, the
   current gadget is the first gadget, from index 1 up, of any kind and active or not, whose name's first 16 characters
   equal the key's (case-sensitive), and none (no selection box, no gadget for the keys to act on) when no gadget has that
   name. The hot gadget is cleared. `EXITMENU.GUI` (empty key, panel at (309, 162)): the box is on `MAINMENU`, the first
   button below the panel's position (`ui-dialogs`, frame 96, second pass); `ARMOPT.GUI` (key `OK`): the box is on `OK`
   (y 291, `ui-dialogs`, frame 29); `TABMENU.GUI` (key `OPTIONS`): on `OPTIONS` (`display-tab-menu`, frame 14).
7. A file whose only gadget is a text input: that input becomes current and has the focus, its caret at the end of
   its text, and the key queue is emptied.

The opener then usually sets texts and states and asks for a **redraw** (section 4.3.5), which draws the whole
layer a second time in the same frame: `ui-build-menu`, frame 16 (`ARMLAB1.GUI` drawn twice: the second pass shows
`ARMBUILD:1` and the grayed order buttons), `ui-dialogs`, frame 29, `display-tab-menu`, frame 14.

**Position.** The panel's `xpos`, `ypos` are its screen position, settled in this order. First, `xpos` -1 (or the
centred mode) centres it: x = (screen width - w) / 2, y = (screen height - h) / 2; `xpos` -2 (or view-centred) as in
the table. Divisions round toward zero. Second, if x + w is beyond the screen width, x = (screen width - w) / 2; if
y + h is beyond the screen height, y = (screen height - h) / 2. Third, during layout, a `ypos` that is still negative
counts from the bottom: y = ypos + screen height (`ypos` -33 gives 447 on a 480-high screen: `TALK.GUI` and `TABMENU.GUI`; `ypos` -429 gives 51: `SHARE.GUI`). A module takes `ypos` from the layer's file when it draws the layer; the stored files give a positive `ypos` for the side panel layers (128) and the options menu (126, its pages 128), and the three layers with a negative `ypos` (the chat line, the tab menu and the share dialog) are drawn at another size only by `screen-chat-1024` (below). At another size a layer whose file gives a positive `ypos` keeps the top it is drawn at at 640 by 480, whatever the screen's size: the side panel's layers (the build menu, the orders and the options side panel, with `ypos` 128) stay at y 128, the options menu's panel (`ypos` 126) at y 126 and its sound, music and visual pages (`ypos` 128 in their files, but a page opened from the menu takes the menu's top, 126) at y 126 (section 4.11, "The side panel": `screen-panels-1024` frame 25, `screen-options-1600` frames 9 to 11 and 12 to 14 and from 15), and only a layer opened centred (the unit information dialog) follows the screen's width and height. A negative `ypos` adds the real height of the screen at the moment the layer opens, at every size, not 480 (so `TALK.GUI`, `ypos` -33, is at y 735 on a 768-high screen and 1167 on a 1200-high one, and `SHARE.GUI`, `ypos` -429, at 339 and 771): recorded at 640 by 480 and, at 1024 by 768, by `screen-chat-1024` (the layers open in frames 14, 29 and 44 of its display list, and its frame dumps at ticks 15, 30 and 45, which are the display list's frames 18, 33 and 48, show each open: the chat line `TALK.GUI` blitted to (128, 735), the tab menu `TABMENU.GUI` to (130, 735) and the share dialog `SHARE.GUI` to (324, 339), the x of each coming from the layer's own file (128, 130 and 324: not derived from the width); the list writes a position as the blit's `screen -X -Y`, `screen -128 -735` for the first; its Cancel, at ticks 50 to 52, lies past the stored list, which ends at frame 48: frames 49 to 62 have the scopes' counts and digests, the display log's counts and the sound log's `PREVIOUS` at tick 52, and no item list); the sizes other than these two stay Unrecorded for these three layers. The first two steps run at every draw of the layer, on its current y, and the third only in the draw that opens it, so a layer that ends at or above the bottom (the three stored files, `TALK.GUI`, `TABMENU.GUI` and `SHARE.GUI`) is never moved; what a layer whose bottom lies below the screen does at a redraw is Unrecorded. The options menu's pages (354 high, `ypos` 128 in their files) are not placed by these steps: they open inside the options menu's block and take the menu's top, 126. A panel larger than the
screen is not drawn (Unrecorded).

**Layout of each gadget** (part of a full draw, in index order, the panel first):

- Panel and sub-panel: the **background entry** is the panel's `panel` name looked up in the panel archive, then the
  common archive; when neither has it, `BackTile` of the common archive with every frame's offsets set to 0 (named
  `anims/commongui.gaf:BackTile:<n>:0,0`).
- Button with `gaffile` bit 0: section 4.4.5, step 2 ("A button with `gaffile` bit 0").
- Button (not a slider end button and without `gaffile`): its quick key is chosen (section 4.3.11). Its entry is its
  name looked up in the panel archive, then the common archive; failing both, a **generic entry** of the common
  archive: `CHECKBOX` with `attribs` 0x80; with stages, `stagebuttn<min(stages, 4)>`, except that a button whose text
  is exactly `Off|On`, or whose `stages` is 1, or that has `attribs` 0x4000, takes `stagebuttn1`, gets 2 stages and
  `attribs` 0x4000; otherwise `BUTTONS0`. A generic entry has every frame's offsets set to 0, and the button's **frame
  base** is the first of frames 0, 4, 8, ... that makes |h - frame height| + |w - frame width| least (otherwise the
  base is 0). The button's width and height become those of its base frame. A stage button's text is cut at each `|`
  into its stage strings, each translated, and its `attribs` become 1 (plus 0x4000 when it had it).
- Slider: section 4.3.8.
- Text input: its `maxchars` is at most 127 and its text is emptied (the opener sets it).
- List box: all list boxes of one group take the largest row step among them.
- Picture: frame 0 of the entry with the gadget's name, panel archive first.
- Label: a label with an empty `link` gets `attribs` 0x10; otherwise its hot key is chosen (section 4.3.11). Its flash level,
  the field of the file that is called `colorf`, becomes 0, as a button's and a picture's do (section 4.3.9). A label that
  code adds to a layer after its layout (the frontend spec's, and the lines of the unit info dialog, section 4.8.8)
  is not laid out when it is added: it keeps the flash level its adder gave it (15), unless a full draw of the layer
  follows the adding, which lays it out and makes it 0. `ui-unit-info` records it: the dialog's labels draw every glyph as
  `sprite_lit` with light row 15 (section 4.8.8).
- Font: the FNT file is loaded.

**Merging.** With the merge mode the file's gadgets are added after the top layer's gadgets and the file's panel is
dropped. If the top layer has a gadget named `PANEL`, that gadget becomes inactive, the layer loses its save-under,
and each new gadget moves by dx = (PANEL width - new panel width) / 2 + PANEL x and dy likewise with heights and y;
otherwise each moves by the new panel's `xpos`, `ypos`. The layer takes the new file's name, keeps only the dim mode
of the merging call (a no-background mode the layer was opened with is dropped, so its later redraws draw the
background), and (unless deferred) is laid out and given a full draw again, with new targets (`ui-dialogs`, frame 36,
`SPEEDSRT.GUI`; frame 37, a changed-flag redraw that starts with the `BackTile` tiling though `PREFS.GUI` was opened
without background). The layout runs over every gadget of the layer again, in index order: the earlier layer's buttons
choose their quick keys again (section 4.3.11), each first losing the key it holds, while the merged file's buttons still
hold their file keys, which count in the comparison. So the speed page's `PREV` (text `OK`) takes `K`, the file key of
`UNITCHAT` being 79 (`O`): `line SPEEDSRT.GUI 61 272 69 273 61 272 68 272 2` under the `K` (`ui-dialogs`, frame 36). And
the visual page's `CANCEL` (text `Cancel`) takes `a`, the file keys of `RESTORE` and `UNDO` being 99 (`c`): `line
VISUALRT.GUI 48 314 55 315 48 314 54 314 2` under the `a` (section 4.8.3, "The visual page"; `view-shadow-again`, frame 31). On the other pages (kit v187): the speed page's `CANCEL` keeps `C` (`line SPEEDSRT.GUI 40 314 48 315 40 314 47 314 2`, `ui-options-speed-undo`, frame 22); on the sound page (`ui-options-sound-pages`, frame 16) and the music page (`ui-options-music-page`, frame 15) `PREV` keeps `O` and `CANCEL` takes `a`, the two lines being those of the visual page on `SOUNDSRT.GUI` and `MUSICRT.GUI`.

#### 4.3.4 Closing a layer

Closing the top layer, in this order: the hot gadget, the focus and the hover are cleared; the owning section's
close rule for that layer applies; with a save-under, `blit screen x y x+w y+h SAVE%20UNDER x y` (its pixels back where the
panel was, the clip being the whole screen) and the save-under is freed; the layer's target is freed; the layer
leaves the stack; the new top layer, if any, is dirty, and if the closed layer was opened with dim, the new top
layer is redrawn with its background (section 4.3.5), which removes its fade (`ui-scroll-groups`, frame 36; `ui-dialogs`, frames 49 and
104).

**Popping to the main layout.** The battle's "back to the side panel" closes layers from the top until the top
layer is the side's main layout (`<prefix>MAIN2.GUI`) or the stack is empty; section 4.4.2 says when.

#### 4.3.5 The targets and the draws

Each layer has a target with its name and the panel's size, blitted to `screen` at the panel's position, and,
unless it has the no-save-under mode, a target `SAVE UNDER` of the same size. A target's name in the display list is the name above, unless the name is **taken**: it is taken
while a target that has it has not been freed, and, until the end of the frame, by a target that has it and was freed
earlier in the frame after an item of the frame drew on it or read it. A target made while its name is taken is
`<name>#<n>`, with the least n from 2 whose name is not taken (`kit:docs/display-log.md`, "Names"). A target keeps its name
until it is freed. A target made in the place of one freed earlier in the frame is a new target, whatever its name. Targets
are made by a full draw (steps 3 and 4 below: the layer's target, then its save-under) and freed by closing a layer
(section 4.3.4: the save-under, then the layer's target) or by a layer losing its targets (section 4.8.3, "The speed
page"), so the suffixes follow from that order and from the items of the frame alone. `ui-dialogs`: the
commander's page's save-under (frame 11) is `SAVE%20UNDER`; `ARMOPT.GUI`'s, opened over it (frame 29),
`SAVE%20UNDER#2`; `PREFS.GUI`'s (frame 33) `SAVE%20UNDER#3`; `PREFS.GUI` opened again while the first lives (frame 36)
is `PREFS.GUI#2`, with `SAVE%20UNDER#4`; in frame 108 the exit menu closes, reading and freeing its `SAVE%20UNDER#3`
(`blit screen 309 162 459 317 SAVE%20UNDER#3 309 162`), so that name is taken for the rest of the frame and the
question's save-under, made next, is `SAVE%20UNDER#4` (`blit SAVE%20UNDER#4 0 0 400 100 YESORNO.GUI 0 0`); frame 112, the
question's close, reads it as `SAVE%20UNDER#4`, and frame 120 repeats frame 108. `ui-click-select`, frame 26: the closed
page's `SAVE%20UNDER` is read and freed in the frame, so the next page's save-under is `SAVE%20UNDER#2`; in frame 37 that
page, `ARMGEN.GUI` again, closes (reading `SAVE%20UNDER#2`) and the next page's save-under is `SAVE%20UNDER`, as the name is
free again; the closed layer's own target, `ARMGEN.GUI`, has no item in the frame before it is freed, so the layer opened
again keeps its plain name.
`view-shadow-again`, frame 42: the visual page's `VISUALRT.GUI`, drawn on in the frame, is freed and made again in the same
frame, so the new target is `VISUALRT.GUI#2` (`blit VISUALRT.GUI#2 0 0 278 354 screen 0 -126`), as is every `VISUALRT.GUI`
item of frames 43 to 48 until the page closes (the stored list has none in frames 49 to 55).

**A full draw** (on opening):

1. Every pending code (section 4.1, "Pending keys") is dropped.
2. Every gadget is laid out (section 4.3.3).
3. `TargetCreate` of the layer's target, then `blit <layer> 0 0 w h screen -x -y`: the screen's pixels under the
   panel become the target's first contents (`ui-build-menu`, frame 16: `blit ARMLAB1.GUI 0 0 128 352 screen 0 -128`).
4. Unless no save-under: `TargetCreate` of `SAVE UNDER`, then `blit SAVE%20UNDER 0 0 w h <layer> 0 0`. Of the
   battle's side panel layers only the main layout (`<prefix>MAIN2.GUI`, section 4.4.2) has no save-under; the orders
   and build pages have one (`ui-click-select`, frame 16: `blit SAVE%20UNDER 0 0 128 352 ARMCOM1.GUI 0 0`), and closing
   a page puts it back before the next page's own (frame 26: `blit screen 0 128 128 480 SAVE%20UNDER 0 128`, then
   `blit SAVE%20UNDER#2 0 0 128 352 ARMGEN.GUI 0 0`; frame 37: `blit screen 0 128 128 480 SAVE%20UNDER#2 0 128`, then
   `blit SAVE%20UNDER 0 0 128 352 ARMGEN.GUI 0 0`: the names of section 4.3.5's first paragraph).
5. Steps 1 to 3 of a redraw.

**A redraw**, on the existing target:

1. The background (section 4.3.6). The layer's no-background mode leaves it out only in the full draw of opening
   and in the changed-flag redraw of section 4.3.13 (step 5); the redraws that the owning sections ask for, and the
   one a dim layer's close asks of the new top layer, draw it whatever the layer's mode, unless the asking section
   says "without its background".
2. Every active gadget, in index order, as its kind's rule states: sub-panel, picture, button, list box, text input,
   slider, label, hot spot, progress bar, line (a line only in a full draw); panels, fonts and surfaces draw
   nothing. In a full draw, list boxes also start at row 0 with row 0 selected, have their scroll mark set to the clock
   (section 4.3.9), and have their height cut to a
   multiple of LH + 2 (h - (h mod (LH + 2))); sliders start with the knob at 0.
3. The selection box (section 4.3.10) when there is a current gadget and key commands are on.

**Blitting the layers** happens once each frame, after the battle view and the panels, with the clip set to the
whole screen. The layers are taken from the bottom of the stack to the top; each one that qualifies is drawn by
`blit screen x y x+w y+h <layer> x y` and is then no longer dirty. In battle a layer qualifies when it is dirty or
its rectangle (x, y)-(x + w - 1, y + h - 1) overlaps the battle view (128, 32)-(639, 447), both included (the view (128, 32)-(W - 1, H - 33) at another size, section 4.11); in the
frontend only when it is dirty. So a side panel is blitted only in frames that drew on it (`ui-build-menu`, frames
16, 25, 26, 27, none in frame 28), and a dialog over the view every frame (`display-tab-menu`, frames 14 to 23;
`ui-share-chat`, frames 19 to 31). A layer becomes dirty when it opens, when it becomes the top layer, when it is
dimmed, when a button, picture, list box or slider bar is drawn on it, and at every update while a text input on it
has the focus (key or no key).

#### 4.3.6 The background

With background entry E and the rectangle of the panel (origin (0, 0), w by h) or of a sub-panel (G):

- E has more than one frame: it is a **nine-part tiling**. With tile size tw by th (frame 0), rows start at yoff = 0
  and step by th while yoff < h; a row uses frame base 0 when yoff = 0, else 3 when yoff <= h - th, else 6; if
  yoff + th > h, the row is drawn at yoff = h - th (so a panel lower than a tile draws its single row above its top
  edge). Columns step by tw from 0 while x < w: when x + tw >= w the column is drawn at x = w - tw with frame offset
  2, else with offset 1, or 0 for x = 0. Each tile is a `sprite` with its origin at the rectangle's corner plus
  (x, yoff). `ui-dialogs`, frame 29 (128 by 352: rows at 0, 64, 128, 192, 256 and 288 with bases 0, 3, 3, 3, 3, 6;
  columns at 0 and 64 with offsets 0 and 2); `display-tab-menu`, frame 14 (510 by 33: one row at y -31);
  `ui-share-chat`, frame 20 (233 wide: columns at 0, 64, 128, 169).
- E has one frame: `sprite` of frame 0 with its origin at (0, 0) of the layer, for a sub-panel too (QW1).
  `ui-build-menu`, frame 16: `sprite ARMLAB1.GUI 0 0 128 352 anims/commongui.gaf:ARMPAN:0 0 0`.
- No E: the common archive's `Listbox` entry, drawn by the two rules above over the rectangle grown by 3 on each
  side (a one-frame `Listbox` at the layer's (0, 0)); without a common archive, or without a `Listbox` entry in it,
  nothing is drawn (Unrecorded).

#### 4.3.7 Buttons

**The picture.** With entry P (frame count n), base B, status S (0 released, else pressed), stage index K and stage
count N:

| State | Frame | Then |
| --- | --- | --- |
| grayed, `attribs` 0x100 | n - 1 | |
| grayed, N > 0 | K | gray border |
| grayed, slider end button | B | gray border |
| grayed, otherwise | B + min(n - 1, S + 2) | gray border, except a check box |
| not grayed, S not 0 and n > N | n - 2 when N > 0, else B + S | |
| not grayed, otherwise | K when N > 0, else B | |

The frame is drawn as `sprite` with its top left corner at the gadget's (x, y), whatever the frame's offsets (the
item's origin is (x + x offset, y + y offset)): `ui-build-menu`, frame 16, `sprite ARMLAB1.GUI 0 27 64 91
anims/armlab1.gaf:ARMCK:0 281 198`. A button whose flash level is not 0 draws `sprite_lit` with that row instead
(Unrecorded; the flash level is 0 after layout and falls by 2, to 0, at each update on which the menu clock has
moved). A button without a picture draws `fill` G and a bevel border (section 4.3.12): grayed, fill C[19], light
C[0], dark C[19]; pressed, fill C[20], light C[0], dark C[17]; released, the same colours with dark first
(Unrecorded).

**The text.** Its width W is that of the button's text up to its first stage separator (for a stage button, stage
0's string, whatever stage is shown); the button shows its text without as few last characters as make W ≤ w - 6 (a
stage button: QW2).
The string drawn is the current stage's for a stage button. A pressed button moves its text one pixel right and one
down (t = 1, f = 1; otherwise both 0): `ui-dialogs`, frame 96 (the pressed `Exit` at 49, 240 against 48, 239);
`ui-build-menu`, frame 35. With `top`, `bottom`, `left`, `right` the corners of G:

```text
y = floor((bottom - LH - top) / 2) + f + top
attribs 1:    x = left + 3 + t
attribs 4:    x = max(left, right - W - 3)
attribs 2:    x = floor((right - W - left) / 2) + t + left + 1
attribs 0x20: x as attribs 2, and y = bottom - 4 - LH + f
```

(floor here for non-negative operands; a negative difference divides toward zero.) The width limit is w. Without
any of these bits the button has no text. A centred button (2) that has a quick key, is not grayed and has the key
character in its string (first occurrence, case-sensitive) draws the part before it, the key character, then a
`line` from (xk, y + LH - 1) to (xk2 - 1, y + LH - 1), where xk and xk2 are the key character's left and right
edges, in C[0] when pressed else C[2], then the rest (`ui-dialogs`, frame 29: `line ARMOPT.GUI 40 312 47 313 40 312 46
312 2` under the R of `Resume`). A bottom-text button (0x20) with its quick key in the string draws the same three
parts without the line: the key character in C[10], at the text's start plus the width of the button's stored text
from its first character (for a stage button, stage 0's string, not the shown stage's), and the part after it in
C[the button's flash level] even when pressed; and from then on that string ends before the key character: every later
drawing of it shows only the part before the key. On a stage button the string so cut is the shown stage's, the part
after the key then stands as the next stage's string, and each stage after that takes the string of the stage before it
(QW9; Unrecorded, no stored bottom-text button has a quick key in its text). `ui-build-menu`, frame 27: the text `+1` of
`ARMPW` (G 64..127 by 27..90) at (90, 72).

**The gray border**, after the text: `gray` over G, then `fade` G -20 (`ui-build-menu`, frame 16: `gray ARMLAB1.GUI 64
155 128 219`, `fade ARMLAB1.GUI 64 155 128 219 -20`).

**Pressing.** In the frame that handles a mouse button-down (left or right) inside G of a button that is not
grayed, the button takes the focus. While it has the focus, by type:

| Type | While a button is held | On release |
| --- | --- | --- |
| plain | pressed when the pointer is inside G, released when outside, drawn on each change | released, the other pressed buttons of its group released and drawn; inside G (and not a slider end): a stage button's stage advances (wrapping to 0), the button is drawn and **selected**; outside: drawn |
| radio (0x10) | on the button-down itself: pressed, the other pressed buttons of its group released and drawn, drawn, selected, and the focus cleared (`ui-dialogs`, frame 36: the press on `SPEEDS` opens the speed page and plays `OPTIONS`) | nothing: the button no longer has the focus |
| toggle (0x40) | pressed when inside, released when outside, drawn on each change | inside: the opposite of its state at the press, group released, drawn, selected; outside: back to its state at the press, drawn |
| flip (8) | | inside: status 0 and 1 swap, group released, drawn, selected |
| cycle (0x100) | on a left button-down inside (a right one does not step it): status steps to the next frame (n - 1 wraps to 0), group released, drawn, selected | |

The focus is cleared on release. `ui-build-menu`: frame 25 shows `ARMPW:1` (button-down), frame 26 `ARMPW:0` (the
release, which selects it; section 4.4.5 plays `ADDBUILD` and keeps the layer), frame 27 the redraw section 4.4.5 asks for;
the same with right clicks at frames 54 to 56 and 65 to 67.

A slider end button (both ends carry `attribs` 0x2000) is pressed by a button-down inside it and stays pressed while a
button is held, wherever the pointer goes. The input pass (section 4.1, "Input passes") that takes the press steps its
slider: the knob moves by one (more or less, kept within 0 to range - 1), the slider bar and its linked gadgets are
redrawn, and the slider's change rule runs (so the texts the owning section ties to the slider follow). A later pass
with the button still pressed **counts** when its menu clock differs from that of the last pass that counted for any end
button (none before the first). The pass that takes the press steps its slider but is no counting pass and records no
clock: so the pass after it counts even at the same menu clock, unless an earlier hold last counted at that clock. The
first 15 counting passes after the press step nothing, and each counting pass after them steps the slider once; a pass
that does not count does nothing. The release steps nothing. The menu clock is the one of section 4.3.13, step 1, which in
a test-mode run is the frame clock (`kit:docs/display-log.md`, "Three timers of the interface"), so the frames of the steps
are the same in every run. `ui-held-timers`, the share dialog's `METAL` slider (section 4.8.6): the press at tick 221, taken
in the pass of frame 224, steps the knob from 0 to 1; the 40 passes of frames 225 to 264 count (their menu clocks, 222 to
261, differ from one another), the first 15 step nothing and the other 25 step once, so the knob is 26 when the release
arrives in the pass of frame 265, which steps nothing; the slider's value is trunc(26 ÷ 85 × 100000) = 30588 and the `OK` at
tick 268 sends it (`amount 1190066176`, the single 30588.0). The pointer moves off the button at tick 222 and the button
stays pressed.

#### 4.3.8 Sliders

**Layout.** The `SLIDERS` entry is taken from the panel archive, else the common archive. Only an entry found in
the common archive has its frames' offsets set to 0, sets the style s (10 when w > h, horizontal; else 0) and sets
the slider's size: a slider with w < h takes frame s's width, any other (a square one too, which has style 0)
takes frame s's height. An entry found in the panel
archive keeps its offsets, the style stays 0 and the size is unchanged (Unrecorded; the stored layers use the common
archive). With either entry, two buttons are added after every gadget of the file, in the slider's group and
activity: the **less end** at the slider's (x, y) with frame s + 6, and the **more end** with frame s + 8, each the
size of its frame, both skipped by the keyboard. With w6 the width and h6 the height of frame s + 6: when w > h the
more end is at x = slider x - (w6 - slider w), the slider moves to x + w6 and narrows by 2 w6, its knob size becomes
the width of frame s + 5 and its range w - knob - 4; otherwise the more end is at y = slider y - (h6 - slider h) and
the slider's x, the slider moves to y + h6 and shortens by 2 h6, and its knob size and range stay the file's
`knobsize` and `range` (Unrecorded). Without `SLIDERS` the range is max(w, h) - 6 and the knob size is the file's.

**The bar** (horizontal, with pictures; limit = x + w - 1): frame s at (x, y); frame s + 1 from x + width(s) on, while
the next tile's right edge stays within the limit; frame s + 2 at (limit - width(s + 2) + 1, y); the knob frame s + 3
at x = min(knob + x + 3, limit - width(s + 3) - 2), y = y + floor(height(s + 2) / 2) - floor(height(s + 3) / 2); all as
`sprite` with their origin at those points. The end buttons are drawn as buttons, after the file's gadgets.
`ui-share-chat`, frame 20: frame 10 at 58, frame 11 at 74, 90, 106, 122, 138, frame 12 at 144, the knob (13) at 61,
191, the ends `SLIDERS:16` at 49 and `SLIDERS:18` at 160. A disabled slider
(`attribs` 0x10, or locked by its layer) adds `gray` and `fade` -20 over G. Value text (`attribs` 4) is FNT text at
(x + w + 2, y + 4) (Unrecorded).

**A vertical bar** (one higher than it is wide, w < h; any other is the horizontal bar above; limit = y + h - 1) stacks the frames downward: frame s at (x, y); frame s + 1
from y + height(s) on, in steps of its height, while the next tile's bottom edge stays within the limit; frame s + 2 at
(x, limit - height(s + 2) + 1); then the knob, of length N = the lesser of h - 6 and its knob size, whose top y0 = min(knob + y + 3, limit - N - 2) and
whose x is x + 3: frame s + 3 at y0, frame s + 4 at y0 + 1 and every 3 below while the next tile's bottom edge is not
below y0 + N - 1, one more frame s + 4 at y0 + N - 4, and frame s + 5 at y0 + N - 1, all as `sprite` with their origin at
those points (the frames of the common archive's `SLIDERS` entry are 16 wide for s, s + 1 and s + 2, 10 wide for s + 3, s +
4 and s + 5, and 1 high for s + 3 and s + 5, 3 high for s + 4). `ui-held-timers`, frame 186, the bar of the share
dialog's list (y 66, h 85, s 0): `SLIDERS:0` at 66, `SLIDERS:1` at 82, 98, 114 and 130, `SLIDERS:2` at 135; the knob with
N = 54 and knob 9 at y0 = 78: `SLIDERS:3` at 78, `SLIDERS:4` at 79, 82, ..., 127 and 128, `SLIDERS:5` at 131; with knob
0 (frames 179 and 210), 18 (frame 189) and 28 (frame 192): y0 = 69, 87 and, because 97 is past the limit 150 - 54 - 2, 94. The end buttons are the two added buttons (section 4.3.7): `SLIDERS:6` at (x, y - 10) and `SLIDERS:8` at (x, y + h),
drawn after the bars. (Unrecorded: a last `SLIDERS:4` tile that ends exactly at y0 + N - 1, a vertical bar not tied to a list, a knob size above h - 6.) A text list that has no more rows than fit its height has its bar and its end buttons inactive and not drawn: in `ui-share-chat` frame 19 draws them while the list is empty (knob size 10), and frame 20 and every later frame have no `SLIDERS` item of the bar and no `SLIDERS:6` or `SLIDERS:8`.

**Knob size from the list** of its group (when redrawn by the list): a list sets it by the rule of its rows. A list with **text rows**,
a list whose `attribs` have the bit 0x10, sets it as below; a list with picture rows (`attribs` bit 0x20 or 0x80) has a rule of its own
(Unrecorded). The file's lists have all of these bits clear, so a bar whose list has none yet (the opener has not given it rows) keeps the knob size and range of its own gadget, the file's `knobsize` and `range`: 10
in the `PLYRLIST` bar of `SHARE.GUI`, 175 in the `SLIDER` of the frontend's `SELMAP.GUI` (frontend spec 4.C.5, whose first redraw draws that
bar at 175 with the list still empty, the list's `attribs` being 1). For text rows with V = floor((list h - 2) /
max(row step, LH + 1)) visible rows of `rows`, knob = trunc(V / rows * (h - 3)) in double precision, at least 10, and
range = 0 when rows <= V, else h - knob - 3; a list given no row (a count of 0) has an infinite quotient: the knob size is 10
and the range 0 (Unrecorded). `ui-held-timers`: the share
dialog's list of 9 rows with 6 visible (step 15) and its bar of h 85 give knob 54 (trunc(6 ÷ 9 × 82)) and range 28 (85 - 54
- 3); the layer's full draw in frame 179, made before the list has any row, draws the knob with the file's size 10 (`SLIDERS:3` at 69,
`SLIDERS:4` at 70, 73 and 75, `SLIDERS:5` at 78), the bar alone again with size 54 right after that full draw (the opening having filled the list, section 4.8.6), and the redraw of the same
frame with size 54 too (`SLIDERS:3` at 69, `SLIDERS:4` at 70, 73, ..., 118 and 119, `SLIDERS:5` at 122).

**The list to the bar.** When a scroll or a selection moves a list's first row, the knob of the slider linked to it (the
same group) becomes trunc(range × first row ÷ last first row) in double precision (the last first row is the list's
number of rows less the rows that fit its height, floor(list h ÷ row step): 9 - 6 = 3; the knob is left as it is when that
is 0), and the bar is redrawn when its knob changes. `ui-held-timers`: first rows 1, 2 and 3 of the share dialog's list give knob 9, 18 (frames
186 and 189) and 28 (frame 192, drawn at y0 94), and first rows 2, 1 and 0 (frames 204, 207, 210) give 18, 9 and 0.
(Unrecorded: a list whose h ÷ step and (h - 2) ÷ step differ in whole rows.)

**Dragging.** The input pass (section 4.1, "Input passes") that handles a button-down inside the slider gives it the
focus; inside the knob's rectangle a drag starts. That pass moves nothing. The knob's rectangle is, with `attribs` 1,
(x + knob + 1, y + 1) to (x + knob + 1 + knob size, y + h - 1), else (x + 1, y + knob + 2) to (x + w - 1, y + knob + 2 +
knob size) (QW3). In each later pass with a button held (section 4.3.13, step 2): while dragging, the knob is its value
at the press plus the pointer's move along x (`attribs` 1) or y; without a drag, the knob steps by one toward the
pointer when the pointer is before or after the knob's rectangle along that axis, and else stays. The pass that finds no
button held, the one that takes the release, clears the focus and the drag and then moves the knob once by the rule
without a drag, at the end of a drag too (the drag's rule is not applied to the release's position). So a button
held beside the knob steps it once in each input pass after the press's, the release's included, on no clock. The knob is kept
within 0 to range - 1; each change redraws the bar and the linked list (its first row becomes trunc((list rows -
floor(list h / step)) * knob / (range - 1)), in double precision). A click beside the knob is recorded: in `ui-dialogs`
the pass of frame 44 takes the press and that of frame 45 the release, which steps the knob once (section 4.8.3, the
table of clicks). A horizontal drag is recorded: in `ui-message-keys` a press at 200 159 on the
knob of the speed page's `GAME` slider (knob 42 of range 88, drawn at x 195) and, while it is held, a move to 300 159
give knob 87, the range's last (frame 137 redraws the bar, `SLIDERS:10` at x 150, `SLIDERS:11` five times, `SLIDERS:12`
at 236 and the knob, `sprite SPEEDSRT.GUI 239 28 249 38 anims/commongui.gaf:SLIDERS:13:0,0 239 28`), value 21
(`121 speed 20`); the release, off the layer and past the knob, leaves the knob at the range's last and draws nothing.
In `ui-score-panel`, frames 285 to 289, a drag of the same knob to x 160 gives knob 2 (drawn at x 155), value 0, so
speed 1 (`271 speed 1`), and its release, inside the knob, moves nothing. (Unrecorded: a button held beside the knob for
longer than the click of `ui-dialogs` holds it, a release after a drag that moves the knob, a drag past the low end,
a drag of a vertical slider or of one linked to a list, and the move of a list's first row by its bar.)

#### 4.3.9 Lists, text inputs, labels, hot spots, pictures, progress bars, lines

**List box.** Row step S (`itemheight`, or LH + 1; text lists at least LH + 1). The background is the common
archive's `LISTBOX` nine-part tiling (section 4.3.6) over G grown by 3 (unless the layer has no background)
(`ui-share-chat`, frame 20: tiles from 36, 56 for a list at 39, 59). Text rows from the first shown row F: row n (from
0) has the rectangle (left + 2, top + 2 + n S) to (left + w, top + 2 + n S + S); its string is drawn at the rectangle's
top, x by `attribs` (1: its left; 4: right - W; 2: max(left, floor((left + right - W) / 2))), wrapped when S > LH + 6.
A row whose string starts with `&G` is drawn without those two characters and then faded by -19, -20, -21 and -22
over its rectangle. The selected row (unless the list is grayed) is faded by +30 over its rectangle after its text; both ends of the
rectangle are included in the fade, so the `fade` item is (left + 2, top + 2 + n S, left + w + 1, top + 2 + n S + S + 1):
`ui-share-chat`, frame 20, `fade SHARE.GUI 41 61 173 77 30`, and `ui-held-timers`, frame 186, `fade SHARE.GUI 41 136 173 152 30`
for row 5 of the same list (at (39, 59), w 133, h 96, S 15). (Unrecorded: whether the `&G` fades take the same area.) Rows are drawn while at least LH of the height remains and
rows remain. Picture rows draw each row's picture as a `quad` onto the row (Unrecorded).

A button-down inside the list's hit rectangle (G with its top 2 lower and its bottom 3 higher) gives it the focus;
while it has the focus, a pointer inside makes it current and selects row floor((py - top - 2) / S) + F (kept within
the shown rows and the row count; a `&G` row is refused when `attribs` 0x200), copies the selection to the other
lists of its group, and redraws the list if the selection changed; with `attribs` 0x40 the list is selected, else
the changed flag is set. While it has the focus and the pointer is
above the list (its y less than the top of the list's hit rectangle, the rectangle of the button-down above), the list scrolls up by one row when its first row is above 0 and the menu
clock of the pass (section 4.3.13, step 1) is above the list's scroll mark; the mark then becomes that clock plus 2, so the
rows are at least three thirtieths apart. In the scroll the selection is first limited to the first row (the lesser of the
two) and then the first row and the selection both go down by one place, so the selection is the first shown row, or, from a
selection of 0, row -1, no row. A pass above the list that does not scroll sets a selection above 0 (any row but row 0) to
row 0, whose row may be out of view, and redraws the list, and the bar only when its knob changes (`ui-held-timers`, frame
205: the list's tiles and texts, no `SLIDERS` item). With the pointer below
the list (its y past the bottom of the hit rectangle), the list scrolls down by one row when its first row is below the last first row
(section 4.3.8, "The list to the bar") and the clock is above the mark, the mark becoming the clock plus 2, and the selection
becomes the last shown row (the new first row + shown rows - 1); a pass that does not scroll changes nothing. After a scroll in either direction, when the row now selected is one whose string begins with `&G`, the selection goes back to what it was when the pass began (Unrecorded; for a selection below 0 it is row 0's string that decides). Each scroll
redraws the list and moves the linked bar's knob, which redraws the bar only when the knob changes. The mark is set by the list's layout, in a full draw (section 4.3.5), to
the clock of that draw. The menu clock is the frame clock of a test-mode run (`kit:docs/display-log.md`, "Three timers of the
interface"): 33 × (f − 1) × 30 ÷ 1000 for the draw of frame f and 33 × F × 30 ÷ 1000 for the pass of step 6 of frame F (section
4.3.13, step 1). `ui-held-timers`, the share dialog (section 4.8.6): its draw in frame 179 sets the mark to 176; the press at
tick 181 is on row 0; the pointer is below the list from the pass of frame 185 (clock 183): the list scrolls in that pass
(first row 1, selected row 6, mark 185) and then in the passes of frames 188 (clock 186) and 191 (clock 189), so frames 186,
189 and 192 draw it with first rows 1, 2 and 3 (the last first row) and the selected row at the list's sixth place (`fade
SHARE.GUI 41 136 173 152 30` in frame 186); the pointer is above the list from the pass of frame 203 (clock 200, mark 191
before): first rows 2, 1 and 0 in frames 204, 207 and 210, the first with its first shown row selected (`fade SHARE.GUI 41 61 173 77
30`), the pass of frame 204, which does not scroll, setting the selection to row 0 (frame 205 redraws the list with no row
selected in view) and the scrolls after it leaving no row in view selected (frames 207 and 210 have no `fade` of the list). A
double click on a row with `attribs` 0x200 selects the list. The keys Up and Down move the selection by one row,
scrolling to keep it shown. (Unrecorded, except the click of `ui-share-chat` at tick 21 on row 0, the click on row 0 of
`ui-held-timers` at tick 264 and the held scroll above.)

**Text input.** With `attribs` 1, `fill` G in C[0] (`ui-share-chat`, frame 54: `fill TALK.GUI 16 7 366 26 0`); else,
on a layer that has a backing picture (a frontend menu's), that picture's rectangle G is copied under the input, and
otherwise the `Listbox` tiling around G (Unrecorded). The text is drawn at (left, top + 3) with the limit w - 1 and light row
equal to its **flash level** (its `colorf`; the selection box sets it to 30 or 0): `ui-share-chat`, frame 57,
`sprite_lit TALK.GUI ... 15`. With the focus, the caret is a `line` from (left + width of the text before the caret,
top + 3) to the same x at top + 3 + LH, in C[9] (`ui-share-chat`, frames 54, 57, 58). In the frame that handles a
button-down inside, the input becomes current and focused, the caret at the end of its text, and the key queue is
emptied. While it has the focus, it takes keys in the update one after another, up to and including an Escape (the
keys behind an Escape stay waiting): with the layer's keyboard mode on, the update's key (section 4.3.13, step 3) and
then every key waiting in the key queue, and none while Alt is held; when the update has no key left for it (none, or
a keyboard command took it), it takes nothing; with the mode off, every key waiting in the queue,
Alt held or not. Each key it takes: Home caret to 0; End caret to the end; Backspace deletes
before the caret; Left and Right move the caret; Delete deletes at the caret; Insert (238) and Ctrl+V (191) leave the
text as it is (3.1c replaces the text with the host's clipboard text, at most maxchars - 1 characters, then cuts it
from the end while wider than w, and leaves the caret where it was; with nothing on the clipboard it changes nothing; no call
of this interface reads a clipboard, so the module takes it as holding nothing; Unrecorded); a character from 32 to 127 is inserted
at the caret when the text is shorter than maxchars, the character is allowed (`attribs` 2), and the text with it is
at most w - 4 wide. When the last key the input takes in that update is Enter, it clears the focus and selects the
input; when it is Escape, it clears the focus, empties the text and selects it; in that update the layer is not made
dirty. Any key redraws the input. While the input has the focus its layer is dirty at every update but that one (every update in which it has the
focus and the last key it takes is neither Enter nor Escape), key or no key. `ui-share-chat`: each typed character shows in
the next frame (frames 57, 58), Enter at tick 58.

**Label.** In the small font. If x is -1, x becomes floor((panel w - W) / 2) for good. With `colorb` not 0, `fill` G
in C[`colorb`] first. The text's x: `attribs` 4, left + w - W; 2, left + floor(w / 2) - floor(W / 2); else left; y =
top. When h - 1 > 2 LH (that is, h > 2 LH + 1) the text is wrapped within w by h; else one line with the limit w;
the light row is the label's flash level, which layout makes 0 for a label of a file whatever its `colorf` (section 4.3.3):
in the in-game layers such a label draws every glyph as `sprite`, never `sprite_lit` (the frontend's screens, which colour some labels by code, are the frontend spec's; `ui-share-chat`, frames 19 and 20: labels as `sprite` from
`hattfont11`; `ui-dialogs`, frame 108: `TITLE` of `YESORNO.GUI`, `colorf` 15 in the file, draws its text `Title` in the full
draw of that frame and the question later in the same frame and in frames 109 to 112, all as `sprite`). A label that
code adds is as section 4.3.3 says (`ui-unit-info`, section 4.8.8). A grayed label adds `gray` and `fade` -20 over G;
otherwise, when it has a hot key (section 4.3.11: only a label with a `link` has one) and its text holds the key's
character (compared exactly), one `line` item follows the glyphs of the text, in C[2]: with (x, y) the left and top of G,
a the sum of the small font's glyph widths of the text before the first such character and k the width of that
character's glyph, it runs from (x + a, y + LH − 1) to (x + a + k − 1, y + LH − 1), that is `line <target> x+a y+11
x+a+k y+12 x+a y+11 x+a+k−1 y+11 C[2]` with LH = 12. a is counted from G's left edge whatever the label's alignment
(QW4). A label with no hot key, or whose text lacks the character, has no line. `frontend-skirmish` records it from
frame 74: `Line of Sight` at (476, 246) takes `i` (`L` is taken), a = 5, k = 4, `line SKIRMISH.GUI 481 257 485 258 481
257 484 257 2` (`specs/presentation-frontend.md`, 4.C.1, lists the screen's five). In the frame that handles a release inside a label that had the button-down, or a key equal to its hot
key (either case; only while debug mode is off and no text input has the focus unless Alt is held, and a matching
key is removed from the queue as for a quick key, QW8), the label is **clicked**: its link gadget, if a button that is
active and not grayed, advances its stage, is drawn and is selected; an active gadget of another kind, grayed or not,
becomes current (a text input also focused) and is selected, except a locked slider, for which the click does
nothing; an inactive link, or a grayed button link, does nothing; a label without a
link is selected itself (Unrecorded).

**Hot spot.** Its picture (set by the layer's handler) is drawn as a `quad` of the picture's (1, 1)-(pw - 1, ph - 1)
onto G's corners, or a compressed picture as a `sprite` at G; without one, `fill` G C[7]. A clickable hot spot is
selected by a release inside it after a button-down inside it, tested with screen coordinates (QW5) (Unrecorded).

**Picture.** Frame 0 of its entry, `sprite` with its top left at (x, y) (`ui-dialogs`, frame 29, `anims/armopt.gaf:OPTBG:0
320 240` over 0 0 128 352; `ui-share-chat`, frame 54, `anims/talk.gaf:console:0 321 240`), `sprite_lit` while it
flashes; grayed, then `fade` G -28. Dirty.

**Progress bar** (Unrecorded): a filled bevel box over (x, y)-(x + w, y + h), its inside shrunk by 2 filled with
`colorb`, then (x + 2, y + 2)-(x + 2 + trunc(value / total * (w - 4)), y + h - 2) filled with `colorf` (double precision);
an optional value text centred, small font.

**Line** (Unrecorded): on a full draw only, a `line` on G's top edge (`attribs` 1), left edge (2) or diagonal (4), in
C[`colorf`].

#### 4.3.10 The keyboard: navigation, commands, selection box

**Eligible gadgets**: active, without `attribs` 0x400, of kind button, list, text input, slider or hot spot, and not
a grayed button, a locked slider, a vertical slider (w < h) or a grayed list. Each gadget's **column** is, in index
order, the column of the first earlier gadget whose column is within 9 of its x, else its own x; the search through
earlier gadgets stops at a column of 0 (QW6). Keys: row-major x + 5000 y, column-major y + 5000 column. "Next" (and
Right) picks the eligible gadget with the least row-major key above the current gadget's, adding 25,000,000 to keys
not above it (so it wraps); "previous" (and Left) the greatest below, subtracting 25,000,000 from keys not below it;
Down and Up do the same with column-major keys. The current gadget's own key is computed even if it is not eligible
(the panel's from its screen position, with column 0 for Down and Up). The result becomes current and the focus is cleared; a text input reached
this way takes the focus with its caret at the end, and is drawn (`fill`, the text, then the caret `line`) twice in a
row (`display-chat-dither`, frame 14: section 4.7, "The chat line and `Console`").

**Commands** (only with key commands on and the layer's keyboard mode on), applied to the key the update takes:

| Key | Effect | Taken |
| --- | --- | --- |
| Tab | previous with Shift held, else next; changed | yes |
| Escape | selects the Escape gadget if it exists and is active | only then |
| Enter | when the focus is a text input: nothing here (the input takes it, section 4.3.9). Else selects the Enter gadget if active and not a grayed button; else as Space | no with a focused text input; yes when the Enter gadget is selected; else as Space |
| Space | on a current button (not grayed), list or hot spot that is active: selected; a radio button is pressed, its group released, drawn; a stage button advances its stage | yes, except on a text input or other kinds |
| Up, Down | a current list moves its selection (and the owning section's rule for a list change applies); else navigation up / down; changed | yes |
| Left, Right | not on a text input. A horizontal slider moves its knob by one (redraws, changed); else previous / next | yes |

**The layer's record of typed keys.** A layer holds a record of its last 15 **untaken keys**, 15 bytes, all 0 when the
layer opens, and a **text rule**, a handler its owning section may arm (none otherwise; the frontend's menus arm one, the
frontend spec). A key enters the record when all of these hold in the update (section 4.3.13, step 4): the layer's keyboard
mode is on (the key was taken in step 3), key commands are on, the key code is not 0, and the commands above did
not take it. A key a command takes never enters it: Tab; an Escape that selects the Escape gadget; an Enter that selects
the Enter gadget, or that acts as Space; a Space (or such an Enter) on a current gadget that is active and is a button (not grayed), a list or a hot spot; Up and Down; Left and Right unless the current gadget is a text input. Every other key
is untaken: an Escape with no active Escape gadget, an Enter with the focus on a text input or one that finds neither an
Enter gadget nor a current gadget it can act on as Space, a Space on a text input or on any other kind of gadget, Left and Right on a text input, and every code no command names (letters, digits, the
other keys, the function keys). With key commands off, or the keyboard mode off, no key enters the record.

An untaken key is recorded **before** the gadgets see it and **without being removed from their input**: the record's 14
newest bytes move one place toward the oldest (the oldest is dropped), the key code goes in as the newest byte (the
letters `a` to `z` as `A` to `Z`, every other code unchanged, one byte each), then the layer's text rule runs once if it
has one, reading the record (a rule that matches may clear it or change it), and the hot gadget is cleared. The key is
then still the key that step 7 gives to each active gadget, so a quick key (section 4.3.11), a hot key and a text input
act on the very key press that was recorded. A key not taken thus clears the hot gadget; no in-game layer does more with
it. (Unrecorded, except Enter on a focused text input: `ui-share-chat`, tick 58.)

**The selection box.** At the end of every redraw with a current gadget and key commands on: every text input's flash
level becomes 0; a current text input gets flash level 30 and nothing is drawn; a current label or list draws
nothing; any other current gadget draws six `outline_lit` rectangles around G, grown by 1 to 6 pixels, with light
rows 31, 28, 24, 19, 13, 6. Each such redraw sets the changed flag, so while key commands are on the top layer is
redrawn in full at every update (QW7). `ui-dialogs`, frames 29 to 52 (`outline_lit ARMOPT.GUI 13 290 111 323 13 290
110 322 31` ... `8 285 116 328 8 285 115 327 6` every frame); `display-tab-menu`, frames 14 to 23.

#### 4.3.11 Quick keys and hot keys

A button starts with the `quickkey` of its file (section 4.3.1; 0, no key, when the key is absent). A button's **quick
key** and a label's **hot key** are then chosen at layout and whenever the owning section sets the gadget's text (the
count texts of section 4.4.5 are written without a choice): a button with `attribs`
0x10000 keeps the key it has; otherwise a stage button gets none, and a button whose text is empty keeps the key it
has (so a picture button keeps its file's key); a label without a `link`, or
with an empty text, has none; otherwise the gadget's own key is cleared and it takes the first character of the text, spaces
skipped, that no button's quick key and no label's hot key of the layer equals, compared case-insensitively, or none
when every character is taken. Every gadget of the layer counts in that comparison, the file keys of the gadgets not
yet laid out included. Gadgets are laid out in index order, so earlier gadgets take letters first. The order buttons
of the side panel's pages have no text and so answer to their file keys (section 4.4.3).
`ui-dialogs`, frame 29: the button whose text becomes `Settings` takes `t`, `S` and `e` being taken (its underline at
48..54).

Quick keys and hot keys work only while debug mode (section 4.5) is off: the key that turns debug mode on disables
them, and turning it off enables them again (`ui-debug-keys` reaches debug mode). In the frame that handles a key,
when no text input has the focus (or Alt is held), a button that is not grayed, not focused and whose quick key
equals the key in either case: a toggle flips, a radio button is pressed if it was not (each drawn), its group is
released, the key is removed from the queue (QW8), and the button is selected. A label's hot key has only two of
these gates, debug mode off and no focused text input unless Alt is held (section 4.3.9) (Unrecorded).

#### 4.3.12 Bevel border

A bevel border of a rectangle with colours L and D draws eight `line` items: (left, top)-(right, top),
(left, top + 1)-(right - 1, top + 1), (left, top)-(left, bottom), (left + 1, top)-(left + 1, bottom - 1) in L, then
(right, top + 1)-(right, bottom), (right - 1, top + 2)-(right - 1, bottom), (left + 1, bottom)-(right, bottom),
(left + 2, bottom - 1)-(right, bottom - 1) in D; "dark first" uses D for the first four and L for the last four
(Unrecorded).

#### 4.3.13 The update

Once in each input pass (section 4.1, "Input passes") of a frame that has a layer, in this order. In battle it is the
first thing of the pass, after only the F2, Ctrl+F9 and `~` rules of section 4.8.2, before the battle view handles its mouse event.
In a menu loop, once per pass of the loop. The opening of a message box makes one more (section 4.8.7).

1. The **menu clock** advances to the update's menu time: 33 milliseconds for each frame drawn before the update, in
   thirtieths of a second, rounded down. That is 33 × F × 30 ÷ 1000 in step 6 of frame F, and 33 × (F − 1) × 30 ÷ 1000
   in a pass before step 1 of F or an update made during step 1 of F (section 4.8.7). The cursor animation steps by the
   time since the last update.
2. **The mouse.** The widgets keep a **point** (a position and a message) and the **held buttons**, none when the
   module starts. The button event at the head of the mouse queue and the current mouse event are those of section 4.7,
   "Which mouse event". Three cases. A button event is queued, and it lies inside the top layer's screen rectangle or
   holds nothing (no button, neither Ctrl nor Shift): the widgets take it, its position and message are the point, and
   the buttons it holds are the held buttons. A button event is queued, it lies outside and holds something: it stays
   queued for the battle, and the point and the held buttons are unchanged. No button event is queued: the point is the
   current mouse event's position and message, a move (`ui-build-menu`: the move to 96 187 of frame 23 is the point of
   frame 23's update, so frame 24's bottom panel shows the hovered `ARMPW`), and the held buttons are unchanged, those
   of the last event the widgets took.
   Moves are not queued events: they change only the current mouse event.
3. **The key.** With the top layer's keyboard mode off, the key is the head of the key queue, left in the queue, and
   F1 to F10 read as no key; with it on, the key is removed from the queue.
4. Keyboard commands (section 4.3.10) when the keyboard mode and key commands are on.
5. If the changed flag is set, it is cleared and the top layer is redrawn, without its background when the layer was opened with the
   no-background mode and has not lost it (section 4.3.5, "A redraw", step 1; section 4.3.3, "Merging"). The sections that own a rule set the flag
   where they say so, among them the count texts' writes of section 4.4.5.
6. **The cursor**: inside the top layer's rectangle (screen coordinates, edges included) it is
   `anims/cursors.gaf:cursornormal` (frame 0, not animated); outside, the cursor the battle or menu last set
   (`ui-build-menu`, frames 24 to 73, `cursor anims/cursors.gaf:cursornormal 96 187`; `ui-dialogs`, frame 29,
   `cursorselect` at 384, 240 outside `ARMOPT.GUI`).
7. The point is taken relative to the top layer's panel. The hover is cleared, then each active gadget of the top
   layer, in index order, sets the hover when the point is inside G, and acts by its kind (sections 4.3.7 to 4.3.11),
   with the key (a text input is given no key while Alt is held; section 4.3.9 says what it takes itself). The first gadget that is selected ends the pass; when a
   keyboard command of step 4 selected a gadget, the pass ends after gadget 1 (only gadget 1 sees the hover and the
   input).
   Buttons and pictures whose flash level is above 0 lower it (by 2 and by 1, not below 0) when the menu clock has
   moved since the last update that saw it move, and make the layer dirty.
8. If the hover changed: the help text (below).
9. If a gadget was selected: it becomes the hot gadget and the current gadget, the focus is cleared (a text input
   takes it back with its caret at the end, and the key queue is emptied), and the owning section's rule for that
   gadget applies. **A selected gadget then closes its layer (section 4.3.4) unless the owning section says the layer
   stays** (`ui-build-menu`, frame 26: the build panel stays).

**Help text.** When the hover changes, a label named `HELPTEXT` in the top layer, if any, takes the translated `help`
of the hovered gadget (empty without one), and the changed flag is set (Unrecorded).

### 4.4 The side panel and the build menu

The **side panel** is the layer (section 4.3) at the left of the battle screen, under the minimap: 128 by 352 pixels,
blitted to `screen` at (0, 128) (`blit screen 0 128 128 480 <name> 0 128`). It shows one of three kinds of layer: the
side's main layout, an **orders page** or a **build page**. This section states which one shows, the states the module
gives its gadgets, what a selected gadget does (sounds, order modes, commands), the count texts of a build page, the
page stepping, and the placing of a build site on the map. How a layer is opened, drawn, pressed and selected is
section 4.3.

Words used in this section:

- The **local player** is `PlayerView.controller`; the **viewer** is `PlayerView.viewer`.
- A side's **prefix** is the `nameprefix` of its section of `gamedata/sidedata.tdf` (`ARM`, `COR`); the prefix of a
  player is that of `ViewPlayer.side`.
- A **live unit** is a `ViewUnit` whose `unitDefIndex` is not 0. Its **type** is the unit definition that
  `unitDefIndex` names, read through the files service (its FBI file).
- A **unit definition number** is a position in the **unit type table**, the numbering of `ViewUnit.unitDefIndex`
  (the battle spec's 4.C.3 "The fields of a model item", its paragraph "From `unitDefIndex` to the definition"; `kit:docs/view.md`, "Loaded data"): the definitions
  sorted by `UnitName`, counted from 1, 0 being none. A name **names a unit type** when a definition of the table has
  that `UnitName`, compared without regard to case, and its number is that definition's position. In game type 1 the
  table holds only the types the mission allows (the battle spec's 4.B.2 "The feature table: from `featureIndex` to a definition", step 3, and its quirk B-Q10), so every number here is
  one of that shorter table: the build type, `params[0]` of `ORDERS_GROUP_BUILD` (section 4.4.7) and the
  build types of the queued counts (section 4.4.5); a button whose name is a type the mission leaves out names no
  unit type (a build page other than the first grays it, section 4.4.5, step 7). `ui-build-place` (game type 2): `ARMSOLAR` is 112 and
  `ARMWIN` 135, the `params` of its commands.
- The **selection** is the set of units the select record names (the selection is stated with the input). A unit is
  **selected** when it is in it.
- The **hover unit** is the unit the cursor last picked over the battle view or the minimap (stated with the input);
  it keeps its value while the cursor is elsewhere, the side panel included.
- The **order mode** is the module's mode of the next battle click: 1 (the default), or one of the modes of
  `kit:docs/commands.md`, section 6.1 (2 move, 3 attack, 4 d-gun, 5 unload, 6 load, 7 guard, 8 repair, 9 patrol, 12
  reclaim, 13 capture, 14 build). With mode 14 the module also keeps the **build type**, a unit definition number.
- The **focus unit** is the module's own unit number for the unit the side panel was last opened for, or none.
- A **panel refresh** is asked for by the events of section 4.4.2 ("What sets panel refresh pending") and runs at the
  refresh point of a later frame; while one is asked for and has not run, **panel refresh pending** holds, and asking
  again changes nothing.
- The **page state** of a unit is two values the module keeps for each live unit: **open** (0 or 1) and **page** (0 to
  7).
- An **interface sound** is a request of the sound table by name (the sound spec's 4.3 and 4.7): `Play` with `hasPos`
  0 and the in-game volume, -585 in every stored log, under the gates of the sound spec's 4.2. The name given here is
  the one the table is searched for, without regard to case; the call carries the name as the table spells it (the
  record name of `gamedata/allsound.tdf`), not as given here: `addbuild` is passed as `ADDBUILD`. A name the table
  lacks asks for nothing. The stock spellings the stored logs show: `ADDBUILD`, `SUBBUILD`, `OKTOBUILD`,
  `IMMEDIATEORDERS`, `CREATESQUAD`, `SELECTSQUAD`, `SMALLBUTTON`, `BIGBUTTON`, `PANEL`, `OPTIONS`, `EXIT`,
  `SelectMultipleUnits` and `MessageArrived`.
- A gadget **found by** a text is the first gadget of the top layer, in index order, whose name contains that text
  (case-sensitive). When none does, the rule that uses it does nothing.
- A **send** is one `Send` call with the payload stated field by field; every field not stated is 0. A unit in a
  payload is written as "the ref of unit i" (section 2).

#### 4.4.1 The pages and their files

A unit type's **page files** are the files `guis/<N><k>.GUI`, where `<N>` is the type's `UnitName` as the FBI writes it
and `<k>` a decimal page number. The type **has page 0** when `guis/<N>0.GUI` exists (a file exists when the files
service gives it a length above 0). The type's **page count**:

```text
k = 1, 2, 3, ... while guis/<N><k>.GUI exists; m = the first k that does not exist
page count = m              when guis/<N>1.GUI exists
           = 1              when it does not, but the type has page 0
           = 0              otherwise
page count = the largest of that and the MENU of every download entry for the type
```

A **download entry** is one section of a `download/*.TDF` file, with the keys `UNITMENU` (the name of the unit type that
builds it, compared case-insensitively), `MENU` (an integer), `BUTTON` (an integer) and `UNITNAME` (the unit type it
adds, at most 31 characters).

A type **has build pages** when its page count is above 0. The pages a unit can show are 1 to page count - 1, and page
0 when its type has page 0 (`ARMLAB1.GUI` exists and `ARMLAB2.GUI` does not, so the files give the lab the page count 2; its
download entries (`ARMWAR`, `MENU` 3, `BUTTON` 0, from the base data; `ARMFLEA`, `MENU` 3, `BUTTON` 1, from the unit pack
`AFlea.ufo`) raise it to 3, so the lab's pages are 1 and 2, and page 2 has no file of its own: `ui-download-pages`, frame 24).

The download entries are read from the files that `FindFirst` lists for `download\*.TDF` (`state` -1, `recursive` 1: the
disk, then the archives in search order, an entry hidden by the disk or an earlier archive not listed), in the listing's
order, and from each file the top-level sections in file order, whatever their names (`[MENUENTRY1]` in the stored files).
They are read once, when the match's unit types are loaded, each from its file in the `download` directory (the files do not change in a run). A file name that the listing gives twice (read twice or once) is Unrecorded. A section without `UNITMENU`, or whose `UNITMENU` names no unit type, adds nothing (Unrecorded). Where two entries of one
page name one `BUTTON`, the later one in this order is the one that stays (Unrecorded).

**Page state.** When a live unit first appears in the view (a `ViewUnit.id` the module has not seen live, or one that was
not live in the last frame), its page state is open 1, page 1 when its type's page count is above 1, else open 0, page 0.
In a match loaded from a saved game (`PresentationLoad.fromSave` 1), a unit that `PresentationLoad.pageBits` lists
(`unit` its `ViewUnit.id`) takes its page state from that entry instead, the first time the module sees it live: open
is bit 0 of `bits` and the page is `(bits >> 1) & 7` (the unit's flag bits 22 and 23 to 25 of the saved game). A unit
the list does not hold takes the rule above (`load-midgame`, `load-targets`, `load-camera`).

#### 4.4.2 Which layer the side panel shows

The **main layout** is `<P>MAIN2.GUI` with `P` the viewer's prefix, opened when the match loads (section 4.3) with the no-save-under mode and never
closed in battle; a selected gadget of it does nothing but clear the hot gadget. Every stored display list shows it
(as the `picture` item of section 4.3).

**Back to the main layout** closes layers as section 4.3.4, "Popping to the main layout", says, and sets the focus unit to
none. When a dialog is open (stated with the dialogs) it closes nothing, changes nothing else, sets panel refresh pending,
and **fails**; otherwise it **succeeds**.

**The refresh.** Once in each frame, after the keys and the edge scroll have been handled and before the frame is drawn,
when panel refresh pending is set: if a dialog is open, the focus unit becomes none and the flag stays set; otherwise the
flag is cleared and the refresh below runs.

1. **The panel's units.** With a focus unit: when it is not a live unit the focus unit becomes none and the refresh
   ends; otherwise the panel's units are that one unit, and the order bits (section 4.4.3) keep their values (QS1).
   Without one: the panel's units are the live units of the local player that are selected, in the order of the unit
   array; the order bits are recomputed from them.
2. **No unit**: back to the main layout. End.
3. **One unit U whose type has build pages**: let `p` be U's page when U's page state is open, else 0. When `p` > 0, or
   U's type has page 0: unless the top layer is already named `<N><p>.GUI` with U the focus unit, back to the main layout,
   and when that succeeded, open the build page `p` for U (section 4.4.5). End (in both cases).
4. **Otherwise**: back to the main layout, and when that succeeded, open the orders page: `<Q>GEN.GUI` with `Q` the
   local player's prefix; apply the order bits (section 4.4.3) with U when there is exactly one unit, else with no unit;
   redraw it; the focus unit becomes U when there is one unit, else none.

So with nothing selected the panel shows `ARMMAIN2.GUI`; with one finished factory or builder whose page state is open,
its build page (`ARMLAB1.GUI`, `ARMCOM1.GUI`, `CORFMD1.GUI`); with anything else (several units, one unit without build
pages, one builder whose page state is closed) the orders page (`ARMGEN.GUI`). `ui-click-select`: frame 16 (the
commander, `ARMCOM1.GUI`), frame 26 (one Peewee, `ARMGEN.GUI`), frame 37 (two Peewees, `ARMGEN.GUI`); `ui-build-menu`,
frame 16 (`ARMLAB1.GUI`); `ui-antinuke-range`, frame 3612 (`CORFMD1.GUI`); `ui-scroll-groups`, frame 305 (the commander
and the lab, `ARMGEN.GUI`) and frame 655 (the lab and a Peewee). The orders page is opened anew, and so drawn in full, on
every refresh that reaches step 4 (`ui-scroll-groups`, frames 305 and 315). A page that section 4.4.5 opens under the name
`<Q>DL` is never named `<N><p>.GUI`, so step 3 closes it and opens it again each time it is reached (`ui-download-pages`,
frame 36: the lab starts the unit at tick 33, `SIM_EVENT_SELECTION_ORDERS_DIRTY` for it sets panel refresh pending, and
the frame closes `ARMDL#2` and opens `ARMDL`, then `ARMDL#3` in the full draw of section 4.4.5 step 2). The refused refresh
while a dialog is open and page 0 (Unrecorded).

**What sets panel refresh pending**: every change of the selection that selects a unit (section 4.7; each such change
also makes the focus unit none); the page steps (section 4.4.6); a refused back to the main
layout; `SIM_EVENT_SELECTION_ORDERS_DIRTY` for a unit of the local player that is selected.

**The focus unit dies.** In each frame, after the frame's ticks and its drawing, when the focus unit is set and is not a
live unit (a unit of the controller's that the viewer does not see is live while it has a row, with
`VIEW_RELATION_UNSEEN`): back to the main layout. The frame in which the unit dies still draws the old layer; when no dialog is
open, the main layout shows from the next frame, unless the next frame's refresh opens a page (Unrecorded). When the
refresh runs in the frame in which the unit dies, its step 1 makes the focus unit none first, and the layer is left
as it is (Unrecorded).

#### 4.4.3 The order bits and the order buttons

Each unit type has these **abilities**, from keys of its FBI file (a key that is missing is 0):

| Ability | FBI key | Button |
| --- | --- | --- |
| standing move order | `mobilestandorders` | `MOVEORD` |
| standing fire order | `firestandorders` | `FIREORD` |
| on/off | `onoffable` | `ONOFF` |
| stop | `canstop` | `STOP` |
| attack | `canattack` | `ATTACK` |
| guard | `canguard` | `DEFEND` |
| patrol | `canpatrol` | `PATROL` |
| move | `canmove` | `MOVE` |
| load | `canload` | `LOAD`, `UNLOAD` |
| repair | `canreclamate` (QS2) | `REPAIR` |
| reclaim | `canreclamate` | `RECLAIM` |
| capture | `cancapture` | `CAPTURE` |
| cloak | `cloakcost` above 0 | `CLOAK` |
| d-gun | `candgun` | `BLAST` |

**The order bits** are computed over the panel's units (step 1 of the refresh), each unit in turn:

- **fire**: starts at 4 (none). For each unit with the standing fire order ability: when fire is 4 it becomes the unit's
  `ViewUnit.fireOrder`; otherwise, when it differs from it, 3 (mixed).
- **move**: the same with the standing move order ability and `ViewUnit.moveOrder`.
- **onoff**: starts at 3 (none). For each unit with the on/off ability: when onoff is 3 it becomes `activateFlags` bit 0;
  otherwise, when it differs, 2 (mixed).
- **cloak**: starts at 3 (none). For each unit with the cloak ability: when cloak is 3 it becomes `ViewUnit.cloakOrder`;
  otherwise 2 (mixed), equal or not (QS3).
- **can move**, **can stop**, **can attack**, **can guard**, **can patrol**, **can load**, **can repair**, **can
  reclaim**, **can capture**, **can d-gun**: 1 when any of the units has the ability, else 0.

**Applying the order bits** to the top layer, with a unit or none, in this order ("gray" sets the gadget's grayed mark
and never clears one; "status" sets the button's status as section 4.3.7 does, which, for a button whose group is not 0
(section 4.3.1, `assoc`), releases the other pressed buttons of its group and draws them, and for a button of group 0
releases nothing and draws nothing: in `ARMGEN.GUI` the four buttons of group 0 keep their statuses together, so a
Peewee's `ARMMOVEORD:1` stays after `ARMFIREORD:2` is set; the items of the redraw that follows are the only items these
steps make when no button of a nonzero group has a pressed peer, which is so in every stored page: the two buttons of group 8
in `ARMGEN.GUI`, `ARMORDERS` and `ARMBUILD`, are both grayed there, or (`ui-score-panel`, frames 264 to 299) `ARMORDERS:1`
beside `ARMBUILD:0`, never both pressed):

1. Found by `BUILD`: with a unit whose type has build pages, status = the unit's open; otherwise gray.
2. Found by `ORDERS`: with such a unit, status = 1 - open; otherwise gray.
3. Found by `CLOAK`: cloak 3: gray; otherwise status = cloak.
4. Found by `ONOFF`: onoff 3: gray; otherwise status = onoff.
5. Found by `MOVEORD`: move 4: gray; otherwise status = move.
6. Found by `FIREORD`: fire 4: gray; otherwise status = fire.
7. Gray the gadget found by `MOVE` unless can move; `STOP` unless can stop; `ATTACK` unless can attack; `DEFEND` unless
   can guard; `PATROL` unless can patrol; `RECLAIM` unless can reclaim; `REPAIR` unless can repair; `CAPTURE` unless can
   capture.
8. Without can load: the gadget found by `LOAD` becomes inactive (not drawn), the one found by `UNLOAD` is grayed, and
   the one found by `BLAST` is grayed unless can d-gun. With can load: the gadget found by `BLAST` becomes inactive.

In `ARMGEN.GUI` the gadgets are, in index order, `ARMORDERS`, `ARMBUILD`, `ARMMOVE`, `ARMSTOP`, `ARMPATROL`, `ARMATTACK`,
`ARMDEFEND`, `ARMFIREORD`, `ARMMOVEORD`, `ARMONOFF`, `ARMCAPTURE`, `ARMRECLAIM`, `ARMREPAIR`, `ARMLOAD`, `ARMCLOAK`,
`ARMBLAST`, `ARMUNLOAD` (so `MOVE` finds `ARMMOVE` and `LOAD` finds `ARMLOAD`); `ARMLOAD` and `ARMBLAST` share the
rectangle 64, 317 to 118, 347.

**The order keys.** The order buttons have no text, so each answers to the `quickkey` of its file (section 4.3.11): a
character event (or Alt and the letter's key, section 4.7, "Key codes") equal to it in either case, handled in an input
pass (section 4.1), selects the button as section 4.3.11 says, and section 4.4.4 then acts on it as on a click: a toggle
flips (so `ATTACK` gives mode 3 the first time and mode 1 the second), a plain button such as `STOP` is selected
without a change of status. A grayed button does not answer, and its code stays pending (section 4.7, "The game keys",
where these letters do nothing). The stock keys are the same on every page that holds the button: `ORDERS` `o`, `BUILD`
`b`, `MOVE` `m`, `STOP` `s`, `PATROL` `p`, `ATTACK` `a`, `DEFEND` `g`, `BLAST` `d` (in `ARMGEN.GUI` and `ARMCOM1.GUI`),
and in `ARMGEN.GUI` also `FIREORD` `f`, `MOVEORD` `v`, `ONOFF` `x`, `CAPTURE` `c`, `RECLAIM` `e`, `REPAIR` `r`, `LOAD`
`l`, `CLOAK` `k`, `UNLOAD` `u`. `ui-keys` (the commander, `ARMCOM1.GUI`): `a` at tick 20 gives `20 play
IMMEDIATEORDERS` and the attack of the click at tick 22 (`23 ORDERS_GROUP_COMMAND ... mode 3`); `p` at 30 mode 9; `m`
with Shift at 41 mode 2 with `queue` 1; `s` at 50 the `STOP` (`51 ... type 45`); `d` at 60 mode 4.
`ui-left-click-orders` (the commander too, `ARMCOM1.GUI`: the selection is unit 1): `a` at tick 20, `p` at 30, `m` at 40, `s` at 50 and `m`
at 60 likewise.

`ui-click-select`, frame 26 (one Peewee: `ARMORDERS:2` and `ARMBUILD:2` grayed, `ARMFIREORD:2`, `ARMMOVEORD:1`,
`ARMONOFF:4` and `ARMCLOAK:4` (grayed cycle buttons: their last frame and no gray border, section 4.3.7), `ARMCAPTURE`, `ARMRECLAIM`, `ARMREPAIR`, `ARMBLAST` and `ARMUNLOAD`
grayed, no `ARMLOAD` item); `ui-scroll-groups`, frame 305 (the commander and the lab, in the second draw: `ARMFIREORD:2`, `ARMMOVEORD:3`, mixed, `ARMONOFF:4` grayed;
`ARMCLOAK:0`, only the commander cloaks; capture, reclaim, repair and the d-gun not grayed); `ui-build-menu`, frame 16
(the lab: `ARMATTACK`, `ARMDEFEND`, `ARMBLAST` grayed, `ARMBUILD:1`); `ui-antinuke-range`, frame 3612 (`CORFMD1.GUI`:
`CORMOVE`, `CORSTOP`, `CORPATROL`, `CORATTACK`, `CORDEFEND`, `CORBLAST` grayed, `CORBUILD:1`); `view-follow-held-shot`, frame 16
(one Big Bertha, `ViewUnit.fireOrder` 0, `moveOrder` 2, `activateFlags` 0, `immobile` 1; its type has no standing move order, so `moveOrder` is not read: `ARMFIREORD:0`, `ARMMOVEORD:5`, `ARMONOFF:4` and `ARMCLOAK:4`
(grayed cycle buttons); `ARMORDERS:2`, `ARMBUILD:2`, `ARMMOVE:2`, `ARMPATROL:2`, `ARMDEFEND:2`, `ARMCAPTURE:2`, `ARMRECLAIM:2`, `ARMREPAIR:2`, `ARMBLAST:2`
and `ARMUNLOAD:2` grayed; `ARMSTOP:0` and `ARMATTACK:0` not grayed; no `ARMLOAD` item).

#### 4.4.4 Selecting a gadget of an orders or build page

When section 4.3 tells the handler of an orders page or a build page that a gadget was selected (on the release, with the
button's status already changed), with `T` its name (its first 16 characters) and U the focus unit (none possible), the
first of these that applies:

| Gadget | What happens |
| --- | --- |
| `T` contains `PREV` | a **previous page** request (section 4.4.6); no sound |
| `T` contains `NEXT` | a **next page** request |
| `T` contains `ORDERS` | an **orders** request; interface sound `ordersbutton` |
| `T` contains `BUILD` | a **build** request; interface sound `buildbutton` |
| `T` names a unit type (case-insensitive, unit definition number above 0) whose FBI `BMcode` is 0 (a structure) | the order mode becomes 14 and the build type that type (section 4.4.7); it does not end a box drag; interface sound `addbuild`; no send |
| `T` contains `MOVEORD` | move steps 0 to 1, 1 to 2, 2 or 3 to 0; send a **standing order** `STANDING_MOVEORDER` with the new move; interface sound `setmoveorders`; the button's status becomes the new move |
| `T` contains `FIREORD` | the same with fire, `STANDING_FIREORDER`, interface sound `setfireorders` |
| `T` contains `STATUS` or `ONOFF` | onoff 0 or 2: send `ACTIVATE`, onoff becomes 1; onoff 1: send `DEACTIVATE`, onoff becomes 0; interface sound `specialorders`; the status becomes onoff |
| `T` contains `CLOAK` | cloak not 0: send `CLOAK_OFF`, cloak becomes 0; cloak 0: send `CLOAK_ON`, cloak becomes 1; interface sound `specialorders`; the status becomes cloak |
| `T` contains `MOVE` | order mode 2 when the button is pressed, else 1; interface sound `immediateorders` |
| `T` contains `STOP` | order mode 1; send `STOP`; interface sound `immediateorders` |
| `T` contains `ATTACK` | mode 3 when pressed, else 1; `immediateorders` |
| `T` contains `BLAST` | mode 4 when pressed, else 1; `immediateorders` |
| `T` contains `DEFEND` | mode 7 when pressed, else 1; `immediateorders` |
| `T` contains `REPAIR` | mode 8 when pressed, else 1; `specialorders` |
| `T` contains `PATROL` | mode 9 when pressed, else 1; `immediateorders` |
| `T` contains `RECLAIM` | mode 12 when pressed, else 1; `specialorders` |
| `T` contains `CAPTURE` | mode 13 when pressed, else 1; `specialorders` |
| `T` contains `UNLOAD` | mode 5 when pressed, else 1; `specialorders` |
| `T` contains `LOAD` | mode 6 when pressed, else 1; `immediateorders` |
| anything else, with U selected | a **queue build** (below) |
| anything else | nothing |

After the four toggles (`MOVEORD`, `FIREORD`, `ONOFF`, `CLOAK`) the module applies the order
bits again to the top layer with U (or no unit), and redraws it. A toggle selected while its value is "none" (move or
fire 4, onoff 3) sends nothing and keeps its value, but still plays its sound, sets the button's status to that value
and applies the order bits again; with cloak 3 (none) the cloak row applies as for a value not 0: `CLOAK_OFF` is sent
and cloak becomes 0. These cases need a grayed toggle to be selected, which section 4.3 does not do with the mouse
(Unrecorded). The order-mode rows (`MOVE` to `LOAD`, `STOP`) also end a box drag of the battle (stated with the
input), whatever mode they set. In every case the hot gadget is then cleared, so the page stays open.

**The standing orders and `STOP`** send an `ORDERS_GROUP_COMMAND` payload (`OrdersGroupCommand`): `h.kind`
ORDERS_GROUP_COMMAND; `h.unit` the ref of unit F, the first slot of the controller's range (section 4.7, `PlayerView.players[controller].firstUnit`); `mode` 0; `type`
`MissionTypeFromName` of the order name (`kit:docs/commands.md`, section 6.2); `queue` 1 when Shift is held at the release,
else 0; `target` the ref of the hover unit, or 0 when there is none (QS4); `hasPos` 0; `pos` 0, 0, 0; `params[0]` the new
move or fire for a standing order, else 0; `params[1]` 0; `units` bit i set for each selected unit i slots after the
first unit slot (as `kit:docs/commands.md`, section 6.2). `ui-keys` selects the order buttons by their quick keys (section 4.4.3, "The order
keys"): `51 ORDERS_GROUP_COMMAND ... type 45` is its `STOP`; `ui-left-click-orders` likewise.

**A queue build**: with `n` 5 when Shift is held at the release, else 1, and `-n` when the gadget was selected with a
button other than the left, send `ORDERS_QUEUE_BUILD` (`OrdersQueueBuild`): `h.kind` ORDERS_QUEUE_BUILD, `h.unit` the ref of U, `count`
that number, `name` `T` followed by zero bytes to 32. When U's owner is the viewer, interface sound `addbuild` when the
count is above 0, else `subbuild`. Then, when U is `immobile`, or the first weapon its FBI names has `stockpile` 1,
the count texts are written (section 4.4.5) in the next input pass. In both cases the changed flag of section 4.3 is then set. `ui-build-menu`: the
release on `ARMPW`, frame 25's event (tick 22), gives `ADDBUILD` (stamped 22, in frame 26's sound column) and `23 ORDERS_QUEUE_BUILD unit 2 count 1 name ARMPW`;
Shift (release at tick 32) gives `ADDBUILD` stamped 32 and count 5 stamped 33, `ARMCK` (release at 42) `ADDBUILD` stamped 42 and count 1
stamped 43, the right button (release at 51) `SUBBUILD` stamped 51 and count -1 stamped 52, Shift and the right button (release at 62)
`SUBBUILD` stamped 62 and count -5 stamped 63: each sound has the tick of its release, each command the tick after it.
`ui-scroll-groups`, release at tick 22: `22 play ADDBUILD` and `23 ORDERS_QUEUE_BUILD unit 2 count 1`.
A download button (section 4.4.5) is selected and queues exactly as a button of `ARMLAB1.GUI`. `ui-download-pages`: the release at
tick 32 on `ARMWAR` (pointer 32,187, panel-relative (32,59), inside its 64 by 64 rectangle at (0,27)) and at tick 42 on
`ARMFLEA` (96,187, inside (64,27)) give `32 play ADDBUILD` and `33 ORDERS_QUEUE_BUILD unit 2 count 1 name ARMWAR`, then
`42 play ADDBUILD` and `43 ORDERS_QUEUE_BUILD unit 2 count 1 name ARMFLEA`. The lab is `immobile`, so the count texts are written in
the next input pass: frame 37 redraws the layer with `+1` on `ARMWAR` at 26 77 and 33 73, and frame 47 also has `+1` on `ARMFLEA`, at
90 77 and 97 73. The press of the click draws the pressed frame (frame 35, `ARMWAR:1`) and the release the released one (frame 36).

#### 4.4.5 The build page

**Opening the build page `p` for a unit U**, when U's `buildLeft` is 0 (otherwise nothing opens, and the panel stays on
the main layout):

1. The file is `<N><p>.GUI` (section 4.4.1); when `guis/<N><p>.GUI` does not exist, the page is `<Q>DL` with `Q` the local
   player's prefix (not the owner's: `ARMDL` for the Arm viewer, `CORDL` for Core). It is opened as section 4.3.3 says,
   with the name given: for the first file `<N><p>.GUI` (extension included, as in `ARMLAB1.GUI`), for the fallback `<Q>DL`
   with **no extension**. The layer and its targets are therefore named `ARMDL`, `ARMDL#2`, `ARMDL#3`, never `ARMDL.GUI`.
   The file read is `guis/ARMDL.GUI`, the extension being forced, and the panel archive is `anims/ARMDL.gaf`, which the
   stock install lacks, so every picture of the file comes from the common archive. `ARMDL.GUI` and `CORDL.GUI` hold, in
   file order: the panel, then 17 gadgets: a font, `ARMPREV` and `ARMNEXT`, six `IGPATCH` buttons (grayed, 64 by 64, no build mark) at (0,27),
   (64,27), (0,91), (64,91), (0,155) and (64,155) (gadgets 4 to 9, so a download entry's `BUTTON` 0 to 5 names them in this
   order), and `ARMORDERS`, `ARMBUILD`, `ARMMOVE`, `ARMSTOP`, `ARMPATROL`, `ARMATTACK`, `ARMDEFEND` and `ARMBLAST`, at the places of `ARMLAB1.GUI`. The opening's full draw shows the six `igpatch` pictures grayed and no download
   button yet (`ui-download-pages`, frame 24, the first `ARMDL`).
2. For each download entry whose `UNITMENU` is U's type and whose `MENU` - 1 equals `p`, in the order of section 4.4.1:
   gadget `BUTTON` + 4 of the layer gets the name `UNITNAME`, the build button mark, no grayed mark, and has
   `gaffile` bit 0 set (its picture is then the one of its own `anims/<name>_gadget.gaf`, below). Its place, its size and its
   other keys (`attribs` 0x20, no text, no quick key) stay those of the file's gadget. When at least one entry was applied,
   the layer loses its targets and is laid out and drawn in full again at once, before steps 3 to 8 and in addition to
   step 8's redraw:
   - the save-under goes back on the screen (`blit screen 0 128 128 480 SAVE%20UNDER#2 0 128`) and the targets are freed;
   - the targets made again take the next free names (`blit ARMDL#2 0 0 128 352 screen 0 -128`,
     `blit SAVE%20UNDER#3 0 0 128 352 ARMDL#2 0 0`);
   - this second layout gives the filled gadgets their pictures, so the full draw already shows `ARMWAR` at (0,27) and
     `ARMFLEA` at (64,27) with `ARMBUILD:0` and `ARMATTACK:0`, and step 8's redraw shows `ARMBUILD:1` and the grayed order
     buttons (`ui-download-pages`, frame 24: both passes).
   - **A button with `gaffile` bit 0** keeps its width, height and frame base, takes no quick key (it keeps the key it
     holds, 0 when its file has none) and looks for no generic entry. Its entry is the one named like the gadget (the whole
     name, up to 16 characters, case not counted) in the file `anims/<name>_gadget.gaf`; neither the panel archive nor the
     common archive is searched for it. When the files service gives that file a length of 0, or the file has no such entry,
     the gadget has no picture (Unrecorded). The lookup is made at every layout. `ui-download-pages`, frame 24:
     `sprite ARMDL#2 0 27 64 91 anims/armwar_gadget.gaf:ARMWAR:0 281 198` and
     `sprite ARMDL#2 64 27 128 91 anims/armflea_gadget.gaf:ARMFLEA:0 345 198` (each file has three 64 by 64 frames, with the
     offsets 281 and 171: released, pressed, grayed, as section 4.3.7 reads them; the gadget's place (0,27) and (64,27) plus
     the offsets gives 281,198 and 345,198). No `.GUI` file of the stock install sets `gaffile`: only the download entries
     do. `anims/armwar_gadget.gaf` is in the base data and `anims/armflea_gadget.gaf` in the unit pack `AFlea.ufo`.
3. When U's type has a page count below 2, the gadgets named exactly `<O>PREV` and `<O>NEXT` become inactive, with `O` the
   prefix of U's owner (`ViewUnit.owner`).
4. The order bits are applied with U (section 4.4.3; the order bits are those of the refresh).
5. The count texts are written.
6. When U is `immobile`, the gadget found by `ONOFF` takes the status U's `activateFlags` bit 0.
7. When `p` is not 0: for each gadget with the build button mark, among gadgets 0 to the layer's gadget count - 1 (QS5),
   its grayed mark becomes 1 when its name is not a unit type, else 0.
8. The layer is redrawn; the focus unit becomes U.

A gadget has the **build button mark** when its `commonattribs` has 4 (0x4) (or step 2 gave it); the **stockpile mark**
when `commonattribs` has 8 (0x8). A unit button draws its picture from the layer's own archive (`anims/armlab1.gaf:ARMCK`,
`anims/corfmd1.gaf:CORMAKEANTI`); an empty slot is the file's grayed `igpatch` button (section 4.3). `ARMLAB1.GUI` holds
`ARMCK` (0, 27), `ARMPW` (64, 27), `ARMROCK` (0, 91), `ARMHAM` (64, 91), `ARMJETH` (0, 155) and an empty slot (64, 155);
`ARMCOM1.GUI` holds `ARMSOLAR`, `ARMWIN`, `ARMESTOR`, `ARMMSTOR`, `ARMMEX`, `ARMMAKR` at the same six places
(`ui-build-menu`, frame 16; `ui-click-select`, frame 16). `ui-download-pages` records the `DL` file, two download entries
(one from a base archive, one from a unit pack) and step 7's ungraying of their buttons: both are unit types, so they are not
grayed and draw frame 0, and the four `IGPATCH` places keep their gray. A download button whose name is not a unit type is
grayed by step 7 and drawn as any button with a picture; it takes no click (Unrecorded: the stored runs have none).

**The count texts** of the top layer for a unit U are written: when a build page opens; after a queue build that section 4.4.4 says writes them,
in the next input pass and not in the one of the release (below); and on `SIM_EVENT_BUILD_MENU_UPDATE` for the focus unit
(whatever the top layer is). Each write sets the changed flag at its end, whether or not any text changed and whatever the
layer holds (`ui-build-place`, frame 17: the page opened in frame 16 wrote its texts, all empty, and frame 17 redraws the
layer). For each button of the layer:

- with the build button mark, whose name is a unit type `t`: its text becomes `+<q>` with `q` the queued count of `t` in
  decimal, or empty when `q` is 0; a button whose name is not a unit type keeps its text;
- otherwise, with the stockpile mark (a button with both marks is handled only as a build button): its text is `ViewUnit.stockpile` of U in decimal, or empty when it is 0, followed, when the
  queued count of type 0 is not 0, by a space, `+` and that count (`1 +2`, or ` +2` with a leading space).

The **queued count** of a type `v` (a unit definition index; the stockpile builds are `v` 0) for U is the sum of
`ViewOrder.count` over U's orders of both lists (the rows `firstOrder` to `firstOrder + orderCount − 1` of `orders`,
and the rows `ViewUnitMore.firstOrder2` to `firstOrder2 + orderCount2 − 1`) whose `orderFlags` entry has bit 0x100 and
whose `ViewOrder.buildDefIndex` is `v`, in the view the write reads (below). The interface keeps no queue of its own: an
order that a script, a loaded game or another machine made counts as one the player queued (`kit:docs/view.md`, "Orders").
The texts are the buttons' texts of section 4.3.7.

In every stored view an order with bit 0x100 is of kind 12, 13, 25 or 54, and its `buildDefIndex` is:

| Kind | What it is | `buildDefIndex` | Stored |
| --- | --- | --- | --- |
| 12 | a factory's queued build, in the first list | the unit type | `ui-build-menu`, from frame 26: kind 12, `buildDefIndex` 95 (the type of `ARMPW`), flags 0x10110d, `count` the queued number; from frame 46 a second order, `buildDefIndex` 32 (`ARMCK`), and the first has flags 0x10010d (until frame 65) |
| 13 | a stockpile build, in the second list | the weapon slot it fills | `ui-antinuke-range`, frame 13 to 3607: one order, kind 13, `count` 1, flags 0xc0141, `buildDefIndex` 0 (slot 0; the page `CORFMD1.GUI` is not open until frame 3612, so no `+<q>` is drawn while the order is queued) |
| 25, 54 | a build of a mobile builder | the unit type | `ui-build-place`, frame 36: kind 25, `buildDefIndex` 112, `count` 0, flags 0x101509 (a build placed by section 4.4.7 has `count` 0, so it adds nothing to a text); `view-bars-builds`, frame 15: kind 54, `buildDefIndex` 112, `count` 0, flags 0x101509 |

(Unrecorded: any other kind with bit 0x100; a kind 13 order of a weapon slot other than 0, whose `count` the sum gives to the
build button of the unit type with that index, while the stockpile text counts slot 0 only; an interface-sent queue
build of a mobile builder (section 4.4.4), whose order has a `count` above 0 in a view; and the text drawn for an order that a script or a loaded
game made while a build page of its unit is open: in `orders-factory`, from frame 613, the script's kind 12 order of
`buildDefIndex` 95, count 2, is in the view and no build page is open in its stored display list.)

**Which view the texts of a queue build read.** The reference writes them in the pass of the release, from the unit's
orders as the send leaves them, so the new order counts at once. The view that pass reads, the one of the
frame F whose record lists the release, does not hold the order; the view of frame F + 1 does. The module writes the texts in the next input pass, the pass of step 6 of
frame F + 1 (section 4.1, "Input passes"), before that pass's update, from the view of frame F + 1, with the sum above; the
changed flag that the send set (section 4.4.4) makes the update of that pass redraw the layer, as the redraw of the next
pass does in the reference. The released button's redraw, made by the pass of F and first in the list of F + 1, shows the text
the button had before the write; the layer's full redraw, made by the pass of F + 1 and first in the list of F + 2, shows
the new text. (Unrecorded: a pass of F + 1 that is not in step 6, which is the case when F + 1 has `steps` 0.) The write
that `SIM_EVENT_BUILD_MENU_UPDATE` asks for reads the view of the frame that lists the event (the stored event with the page
open, frame 66 of `ui-build-menu`, comes with the queue build's own write from the same view, so it does not tell the views
apart). Stored, `ui-build-menu` (the release is in the record of frame F; the sum is over the view of frame F + 1; the
button of frame F + 1 and the redraw of frame F + 2 are read from the display list):

| Release | F | View of F + 1, kind 12 orders (`count`) | Frame F + 1 (the button) | Frame F + 2 (the redraw) |
| --- | --- | --- | --- | --- |
| tick 22, `ARMPW` +1 | 25 | `ARMPW` 1 | no text | `+1` |
| tick 32, `ARMPW` +5 (Shift) | 35 | `ARMPW` 6 | `+1` | `+6` |
| tick 42, `ARMCK` +1 | 45 | `ARMPW` 6, `ARMCK` 1 | no text | `+6` on `ARMPW`, `+1` on `ARMCK` |
| tick 51, `ARMPW` −1 (right button) | 54 | `ARMPW` 5, `ARMCK` 1 | `+6` | `+5` and `+1` |
| tick 62, `ARMPW` −5 (Shift, right button) | 65 | `ARMCK` 1, no `ARMPW` order | `+5` | `+1` on `ARMCK`, none on `ARMPW` |

The view of frame F itself gives a wrong text in every row (no order in frame 25's, where frame 27 shows `+1`; `ARMPW` 1 in
frame 35's, where frame 37 shows `+6`; no `ARMCK` order in frame 45's, where frame 47 shows `+1` on it; `ARMPW` 6 in frame
54's, where frame 56 shows `+5`; `ARMPW` 5 in frame 65's, where frame 67 shows none), and the sum over the view of frame F + 1
gives every stored text.
`ui-scroll-groups`, release at tick 22 (frame 25's record): frame 27 `+1` on `ARMPW`, from its view of frame 26 (`ARMPW` 1, kind 12,
`buildDefIndex` 95); at frame 573 its three `SIM_EVENT_BUILD_MENU_UPDATE` events come with the unit's one order gone from the
view, and no build page is open, so no text is drawn. `ui-antinuke-range`, frame 3612: `1` on `CORMAKEANTI` (the page opens
in the pass of frame 3611, from its view: one missile stocked, no kind 13 order of slot 0 any more, so no `+<q>`).

#### 4.4.6 Page stepping

The requests of section 4.4.4 are taken once in each input pass (section 4.1), before the battle's mouse handling; only
one is taken in a pass, the first pending of next, previous, build, orders. With `L` the page count of the focus unit's
type minus 1:

| Request | With a live focus unit | Interface sound |
| --- | --- | --- |
| next | page L: page 1; otherwise page + 1; open 1; panel refresh pending | `nextbuildmenu`, also without a focus unit (QS6) |
| previous | page below 2: page L; otherwise page - 1; open 1; panel refresh pending | `nextbuildmenu`, also without one |
| build | open 1 (page unchanged); panel refresh pending | none |
| orders | open 0; panel refresh pending | none |

The keys (stated with the input) act at once:

| Key | With a live focus unit | Interface sound |
| --- | --- | --- |
| `.` | closed: open 1, page 1; open on page L: open 0; otherwise page + 1. Panel refresh pending | `nextbuildmenu`, also without one |
| `,` | closed: open 1, page L; open on page 1: open 0; otherwise page - 1. Panel refresh pending | `nextbuildmenu`, also without one |
| digit `d`, 1 to 9, when it does not recall a group (no Alt held, with the swapped digits option off; with it on the case is Alt held, Unrecorded: section 4.7) | with `n` = d - 1 below the page count: open 1 when `n` > 0, else 0; page `n` when `n` > 0; panel refresh pending | `nextbuildmenu` only then |

`ui-score-panel`, on the commander's pages: `.` at tick 200 opens `ARMCOM2.GUI` (frame 204) and at 210 `ARMCOM3.GUI`
(214), `,` at 220 `ARMCOM2.GUI` (224); the release on `ARMNEXT` (frame 235) opens `ARMCOM3.GUI` (frame 236), the one on
`ARMPREV` (frame 245) `ARMCOM2.GUI` (246); `,` at 250 opens `ARMCOM1.GUI` (254) and `,` at 260, on page 1, the orders
page `ARMGEN.GUI` (264). `NEXTBUILDMENU` is stamped 201, 211, 221, 232, 242, 251 and 261. (Unrecorded: a wrap by `.`,
next or previous, `.` and `,` with the pages closed, a step without a focus unit, the digit pages, and the `BUILD` and
`ORDERS` buttons.)

#### 4.4.7 Placing a build site

**The site values** are the cell (cx, cz), the box's start and end corners, the height `h` of both, and the site's
validity. An input pass (section 4.1, "Input passes") makes them right after the cursor's ground point P and
the hover feature (section 4.7, "The cursor's ground point"; the battle spec's 4.E.8 "The ground under the pointer"): so
from the pass's mouse event, view and scroll, and before its clicks. The draw of step 5 shows the values that the last
pass before it made. This is what the battle spec's 4.A.5 "Its values" describes: the pass of step 6 of frame F is the
start of its frame F + 1, with the view of frame F and the scroll as frame F leaves it, and a pass before step 1 of F is
the start of its frame F, with the view and the scroll of the frame before (a run's first frame with `steps` 0 that has
such a pass has both: section 4.1, "Input passes"). They are made in every pass, paused or
without ticks too, in which the order mode, as the pass's gadgets leave it, is 14 and (mx, my) (section 4.1; a button
event's own position, though the pointer is elsewhere) is inside the battle view (128 to 639, 32 to 447, both ends
included; 128 to W - 1 and 32 to H - 33 at another size, section 4.11). Otherwise nothing of them
changes, and they keep their last values; the box's corners and height are also those of the drag box (section 4.7),
so a box drag and a placement write the same values. At the match's start the order mode is 1, the definition being
placed is index 0 and the validity is 0 (the corners and height before their first write: Unrecorded, no stored run
draws them). With `fx`, `fz` the build type's `footprintx`, `footprintz` (16-bit signed) and `X`, `Z` the x and z of
the cursor's ground point P in 16.16 (section 4.7, "The cursor's ground point": X is the battle spec's world x, a whole
number, × 65536 and Z the 16.16 world z of its search; those are the world point, not the cell (cx, cz) below):

```text
cx = s16((X - fx * 524288 + 524288) >> 20)       cz = s16((Z - fz * 524288 + 524288) >> 20)
start = (16 cx, 16 cz)                           end = (16 (cx + fx), 16 (cz + fz))
```

(32-bit arithmetic, `>>` an arithmetic shift, `s16` the low 16 bits read as a signed number). The fraction of Z never
changes the cell: `fz * 524288 - 524288` is a whole number of world units, so with PX, PZ the whole parts of P the cell
is also `s16((PX - 8 fx + 8) >> 4)`, `s16((PZ - 8 fz + 8) >> 4)` (section 7.6: PZ 300 and `fz` 5 give (300 - 32) >> 4 =
16). The battle spec draws the
box from these (its 4.A.5 "Selection boxes, the drag box and the placement box").

**The build site test** for the build type at (cx, cz): not valid at the first step that fails, else valid. Its inputs:

- **Heights.** `hc(x, y)` is byte 0 of the 4-byte attribute record of cell (x, y) in `maps/<map>.tnt` (the battle
  spec's map file); `low(x, y)` and `high(x, y)` are the least and the greatest of `hc` at (x, y), (x + 1, y),
  (x, y + 1) and (x + 1, y + 1).
- **The yard map**, `fx × fz` bytes row by row, one for each cell of the footprint, from the type's FBI key `YardMap`.
  Each byte is a set of these bits, each a rule of the test below:

  | Bit | Name | The cell, in the test |
  | --- | --- | --- |
  | 0x01 | solid | may not lie on a cell another structure holds (the cell's `VIEW_CELL_FLAG`, set by the sim on the solid cells of a placed structure) |
  | 0x02 | open yard | may hold no unit (the cells a structure's unit fills while its yard is open) |
  | 0x04 | closed yard | may hold no unit (the cells it fills while its yard is closed) |
  | 0x08 | level | its ground sets the site's level and slope (L and H of step 4) |
  | 0x10 | low | its ground may not rise above the site's level (K of step 4) |
  | 0x20 | clear | may hold nothing blocking (step 3) |
  | 0x40 | indestructible | may hold no indestructible feature |
  | 0x80 | vent | at least one such cell must hold a geothermal feature |

  The text is read character by character, and each of these characters fills the next byte (case matters), with the
  bits named: `.` 0x00 (none); `f` 0x6f (solid, open yard, closed yard, level, clear, indestructible); `o` 0x2f (solid, open
  yard, closed yard, level, clear); `c` 0x2d (solid, closed yard, level, clear); `O` 0x2b (solid, open yard, level,
  clear); `w` 0x37 (solid, open yard, closed yard, low, clear); `C` 0x35 (solid, closed yard, low, clear); `y` 0x29
  (solid, level, clear); `Y` 0x31 (solid, low, clear); `G` 0x8f (solid, open yard, closed yard, level, vent). Any other
  character, a space included, fills nothing. The text's last character, when it fills, fills every byte still to fill; characters after the `fx × fz`th
  byte is filled are not read (`ARMSOLAR`'s 27 `o` for 25 cells). A text with no character that fills, or one that
  ends in characters that do not, before every byte is filled, gives no defined yard map (Unrecorded: no stored build
  type has one). A **structure** is a unit type whose FBI `BMcode` is 0 (the low byte of the key's integer value; an
  absent key reads 0): the same test as section 4.4.4's. Every stored build type is a structure with a `YardMap`.
  A structure without the `YardMap` key reads an empty text (no defined yard map, as above); a unit type that is not a
  structure has no yard map (Unrecorded).
- **The type's values**, from its FBI, or from the class of `gamedata/moveinfo.tdf` that its `movementclass` names
  (compared case-insensitively) when it has one, by the same keys: `maxwaterdepth` (16-bit signed, 10000 when absent),
  `minwaterdepth` (16-bit signed, −10000), `maxslope` (low byte, 255) and `maxwaterslope` (low byte, 255), `maxslope`
  becoming `maxwaterslope` when that is less; `draft` is the low byte of the FBI's `waterline` (0 when absent).
- **Occupancy**: the cell's unit (`PlayerView.cells` entry `& VIEW_CELL_UNIT_MASK`) and its flag (`VIEW_CELL_FLAG`).
- **Features**: the feature number of each cell that the battle spec builds for the map overlay (its 4.A.4 "The map debug overlay and the cursor cross"): a
  number from 0xfffb to 0xfffd is blocking with no definition; 0xfffe has the definition of the feature whose
  footprint covers the cell; a number below 0xfffb is a feature index; 0xffff is none. Of a feature definition, the low
  bit of each of its integer keys `blocking`, `indestructible` and `geothermal` (0 when absent).
- `sea` is `PlayerView.seaLevel`.
- **A cut view** (`PlayerView.truncated`; Unrecorded). The reference's test reads every cell of the map, its whole
  sight grid and every feature. A view holds at most `VIEW_MAX_CELLS` cells, row by row (`kit:docs/view.md`,
  "Occupancy"): for a footprint cell whose index `mapWidth × (cz + r) + cx + c` is `cellCount` or more, the module's
  choice is an entry of 0, no unit and the flag clear, where the reference reads that cell's own. Likewise by the
  module's choice, a sight cell past a cut `sight` is hidden, as `kit:docs/view.md` has a draw read it, so the site is
  not valid, and a feature that a cut `features` leaves out is on none of its cells.

The steps:

1. **Bounds**: cx < 1, cz < 1, cx + fx ≥ `mapWidth` or cz + fz ≥ `mapHeight`: not valid.
2. **Sight**: tx = (8 (fx + 2 cx)) >> 5 and ty = (8 (fz + 2 cz) − (hc(cx, cz) >> 1)) >> 5 (arithmetic shifts). Not
   valid when tx or ty is outside the sight grid (0 to `gridWidth` − 1, 0 to `gridHeight` − 1), or when the sight cell
   `PlayerView.sight[gridWidth × ty + tx]` is `VIEW_SIGHT_HIDDEN` in the bits `VIEW_SIGHT_STATE_MASK`: the viewer's sight.
   Then **S** is 1 when mask 0x2 of `sightOptions` (line of sight) is clear, else 1 when the controller has an eye on that
   cell and 0 when it has not. While the controller is the viewer the controller has an eye on the cell when its
   `ViewSight` is `VIEW_SIGHT_IN_SIGHT` (0 when it is only mapped); while the controller is not the viewer, when the
   cell's byte has `VIEW_SIGHT_CONTROLLER_EYE` set, whatever the viewer knows of it (`kit:docs/view.md`, "Occupancy").
3. **Cells**: for each cell of the footprint, (cx + c, cz + r) with yard byte m (byte r × fx + c): not valid when m
   is solid (0x01), the cell's flag is set and S is 1; when m is open or closed yard (a bit of 0x06), the cell's unit is
   not 0 and S is 1 (a cell in sight only: S 0 lets both pass); when m is clear (0x20) and the cell is blocking (a number
   0xfffb to 0xfffd, or a feature whose definition has `blocking`); when m is indestructible (0x40) and the cell's feature
   definition has `indestructible`.
4. **Site**: L and H are the least `low` and the greatest `high` over the level cells (m has 0x08; 255 and 0 when
   there are none), K the greatest `high` over the low cells (m has 0x10; 0 when none), and the ground level G is
   (sea − `draft`) & 255 when H < L (no level cell), else L. Not valid when some cell is a vent cell (m has 0x80) and
   no vent cell has a feature whose definition has `geothermal`; when H ≥ L and H − L > `maxslope`; when K > G; when L < sea − `maxwaterdepth`;
   when the greater of H and K is above sea − `minwaterdepth` (32-bit signed).

**The height** `h` is 0 when step 1 fails, else G of step 4, valid or not: G depends only on the cells with the
level bit and on `draft`, so a site refused at step 2, 3 or 4 has it too. It is the height the battle spec gives its
placement box (its 4.A.5 "Selection boxes, the drag box and the placement box", the paragraph "The height"). Checked:
`view-overlays`, frames 66 to 107, `ARMSOLAR`: cell 36 16 not valid (a Solar Collector's yard byte 0x2f over unit 4 at
36 18), then 38 16, 38 18 and 34 21 valid (the metal rock at 33 19 is not blocking), `h` 1 in all; the 42 frames'
placement boxes reproduce.

**The placement box** is the battle spec's (its 4.A.5 "Selection boxes, the drag box and the placement box", stage 18), drawn from the cell, the validity and the height
above and the definition being placed (section 4.9); `view-overlays` shows it in frames 66 to 107, in both colours.

**A left button-down** in mode 14, wherever the battle's mouse handling receives it (the battle view, or the minimap,
whose own handling does not take it first): `cx`, `cz` come from the cursor's world position of this frame, and the
validity and `h` are the last ones made (QS7):

- **valid**: send `ORDERS_GROUP_BUILD` (`OrdersGroupCommand`): `h.kind` ORDERS_GROUP_BUILD; `h.unit` and `units` as for
  the standing orders (section 4.4.4); `mode` 0; `type` 0; `queue` 1 when Shift is held, else 0; `target` 0; `hasPos` 1;
  `pos` = `(fx + 2*cx) * 524288`, `h * 65536`, `(fz + 2*cz) * 524288`, with `cx`, `cz` taken again from the cursor of this
  frame; `params[0]` the build type's unit definition number (section 4.4, "Words used"); `params[1]` 0. Interface
  sound `oktobuild`, asked at the button-down (the release asks nothing), stamped with the tick of the frame that lists the
  button-down and counted in the next frame's sound column (section 4.1, "The sound column and stamp of an input"):
  `ui-build-place`, the button-downs of frames 35, 38 and 64 (ticks 32, 35 and 61) give `32 play OKTOBUILD`, `35 play OKTOBUILD` and
  `61 play OKTOBUILD`, counted in frames 36, 39 and 65; `view-overlays`, those of frames 83 and 89 give `80 play OKTOBUILD` and
  `86 play OKTOBUILD`, counted in frames 84 and 90. With Shift held the order mode stays 14 and **return on Shift up** is set; otherwise the order mode
  becomes 1 and the order buttons are released (below). The view gives the order's `y` back as `h * 65536`
  (`ui-build-place`, the view of frame 84: unit 1's order of kind 25, `buildDefIndex` 135, `y` 65536).
- **not valid**: interface sound `notoktobuild`, asked at the button-down as `oktobuild` is; nothing else. `ui-build-place`: the
  button-down of frame 84 (tick 81) gives `81 play NOTOKTOBUILD`, counted in frame 85; below. `ui-view-place`:
  `NOTOKTOBUILD` at ticks 71 and 110, button-downs on the battle view (frames 74 and 113: the sight cell of the site holds
  0x80, `VIEW_SIGHT_HIDDEN` for the viewer with the controller's eye, so step 2 refuses it), and at 81 (frame 84), a press on the
  minimap with interface type 1 and order mode 14, which is refused by the validity left standing and not by a test of its own: the
  pass of that press makes no site values, because its mouse event, at 40 40, is not inside the battle view, and neither did the
  pass of the move to 40 40 (tick 80, frame 83). The click uses the validity (and the height) that the last pass with its mouse
  event inside the view made, the pass of step 6 of frame 82 (tick 79), whose event was the current mouse event, the move to 464 380
  of frame 73 (cell 38 21, sight cell (20, 11) holds 0x80 in the views of frames 74 to 113: not valid). That validity stands from
  then until a pass with an event inside the view makes new values, the pass of the move to 384 240 of tick 95 (frame 98), so the
  placement box is drawn in frames 44 to 83 and again from frame 99 and in none of frames 84 to 98 (the battle spec's 4.A.5).
  The same holds for any button-down in order mode 14 that the widgets do not take and that lies outside the view: QS7, section 6.

`ui-view-place` shows the two players of step 2 apart. `+view 1` at tick 20 makes player 1 (Core) the viewer and leaves
player 0 (Arm) the controller (from frame 23 `viewer` 1 and `controller` 0). The Arm commander (unit 1) stays selected
and its build page open, a row of `units` with relation 28 (own as the controller's: `VIEW_RELATION_CONTROLLED`,
`VIEW_RELATION_SELECTABLE` and `VIEW_RELATION_UNSEEN`, 4 + 8 + 16; not `VIEW_RELATION_OWN`), and `ARMSOLAR` is taken from
its build menu at tick 32 (`32 play ADDBUILD`). The scenario spawns a Core Solar Collector at tick 116, which the
viewer sees (`116 play_file solar2.WAV` is the unit speech of the sim event, the sound spec's 4.6), and the
button-down of frame 133's record (tick 130) at 604 420 takes cell (46, 24): sight cell (24, 13) holds 0x02,
`VIEW_SIGHT_IN_SIGHT` for the viewer and no `VIEW_SIGHT_CONTROLLER_EYE`, so S is 0 and the collector's unit and flag
cells refuse nothing in step 3: the site is valid, with `h` 1. The log has `130 play OKTOBUILD` (counted in frame 134)
and `131 ORDERS_GROUP_BUILD`, `unit` 1, `mode` 0, `type` 0, `queue` 0, `target` none, `hasPos` 1, `pos` 776 1 424 and
`params[0]` 112, `units` holding unit 1. The stored list ends at frame 118, before the placement is taken, so the later
frames are judged by the counts and digests of `scopes.txt` (152 frames), with the sound log and the commands.

In each input pass (section 4.1), after the site values and the page request and before the click, when return on Shift
up is set and
Shift is not held, it is cleared, the order mode becomes 1 and the order buttons are released: the frame whose events
release Shift still draws the placement box (`view-overlays`, frame 107, tick 104). A right button-down while the order
mode is not 1 makes it 1 and releases the order buttons, with
no sound (`ui-build-place`, below). **Releasing the order buttons** sets status 0, and draws, every pressed button of the group of the gadget found
by `STOP` (section 4.3.7). Each button drawn is its `sprite` at frame 0 and the layer's `blit` to `screen` (2 items for one button,
as for a build button, `ui-build-place`, frame 26). When at least one button was pressed and is drawn, the changed flag is set, so the update of
the next frame redraws the top layer without its background (section 4.3.13, step 5): for `ARMCOM1.GUI` its 17 `sprite`s and the `blit`, 18 items. When
no button of the group is pressed, nothing is drawn and the flag is not set (`ui-build-place`, frames 94 and 95, below).
`ui-keys` (the commander, `ARMCOM1.GUI`, 22 interface items in the frames around): the `ATTACK` button pressed by the key of tick 20 is
released by the click of ticks 22 and 23, frame 26 (tick 23) has 24 items and frame 27 has 40 (22 + 18); the `PATROL` button, clicked at
ticks 32 and 33, gives 24 in frame 36 and 40 in frame 37; the Shift of the `MOVE` key of tick 41 is released at tick 45 (stay in mode ends, the
button is released), 24 in frame 49 and 40 in frame 50. `ui-left-click-orders` (the commander too, 20 items around): frames 26 and 27 have 22
and 38 (the click of ticks 22 and 23), frames 36 and 37 the same (ticks 32 and 33), frames 46 and 47 the same (ticks 42 and 43). These two
scenarios have no stored display list, so only the counts are known.

`ui-build-place`. As in section 4.1, an event is named by the frame whose input record holds it ("frame N's record");
the mouse events below are handled in step 6 of that frame, after its draw, so the items their handling draws are in
the list of frame N + 1. `ARMSOLAR` (definition 112, footprint 5 by 5) is
selected by the release of frame 25's record (tick 22; `ADDBUILD`, stamped 22, is in frame 26's sound column). The
button-down with Shift of frame 35's record (tick 32) gives `OKTOBUILD` and `33 ORDERS_GROUP_BUILD ... queue 1 ... pos
648 1 296 ... params 112`, and that of frame 38's record (tick 35) `OKTOBUILD` and `pos 584 1 344`. The Shift up of
frame 40's record (tick 37) ends mode 14, so `ARMWIN` (definition 135, footprint 4 by 4) is selected again by the
release of frame 55's record (tick 52), and the button-down of frame 64's record (tick 61) gives `OKTOBUILD` and `62 ...
queue 0 ... pos 640 1 384 ... params 135`. `ARMSOLAR` is selected again by the release of frame 75's record (tick 72;
`ADDBUILD`, stamped 72, is in frame 76's sound column). The button-down of frame 84's record (tick 81), on the site at
cell (33, 13), whose footprint holds cells of the commander, in sight, gives `NOTOKTOBUILD` (`81 play NOTOKTOBUILD`):
nothing is sent and the order mode stays 14. The right button-down of frame 94's record (tick 91) makes the order mode
1 with no sound and no command; no order button is pressed there, and frames 94 and 95 hold the same six interface
items: no order button is pressed there, so none is released, drawn or flagged ("Releasing the order buttons", above). The placement box of frames 84 to 94 has colour 213
(frame 84: `outline screen 352 208 433 289 352 208 432 288 213`), and frame 95 has none.

`ui-build-place` has a stored display list for frames 1 to 98 (to tick 95); its later frames are judged by the counts
and digests of its `scopes.txt` (202 frames), with its UI log, sounds and commands (`kit:docs/presentation-gate.md`, "The
four scopes"). Its interface counts follow the rules above: 21 in frame 4, the first frame with a view (the top bar's
14 items, the minimap's four, the side layer's `blit`, and the bottom panel's tile and `Metal`, the hover feature at
the module's start); 19 in frame 5 (the bottom panel's bare tile, the hover feature being none); 18 in frames 6 to 13
(the top bar's 14 items and the minimap's four); 28 in frame 14, where
the move to 384 240 of frame 13's record (tick 10) makes the commander the hover unit, so the minimap adds its
`radlogohigh` and the bottom panel draws it (nine items: the tile, the title, one bar `fill`, the logo, four resource
texts, the order name); 19 in frame 15 (the `radlogohigh`); 58 in frame 16, where the release of frame 15's record
(tick 12) selects the commander, the minimap adds its two range rings, and the refresh opens `ARMCOM1.GUI` (section
4.4.2, step 3): its full draw (the two `blit`s of section 4.3.5, steps 3 and 4, and 17 `sprite`s, `ARMPAN` and 16
buttons), the opener's redraw (17 more) and the layer's `blit` to `screen`; 39 in frame 17, the changed flag's redraw
(section 4.3.13, step 5: opening the page wrote the count texts, section 4.4.5), 17 `sprite`s and the `blit`; 21 in
frames 18 to 42 but frames 24 to 26, 35 and 36. In frame 24 (24) the move to 32 187 of frame 23's record (tick 20)
hovers `ARMSOLAR`, and the bottom panel shows the button (its tile and two texts). In frames 25 and 26 (23 each) the
button is drawn and the layer blitted, for the button-down of frame 24's record (tick 21) and the release of frame 25's
record (tick 22); selecting a structure sets no changed flag (section 4.4.4), so frame 27 has no redraw. The count is
30 in frames 35 and 36 against 21 around them: the bottom panel (section 4.5) drawn twice for the hover unit, the
commander, which order mode 14 leaves stale. In frame 35 because the hovered button became none (the move to 464 300 of
frame 34's record, tick 31), in frame 36 because its first order's name went from `Standby` (kind 41) to
`Nanolathing` (kind 25) with the order of frame 35's button-down, stamped 33; nine items each. The queued second site
(frame 38's record, tick 35) leaves the first order, so nothing more is drawn. The Shift up ends order mode 14 in step
6 of frame 40, after that step has kept the hover unit (section 4.7, "The hover unit"), so the hover ends in step 6 of
frame 41, the pointer (400 340) being on no unit: frame 42 (21) has no `radlogohigh` and draws the bottom panel as its
bare tile (the top bar's 14, the minimap's six and the tile), and frames 43 to 51 have 20 (the top bar's 14 and the
minimap's six; the snapshot does not change). From frame 52 the shown stores have reached the full 1000 and 1000 and
the top bar is not drawn (section 4.5, step 6): from frame 52 to frame 140 the count is the minimap's six (the `blit`
from `RADAR MAPPED`, the commander's `radlogo` and its two rings, the screen copy and the view outline), but in frames
54 to 56, 63, 64, 74 to 76, 84, 93 and 123, which follow. In frame 54 (9) the move to 96 187 of tick 50 (frame 53's
record) hovers `ARMWIN` and the bottom panel shows the button (its tile, `Wind Generator  M:52 E:509` and `Produces
Energy`). In frames 55 and 56 (8 each) `ARMWIN` is drawn and the layer blitted, for the button-down of frame 54's record
(tick 51) and the release of frame 55's record (tick 52), and frame 57 has no redraw, as frame 27. In frames 63, 93 and
123 (ticks 60, 90 and 120; 7 each) and 153 the minimap adds the `pixels RADAR%20MAPPED` item of the explored cells (the
battle spec's 4.E.11 "The mapped picture (`RADAR MAPPED`)"): frame 63's is `pixels RADAR%20MAPPED 11 0 31 16
@RADAR%20MAPPED:20x16:2c25fb66474682a5` and frame 93's `pixels RADAR%20MAPPED 12 0 31 17
@RADAR%20MAPPED:19x17:41bc81b3d5aa6bdd`. Frame 64 also has 7, for another reason: the six and the bottom panel drawn as
its bare tile. The move to 464 380 of tick 60 is in frame 63's record, so section 4.1 handles it in frame 64; it leaves
the button, and in order mode 14 on the battle view the hover unit stays none (section 4.7, "The hover unit"). In frame
74 (9) the move to 32 187 of tick 70 (frame 73's record) hovers `ARMSOLAR` (its tile,
`Solar%20Collector%20%20M:145%20E:760` and `Produces%20Energy`); in frames 75 and 76 (8 each) the button is drawn
(`ARMSOLAR:1`, then `:0`) and the layer blitted; frame 84 (7) draws the bare tile, the move of tick 80 (frame 83's
record) having left the button. From frame 141 the Wind Generator's nanoframe, from the order of tick 61, is in the view
and the minimap draws its `radlogo`: 7 in frames 141 to 152, 8 in frame 153, 7 in frames 154 to 182. In frames 183 to
186 (ticks 180 to 183) it is 21, the top bar's 14 items more: the build drains the stores from tick 180 (the view's
`energy` 996.42 and `metal` 998.08, from 1000), so the shown energy steps 999, 998, 997, 996 and the shown metal 999,
998 by the approach, and in frame 184 `displayTimer` changes (210) and the use readouts become `28` and `2.9`; from
frame 187 the new record equals the shown one, and frames 187 to 202 have 7.

#### 4.4.8 Sim events

| Kind | What the side panel does |
| --- | --- |
| `SIM_EVENT_SELECTION_ORDERS_DIRTY` | when the unit's owner is the local player and it is selected: panel refresh pending |
| `SIM_EVENT_BUILD_MENU_UPDATE` | when the unit is the focus unit: the count texts are written for it |
| `SIM_EVENT_GUI_CHANGED_IF_SCREEN` | screen 0 is `BUILDER.GUI`: when the top layer is named so, the changed flag is set (QS8) |
| `SIM_EVENT_BUILD_QUEUE_SOUND` | when argument 0 is the viewer: interface sound `addbuild` when argument 1 is above 0, else `subbuild` |
| `SIM_EVENT_POP_TO_GAME_LAYOUT` | its argument 0, the force flag, is always 1 (`kit:docs/sim-events.md`): layers close from the top until the top layer is the main layout (section 4.3.4, "Popping to the main layout"), whether or not a dialog is open, and the focus unit becomes none (with a force flag of 0 an open dialog would refuse it as back to the main layout, section 4.4.2, does). `ui-score-panel`, frame 153 (tick 150): the event comes with nothing open above the main layout; closing a layer by it is (Unrecorded) |

### 4.5 The top bar, the bottom panel and the score panel

This part draws the bar across the top of the screen (the viewer's stores), the panel across the bottom (the unit,
feature or build button under the cursor), the score panel and the light bars of the last loading frame. Of these, the top bar, the bottom panel and the score panel are drawn with
the whole screen as the clip and are judged in the `interface` scope. The light bars are on a frame with no view
(`frontend` scope). The items over the battle view are the battle spec's (section 4.5, "Items over the battle view").

Words used in this part:

- Game types are those of `kit:docs/sim-events.md`, Terms.
- **W** and **H**: the screen's width and height (`PresentationLoad.width` and `height`), 640 and 480 in every stored scenario but five, which are 1024 by 768 or 1600 by 1200 (section 4.11).
- **Colour n** (n from 0 to 15): as section 4.2 defines it. In the stored palette colour 0 is 0, 4 is 213, 10 is
  233, 12 is 211, 14 is 194 and 15 is 255.
- **The frame clock**: 33 milliseconds for each frame drawn since the module started, as `kit:docs/display-log.md`
  counts it for the menus' cursor (frame number f gives 33 × (f − 1) at the time frame f is drawn).
- **Truncate**: a value made whole by dropping its fraction, toward zero.
- **Debug mode**: the module's state that the F11 key turns on (`display-debug-overlay`, input at tick 10;
  `ui-debug-keys`, input at tick 40).
- **The panel font**: the font that the viewer's side names (`font` key, below). In the stock data it is `console`
  for both sides.
- A text item is written `text screen x0 y0 x1 y1 <font> <colour> 254 254 x y <text>`: the back and key colours are
  254 in every text of this part.
- A rectangle written (l, t, r, b), or "from (l, t) to (r, b)", includes both corners. A rectangle "filled from (l, t)
  to (r, b)" is the item `fill screen l t r+1 b+1 <colour>`, and a `fade` of (l, t, r, b) at level v is the item
  `fade screen l t r+1 b+1 v`, each area then cut to the clip (`kit:docs/display-log.md`, "The area": the log's right and
  bottom edges are excluded). `view-speed`, frame 18: the score panel's (609, 32, 734, 126) is `fade screen 609 32 640
  127 -24`, and the controller's row (613, 46, 730, 85) is `fade screen 613 46 640 86 31`. A rectangle written as an
  item's own fields (section 4.3: `fade <target> 0 0 w h -24`) is already in the log's form.
- A text "centred at x" has its left edge at x minus half its width in the panel font, the half rounded down.
- A number written with `%d`, `%.1f` or `%.0f` is printed as C's printf prints it: a whole number in decimal with a
  leading `-` when negative, or a number with one decimal or no decimal, rounded to nearest.

#### Side data

The panels read `gamedata/sidedata.tdf` (the copy that the files service finds first). Each side is a section
`SIDE0`, `SIDE1` and on. A player's side is `ViewPlayer.side`. From each side section the panels read:

| Key | Use |
| --- | --- |
| `intgaf` | The panel pictures: `anims/<intgaf>.gaf`, entries `PANELTOP`, `PANELBOT`, `PANELSIDE` (`ARMINT`, `CORINT`) |
| `font` | The panel font, `fonts/<font>.fnt` |
| `energycolor`, `metalcolor` | The fill colours of the energy and metal bars (208 and 224 in the stock data) |

and these subsections, each with keys `x1`, `y1`, `x2`, `y2` (stock values, the same for ARM and CORE):

| Subsection | x1, y1, x2, y2 | Subsection | x1, y1, x2, y2 |
| --- | --- | --- | --- |
| `LOGO` | 132, 5, 152, 25 | `LOGO2` | 132, 455, 152, 475 |
| `ENERGYBAR` | 471, 12, 598, 14 | `METALBAR` | 218, 12, 345, 14 |
| `ENERGYNUM` | 529, 18 | `METALNUM` | 278, 18 |
| `ENERGY0` | 468, 1 | `METAL0` | 215, 1 |
| `ENERGYMAX` | 595, 1 | `METALMAX` | 341, 1 |
| `ENERGYPRODUCED` | 609, 5 | `METALPRODUCED` | 358, 5 |
| `ENERGYCONSUMED` | 609, 17 | `METALCONSUMED` | 358, 17 |
| `UNITNAME` | 245, 452 | `UNITNAME2` | 555, 452 |
| `DAMAGEBAR` | 200, 463, 290, 465 | `DAMAGEBAR2` | 510, 463, 600, 465 |
| `UNITMETALMAKE` | 350, 458 | `UNITENERGYMAKE` | 400, 458 |
| `UNITMETALUSE` | 350, 468 | `UNITENERGYUSE` | 400, 468 |
| `MISSIONTEXT` | 385, 449 | `NAME` | 132, 452 |
| `DESCRIPTION` | 132, 465 | | |

Where only x1 and y1 are listed, only they are used. The section `GENERAL`, key `baseheight` (480 when absent; the
stock file has none) gives the panel offset: **yOffset** = H minus `baseheight`, 0 at 640 by 480, 288 at 1024 by 768 and 720 at 1600 by 1200 (section 4.11, "The top bar and the bottom panel"). The
subsections `TOTALUNITS`, `TOTALTIME` and `RELOAD1` to `RELOAD3` are read and never drawn.

Sides are read from `SIDE0` upward, up to the first section that is missing. A missing `energycolor` or `metalcolor`
is 0. Each subsection above, and `TOTALUNITS`, `TOTALTIME` and `RELOAD1` to `RELOAD3`, is required: a missing one
stops the game with the error `No [<subsection>] in GAMEDATA/SIDEDATA.TDF for side:<name>`, with the side's `name`
key. A missing `x1`, `y1`, `x2` or `y2` is 0. (Unrecorded: the stock file has every subsection.)

A picture of the panel GAF is drawn as a `sprite` whose origin is the position given below plus the frame's own
offsets from the GAF file. `anims/armint.gaf:PANELBOT:0` has a y offset of -33 and `anims/corint.gaf:PANELBOT:0` one
of 0, so the items differ (`ui-build-menu` and `ui-antinuke-range`, frame 3).

A **logo** of player p in a rectangle (x1, y1, x2, y2) is the item
`quad screen x1 y1 x2+1 y2+1 textures/logos.gaf:32xlogos:<c> x1,y1 x2,y1 x2,y2 x1,y2 0,0,w,0,w,h,0,h`, with c the
player's `ViewPlayer.color` and w, h the frame's width and height (32, 32).

#### The light bars

On the last frame of a match's loading (frame 3 of every stored scenario that starts in its match; no view, so
`frontend` scope), with the whole screen as the clip, and with S the viewer's side (`PresentationLoad.side`, or the
side of the module's own `StartMatch` record for a match the menus start). The frame's tick is 0, but in a loaded
saved game it is the saved tick (900 in `load-midgame`, 150 in `load-targets`, 100 in `load-camera`); the light bars
do not depend on it:

1. `clear screen 0 0 W H 0`;
2. `PANELTOP` frame 0 of S at (129, 0);
3. `PANELBOT` frame 0 of S at (129, H − 32);
4. `PANELSIDE` frame 0 of S at (0, 0);

each at that position plus the frame's offsets. `ui-build-menu`, frame 3:
`sprite screen 129 0 640 32 anims/armint.gaf:PANELTOP:0 130 0`,
`sprite screen 129 448 640 480 anims/armint.gaf:PANELBOT:0 129 415`,
`sprite screen 0 0 129 480 anims/armint.gaf:PANELSIDE:0 0 0`. A Core viewer's side names `corint.gaf`
(`view-acid-plants`, frame 3: `sprite screen 129 0 640 32 anims/corint.gaf:PANELTOP:0 98 39`, the frame's offsets
differing).

#### The top bar

**State.** The module keeps the **shown record**: the owner (a player index), the shown energy, the energy income,
the energy use, the shown metal, the metal income, the metal use, the energy capacity and the metal capacity (all
single precision but the owner). It also keeps, for each player index from 0 to 10, the **readout mark**, a 32-bit
value that starts at 0xFFFFFFFF.

When a match loads, the shown energy, the shown metal and the two capacities become 0. The owner, the four
income and use values and the readout marks keep their values across a load. They start at 0 (the marks at
0xFFFFFFFF) when the module starts.

**Each frame with a view**, whatever its steps (0-step frames included), with P the viewer's `ViewPlayer`, the
module makes a new record N:

1. N starts as a copy of the shown record, and its owner is the viewer.
2. The shown energy of N is the approach from the shown energy to `P.energy`, and the shown metal is the approach
   from the shown metal to `P.metal`. The **approach** from c to t truncates both to whole numbers; with d the
   whole t minus the whole c, d is divided by 8 rounding toward zero; a quotient of 0 becomes 1 when d is above 0
   and −1 when d is below 0, and stays 0 when d is 0. The result is the whole c plus that step, as a single.
3. The energy capacity of N is `P.energyCapacity`, the metal capacity `P.metalCapacity`.
4. A shown energy above the energy capacity becomes the capacity. The same holds for metal.
5. When `P.displayTimer` differs from the viewer's readout mark, the mark becomes `P.displayTimer`, and N's energy
   income, energy use, metal income and metal use become `P.energyIncome`, `P.energyUsage`, `P.metalIncome` and
   `P.metalUsage`. Otherwise they keep their values.
6. When N differs from the shown record in any byte (the singles compared by their bits), N becomes the shown
   record and the top bar is drawn. Otherwise nothing of the top bar is drawn in this frame.

`ui-build-menu`, frames 4, 5 and 6: the shown energy is 125, 234 and 329 (energy 1000). `ui-dialogs`, frames 14 to 16:
767, 796 and 821, the last two with 0 steps while the game is paused. The stored display list of `ui-build-menu` holds frames 1 to 73 of the recording's 202 (up to the last frame of its last
`frames` tick, tick 70: `kit:docs/display-log.md`, "Files"). In it, frames 4 to 73 have a view, and the bar is drawn in each
of them but frames 58 to 62, where N equals the shown record (step 6). Frames 74 to 202 are compared only by their
`scopes.txt` counts and digests and their display digests (`kit:reference/display`). The `PANELTOP` of frame 3, which has no view, is the loading frame's ("The light bars").

**Items**, in this order, with S the viewer's side and N the shown record:

1. The tiles: x starts at 129. The first tile is `PANELTOP` frame 0 and every later tile `PANELBOT` frame 0, each
   at (x, 0); x grows by the frame's width; tiles are drawn while x is below W. At W 640 `PANELTOP` is the only tile and its item ends at 640
   (`sprite screen 129 0 640 32 anims/armint.gaf:PANELTOP:0 130 0`); at a W of 642 or more its item is 129 to 642 and the next
   tile starts at 642 (section 4.11, "The top bar and the bottom panel").
2. The logo of the viewer in `LOGO`: area 132 5 153 26.
3. When the energy capacity is above 0: the energy bar, filled from (`ENERGYBAR`.x1, y1) to (r, y2) in
   `energycolor`, where r is the truncated double `(x2 − x1) × shown energy ÷ energy capacity + x1`. Then, when
   `P.shareEnergy` is above 0 and `P.energy` is above `P.shareEnergy`, the share mark: m is the truncated double
   `(x2 − x1) × P.shareEnergy ÷ energy capacity + x1`, filled from (m, y1) to (m + 2, y2) in colour 12.
   (The share mark (Unrecorded).)
4. In colour 15: the truncated shown energy as `%d` at `ENERGYNUM`; `0` at `ENERGY0`; the truncated
   energy capacity as `%d` with its right edge at `ENERGYMAX`.x1 (left edge x1 minus its width), y1.
5. In colour 10 at `ENERGYPRODUCED`: the energy income, as `%dK` of the truncated income divided by 1000
   rounding toward zero when the income is above 99999.0, else as `%d` of the truncated income.
6. In colour 12 at `ENERGYCONSUMED`: when the energy use is below −99999.0, `%dK` of the truncated use
   divided by 1000 rounding toward zero; else `%d` of the magnitude of the truncated use.
7. The metal bar and share mark as in 3, with `METALBAR`, `metalcolor`, the shown metal, the metal capacity,
   `P.shareMetal` and `P.metal`.
8. In colour 15: the shown metal, `0` and the metal capacity, as in 4, at `METALNUM`, `METAL0` and
   `METALMAX`.
9. In colour 10 at `METALPRODUCED`: the metal income as `%.1f`.
10. In colour 12 at `METALCONSUMED`: the magnitude of the metal use as `%.1f`.

The texts are in the panel font. `ui-build-menu`, frame 4: `fill screen 471 12 487 15 208` (127 × 125 ÷ 1000 =
15.875), `125` at 529 18, `0` at 468 1, `1000` at 571 1, `25` in 233, `0` in 211, `fill screen 218 12 234 15 224`,
`1.0` in 233 at 358 5 and `0.0` in 211 at 358 17.

#### The bottom panel

**Inputs.** The **hovered button**: the gadget under the mouse in the side panel's top layer, or none, as it was last
set: each update clears the hover and sets it again from the point (section 4.3.13, step 7), and closing a layer clears
it (section 4.3.4). So a layer opened in one frame changes it at the next update, and a layer closed makes it none at
once, until the next update sets it from the point (`ui-dialogs`: the release of `21.4`, frame 33, opens `PREFS.GUI`
and the tiles are drawn in frame 34; the release of `21.20`, frame 49, closes the page and then the panel (section
4.8.3), and the tiles are drawn in frame 49 and, the next update setting the hover against `ARMOPT.GUI`, in frame 50);
its name is the first 16 characters of the gadget's name. The **hover unit**: the unit under the cursor, or
none (section 4.7). The **hover feature**: the definition of the feature under the cursor's ground point P, or none
(section 4.7, "The cursor's ground point": made with P in every input pass, wherever the mouse is and in every order
mode). The snapshot below holds its definition, so two features of one definition are no change.

**The change test.** Each frame with a view the module makes a **snapshot**: the hovered button, the hover unit's
id, the hover feature, and, when there is a hover unit:

- its `health`, its `killCount` and the name of its first order (`orderKind` by the table of order names below: the kind of
  the first row of its first order list, never of its second list; `orderKind` 0, `Ready`, also when that list is empty). The names are compared as texts, so a change between two kinds
  with the same name (such as 12 and 25, both `Nanolathing`) is no change (QP8);
- for each of its three weapon slots k (0 to 2), the slot's reload timer `ViewUnitMore.weapons[k].reload` when the
  slot's weapon has a reload time above 30 ticks and bit 0x2 of `ViewUnitMore.weapons[k].flags` (as the view gives it)
  is set, else −1 (both given for a unit of any owner). Slot k's weapon is the one the unit's FBI names in
  `Weapon1`, `Weapon2` and `Weapon3` for k = 0, 1, 2 (a weapon TDF section of that name, compared without regard to
  case); its reload time in ticks is its `reloadtime` (seconds) times 30, truncated (the value read as the nearest
  double, multiplied by 30 in double precision). A slot whose FBI key is absent or names no weapon has bit 0x2 clear;
- its `metalMake`, `metalUse`, `energyMake` and `energyUse`, compared by their bits;
- when its `owner` is the viewer, the target of its first order (`ViewOrder.target` of the order at `firstOrder`, an id plus one, 0 for none; every order kind, whatever `ViewUnit.orderTarget` holds, which is the field of bit 0x8 of the order's flags and is 0 for a structure under construction) and that target's `health`, else none.

The view gives `killCount`, `orderKind` and the four resource values for a unit of any owner.

When the snapshot equals the module's last snapshot, nothing of the bottom panel is drawn in this frame. Otherwise
the snapshot becomes the last snapshot and the whole panel is drawn, even when its items come out the same as the
last time. The last snapshot is kept across a match load. On the first frame with a view after the module starts,
the panel is drawn (frame 4 of every stored scenario).

**Items**, in this order, with S the viewer's side; texts are in the panel font and in palette index 83 unless said:

1. The tiles: `PANELBOT` frame 0 of S at (x, H − 32), x from 129 growing by the frame's width while x is below W.
2. The first case that holds of these:

**A hovered button.** When a unit type has the button's name (case not counted) and the name is not `CORBUILD`
(case not counted either):
the text `<Name>  M:<m> E:<e>` (two spaces before `M:`) at `NAME` (x1, y1 + yOffset), with the type's `Name`, and
m and e its `buildcostmetal` and `buildcostenergy` truncated, as `%d`; then the type's `Description` at
`DESCRIPTION`. Otherwise nothing more. In both cases the unit and the feature are not drawn. A hovered gadget of any kind
counts, one with no name too (the end button of a slider has none): it names no unit type, so nothing more is drawn and the
hover feature is hidden (`ui-held-timers`: the pointer reaches 488 247 in frame 223, whose pass sets the hover to the end button of the
share dialog's `METAL` slider, so the draw of frame 224 is the tile alone and the `Node` text of the feature under the pointer is not
drawn; frame 226, the pointer at 488 300 on `SHARUNIT`, which is no unit type: the tile alone). `ui-build-menu`,
frame 24: `Peewee  M:53 E:697` at 132 452 and `Infantry Kbot` at 132 465; frame 44: `Construction KBot  M:120 E:2410`
and `Tech Level 1`. `ui-download-pages`, frame 34 (pointer on `ARMWAR` since tick 30): `Warrior  M:196 E:2236` at 132 452
and `Medium Infantry Kbot` at 132 465; frame 36, the page closed and opened again: the hover is none and the panel is the hover
unit's (the lab); frame 37, the update having set the hover again: `Warrior  M:196 E:2236` once more; frame 44 (pointer on
`ARMFLEA` since tick 40): `Flea  M:44 E:712` and `Fast Light Scout Kbot`.

**A hover unit that is dead**, that is, not in `units` (`kit:docs/view.md`, "Units": a living unit has its row whether the viewer sees it
or not): nothing more, so the panel is its tile alone. The draw (section 4.1, step 5) comes before the frame's input pass (step 6), so the
hover unit is still the dead unit in the draw of the first frame whose view lacks it; the pass of that frame then sets the hover unit
to none, the pointer being on the battle view and the unit not in the visible list (section 4.7, "The hover unit"). A hover unit
missing from `units` counts as different from the last snapshot, which had its row, so that draw happens; the next frame's snapshot, with
no hover unit, differs from it too, and the panel is drawn again, bare. `ui-debug-keys`: the pointer stays at 294 290 from tick 50 over
the enemy unit 252; frame 54 draws its panel (`Attacking`, the four rates as `+0.0 +0 -0.0 -0`); frame 55 draws none; unit 252 is not in
`units` from frame 56 (tick 53) on; frames 56 and 57 each draw the tile alone (`sprite screen 129 448 640 480
anims/armint.gaf:PANELBOT:0 129 415`, 7 interface items in each), frame 56 with `cursorattack` as the mode of the frame before and frame 57
with `cursormove`, which the pass of frame 56 set; frame 58 draws none. (Unrecorded: a dead hover unit that the pass leaves in place, as in
order mode 14 or with the pointer off the battle view and the minimap.)

**A hover unit in `units` with `VIEW_RELATION_UNSEEN`**: the text `S: Unidentified object` when the blip's `VIEW_BLIP_SONAR` is set, else
`R: Unidentified object`, centred at `UNITNAME`.x1, y1 + yOffset; nothing more. (Unrecorded)

**A hover unit in `units`** (without `VIEW_RELATION_UNSEEN`):

1. The title, centred at `UNITNAME`: in game type 3 (`PlayerView.gameType`), when the type has `showplayername=1` or
   `commander=1`, the owner's player name, `PlayerView.playerNames[owner]`; otherwise the type's `Name`. `ui-build-menu`,
   frame 14: `Kbot Lab` at 220 452 (width 50).
2. When the owner is the viewer or the type has no `hidedamage=1`: the bar of `DAMAGEBAR` for `health` out of the
   type's `maxdamage` (below).
3. The owner's logo in `LOGO2`: the logo item of the rectangle (132, 455 + yOffset, 152, 475 + yOffset) (the definition under "A **logo** of player p"), which is the item for 132 455 152 475 when yOffset is 0, as at 640 by 480, and `quad screen 132 1175 153 1196 textures/logos.gaf:32xlogos:0 132,1175 152,1175 152,1195 132,1195 0,0,32,0,32,32,0,32` at 1600 by 1200 (`screen-hover-1600`, frame 24, section 4.11).
4. When the owner is the viewer, or in debug mode:
   - in colour 10: `+` and `metalMake` as `%.1f` at `UNITMETALMAKE`; `+` and `energyMake` as `%.0f` at
     `UNITENERGYMAKE`;
   - in colour 12: `-` and `metalUse` as `%.1f` at `UNITMETALUSE`; `-` and `energyUse` as `%.0f` at
     `UNITENERGYUSE`;
     where a value not above 0 (a negative zero and a NaN included) is printed as 0. `ui-antinuke-range`, frame
     3610: `+0.0`, `+0`, `-1.0`, `-84`; `ui-debug-keys`, frame 54 (an enemy in debug mode): `+0.0 +0 -0.0 -0`;
   - when bit 0x80000000 of the unit's `flags` is set and `killCount` is not 0, in colour 15 at
     (`DAMAGEBAR`.x1, `DAMAGEBAR`.y2 + yOffset + 2): `<n> kill` when n is 1, `<n> kills` when n is 2 to 4, and
     `<n> kills - Veteran` when n is above 4 (Unrecorded);
   - the order's name, translated, centred at `MISSIONTEXT`: the status text of the kind `orderKind` in the order
     type table (`specs/orders.md`, "The order type table", its `value` column; the kinds are numbered in the order
     of their names compared without regard to case, kind 0 being the unnamed `Ready`). By kind: 0, 22 `Ready`; 1
     `Activate`; 2 `Airstrike`; 3, 4, 5 `Engaging target`; 6, 7, 8, 10 `Attacking`; 9 `Annihilating`; 11 `Being
     transported`; 12, 13, 23, 25, 51, 54 `Nanolathing`; 14 `Capturing`; 15 `Decloaking`; 16 `Cloaking`; 17
     `Deactivate`; 18, 49 `Guarding`; 19 `Under construction`; 20, 57 `Loading`; 21, 65 `Unloading`; 24 `Unit is
     available`; 26, 55 `Moving`; 27 `Paralyzed`; 28 `Parking`; 29, 56 `Patrolling`; 30, 31 `Ready with orders`; 32,
     33, 58, 59 `Reclaiming`; 34, 60 `Repair patrol`; 35, 36, 40, 61 `Repairing`; 37 `Resurrecting`; 38, 39 `SELF
     DESTRUCT ENGAGED`; 41, 42, 64 `Standby`; 43, 44 `Acknowledged`; 45 `Stopping`; 46 `Suppressing fire`; 47
     `Teleporting`; 48 `Evading`; 50 `Under repair`; 52 `Seeking to land`; 53 `Landing`; 62 `Seeking to attack`; 63
     `Seeking to guard`; 66 `Waiting`; 67 `Waiting for attack`. `ui-build-menu`, frame 14: kind 0, `Ready` at 368 449;
     `ui-scroll-groups`, frames 34 and 84: kinds 41 and 12, `Standby`, `Nanolathing`; `view-overlays`, frame 124: kind
     56, `Patrolling`; `ui-debug-keys`, frame 54: kind 6, `Attacking`.
5. When `weaponBuild` is not 0: if the owner is not the viewer, nothing more; else `Weapon` centred at
   `UNITNAME2` and the bar of `DAMAGEBAR2` for `weaponBuild` out of 100, and nothing more. (Unrecorded)
6. When the unit's first order has a target (item 6 of the snapshot, read from the order table as the snapshot says, for the viewer's own units only; `screen-hover-1600` frame 74: the plant, first order kind 19, `ViewUnit.orderTarget` 0, `ViewOrder.target` the builder plus one, draws the row for its builder `Construction%20KBot` and the builder's bar): if the target is not in `units`, or is in it with `VIEW_RELATION_UNSEEN`, or is dead, nothing more; else the target
   type's `Name` centred at `UNITNAME2`, then, when the target's owner is the viewer or its type has no
   `hidedamage=1`, the bar of `DAMAGEBAR2` for its `health` out of its `maxdamage`. `ui-scroll-groups`, frame 90:
   `Peewee` at 536 452.

**yOffset in this panel.** Besides the items above that state it, these are placed at the table's y plus yOffset, the x never moving: the title (`UNITNAME`), the four figures, the order's name (`MISSIONTEXT`), `Weapon` and the target's name (`UNITNAME2`), a hovered button's `DESCRIPTION` and a hover feature's `NAME`. (Recorded at a nonzero yOffset, section 4.11: the title, the four figures and the order's name in `screen-hover-1600` and `screen-panels-1024`, the target's name in `screen-hover-1600`, a hovered button's `DESCRIPTION` in `screen-panels-1024` frames 24 and 26 (`Infantry Kbot` at 132 753) and the hover feature's name in frame 4 of the five (`Metal` at 132 1172 at 1600 by 1200 and at 132 740 at 1024 by 768, which is 452 plus yOffset). Unrecorded: `Weapon` at a nonzero yOffset.)

**A hover feature**, when its type has no `nodisplayinfo=1` or in debug mode: the name is the type's `description`
(in debug mode, the type's section name). When the type has `indestructible=1` the text is the name; otherwise it
is the name, a space, then ` M:<m>` when `metal` is not 0 and ` E:<e>` when `energy` is not 0 (each truncated, as
`%d`). The text is at `NAME`, plus yOffset (above). The feature is named whatever the viewer's sight. `combat-deaths`, frame 4: `Metal`
at 132 452.

**Nothing**: only the tiles. `combat-deaths`, frame 5.

**The bar** of a rectangle (x1, y1, x2, y2) for v out of m: v is clamped to 0 and m; r = x1 + (x2 − x1) × v ÷ m,
the division rounding toward zero. It is filled from (x1, y1 + yOffset) to (r, y2 + yOffset) in colour 10,
then, when r is not x2, from (r + 1, y1 + yOffset) to (x2, y2 + yOffset) in colour 4. `ui-build-menu`,
frame 14: `fill screen 200 463 291 466 233`; `ui-scroll-groups`, frame 90: `fill screen 510 463 511 466 233` and
`fill screen 511 463 601 466 213`.

**The debug panel.** While debug mode and debug info are both on (F11 turns debug mode on when debug keys are
allowed; then `i`, a debug key, turns debug info on: section 4.7, "The debug keys"), the debug panel is drawn in place of
the bottom panel. It is drawn in every frame with a view and has no change test. It leaves the last snapshot as it was,
so after debug info turns off the bottom panel is drawn again only when its snapshot differs from that one. The debug
panel holds the bottom panel's tiles, then these texts in the font `comix`, fore 83 and back and key the key colour
(254, as the bottom panel's texts), with y1 = H − 15 (H − 1 less the height of `comix`, 14) and y2 = y1 − 16, each
number as `%d` and each text ending in a line feed that is part of its string (`%0A` in the list, its glyph counted in
the width):

1. `PFSTATE <a>, PFABLE <b>` at (130, y1);
2. when there is a hover unit, `MOVEORD: <m> FIREORD: <f>` at (264, y1): its `moveOrder` and `fireOrder`;
3. `DELTATIME: <d>` at (400, y1): the ticks one frame runs, the `steps` of a frame with ticks, in a paused frame too;
4. `GAMETIME: <t>` at (520, y1), t the frame's tick;
5. `X: <sx>  Y: <sy>` (two spaces) at (130, y2): the scroll;
6. `UNITS <u>\<v>` at (264, y2): u the number of live units that the frame's last tick stepped, of every player that
   takes part in the match, and v the number of units in the visible list (section 4.7, "The visible list");
7. `PACKETS: <p1> <p2> <p3>` at (400, y2): the network messages counted for players 1, 2 and 3;
8. `XYH: <cx> <cz> <ch>` at (520, y2): PX ÷ 16 and PZ ÷ 16 rounded down (the cell of the cursor's ground point,
   section 4.7) and that cell's height in `maps/<map>.tnt` (section 4.2, "Files").

The kit gives neither a, b (the reference's display device), u, nor p1 to p3, nor m and f for a hover unit that is
not the viewer's (the view gives 0): the module prints 0 for each (decided in ozgb/byte-tactics-moddable#1632). No stored
scenario turns debug info on (`display-debug-overlay`, `ui-debug-keys` and `view-overlays` press F11, but none types
`i` in debug mode), so no stored run draws this panel. (Unrecorded)

#### The score panel

In game types 2 and 3, in every frame with a view: in the battle spec's stage 19, after the placement box or drag box
and before the status panel, with the whole screen as the clip, so every item of the panel is judged in `interface`
whatever its area (section 2, "The clip decides the scope"); the clip goes back to the battle view after it,
whether or not the panel draws (the battle spec's 4.A.2 "The order of the items of a battle frame"). The status panel that also slides on Space (`LIGHTBAR`,
`Game Time`, `Total Units`, `Game Speed`) is the battle spec's (its 4.A.8 "Hit point bars, group digits and the other stage items", stage 20).

**State**: the **slide** s, from 0 to 125, 0 at a match load; a **kill flash** and a **loss flash** for each player,
0 at a match load; the **flash mark**, 0 when the module starts; and each player's **panel rank** (below). A
`SIM_EVENT_SCORE_FLASH`
(`kit:docs/sim-events.md`) that comes while the score option (section 4.7, code 229) is on sets the killer's kill flash
and the loser's loss flash to 30; while the option is off it changes nothing.

A player's **panel rank** is `players[].rank` of the view in each frame with `steps` above 0 (the first frame with a
view of a match is one), whether or not the panel draws; a frame with `steps` 0 leaves it as it was. Step 3 reads and
moves the panel ranks. So after a frame whose panel closed a gap, a frame with `steps` 0 draws the players at their new
places and sends nothing again, though its view still holds the old ranks. A gap that step 3 leaves in one frame (two
places side by side that nobody holds) is worked on again the next time step 3 runs, which sends the command again, in a
frame with `steps` 0 too (Unrecorded: `ui-score-panel` closes its one gap in frame 153, and its frames 150 to 157 all have `steps`
1). Nothing of the panel ranks is kept past a match.

1. The **flash clock** counts thirtieths of a second. The **decay step** runs once in each frame that has a view (frames 1 to
   3 of a match, which have none, do not run it; the mark is not reset at a match load, so it carries over from an earlier
   match of the session (Unrecorded)), before the panel is drawn and whether or not the panel is wanted: when the flash mark is below
   the flash clock, the flash mark becomes the flash clock plus 1, and every flash above 0 drops by 2 (not below 0). It
   runs whatever the frame's steps, so the flashes also fade while the game is paused (QP9). The flash clock is the frame
   clock of a test-mode run (`kit:docs/display-log.md`, "Three timers of the interface"): 33 × (f − 1) × 30 ÷ 1000 for frame f,
   rounding down, so a flash's value in a given frame is the same in every run. The mark is compared to that clock, not to a
   count of steps: from the mark 0 of the module's start the first decay step is in frame 4 (clock 2: the mark becomes 3),
   then the clock rises by 0.99 a frame, so the steps are in frames 4, 6, 8, ..., 100, then, the clock being f - 2 up to frame
   101 and f - 3 after it, one gap of three frames to 103, 105, ... and so on every second frame (frames 131, 133, 135, 137,
   ... 163, 165 are step frames; the next gap of three is from frame 201 to 204). A decay step run from frame 1 would give 28 or 30 in frame 136 (by the order of the event and the step), 28 or 30 in frame 137 and 26 or 28 in frame 138, not 30, 28 and 28,
   and the stored values need the first step in frame 4. `ui-held-timers`: the `SIM_EVENT_SCORE_FLASH` of tick 133
   (arguments 0 and 1, in frame 136) sets the kill flash of player 0 and the loss flash of player 1 to 30; the digits `1`
   of player 0's kills (at 524 68) and of player 1's losses (at 626 108) are drawn as `sprite_lit` with the flash as the
   light row, 30 in frame 136, then 28 in frames 137 and 138, 26 in 139 and 140, and so on, two less at every second frame,
   to 2 in frames 163 and 164; from frame 165 they are drawn as `sprite` (the flash is 0). The two flashes are equal in
   every frame, and the stored frames do not tell whether the frame's decay comes before or after the event that sets 30
   (frame 136 is not a step frame, so both orders give these values; the steps of frames 137, 139, ..., 163 give 28, 26, ...,
   2 and the step of frame 165 gives 0). The panel of `ui-score-panel` holds no flash above 0: its `SIM_EVENT_SCORE_FLASH` of
   tick 117 (arguments 0 and 2, in frame 120) comes with the option off and changes nothing, and that of tick 150
   (arguments 1 and 1) sets only the flashes of player 1, who is defeated and not drawn.
2. The panel is **wanted** while the score option is on, or while the Space key is held (section 4.1, "Held keys": the
   frame's own events count) and the focus (section 4.3) is not a text input. The slide steps once in every frame, with
   no clock. While it is not wanted: at s 0 nothing is drawn; else, at s 125 the interface sound `Panel` (logged `PANEL`) is asked,
   s drops by s ÷ 4 (rounding down, at least 1), and when it reaches 0 or less it becomes 0 and `Options` is asked.
   While it is wanted and s is below 125: at s 0 `Panel` is asked, s grows by (125 − s) ÷ 4 (rounding down, at least
   1), and at 125 or more it becomes 125 and `Options` is asked.
3. This step runs when s is above 0 after step 2, and in the frame whose step 2 brought s to 0, where nothing of it
   shows but the places move and the command is sent as in any frame (Unrecorded: no gap is open in such a frame). That
   frame is the one case where `PLAYERS_COMPACT_RANKS` is sent though the panel draws nothing: `kit:docs/commands.md`,
   section 8, words its sender as the score panel "on a frame it draws", and for this frame this step is the rule.
   With L = W − s (W the screen's width, 640 in every stored scenario but five, section 4.11: "Words used in this part" above): `fade screen` of (L, 32, L + 125, 40 × n + 46) at level −24, n the number of rows of the view's `players`
   with `active` not 0 and `type` 1, 2 or 3 (the players the match started with: a defeated player and one in watch mode
   count, an open slot does not; a player who leaves a multiplayer game stops being active and n drops, Unrecorded).
   `view-speed` and `view-overlays`: rows 0 and 1, n = 2. The headings are the translation lookups (section 4.2) of
   the keys `Kills` and `Losses`: `Kills` at (L + 2, 32) and `Losses` with its right edge at L + 123, y 32. Then from
   y = 47, for each place i from 0 below n, the counted player whose panel rank is i: a **counted player** is active, of
   type 1, 2 or 3, not defeated (`unitCount` 0 with `unitsCreated` not 0) and not in watch mode (section 2, "What the
   interface reads"). For that player:
   when it is the controller, two `fade` items of (L + 4, y − 1, L + 121, y + 38) at levels 31 then 20; its logo
   as a quad onto (L + 7, y + 1), (L + 119, y + 1), (L + 119, y + 37), (L + 7, y + 37) from the frame's corners
   1,1 to w−1,h−1; its name (`PlayerView.playerNames`) at (L + 9, y + 6); its kills (`commanderKills` when
   `commanderDeath` is 2, else `kills`) as `%d` at (L + 9, y + 21) with its kill flash; its losses
   (`commanderLosses` or `losses`) with its right edge at L + 117, y + 21, with its loss flash; then y grows by 40.
   When no counted player holds place i (a defeated player's place, for one), every counted player above i moves
   down one place at once, and the places go on from i + 1: the player moved down into place i is not drawn in this
   frame, and the panel's height stays 40 × n + 46. When step 3 of a frame moved at least one counted player down
   a place, the module sends `PLAYERS_COMPACT_RANKS` after the panel (`kit:docs/view.md`, "Players, economy and score"); a
   place that nobody holds with no counted player above it moves nobody and sends nothing. `ui-score-panel`: frame 153
   (tick 150, player 1 defeated at place 1) draws only player 0's row, from frame 154 player 2 is drawn at place 1, and
   the command is sent once, in frame 153, and its stored command log has `151 PLAYERS_COMPACT_RANKS unit -`, the only
   command of the run (the stamp is that of the tick after the frame's, as for every command: `kit:docs/commands.md`, section 8,
   "The score panel"). Every text of the panel
   (the headings, the names and the numbers) is drawn as section 4.3.2, "Drawing a string", in the current GAF font
   with the width limit 119 (the panel's 125 minus 6), so a longer name is cut; the light row is the kill flash for
   the kills, the loss flash for the losses and 0 for the others. Widths for the right edges are that font's.

Stored: `view-speed` (game type 2, Space held from tick 15, frame 18, to tick 70, frame 73) and `view-overlays` (Space
held from tick 466, frame 474, to the list's last frame 485). In `view-speed` the `fade` at level −24 has L = 609, 586,
569, 556, 546, 539, 533, 529, 526, 524, 522, 521, 520, 519, 518, 517, 516 in frames 18 to 34 (s = 640 − L)
and 515 (s 125) from frame 35 (tick 32) on. Each frame has the
headings, then two rows: the controller's with its two `fade` items, then the other player's. The slide down after
tick 70 comes after the stored list's last frame (72), so only the digests of `scopes.txt` judge it.
`ui-score-panel` has the score option on from the code of F4 of tick 125 to that of tick 180, with no Space: the panel
is drawn in frames 129 to 200. s is 31, 54, 71, 84, 94, 101, 107, 111, 114 and 116 in frames 129 to 138, rises by 1 a
frame from 118 in frame 139 to 124 in frame 145, and is 125 from frame 146 (tick 143) to frame 183. It is then 94, 71,
54, 41, 31, 24, 18, 14, 11, 9 and 7 in frames 184 to 194, falls by 1 a frame from 6 in frame 195 to 1 in frame 200, and
is 0, nothing drawn, in frame 201.

The sounds. The panel's `Panel` and `Options` above are the sound spec's rows for the score panel. The battle spec's
status panel (its 4.A.8 "Hit point bars, group digits and the other stage items") asks its own on the same held Space, after this panel's, in the same draw. Each is stamped
with the frame's tick, in that frame's own sound column. `view-speed`'s log:
- `PANEL` twice at tick 15: this panel at s 0, then the status panel;
- `OPTIONS` at 24: the status panel fully up;
- `OPTIONS` at 32: this panel at 125;
- `PANEL` twice at 70: this panel at s 125, then the status panel;
- `OPTIONS` at 79: the status panel fully down. This panel is then at s 9, and the run ends before it reaches 0.

Space is a held state that counts in the frame that lists its press, so its `PANEL` has the tick of the press (15) and that of the
release (70). F4 is a key code (29 of section 4.7): the press makes it, step 4 of the next frame handles it, and the draw of that
frame, which follows, starts the slide, so the `PANEL` has the tick after the press; the release makes no code. The tick after the
press is also the tick of the release in the stored scripts, which release a tick after the press, and it is not the release that
asks. After the step that asks `PANEL` this panel takes 17 further steps to reach 125 or 0 (the values of s above), so its `OPTIONS` is 17
ticks after the `PANEL`; the status panel's slide has ten steps (the battle spec's 4.A.8), nine after the one that asks `PANEL`, so its
`OPTIONS` is 9 ticks after its `PANEL`.

`ui-score-panel`'s log has this panel's own: `PANEL` at 126, `OPTIONS` at 143, `PANEL` at 181 and `OPTIONS` at 198 (F4 pressed at
ticks 125 and 180, in the records of frames 128 and 183; the `PANEL`s are in frames 129 and 184, the `OPTIONS` in frames 146 and 201).
`ui-held-timers` (game type 3, ten players on Lava Run) presses F4 at tick 5 (frame 8's record) and releases it at 6: frame 9
(tick 6) draws the panel at s 31 and asks `PANEL` (`6 play PANEL`), and the panel is at 125 in frame 26 (tick 23), `23 play OPTIONS`;
the option stays on, so the panel makes no other sound in the run, whose next `OPTIONS` (tick 268) is the share dialog's `OK` (section 4.8.6).

In `view-overlays`, Space goes up at tick 478 before this panel reaches 125, so the `PANEL` of that tick is the status
panel's alone. Space held while a text input has the focus is not stored (Unrecorded).

#### Items over the battle view

The items drawn with the battle view as the clip are `battle` scope, and the battle spec states them and their order
(its 4.A.2 "The order of the items of a battle frame", stages 15 to 24): the hit-point bars and group digits, the status panel, the network statistics, the
message log, the debug text, the paused picture, the victory and defeat banners, the clock and the lag hourglass
(its 4.A.7 "The message log" to 4.A.9 "The debug text"). This part gives them the state they test: the health-bars option (the keys `!` `#` `*` `` ` ``
`~`, section 4.7), Space held and whether a text field has the focus (section 4.3.10), debug mode and debug info
(section 4.7), the pause (section 4.8.1), the open dialogs, the message log's options and the options menu's speed
requests and restores (section 4.8.3; the whole list is section 4.9).

### 4.6 The minimap

The minimap is the picture of the whole map in the top left corner of the screen. Its items are all judged in the
`interface` scope, and the battle spec states them, as the part of the same module that keeps the camera: the three
targets `RADAR PICTURE`, `RADAR MAPPED` and `RADAR FINAL`, the geometry (`posX`, `posY`, `rw`, `rh`), the pictures each
radar snapshot draws, the blink, the load's pictures, the screen copy and the view's rectangle (`blit screen 0 36 126
89 RADAR%20FINAL 0 36` and the `outline` in colour 14 on The Pass), and the hot spots (the battle spec's 4.E.9 "The minimap: events, snapshots, geometry and targets" to
4.E.14 "The load's events: the frame before the first view"). A unit record's `radlogohigh` and range rings test this part's hover unit and selection (section 4.7, as they
stand when the snapshot is drawn). This part adds only what the battle spec leaves to the interface.

**The minimap rectangle** is the picture's own, from (`posX`, `posY`) to (`posX + rw − 1`, `posY + rh − 1`), both
corners included (the battle spec's 4.E.9 "The minimap: events, snapshots, geometry and targets"): (0, 36) to (125, 88) on The Pass. **The mouse is on the minimap** when the
position of the latest input pass's mouse event is in that rectangle and no box selection is being dragged (section
4.7).

**The ground point under the mouse** on the minimap is the battle spec's 4.E.8 "The ground under the pointer", first case. An order given by a click
on the minimap goes to that point: `ui-left-click-orders`, `m` at tick 60, then a left press at 64 64 at tick 62,
gives the command at tick 63, `ORDERS_GROUP_COMMAND ... mode 2 ...` with x whole part 1804 and z whole part 794.

**The minimap drag** (which press starts it, the centring on the mouse and the release that ends it) is the battle
spec's 4.E.6 "Input: what moves the camera". This part gives it the tests that spec leaves to the interface: the order mode (section 4.7: a drag
starts only in the default mode 1), whether a box is in progress, and the two rectangles. The frame that starts a
drag sets the cursor mode to 19 (section 4.7, "The cursor modes and pictures").

**The hover from the minimap.** When the mouse is outside the battle view and on the minimap, the hover unit (section
4.7) is decided by the hot spots of the last units snapshot (the battle spec's 4.E.13 "The items on the screen: the picture and the view rectangle", its paragraph "The hot spots"):

- the record whose hot spot is nearest to the mouse, with the squared distance below 4;
- among equal distances, the first in the snapshot's order;
- none when no hot spot is that near.

(Unrecorded: every stored `radlogohigh` comes from a hover over the battle view.)

**The options menu's opening.** In the frames of the options menu's opening animation (section 4.8.3), which have no
tick, the screen copy and the view's rectangle of the battle spec's 4.E.13 "The items on the screen: the picture and the view rectangle" are made again, right after `PANELBOT`,
with the scroll as the frame draws it: `ui-dialogs`, frames 34 to 36, hold the `blit` and the `outline` but no
composition.

### 4.7 Selection, the cursor and the keys

Words used in this part (with those of section 4.1). The game types are those of `kit:docs/sim-events.md`, Terms.

- **The battle view** is the screen rectangle from (128, 32) to (639, 447), both corners included; it is 512 pixels
  wide (**VW**) and 416 high (**VH**) at 640 by 480, and from (128, 32) to (W - 1, H - 33), `W - 128` by `H - 64`, at another size (section 4.11).
- **The scroll** (sx, sz) is the camera's (the battle spec's `scrollX`, `scrollY`, 4.E.1 "The camera: state and the world to screen mapping"), as the `Scroll` record
  gives it.
- **A unit** is an entry of the view's `units`; "unit i" is the unit whose `id` is i. Its position (x, y, z) is 16.16;
  its whole position (ux, uy, uz) is each shifted right by 16 with the sign kept. **Its type** is the unit definition
  its `unitDefIndex` names (`kit:docs/view.md`, "Loaded data"), read from its FBI file.
- **An own selectable unit** is a unit with `VIEW_RELATION_CONTROLLED` and `VIEW_RELATION_SELECTABLE` set.
- **An unseen unit** is a unit whose `relation` has `VIEW_RELATION_UNSEEN` (`kit:docs/view.md`, "The controller's units"): while
  the controller is not the viewer, a live unit of the controller's that the viewer does not see. It has a row in `units`
  and no pieces. It is an own selectable unit like any other of the controller's, so the box selection, the category keys,
  the control groups and the orders reach it, and so does the side panel and the build menu of a selected one. It is not
  in the visible list (section 4.7, "The visible list"), so the hover unit never is one, a click does not find it and
  Ctrl+S (code 188) passes over it. Selecting a unit while the controller is not the viewer queues no select speech
  (Unrecorded: no stored selection is made under such a controller).
- **The controller's range** is the slots of the unit table that belong to the controller: first slot F
  (`PlayerView.players[controller].firstUnit`) and M slots (its `unitSlots`). The stored scenarios have F = 1 for
  player 0.
- **The selection** is a set of units the module keeps. **The visit mark** is the battle spec's mark per unit number
  that the key `n` reads (its 4.E.6 "Input: what moves the camera", its paragraph "The focus and follow keys"); this part sets and clears it as below.
- **The order mode** is a number the module keeps: 1 (default) or the mode of an order button of section 4.4,
  selected with the mouse or with its quick key (section 4.4.3, "The order keys") (2 move, 3 attack, 4 special attack, 5 unload, 6 load, 7 guard, 8 repair, 9 patrol, 11 teleport, 12
  reclaim, 13 capture, 14 build site). **Stay in mode** is a mark the module keeps. **Back to default** means: the
  order mode becomes 1, stay in mode is cleared, and the `STOP` button's group status is cleared (section 4.4).
- **Debug keys allowed** is 0 or 1: `PresentationLoad.debugKeys` at the start (1 in `ui-debug-keys` alone, whose scenario
  sets `debug_keys 1`); each `PRESENTATION_INPUT_DEBUG_KEYS` input event sets it to its `a`, 1 set and 0 clear. The event is a
  host event, not key or mouse input: a scenario's `console` line changed bit 0x2 of `uiOptionFlags`, as the cheat code of
  `kit:docs/commands.md`, section 3 ("The cheat code"), does, and it reaches the module in the frame that follows the line's
  tick. The 38 stored events all have `a` 1 and lie in frame 4, the first frame with a view (tick 1; tick 3 in `view-steps`
  and `view-steps-pieces`), but for the one of `frontend-endgame`, in frame 276: `display-debug-overlay`, `view-overlays`
  and 35 more. In eight recordings (`ai-react`, `ai-squads`, `los-radar-cloak`, `ui-held-timers`, `ui-score-panel`,
  `view-bars-builds`, `view-follow-held-shot` and `view-overlays`) frame 4 holds this event and a `PRESENTATION_INPUT_INTERFACE_TYPE` event, in
  either order; the two set unrelated state. A `PRESENTATION_INPUT_DEBUG_KEYS` with `a` 0 (Unrecorded) turns the permission
  off, and a key event of the frame that holds an event is Unrecorded too.
- **The interface type** is 0 or 1: `PresentationLoad.interfaceType` at the start; each `PRESENTATION_INPUT_INTERFACE_TYPE`
  input event (a scenario's `+iface` console line) sets it to its `a` (as the battle spec's 4.E.6 "Input: what moves the camera" says when it takes
  effect), and the options panel's `LEFTCLICK` sets it (section 4.8.3). It is 0 at the start of all 137 recordings, and
  26 of their scenarios have a `+iface` line: `ui-debug-keys`, `ui-dialogs` and `ui-left-click-orders` set 0, and 23 set 1
  (`ai-react`, `ai-squads`, `los-radar-cloak`, `save-camera`, `ui-build-menu`, `ui-build-place`, `ui-click-select`,
  `ui-drag-select`, `ui-groups`, `ui-held-timers`, `ui-keys`, `ui-message-keys`, `ui-right-click`, `ui-score-panel`,
  `ui-scroll-groups`, `ui-share-chat`, `ui-view-place`, `view-bars-builds`, `view-fog-edges`, `view-follow-held-shot`,
  `view-follow-structure`, `view-overlays` and `view-speed`); the other 111 stay at 0. Each of the 26 has one such line, at tick 1 but for `view-fog-edges`, whose line is at tick 35 (frame 38: its interface type is 0 until then).
- **Truncate**: drop the fraction, toward zero. **Floor shift**: shift right with the sign kept (rounds down).
- **The ref of unit i** is as section 2 says.

#### Which mouse event

The module keeps a **mouse queue** and the **current mouse event**, the battle spec's button queue and current mouse
event (its 4.E.6 "Input: what moves the camera", the paragraph "The mouse events"): the queue holds the button events
(presses and releases of either button), oldest first, kept from frame to frame, at most 19, and a button event that
comes while 19 wait is dropped; the current mouse event is the last move input, with its position and what it holds (the
buttons, Ctrl and Shift), and no button event changes it. In each input pass the update (section 4.3.13, step 2) takes
the event
at the head of the queue or leaves it. Then the battle view handles one mouse event:

- the update took none: the event at the head, which leaves the queue; with the queue empty, the current mouse event, a
  **move**;
- the update took an event E, and the event now at the head is of the same kind as E (both left presses, say): that
  event, which leaves the queue;
- otherwise, when E is a release: E itself;
- otherwise: the event now at the head, which stays in the queue (the update and the battle view see it again in the
  next pass), or the current mouse event when the queue is empty.

So every input pass (section 4.1) handles exactly one event, and a held box or a minimap drag follows (mx, my) pass
by pass. A button
event that neither the update nor the battle view takes is not dropped: it waits in the queue and is handled in a later
pass, one event a pass. An event's **time** is the tick that the first pass to see it reads (section 4.1, "Input
passes"); the current mouse event has the time of its move. In every stored pass the queue holds at most one event, so only the first
case and the last two with an empty queue occur (`ui-dialogs`, frame 123: the update takes the press on `Yes` and the
battle view handles the current mouse event, at 312 255); the second case, and the last two with an event left at the head, are
Unrecorded.

#### The cursor's ground point

**The cursor's ground point** P is the cursor's world point of the battle spec's 4.E.8 "The ground under the pointer",
made once in each input pass from the pass's mouse event, first in the battle view's handling, with the scroll that
the pass reads (section 4.1: in step 6 as steps 1 to 5 of the frame leave it, before step 1 as the frame before left
it): in 16.16, x = the battle spec's world x (a whole number) × 65536, z the 16.16 world z of its search
and y = its height × 65536, with whole parts (PX, PY, PZ). On the minimap (section 4.6) it is the point under the minimap position; on
neither the minimap nor the battle view, the ground point under the point of the battle view nearest (mx, my). The
mouse is **on the battle view** when (mx, my) is inside the battle view, and **on either** when it is on the minimap or
on the battle view. **The map's ground height** at (x, z) is the battle spec's `G(x, z)` (its area A).

**The hover feature** is the definition (`featureIndex`) of the feature under P ("The order cursor of one unit"
below), or none when no feature is under P. It is made right after P, in every input pass, wherever the mouse
is and in every order mode, 14 included (unlike the hover unit). When the module starts it is the feature definition of
index 0, and a match load does not change it. Nothing else changes it: no `console` line of a scenario does (a console command runs with a cursor point, a cell and a
feature of its own, and the hover state is put back when it returns: `kit:docs/commands.md`, section 3, "The cursor"). So the
first frame with a view (frame 4), whose draw comes before its
step 6, shows that definition, in every stored list with a view, `console` line or none (but for `ui-held-timers`, on Lava Run, whose frame 4
draws no text there): `combat-deaths`, frame 4, `Metal` at
132 452 (`Thermal%20Vent` on the map of `view-acid-plants`, `Glyph` on those of `view-mars-burn` and `view-steps`). In frame 5 it is none (the pointer at
0 0 puts P at the battle view's top left corner, on no feature), and the bottom panel shows only its tiles. A later
`console` line that puts a feature on cell (40, 16) (`view-fog-edges`, `console-features`) changes no frame of either.

`ui-keys`, tick 22: the press at 470 310 with the scroll 304 32 gives P = (646, 1, 310) (the `pos` of the command
stamped 23).

#### The visible list

Rebuilt after step 4 of every frame, before the draw, and by the key `n`. A unit is in it, in `id` order, when it is in `units`
with no `VIEW_RELATION_UNSEEN` in its `relation` (the viewer's own units and the others the viewer sees: the battle spec's
4.A.2.1 "The visible list and the unit rows" makes the same list), and its screen box overlaps the battle view (edges
included). With f and g the type's footprint in cells along x and z, and m the highest point of the type's 3DO model
(whole pixels):

```text
left   = ux − 8 f − sx + 128          right  = ux + 8 f − sx + 128
top    = (uz − 8 g − sz) − floor shift(uy + m, 1) + 32
bottom = (uz + 8 g − sz) − floor shift(b, 1) + 32
```

where b = uy, lowered to the height of the unit's map cell (the TNT's height of the cell (floor shift(ux, 4),
floor shift(uz, 4)), not blended) when the unit's `ground` is 0 and that height is below it.

#### The hover unit

Set at the start of the battle view's handling of each input pass, when the mouse is on either and the order mode is
not 14 on the battle view; otherwise it
keeps its value (a stale hover unit is still the target of orders and keys).

- **On the battle view**: among the units of the visible list whose screen hull holds the point (mx, my), the one with
  the smallest pick size; the first in `id` order wins a tie; none gives no hover unit. The **pick size** is
  `((sizeY × 32768) >> 16) + sizeZ`, multiplied by sizeX and shifted right by 16 (64-bit products), where sizeX and
  sizeZ are 16 × the footprint in 16.16 and sizeY the model's height in 16.16.
- **The screen hull**: take the bounding box (lo, hi) of the vertices of the root piece of the type's 3DO model (the
  model with x and z negated, the box starting from 0 0 0, and only when the piece has more than 2 vertices). Its four
  corners at lo.y, (lo.x, lo.z), (hi.x, lo.z), (hi.x, hi.z), (lo.x, hi.z), are each rotated by the unit's angles: (x, y)
  by its bank (`ViewUnit.bank`), then (that y, z) by its pitch, then (that x, that z) by its heading, with the
  16-bit-angle rotation of the battle spec. A rotated
  corner v gives the screen point

```text
X = whole(v.x + x − sx × 65536) + 128
Y = whole(z − sz × 65536 − v.z) − floor shift(whole(v.y + y), 1) + 32
```

  where whole() is the floor shift by 16 taken as a signed 16-bit value. The point (mx, my) is in the hull when, for
  each of the four edges from a corner (ax, ay) to the next one (bx, by) (the fourth corner to the first),
  (by − ay) × (mx − ax) > (bx − ax) × (my − ay) (32-bit products): a point on an edge is outside, and a quadrilateral
  whose corners run the other way round holds no point (Unrecorded: no stored click that selects lies on an edge).
- **On the minimap**: the hot spot nearest to (mx, my) with dx² + dy² < 4 (section 4.6).

#### The cursor modes and pictures

The cursor mode is a number from 1 to 20; each names an entry of `anims/cursors.gaf`:

| Mode | Entry | Mode | Entry |
| --- | --- | --- | --- |
| 1 | `cursorattack` | 11 | `cursorreclamate` |
| 2 | `cursorairstrike` | 12 | `cursorload` |
| 3 | `cursortoofar` | 13 | `cursorunload` |
| 4 | `cursorcapture` | 14 | `cursormove` |
| 5 | `cursordefend` | 15 | `cursorselect` |
| 6 | `cursorrepair` | 16 | `cursorfindsite` |
| 7 | `cursorpatrol` | 17 | `cursorred` |
| 8 | `cursorpickup` | 18 | `cursorgrn` |
| 9 | `cursorteleport` | 19 | `cursornormal` |
| 10 | `cursorrevive` | 20 | `cursorhourglass` |

At the start of the battle view's handling of each input pass: in order mode 14 on the battle view only the site values of section 4.4.7 are made, and the
hover unit and the cursor mode keep their values (`ui-build-place`: `cursornormal` in frames 36, 63 and 85 to 94);
else, when the mouse is on neither, the mode is 19; else the hover unit is set and the mode is **the resolve** with the
order mode, 14 on the minimap included (`ui-view-place`: `cursorfindsite` in frames 84 to 87).
The event's handling below may set it again. The cursor line of the next draw shows it: the next frame's for step 6
(`ui-debug-keys`, frame 54: `cursorattack 294 290`, the commander selected and an enemy under the cursor; frame 57:
`cursormove`), the same frame's for a pass before step 1 (section 4.1, step 5; `ui-dialogs`, frame 31).

**The resolve**: let T be the hover unit and S the selection minus T.

- S empty: 15 when the order mode is 1 and T is an own selectable unit; else 19 (`ui-click-select`, frame 14:
  `cursorselect`).
- Otherwise the smallest **order cursor** of (the order mode, u, T, P) over the units u of S.

#### The order cursor of one unit

For a unit u of type D, a target T (or none) and the ground point P. **Friendly**: T exists and the controller is allied to
T's owner: the `allied` entry of T's owner's row in `players` while the controller is the viewer, its `controllerAllied`
entry while it is not (a player is allied with itself). **Enemy**: T exists and is not friendly.
**Mobile**: `immobile` is 0. **Airborne**: bits 0x3 of the unit's `flags` equal 2 (1 on the ground, 2 in the air),
for every unit. **Top**: uy plus the type's model height. The FBI keys
below are read as integers, 0 when absent.

| Order mode | Result |
| --- | --- |
| 3 attack | `canattack` and D's first weapon (FBI key "weapon1") has `dropped`: 2. Else `canattack`: when u is mobile 1; else with T, 1 when the first weapon reaches T and 3 when not; without T, 3 when the first weapon does not reach P from u's position or has `toairweapon`, else 1. Else 19. |
| 9 patrol | `canpatrol`: 7; else 19. |
| 8 repair | u can repair T: 6; else 19. |
| 7 guard | `canguard`, friendly, and (D has `canfly` or T's type has not): 5; else 19. |
| 12 reclaim | `canreclamate` and the feature under P is reclaimable and in sight: 11; else T exists and u can reclaim T: 11; else 19. |
| 13 capture | `cancapture` and T's owner is not u's: 4; else 19. |
| 6 load | T exists and u can load T: 8 when D has `canfly`, else 12; else 19. |
| 5 unload | `canload`: 13; else 19. |
| 14 build site | D has a build menu (section 4.4) and u is mobile: 16; else 19. |
| 4 special attack | `candgun`: 3 when the owner's stored energy is below the third weapon's (FBI key "weapon3") `energypershot` or its stored metal below its `metalpershot`, else 1; else 19. The stores are the owner's `ViewPlayer.energy` and `metal`, which the view gives for the viewer only. |
| 11 teleport | 9. |
| 2 move | not `canmove`: 19. `canresurrect` and the feature under P is reclaimable and in sight: 10. No T or u not mobile: 14. `cancapture` and enemy: 4. Enemy and u can reclaim T: 11. Friendly and u can repair T: 6. D has `canfly` and T's type has `isairbase`: 13. u can load T: 8 when `canfly`, else 12. `canguard` and friendly: 5. Else 14. |
| 1, interface 1 | T an own selectable unit: 15. Enemy: 17. Friendly: 18. `canresurrect`, then `canreclamate`, with a reclaimable feature under P in sight: 18. Else 19. |
| 1, interface 0 | `canattack` and enemy: the result of mode 3. `canreclamate` and enemy: the result of mode 12. T exists, u can repair T and T's `buildLeft` is not 0: 6. T an own selectable unit: 15. `canresurrect` with a reclaimable feature under P in sight: 10. `canreclamate` with one: 11. Else 14 when `canmove`, 19 when not. |
| any other | 19. |

The rows are tried in their order, and the first that applies gives the result.

- **The feature under P**: the feature of `features` whose anchor cell and footprint (its feature definition's
  `footprintx` and `footprintz`) cover the map cell (truncate(PX / 16), truncate(PZ / 16)). It is **reclaimable** when
  its definition has `reclaimable` 1. It is **in sight** when the sight cell (floor shift of x by 5, floor shift of
  (z − floor shift(y, 1)) by 5, from P's 16.16 parts taken whole) lies inside `gridWidth` by `gridHeight` and its
  `sight`, read in the bits `VIEW_SIGHT_STATE_MASK` (the viewer's sight, whatever the controller's eye), is not
  `VIEW_SIGHT_HIDDEN` (Qi2).
- **Can repair**: T exists; D has `canreclamate`; T's `health` is not T's type's `maxdamage`; T is not airborne; when
  D has `canfly` and not `amphibious`, T's top is at or above `seaLevel`; when D lacks `canfly`, T's top is at or above
  `seaLevel` minus D's `maxwaterdepth`.
- **Can reclaim**: D has `canreclamate`, T is not airborne and T's type lacks `cancapture`.
- **Can load**: T's type lacks `cantbetransported`; D has `canload`; fewer units than D's `transportcapacity` have
  u's id plus one as their `carrier`; T is mobile; T's type's footprint x is at most D's `transportsize`; T is not
  airborne; when D lacks `canfly`, T's type's `minwaterdepth` is below 0; T's y plus T's model height (16.16) is above
  `seaLevel` × 65536; T's `buildLeft` is 0.

The footprint, `maxwaterdepth` and `minwaterdepth` of a type are those of its `movementclass` entry of
`gamedata/moveinfo.tdf`, or of the FBI's own keys of those names when it has no `movementclass`.

**Reach to a unit** (u's weapon W, target T; W's `range` R, default 32767): with dx and dz the differences of the
16.16 x and z of T and u, the **distance test** is `(dx × dx >> 32) + (dz × dz >> 32) ≤ R × R` (64-bit products, each
shifted sum part truncated to 32 bits).

- W has `waterweapon`: no when T's type lacks `floater` and T's uy is above `seaLevel`; no when T's type has
  `canhover` and floor shift(T's model height, 1) + T's uy is above `seaLevel`; else the distance test.
- Otherwise: no when u's top is at or below `seaLevel`, or T's top is at or below it; no when W has `toairweapon` and
  T is not airborne; no when W has `ballistic` and the launch test fails for T's position minus u's; else the distance
  test.

**Reach to a point** (from u's position to P): no when the distance test fails; yes when W has `waterweapon`; no when
u's top is at or below `seaLevel`; no when W has `ballistic` and the launch test fails for P minus u's position; else
yes.

**The launch test** of a difference (dx, dy, dz) in 16.16, with W's speed V = truncate(`weaponvelocity` ×
2184.5333333333333), its angle A = `minbarrelangle` (default −11.25) × π / 180 as a 32-bit float, and the view's
`gravity` g, in double precision:

```text
d = hypot(dx, dz);  D = d²;  s2 = V²;  h2 = dy²;  sum = h2 + D
disc = ((s2 + 2 g dy) s2 + h2 g²) D² − D² g² sum
fails when disc < 0
e = (s2 + g dy) D;  high = (√disc + e) / (2 sum);  low = (e − √disc) / (2 sum)
aH = acos(√high / V) when high > 0, else π/2;  aL = acos(√low / V) when low > 0, else π/2
passes when A < aH ≤ π/4, or else when A < aL ≤ π/4; fails otherwise
```

#### The left button

The battle view handles its event by the first rule that applies:

1. **A minimap drag** is held (section 4.6): the release of the button that started it (right in interface 0, left in
   interface 1) ends it; any other event centres the camera on the mouse (the battle spec's 4.E.6 "Input: what moves the camera").
2. **A mouse scroll** is held: it steps (the battle spec's 4.E.6 "Input: what moves the camera").
3. **A right press**: section 4.7, "The right button".
4. **The order mode is not 1**: a left press is **the click** at once; other events do nothing.
5. **A box is held**: a left release ends it (below); any other event sets the box's end to (PX, PY, PZ).
6. **A left press**: on the battle view, the box starts: its start and end are (PX, PY, PZ), its start time the
   event's time, and the cursor mode is 19. On the minimap: interface 1 starts a minimap drag and sets the mode to 19;
   interface 0 makes **the click** at once.

**The end of a box.** The box ends. When the release's time is less than the start time plus 25, and the start and
the end (the end as the frame before set it) differ by less than 32 in X and in Z, it is **the click**. Otherwise it is
**the box selection**; when that leaves no unit selected, **clear the selection**.

**The click**:

- order mode 14: the build placement of section 4.4;
- cursor mode 15: **select the hover unit**;
- cursor mode 17 or more: in interface 1 with order mode 1, **clear the selection**; else nothing;
- otherwise: **give the order** with the order mode and P. Then, when the event's Shift is held, stay in mode is
  set; else back to default. Every input pass also goes back to default when stay in mode is set and Shift is
  not held.

**The box selection.** The box's two corners on the screen, with the current scroll, are
(X − sx + 128, Z − floor shift(Y, 1) − sz + 32), ordered so that the first is the smaller in each axis. Without Shift,
the selection is cleared first. Every own selectable unit of the controller's range, an unseen unit included, whose point
(ux − sx + 128, uz − sz − floor shift(uy, 1) + 32) is inside the box, edges included, is selected, or toggled with Shift.
Then every unit's visit mark is cleared and the own units of the visible list are marked. When at least one unit lay in
the box, the side panel's refresh is set (an empty box sets none). When the selection then holds
one unit, its select speech is queued (speech kind 1, the sound spec's 4.6 and 4.7, which plays it with `PlayFile` in a
later frame; the sound spec's 4.6 "Queueing a line" queues a line only for a unit of the viewer that is alive and not
dying, so none is queued while the controller is not the viewer: Unrecorded); more than one: the interface sound `SelectMultipleUnits` (section 4.4); none: the box selection reports
no unit. `ui-drag-select`: the box from 300 270 to 430 350 at tick 15 gives `16 select 2,3,4` and
`15 play SelectMultipleUnits`; with Shift, `46 select 2,3,4,5`; an empty box, `75 select -`.

**Select the hover unit**, only when it is an own selectable unit: with Shift, toggle it, and queue its select speech
(as for the box, with the same guard) when it became selected; otherwise clear the selection, mark the own units of the visible list
visited, select it and queue its select speech. `ui-click-select`: `13 select 1`, `23 select 2`, with Shift `34 select 2,3`, the speech
`34 play_file servtny2.WAV`. The clicks released at ticks 12 and 22 queue their lines too and the log has no sound for them: the sound spec's 4.6
plays a line with its sound only when the speech step's tick counter is at least the last speech tick plus 30, and the counters
there are 13 and 23 (the last speech tick is 0 until a line has sounded). `ai-squads` is the same for the clicks released at ticks 24 and 68
(counters 25 and 69; the line of tick 46 sounded at 47) and sounds for the one released at 46 (`47 play_file servtny2.WAV`).
`view-follow-held-shot` is the same for the click released at tick 12 on a Big Bertha, unit 2 (`13 select 2`, counter 13: no sound); the first
line of that scenario to sound is the unit's answer to the order of tick 30 (`SIM_EVENT_UNIT_SPEECH` of unit 2, line kind 5, in frame 33, tick 30),
logged as `30 play_file Servlrg3.WAV` and counted in frame 34 (tick 31, `steps` 1: counter 30, the last speech tick 0 plus 30).

**Clear the selection**: every unit leaves the selection and loses its visit mark, and the side panel goes back to the main
layout at once, in the pass or the code that clears (section 4.4.2, "Back to the main layout": the layers above the main
layout close now, each with the items of section 4.3.4, and the focus unit becomes none; with a dialog open nothing
closes and panel refresh pending is set). Every clear named in this part is this one: the click's, the box selection's
(without Shift the selection is cleared first, before any unit is selected, whether or not the box then holds a unit), the hover unit's
without Shift, Esc's and code 188's. The items of a clear made in an input pass are the first of the next frame's list
(section 4.1, "The draw, by part", item 1), those of a clear made by a pending code (step 4) come after the minimap
composition. Selecting a unit by the click or the box then sets panel refresh pending, whose refresh (section 4.4.2) opens the
next page after the clear's close. `ui-click-select`: `53 select -`; the release at tick 22 (frame 25's record, one Peewee
selected over the commander) closes `ARMCOM1.GUI` in the pass, so frame 26 begins with `blit screen 0 128 128 480
SAVE%20UNDER 0 128`, then the minimap composition, then the opening of `ARMGEN.GUI`; `view-bars-builds`: the box released
at tick 84 (frame 87's record) closes `ARMCA1.GUI` in the pass, and frame 88 begins with the same `blit`; the shifted
click of tick 33 and Ctrl+A of `ui-scroll-groups` (code 170, which adds units and clears nothing) do not clear, and
their frames close the open page in the refresh (`ARMGEN.GUI` in frame 37, `ARMCOM1.GUI` in frame 305) and open `ARMGEN.GUI`.

Every change here and in the keys below that selects a unit sets the side panel's refresh (section 4.4). Clearing the
selection (here, by Esc, and by code 188 when no own unit is in the visible list) sets none.

#### Giving an order

`Send` one `ORDERS_GROUP_COMMAND` (`OrdersGroupCommand`, 112 bytes, every byte 0 first):

| Field | Value |
| --- | --- |
| `h.kind` | `ORDERS_GROUP_COMMAND` (297) |
| `h.unit` | the ref of unit F, the first slot of the controller's range, live or not |
| `mode` | the order mode of a click, 1 for a right-button order, 0 for an order a key gives |
| `type` | 0, or for `mode` 0 the order type of the key (38 self-destruct; 45 stop, from section 4.4) |
| `queue` | 1 when the Shift of the mouse event the battle view handles in the frame is held, else 0; for a key order too, the Shift of that mouse event, not the keyboard's Shift when the code is handled (Qi8) |
| `target` | the ref of the hover unit, or 0 |
| `hasPos`, `pos` | 1 and P (16.16 x, y, z) for a click; 0 and zeros for a key order |
| `params` | 0, 0 |
| `units` | bit i set for each unit of the selection in slot F + i |

The command is sent whether or not the selection holds a unit (Unrecorded with an empty selection).

In a match with a unit limit above 512 (btm's own, `specs/engine-play.md`, 4.14) a selected unit can be in a slot past F + 511. The slots from F on
are then taken in sets of 512, and one command is sent for each set that holds a selected unit, in increasing order: `h.unit` is the ref of the
set's first slot and bit i of `units` is the slot i after it. With an empty selection the first set's command is sent alone.

`ui-keys`: `23 ORDERS_GROUP_COMMAND unit 1 mode 3 type 0 queue 0 target - hasPos 1 pos 000086020000010000003601`,
`33 ... mode 9`, `44 ... mode 2 queue 1` (Shift), `63 ... mode 4`; `ui-right-click`: `62 ... mode 1 ... target 252`;
`ui-groups`: `72 ... units 06...` (units 2 and 3 with F = 1). The unit's spoken answer to an order (`kcarmmov.WAV` at 51
in `ui-keys` and at 32 in `ui-dialogs`) is not this part's: the simulation raises a `SIM_EVENT_UNIT_SPEECH` when it
takes the order, and the sound spec queues and plays it (its 4.4 "Requests of the sim events" and 4.6 "Unit speech").

#### The right button

On a right press:

- order mode not 1: back to default, and nothing else (`ui-build-place`, tick 91: section 4.4.7);
- interface 0, on the battle view: with Ctrl, start a mouse scroll (the battle spec's 4.E.6 "Input: what moves the camera"; `view-fog-edges`);
  without, clear the selection;
- interface 0, on the minimap: start a minimap drag (section 4.6; the battle spec's 4.E.6 "Input: what moves the camera") and set the cursor mode to
  19 (`ui-left-click-orders`, ticks 71 to 73: `73 scroll 2563 1088`);
- interface 1, on either: give the order with mode 1 and P (`ui-right-click`, ticks 21 and 61; `ui-scroll-groups`,
  ticks 42 and 45 with Shift, `queue 1`). On the minimap this orders a move to the minimap point (Unrecorded).

#### Key codes

A key event carries the key's Windows virtual-key number (`kit:interfaces/presentation.h`; the UI log's `input key` lines
print it in decimal, whatever hex or key name the scenario wrote: `ui-dialogs`' `key down 0x13` and `key down f2` are
`10 input key down 19` and `20 input key down 113`): Shift 16, Ctrl 17, Alt 18, Space 32, Enter 13, Esc 27, Pause 19, Page Up 33, Page Down 34, End 35, Home 36,
the arrows 37 left, 38 up, 39 right and 40 down, Insert 45, Delete 46, the digits `0` to `9` 48 to 57, the letters `A`
to `Z` 65 to 90, F1 to F12 112 to 123, and the punctuation keys 186 to 192 and 219 to 222. The module turns key presses
(`PRESENTATION_INPUT_KEY_DOWN`) and character events (`PRESENTATION_INPUT_CHAR`) into key codes; a key release makes
none.

- A character event gives its character's code (Enter 13, Esc 27, Tab 9, letters as typed), whatever keys are held.
- A key press of an arrow gives 245 up (38), 247 down (40), 244 left (37), 246 right (39); Insert (45) 238, Delete (46)
  239, Home (36) 240, End (35) 241, Page Up (33) 242, Page Down (34) 243; Pause (19) 248; F1 to F12 (112 to 123) give
  226 to 237, or 206 to 217 with Ctrl held (`ui-dialogs`: F2, 113, is 227; `ui-scroll-groups`: Ctrl+F5, 116, is 210 and
  F5 is 230). These keys give their codes whether or not Alt is held.
- Every other key press gives a code only while Ctrl or Alt is held:
  - with Ctrl held (Alt held or not): a digit key gives its number plus 148 (Ctrl+1, 49, is 197; Ctrl+0, 48, is 196), a
    letter key its number plus 105 (Ctrl+A, 65, is 170; Ctrl+D, 68, is 173; Ctrl+Z, 90, is 195);
  - with Alt held and Ctrl not: a digit key gives the digit's character (its own number: Alt+1 is `1`, 49) and a letter
    key the lower case letter (its number plus 32: Alt+D, 68, is `d`, 100);
  - with either held: the keys 186 to 192 give `;`, `=`, `,`, `-`, `.`, `/`, `` ` `` and the keys 219 to 222 give `[`,
    `\`, `]`, `'`;
  - any other key gives no code (`ui-keys`, tick 70: `key down esc`, 27, does nothing; Enter, 13, makes a code only as
    a character event).
- **Ctrl held** is Ctrl's held state when the code is made, as section 4.1, "Pending keys", says (the events of the frame that
  lists the press as they leave it, or those of the next frame when it has `steps` 0); **Alt held** is Alt's held state as the frame's events up to and including that key press leave it.
- Key presses and character events never combine: each event makes its own code, or none, by the rules above. With
  neither Ctrl nor Alt held a digit, letter or punctuation key press makes nothing and only the character event makes a
  code; with Ctrl or Alt held both would make one each. The stored scenarios send digits and letters as key presses only
  with Ctrl or Alt held (for example `ui-keys`, `ui-groups`, `ui-scroll-groups`) and as character events only with
  neither (for example `ui-keys`, `ui-share-chat`, `ui-debug-keys`, `view-speed`, `display-chat-dither`, and the plain `1` of `ui-groups-switchalt`), never both for one key.
- The pending keys hold at most 29 codes; a code made while 29 wait is dropped.

**The codes in one table.** These are the codes that section 4.1 and "The game keys" use, from the rules above. A number in
the second column is a key press's virtual-key number, `char c` a character event of code c in decimal (as the UI log's
`input char` lines print it), and "Ctrl+" or "Alt+" a key that must be held.

| Code | Made by |
| --- | --- |
| 9, 13, 27 | `char 9` (Tab), `char 13` (Enter), `char 27` (Esc) only |
| `1` to `9` (49 to 57) | `char 49` to `char 57`, or Alt+49 to Alt+57 with Ctrl not held |
| `h`, `n`, `t` (104, 110, 116) | the character, or Alt+72, Alt+78, Alt+84 with Ctrl not held |
| `T`, `!`, `#`, `*`, `~`, `_`, `+` | the character only |
| `,` `-` `.` `=` `` ` `` `\` | the character, or 188, 189, 190, 187, 192, 220 with Ctrl or Alt held |
| 170 to 195 | Ctrl+65 to Ctrl+90 (`A` to `Z`), key + 105: 172 Ctrl+C, 173 Ctrl+D, 188 Ctrl+S, 191 Ctrl+V |
| 196 to 205 | Ctrl+48 to Ctrl+57 (`0` to `9`), key + 148 |
| 206 to 217 | Ctrl+112 to Ctrl+123 (F1 to F12): 210 to 213 Ctrl+F5 to Ctrl+F8, 215 Ctrl+F10 |
| 226 to 237 | 112 to 123 (F1 to F12) with Ctrl not held: 226 F1, 227 F2, 228 F3, 229 F4, 230 to 233 F5 to F8, 236 F11, 237 F12 |
| 238 to 243 | 45 Insert, 46 Delete, 36 Home, 35 End, 33 Page Up, 34 Page Down |
| 244 to 247 | 37 left, 38 up, 39 right, 40 down |
| 248 | 19 (Pause) |

#### The game keys

Each pending code does the following, in step 4 of section 4.1, which handles no code while the options flag is on
(section 4.8.2, "Keys while the options flag is on"); "Shift" is Shift held when the code is handled. Which key or character makes each
code is the table at the end of "Key codes" above. A code that a gadget took in
an input pass (section 4.1; a quick key or a hot key, section 4.3.11, such as the order keys of section 4.4.3) is not
pending and does nothing here.

| Code | Effect |
| --- | --- |
| 27 | When the order mode is not 1, back to default. Else clear the selection, then close layers from the top until the top layer is the main layout (section 4.3.4, "Popping to the main layout"), whether or not a dialog is open, and the focus unit becomes none (Unrecorded). With the options menu open this row is not reached: its layer takes Escape (section 4.8.2, "Keys while the options flag is on"). |
| 197 to 205 | **Make group** n = code − 196, then `Play` `CREATESQUAD`, whatever the selection holds (`ai-squads`: `18 play CREATESQUAD` with three units selected and `28 play CREATESQUAD` with one). |
| `1` to `9` | With Alt held when the code is handled (as Shift: Alt's held state as the events of the frame that handles the code leave it, not at the key press), **recall group** n, then `Play` `SELECTSQUAD`, whichever units the group holds; without, the build menu page n − 1 (section 4.4); with the option **swapped digits** on, the two are swapped: no Alt gives the recall, and Alt held does not recall (the option's own rule below; that Alt held then gives the build menu page is Unrecorded); the option is off in every other stored scenario (no other has a `switchalt` line). |
| 210 to 213 | `Play` `SELECTSQUAD`; camera slot code − 210 takes the scroll (the battle spec's 4.E.6 "Input: what moves the camera"). |
| 230 to 233 | `Play` `SELECTSQUAD`; restore camera slot code − 230 (the battle spec's 4.E.6 "Input: what moves the camera"). |
| `!` `#` `*` `` ` `` `~` | Toggle the health bars and group digits (the battle spec). |
| `,` `.` | The build menu's page back, forward (section 4.4). |
| 248 | The pause request flips and `Pause` is called with its new value (section 4.8.1, "Pause"); nothing else. |
| 226 | With Shift: no output. Without Shift, the **unit info dialog** opens (section 4.8.8), for a unit type found like this. When a button of the top layer is hovered (section 4.5, "The bottom panel"), it is the unit type whose name is the button's name (the first 16 characters, case not counted), and nothing opens when the name is not a unit type (the hover unit is not tried). Otherwise it is the hover unit's type when the hover unit is in `units`, and nothing opens with no hover unit (Unrecorded: a hover unit the viewer does not see). The code asks for no pause, plays no sound and sends no command. `ui-unit-info`: F1 at tick 24, over the build button `ARMPW`, opens the dialog in frame 28 for `ARMPW`; F1 at tick 58, with the pointer on the Kbot Lab outside the side panel, opens it in frame 62 for `armlab`; F1 at tick 52 over bare ground, and F1 with Shift at ticks 43 (over `ARMPW`) and 103 (over the Kbot Lab), open nothing. |
| 9 | Game type 3: the tab menu opens or closes (section 4.8.5); while it cannot open, Tab does nothing. Other game types: as 227. |
| 227 | With Shift: no output (as 226). Without, the options menu opens (section 4.8.2, "Opening"). While the options flag is on, F2 does not reach this step: section 4.8.2 takes it before any layer. |
| 228, 237 | The message log's keys F3 and F12, the battle spec's (section 4.7, "The messages"). |
| 229 | (F4) Toggle the **score option**: while it is on the score panel is wanted (section 4.5) and a score flash is taken (`ui-score-panel`, ticks 125 and 180). |
| 236 | When debug keys are allowed (section 4.7, "Words used": `debug_keys 1` or the console cheat code, as in `display-debug-overlay`), toggle **debug mode**; turning it off also turns debug info off and sets the debug overlay number to 0. While debug mode is on, the quick keys and hot keys of section 4.3.11 are off. Without debug keys: nothing. |
| 215, `\` | With debug keys allowed: film capture, the debug console (Unrecorded, no effect on the logs). Without them: nothing. |
| 170 | Add every own selectable unit to the selection; back to default. |
| 171, 174 to 187, 189 to 194 | **Select a category** `CTRL_` plus the letter (code − 105), adding with Shift. |
| 172 | Select the category `CTRL_C`; then the camera follows the last own unit, in `id` order, whose type is in the category `Commander`. |
| 195 | Add every own selectable unit whose type is the type of a selected unit; back to default. |
| 173 | **Self-destruct**. |
| `h` | Game type 3: the share dialog (section 4.8.6). |
| `n` | **The next unit** (the battle spec's 4.E.6 "Input: what moves the camera" chooses it). |
| 188 | Clear the selection; then select the own selectable units of the visible list; when there is any, back to default. |
| `t`, `T` | The camera follows the next, previous selected unit (the battle spec's 4.E.6 "Input: what moves the camera" chooses it). |
| 13 | `Play` `SMALLBUTTON`; open the chat line unless section 4.7, "The chat line and `Console`", keeps it shut (`display-chat-dither`: `11 play SMALLBUTTON` for Enter at tick 10). |
| `-` `_`, `+` `=` | The game speed's keys, the battle spec's (section 4.7, "The game speed"): its call, its line and the cases that ask nothing (debug mode, Qi5, watch mode, the bounds). |

In debug mode every code also does its **debug key** after the effect above (Qi5).

**The swapped digits option.** A chat line `+switchalt` turns on, from the frame after the one that lists the Enter that sends it, an option that is off at `Load` and swaps what a plain digit and an Alt+digit do: the line is given to `Console` and added to the message log like any other `+` line ("The chat line and `Console`" above), and it makes no sound and no `Send`. The module recognises the word itself, as it does `+dither` (the battle spec's console commands): `Console` is given the line and the core has no word `switchalt`, so it changes nothing there (the stored commands of the run hold only the two `AI_SET_SQUAD` of tick 23), and no cheat code, game type or watch-mode condition is involved (the run has no `+now`; Unrecorded whether another gate applies). The option is on from the frame after the one that lists the Enter that sends the line (the Enter of tick 62 is listed in frame 65, and the line first shows in frame 66, as the `+dither` of `display-chat-dither` shows in the frame after its Enter's): the recording leaves 8 ticks between that Enter and the digit of tick 70, and a digit listed in the frame of the Enter itself is Unrecorded. Recorded by `ui-groups-switchalt` (`console 1 +iface 1`, two `ARMPW` selected by a box and made group 1 with Ctrl+1 at tick 21, then the selection emptied by a click at tick 32): a plain `1`, the character event, at tick 40 with the option off does nothing (its `input` line is the only record after tick 33's `select -`: no `groupsel`, `select` or `group`, and no sound; there is no live focus unit, so section 4.4's digit row, whose column is "with a live focus unit", does nothing either); `+switchalt` is typed at ticks 52 to 61 and sent by Enter at tick 62 (the sounds: `SMALLBUTTON` for the Enter that opens the line, tick 51, and none for the one that sends it); then a plain `1` at tick 70 recalls group 1: `71 groupsel 1 2,3`, `72 select 2,3` and `71 play SELECTSQUAD`, the same effects as the recall by Alt in `ui-groups` (the recall rules below apply unchanged: the group is whole, the selection was empty). The frame of tick 71 (frame 74) holds 58 interface items and 87 battle items (frames 74 to 84 hold 87 and frame 85 holds 88; 79 in the frames from frame 66, tick 63, to the one before it, and 61 in frames 36 to 65: the 18 more are the message log's items for the line `<name> +switchalt` that the Enter of tick 62 sent, the battle spec's 4.A.7), the next frame 38 interface items, and the frames around them 6; the sound scope has the one request. After the click at tick 82 empties the selection (`83 select -`), Alt+1, with Alt down at tick 90 and the `1` key at tick 91 (`input key down 18`, `key down 49`), does nothing: no `groupsel`, no `select` and no sound, and the frames from tick 90 keep their 79 battle and 6 interface items. What each digit does with the option on and a unit selected, an Alt+digit that opens a build menu page (it needs a live focus unit, which no selection of the recording gives), a second `+switchalt` (whether it turns the option off), whether Ctrl+digit (make group) and Shift+digit change with the option on, the case of the word, whether a line with other text after the word counts, and whether the setting outlives the match are Unrecorded and the module's choice.

`ui-scroll-groups` shows Ctrl+F5 at 171 (`172 play SELECTSQUAD`), F5 at 200, `n` at 210, `t` at 220, Ctrl+C at 281,
Ctrl+Z at 291 (no change), Ctrl+A at 301 (`303 select 1,2`), Ctrl+S at 311 (no change), Ctrl+V at 321 (`323 select -`).
`view-follow-held-shot` has `t` (`20 input char 116`, listed in frame 23) with unit 2, a Big Bertha, the only unit selected (`13 select 2`):
the key is the camera's (the battle spec's 4.E.6 "Input: what moves the camera", "The focus and follow keys"), and the `scroll` records
it and the shot's flight and hold lead to, `22 scroll 324 59` to `142 scroll 343 88` (the battle spec's 4.E.4 "The per-tick step of the camera", with the
followed shot and its hold as section 4.10 states them), and the `view` records are the battle spec's too: no call of this part makes one. The orders page opened by the click is
section 4.4.3's, and no button of it takes the character `t`.

**Make group n.** For each live unit of the controller's range in `id` order: a selected unit gets `Send`
`AI_SET_SQUAD` (`AiSetSquad`: the ref of the unit, squad n); an unselected unit whose `group` is n gets one with squad 0.
Then `Group(n, units)` with the units that are now in group n: the selected ones (the view's `group` shows them from
the next frame). The selection does not change. `ui-groups`: `22 group 1 2,3`, `23 AI_SET_SQUAD unit 2 squad 1`,
`23 AI_SET_SQUAD unit 3 squad 1`; `ai-squads`: groups 6, 3, 2, 7, 8 and 9; `los-radar-cloak`: `32 group 9 2,3`. A squad
0 (Unrecorded).

**Recall group n.** First `Groupsel(n, units)` with the live units of the controller whose `group` is n. Then, with the
**group's units** the own selectable units of the controller's range whose `group` is n:

- the recall is **partial** when the group's units hold one in the category `CTRL_F` and one that is **armed** (the
  two may be one unit); otherwise it is **whole**. A unit is armed when bit 0x80000000 of its `ViewUnit.flags` is set
  (`Unit.armed` of `kit:layout.json`; the view gives it for every unit of the controller's range, as it clears only the
  selection, the visit mark and the page bits of the others): the unit was made armed when one of the keys `Weapon1`,
  `Weapon2` and `Weapon3` of its FBI file names a weapon other than the default `NOWEAPON` (`kit:docs/replay-format.md`,
  "Not recorded", the armed bit). The stored units: in `view-bars-builds` frame 20 `ARMCOM` (`flags` 0x90200321), `ARMPW` (0x90240221), `ARMBULL`
  (0x94240221) and `ARMFLASH` (0x98240221) are armed, and `ARMCK` (0x10240225) and `ARMCA` (0x10240226), whose `Category` has
  `NOWEAPON`, are not; `ARMLAB`, with `NOWEAPON` too, is not in `ui-scroll-groups` (0x30240221 in frame 5, 0x3c240321 from frame 89);
- whole: every unit of the group is selected; partial: the group's units in `CTRL_F` leave the selection and the others
  of the group are selected;
- without Shift, every own selectable unit that is not one of the group's leaves the selection; with Shift it stays
  (Unrecorded: no stored recall has Shift held);
- then back to default, the focus unit becomes none and the side panel's refresh is set, whatever the group held; the
  visit marks do not change (Unrecorded: the visit marks, and a group with no own selectable unit).

The three stored recalls: `ui-groups`, units 2, 3 and 4 are `ARMPW`, whose `Category` has no `CTRL_F`, so both recalls
are whole: `62 groupsel 1 2,3` with the selection empty gives `63 select 2,3`, and `82 groupsel 2 4` with 2 and 3
selected gives `83 select 4` (2 and 3 leave, as Shift is not held). `ui-scroll-groups`: group 1 holds the lab (unit 2,
`Category=ARM PLANT CTRL_F LEVEL1 NOWEAPON NOTAIR NOTSUB`, bit 0x80000000 clear) and the `ARMPW` it built (unit 3, not in
`CTRL_F`, bit 0x80000000 set), the selection empty: the recall is partial, so `652 groupsel 1 2,3` gives `653
select 3`, and the order command of tick 662 has `units` bit 2 only (slot F + 2, unit 3). The three stored
recalls also fit the rule "partial when the group holds a unit in `CTRL_F` and a unit not in `CTRL_F`"; the two differ, for example, for a
group of a `CTRL_F` unit with only unarmed others (a lab with a construction unit), which the rule above makes whole
(Unrecorded: no stored group is such).

**Select a category.** The category is a set of unit types: a type is in category `X` when its FBI key `Category` (in the value's first 99
characters) holds `X` as one of its words, words separated by white space and compared without regard to case. Every
type is also in the category `ALL`. `Commander` (code 172) is the same rule, as the battle spec's Ctrl+C states it. Each own selectable unit
whose type is in it is selected; without Shift, each other leaves the selection. Back to default.

**Self-destruct.** For each selected unit in `id` order with an order of type 38 in its **second order list** (the rows
`ViewUnitMore.firstOrder2` to `firstOrder2 + orderCount2 − 1` of `orders`; the first list, `ViewUnit.firstOrder` and
`orderCount`, holds no order of type 38 in any stored view: `ui-message-keys` frame 26, tick 23, unit 1: the first list
is its `Standby` (kind 41) and the second list is the one order, kind 38, `count` 4, flags 0x42041, gone in frame 56 after
the cancel of tick 53; `ui-keys`, frames 86 to 95 likewise): `Send`
`ORDERS_CANCEL` (`OrdersCancel`: the ref of the unit, type 38). When no unit had one: give the order with `mode` 0,
`type` 38, no position, `queue` from the Shift of the last input pass's mouse event (Qi8) and the hover unit as
`target`. `ui-keys`: `83 ORDERS_GROUP_COMMAND unit 1
mode 0 type 38 ... hasPos 0`, then `93 ORDERS_CANCEL unit 1 type 38`.

**The debug keys**, in debug mode. Debug mode turns on only by F11 while debug keys are allowed (code 236 above), and the
same permission decides what the keys 215 (Ctrl+F10), `\` and `~` do (section 4.8.2: with it `~` is removed with no call,
without it `~` toggles the health bars). Every stored scenario that presses F11 has the permission (`display-debug-overlay`
and `view-overlays` by the cheat code, `ui-debug-keys` by `debug_keys 1`); none presses `~`, `\` or Ctrl+F10.

| Code | Effect |
| --- | --- |
| `i` | Toggle debug info. |
| `m` | The debug overlay number becomes (number + 1) modulo 5 (the battle spec). |
| `P`, `p` | No effect on the logs. |
| `]` | When there is a hover unit and its slot holds a live unit (a stale hover unit whose slot is empty sends nothing): `Send` `UNITS_FORGET_ATTACKER` (`UnitsEventHeader`: the ref of the hover unit). |
| `=` | For each player slot 0 to 9 in order whose `active` is set and whose `type` is 1, 2 or 3: `Send` `PLAYERS_SET_STORE` (`PlayersSetStore`: player, resource 0, add 0, amount its energy capacity as a 32-bit float), then the same with resource 1 and its metal capacity (`ViewPlayer.energyCapacity` and `metalCapacity`, given for every player). |

`ui-debug-keys`: `47 PLAYERS_SET_STORE unit - player 0 resource 0 add 0 amount 1148846080` and three more for players
0 and 1; `53 UNITS_FORGET_ATTACKER unit 252`.

**The debug status line** in debug mode is the battle spec's debug text (its 4.A.9 "The debug text").

#### The game speed

**The speed held** (the game speed as the module knows it, 1 to 20, 10 the normal speed), the speed keys, the speed
line and the status panel's speed are the battle spec's: its 4.A.8 "Hit point bars, group digits and the other stage
items", the paragraphs "The panel's speed", "The game speed's keys and line", "The speed held" and "The options menu's
requests and restores". This part gives them the options menu's requests and its restores (section 4.8.3): where the menu
puts the speed back, the module makes `RestoreSpeed` (section 4.8.3), the call that the battle spec's paragraph "The options menu's requests and restores" gives it for the same restores.

#### The chat line and `Console`

Code 13 opens the chat line `TALK.GUI` (section 4.3), unless the local player is in watch mode (section 2, "What the
interface reads"): `display-chat-dither`, frames 14 to 30. An open unit info dialog does not keep it shut: the dialog's keyboard mode is off, so Enter is a code of step 4 and the chat opens over it as over any layer (section 4.8.8, "Keys while it is open"). While
it is open, character events go to its `TALK` gadget. When the line is sent: leading spaces are dropped. A line that
then starts with `+` is given to `Console`, `+` included, and is then added to the message log like any other line. What
is added for a line that is not empty (its name, its addressed forms, its `+`, key 4, unit 0 and last 10, so with no
sound) is the battle spec's: its 4.A.7 "The message log", the table's row for a line typed in the chat dialog.
**The opening.** The key of code 13 (section 4.7, "The game keys") opens `TALK.GUI` (a panel 512 by 33 at (128, 447) at 640 by 480; at another size its y is `H - 33` by the rule of section 4.3.3, its x is 128 and its pixels are recorded at 1024 by 768 by `screen-chat-1024` and Unrecorded at other sizes, sections 4.3.3 and 4.11) in
step 4 of the frame that handles it, with the dim mode and the no-background mode (section 4.3.3), unless a rule above keeps
it shut. After its full draw its current gadget is `SENDTO` (the file names no default focus, and the "next" step from the
panel reaches `SENDTO` before `TALK`: their row-major keys are 375 + 5000 × 6 = 30,375 and 16 + 5000 × 7 = 35,016, the
panel's own key from its screen position being above both; section 4.3.10). The items of the opening come, in this order,
after the frame's minimap composition and before its `terrain`:

1. The dim, the targets and the full draw (sections 4.3.3 and 4.3.5), with no caret since no gadget has the focus:
   `fade ARMMAIN2.GUI 0 0 128 352 -24`, `blit TALK.GUI 0 0 512 33 screen -128 -447`, `blit SAVE%20UNDER 0 0 512 33 TALK.GUI 0 0`,
   then the picture (`sprite TALK.GUI 2 0 510 32 anims/talk.gaf:console:0 321 240`), the input (`fill TALK.GUI 16 7 366 26 0`)
   and `SENDTO` (`sprite TALK.GUI 375 6 495 26 anims/commongui.gaf:stagebuttn1:0:0,0 375 6`, then its text `Options` as seven
   `sprite` items of `anims/hattfont12.gaf:Haettenschweiler%20(120)`, glyphs 79, 112, 116, 105, 111, 110, 115, at x 378, 386,
   393, 400, 405, 412 and 420).
2. The text of `TALK` is set to the kept text of the line (empty in every stored opening) and the stage of `SENDTO` to 0:
   nothing is drawn, and the changed flag is set.
3. Only when `gameType` is 1 or 2: `SENDTO` is made inactive. It is the current gadget, so the current gadget moves on by the
   "next" step of section 4.3.10: `TALK`, the only eligible gadget left, becomes current and takes the focus with its caret at
   the end of its text, and is drawn twice in a row, each time `fill TALK.GUI 16 7 366 26 0` then
   `line TALK.GUI 16 10 17 25 16 10 16 24 9`. In `gameType` 3 `SENDTO` stays active, and nothing is drawn here.
4. `TALK` becomes the current gadget and takes the focus (in `gameType` 3 only now: in 1 and 2 it has them already), and the
   layer is redrawn without its background (section 4.3.5, "A redraw"): its active gadgets in index order, so
   `sprite TALK.GUI 2 0 510 32 anims/talk.gaf:console:0 321 240`, `fill TALK.GUI 16 7 366 26 0`,
   `line TALK.GUI 16 10 17 25 16 10 16 24 9` and, in `gameType` 3 only, `SENDTO` again (the button and its seven glyphs).

The changed flag that steps 2 and 3 set is cleared by the update of the frame's pass of step 6, which redraws the layer once
more without its background (section 4.3.13, step 5): the same items as step 4's, which are the first of the next frame's list
(three items, eleven in `gameType` 3). After that the layer draws only what a key it takes makes (section 4.3.9, "Text
input"). The frame's last item of the layer is the blit of section 4.3.5, `blit screen 128 447 640 480 TALK.GUI 128 447`.
`view-overlays` (`gameType` 2) opens the line three times, in frames 26, 35 and 49 (each holds `blit TALK.GUI 0 0 512 33 screen -128 -447` after the dim), as
`display-chat-dither` does (frame 26 of `view-overlays` has 47 interface items).
Stored: `display-chat-dither` (`gameType` 2), frame 14 (tick 11): the 3 items of step 1's dim and targets, its 10 of the full
draw, the 4 items of the two input draws, the 3 of the redraw; frame 15 has the 3 items of the redraw of step 6 and the
blit, and frame 16 the typed `+` (section 4.3.9). `ui-share-chat` (`gameType` 3), frame 54 (tick 51): 3, 10 and the 11 items
of the redraw; frame 55 the 11 items of the redraw of step 6. A selection of `SENDTO` in `gameType` 3 closes the line and
opens it again as `TALK2.GUI`, which has the recipient controls, with the text typed so far (Unrecorded).
The line is acted on when its `TALK` gadget is selected: by an Enter that is the last key the text input takes in an update, or by an
Escape, which first empties the text (section 4.3.9, "Text input"). The dialog closes (auto-close) whenever the gadget is selected, so
an Enter that sends the line, an Enter on an empty line (or one of spaces alone) and an Escape all close it, and the last two send nothing
and add nothing to the message log. An Enter that is not the last of the keys the input takes in the update does not select it and
leaves the dialog open. This is the battle spec's 4.E.6 "Input: what moves the camera", paragraph "The chat dialog". The Escape
and the Enter on an empty line are Unrecorded (the battle spec's A-U26).
`display-chat-dither`: `+dither` typed from tick 12 and Enter at 26; the line closes in frame 30, the dither of the
battle spec starts there, `<Player> +dither` is the log's line at (138, 52), and the sound log has no `MessageArrived`.
The module sends no command for a chat line; a `+` line publishes what its console command publishes
(`kit:docs/commands.md`, section 3).

#### The messages

The message log (its 30 entries, `head` and `tail`, adding, expiry, the draw and its table of sources, with the text of
each line an event or the chat line adds) is the battle spec's 4.A.7 "The message log". The two keys that act on it are
the battle spec's too: F3 (code 228), its 4.E.6 "Input: what moves the camera", the paragraph "The message key" with
its message marks, and F12 (code 237), the same section's table of keys. `ui-message-keys` reaches both: two lines put
in the log by Ctrl+D, `F3` pressed at ticks 80, 88 and 95 and handled in frames 84, 92 and 99 (after the first the
scroll goes from 2243 768 in frame 85 to 305 33 in frame 96; the later ones change no target), `F12` pressed at tick
100 emptying the log in frame 104, and `F3` of tick 110 then doing nothing.

#### The camera

The camera is the battle spec's (4.E.1 "The camera: state and the world to screen mapping" to 4.E.7 "The camera's operations, and what calls them"): its scroll, target and follow, the clamp, the start position, the
step at each tick and the shake, the edge and arrow scrolling, the mouse scroll, the minimap drag, the camera slots,
the key F3 and the keys `n`, `t`, `T` and Ctrl+C, which it chooses the unit of. This part gives it the codes of "The
game keys" in the frame that handles them, and the selection and the order mode its tests read.

#### What deselects

At step 3 of each frame, a selected unit that is no longer an own selectable unit, or no longer in `units`, leaves the
selection; `SIM_EVENT_DESELECT_IF_INELIGIBLE` does the same for its unit and sets the side panel's refresh. While the
controller is not the viewer every live unit of the controller's is in `units`, one the viewer does not see with
`VIEW_RELATION_UNSEEN`, so going out of the viewer's sight deselects nothing and a unit leaves the selection only when it
dies or stops being selectable. `ui-view-place`: after `+view 1` (tick 20) the commander, unit 1, stays selected (the UI
log has no `select` line after `13 select 1`) with its build page open, and its row has relation 28 (with
`VIEW_RELATION_UNSEEN`) from frame 23.

`SIM_EVENT_FOCUS_COMMANDER` with argument 0 (the force flag) not 0, when it finds the viewer's commander (the battle
spec's 4.E.7 "The camera's operations, and what calls them", "Commander focus"), in the event order of its tick: back to
default; every unit leaves the selection and loses its visit mark; back to the main layout (section 4.4.2); that unit
alone is selected; the side panel's refresh is set. No select speech is queued. `commander-respawn`: the event of tick
360 gives `360 select 1`.

#### What the selection draws

The battle spec draws them from the values of section 4.9: a selected unit's selection box (its 4.A.5 "Selection boxes, the drag box and the placement box"); with Shift
held, the order overlays of the selected units, the followed unit, the unit index and the hover unit (its 4.A.6 "The order overlays (markers)"); and,
while a box is held, the drag box (its 4.A.5 "Selection boxes, the drag box and the placement box").

### 4.8 The in-game dialogs

The dialogs over the battle: the pause, the options menu of F2 with its options panel and pages, the
exit menu and its yes-or-no question, the tab menu of a multiplayer game, the share dialog, and the question after a
defeat. Each is a layer of the
widget kit (section 4.3), whose words this section uses (layer, open modes, handler, selected, key commands, keyboard
mode, changed flag, auto-close). Each gadget's position and size are those its layer's `.GUI` file gives (section 4.3.1),
its pictures as section 4.3.2 says; a position this section or section 7 writes is that file's in the stock data. "Plays S" means an interface sound (section 4.4) of the name S: `BigButton` is passed as
`BIGBUTTON`, `Options` as `OPTIONS` (`kit:docs/sound-log.md`). The chat line is section 4.7. Which frame handles an input event is section 4.1; this
section says "in the frame that handles the event".

Words used here:

- The **pause request** is the module's own flag, asked of the driver with `Pause(1)` and `Pause(0)` each time it
  changes. Whether ticks run is the driver's; in every stored scenario the driver runs no tick while the request is
  on, so the frames drawn then have `steps` 0 and repeat the tick (`ui-dialogs`: frames 15 to 19 at tick 11, 30 to
  52 at tick 21, 93 to 123 at tick 61; `view-shadow-again`: frames 25 to 51 at tick 21; `kit:docs/presentation-interface.md`,
  "Pause"). A match starts unpaused: at every `StartMatch`, in the same frame and before the call, the module calls `Pause(0)` and clears its pause request, whatever the request was (the call changes nothing for a driver that is not paused). A leave drops the request without any `Pause` call, also from the closing of the options menu inside it. The engine spec does not say that a leave or a load clears the core's paused request, and only the module unpauses (engine spec, 4.9), so the module does it itself; the call is the module's choice (no stored scenario starts a second match; Unrecorded).
- The **options flag** is a flag of the module: the F2 opening of the options menu, the tab menu's `OPTIONS` and each
  opening of `PREFS.GUI` (the options panel and every page opening, `UNDO` and `RESTORE` included) turn it on; the
  options menu's close (Escape included, section 4.8.2), F2 again and a page's close turn it off. While it is on, a
  dialog is open (section 4.4.2, "Back to the main layout" and "The refresh").
- `gameType` is `PlayerView.gameType` (`kit:docs/sim-events.md`, Terms: 1 campaign, 2 skirmish, 3 multiplayer).
- The **main layout** is the side panel's layer `<prefix>MAIN2.GUI` (section 4.4); "back to the main layout" closes
  layers from the top until the top layer is the main layout.
- The **option values** are module state that other sections read: the **interface type** (0 left-click, 1
  right-click: section 4.7, from `PresentationLoad.interfaceType` at the start), the **message lines** (0 to 30,
  "None" for 0), the **text scroll** time (seconds, 0 to 20), the **scroll speed** (1 to 65), the **game speed** (the
  speed held, section 4.7, "The game speed"), the **unit chat** level (10) and **unit chat text** (0, 5 or 10). In
  the reference the others' first values come from the player's stored settings, which the kit does not give (decided in
  ozgb/byte-tactics-moddable#1632): the module takes those of a test-mode run's start in every session: message lines
  10 and text scroll 10 (the battle spec's 3.A), scroll speed 32, unit chat 10, unit chat text 5, the game speed as the
  battle spec gives the speed held, and the visual values of section 4.8.3, "The visual page" (a session that starts
  with other stored settings: Unrecorded). **Restore** sets message lines 10, text scroll 10, game speed 10, scroll
  speed 32, interface type 0, unit chat 10, unit chat text 5.

#### 4.8.1 Pause

Only this part handles code 248 (the Pause key, section 4.7, "Key codes"). The frontend spec cites this section for
pause and does not restate it (its 4.F.0 "What this chapter covers, and who specifies the rest"). In the frame that
handles code 248, whatever the game type or the order mode, the pause request flips and the module
calls `Pause` with its new value: 1 when it turns on, 0 when it turns off. While the options flag is on no frame
handles the code: the open layer takes it and it does nothing (section 4.8.2, "Keys while the options flag is on";
Unrecorded). Whether ticks stop is the driver's
(`kit:docs/commands.md`, section 8). The code plays no sound, sends no command and writes no UI
record: for the presses in `ui-dialogs` (ticks 10 to 12) and `view-pause-pieces` (ticks 165 to 167) the UI logs hold
only the `input` lines and, in `view-pause-pieces`, the ticks' `view` records (section 4.1, step 1), and the sound and
command logs hold nothing. The request flips with each press (`ui-dialogs`:
the key at tick 10
turns it on, the frames of tick 11 from frame 14 show the game paused; the second press, at `11.5` (a frame between ticks 11 and 12, `kit:docs/ui-log.md`), turns it off in step 4 of frame 19, whose record holds it (section 4.1, "Pending keys"), so frame 19 has no title and tick
12 follows frame 19). While the request is on, each frame that draws a battle frame has the title, made once: it is the battle
spec's pause picture, the first item of stage 24 of its battle frame (its 4.A.8 "Hit point bars, group digits and the
other stage items", "The pause picture", which gives the picture and its place), after the messages and the debug text
and before the banners, the clock and the layers' copies to the screen (section 4.1, "The order of one frame"). Its
clip is the battle view, so the gate judges it in the `battle` scope (section 2, "The clip decides the scope";
`view-overlays`: frames 214 to 217 hold it and have no `interface` item, and their `battle` count is 135, frame 218's,
without it, 134). The battle view's drawing makes it from this part's pause request (section 4.9); this part makes no
item for it. Stored: `ui-dialogs`, frames 14 to 18, 29 to 52 and 92 to 123, `sprite screen 328 228 445 257
anims/igtitles.gaf:igpaused:0 384 240`, and the same item in `view-overlays`, frames 213 to 217,
`view-pause-pieces`, frames 169 to 173, `view-shadow-again`, frames 24 to 51, `ui-message-keys`, frames 124 to 147,
and `ui-score-panel`, frames 274 to 297. The options menu and the exit menu turn the request on in `gameType` 1 and 2
(section 4.8.2), so the title shows while they are open.

#### 4.8.2 The options menu (F2)

**Opening.** In the frame that handles the key code of F2 without Shift, when the options flag is off: the options
flag turns on and `ARMOPT.GUI` opens with the dim mode (section 4.3.3). `SAVEGAME` and `LOADGAME` are grayed in game
type 3; in `gameType` 2 and 3 `MISSION`'s text becomes `Settings` (translated); key commands turn on; the layer's
keyboard mode turns on; the layer is redrawn; in `gameType` 1 and 2 the pause request turns on. F2 with Shift held does
not open it (it marks the unit under the cursor for the side panel: section 4.4). `ui-dialogs`, frame 29: the
`fade ARMCOM1.GUI 0 0 128 352 -24` of the dim, the full draw of `ARMOPT.GUI` at (0, 128) with the file's
`Briefing`, then the redraw with `Settings` and the selection box on the bottom button (`Resume`); `steps` 1 for that
frame, then 0 until the menu closes (frames 30 to 52).

F2 again while the options flag is on, whether or not Shift is held (Ctrl+F2 is another key code), is taken right
before the top layer's update (section 4.3.13), and so before any layer sees the key, in an input pass where its code is
the oldest pending code at that point: the pass whose events make it when no older code waits, else the first later pass
where the codes ahead of it are gone ("Keys while the options flag is on" below says which passes take them, and when
an F2 is lost instead). The code is removed and
nothing closes: back to the main layout fails, since a dialog is open, and sets panel refresh pending (section 4.4.2).
Then the options flag turns off and in `gameType` 1 and 2 the pause request turns off. The options menu stays the top
layer for that pass's update, which takes a code as "Keys while the options flag is on" below says. It closes at the first refresh
after that (section 4.4.2, "The refresh": for an F2 taken in step 6, the next frame's, after its step 4; for one taken
in a pass before step 1, that frame's own). That refresh
closes the layers back to the main layout and so runs the menu's closing below. While another dialog is open the
refresh, and so the close, waits. A refresh that ends at its step 1 (a focus unit that is no longer live) closes
nothing, and leaves the menu open with the options flag off, as QD1 does (Unrecorded).

**Its buttons** (each a selection of the layer; "stays" means the selection does not close the layer):

| Gadget | Plays | Effect |
| --- | --- | --- |
| `PREFS` | `OPTIONS` | the options panel (section 4.8.3); stays |
| `EXIT` | `OPTIONS` | the exit menu (section 4.8.4); stays |
| `OK` (the text `Resume`) | `OPTIONS` | the menu closes (auto-close) |
| `LOADGAME`, `SAVEGAME`, `HELP` | `OPTIONS` | the load and save screens and `HELP.GUI` (frontend spec #1289) (Unrecorded in battle) |
| `MISSION` | `OPTIONS` | `gameType` 1: `BRIEFING.GUI`; otherwise the game settings dialog (Unrecorded) |
| any other | none | stays |

**Closing** (by auto-close, Escape included, or after F2 by the refresh): key commands turn off; the options panel's light bar stops and its
two targets are freed (section 4.8.3); in `gameType` 1 and 2 the pause request turns off; the options flag turns off.
`ui-dialogs`, frame 53 (tick 22, `steps` 1): the pass before step 1 handles the `Resume` release and closes the menu,
and the frame's list holds `blit screen 0 128 128 480 SAVE%20UNDER#2 0 128` and the uncovered `ARMCOM1.GUI` blitted
after its redraw.

**Keys while the options flag is on.** Keys make codes and the codes become pending as at any time (section 4.7, "Key
codes", at most 29), but step 4 of section 4.1 handles none, so no game key acts. Pending codes reach the top layer's
update (section 4.3.13) instead, which takes the oldest one in each input pass. The options menu, the options panel,
its pages and the exit menu all have keyboard mode on, so their update removes that code. The code acts only as that layer's
key, as a keyboard command (section 4.3.10) or a quick key (section 4.3.11). A code the layer doesn't take is lost; it
is not kept for the game keys. So:

- Escape selects the layer's Escape gadget. On `ARMOPT.GUI` that is `OK` (its file's `escdefault`): Escape plays
  `OPTIONS` and closes the menu as `Resume` does. On `PREFS.GUI` it is `PREV`.
- Tab moves the layer's selection.
- Pause (248) and every key that isn't a layer command or quick key do nothing.

F2 is the exception: the rule above takes it first. A code waits only while an older one is ahead of it.

**Ctrl+F9.** At the same point as the F2 rule, right before the top layer's update and whatever the flag, a code 214
(Ctrl+F9) that is then the oldest pending code is removed. The module makes no call for it: no item, no sound, no
command, no record. 3.1c writes the screen to a picture file here; no call of this interface writes a file, and the
module writes none (Unrecorded: no stored scenario presses Ctrl+F9). While debug keys are allowed (section 4.7, code
236), a code `~` (126) that is then the oldest pending code is removed at the same point, whatever the flag, with no
call and no health-bar toggle (3.1c switches between full screen and a window; Unrecorded: no stored scenario presses
`~`). When the debug keys are not allowed, or the `~` is not the oldest code at that point of a pass, it is no code of this rule
and reaches the key rules of section 4.7 as a character of the health bars' row. The battle spec's 4.E.6 "Input: what moves
the camera", paragraph "The character `~`", says the same for "a frame": its frame is a pass of section 4.1, "Input passes". These rules look at one code, the oldest at that point, so in a frame where 214 or `~` is removed the F2 rule
does not run: that pass's update sees the code behind it as any other key. An F2 there is lost when the layer's
keyboard mode is on, as any code the layer doesn't take, and the options menu stays open. A code the update leaves
waits, with the flag off, for the next step 4 (that of the next frame after step 6, that of F after a pass before step
1 of F), and with the flag on for the next pass's rules and update.

With the flag on and the top layer's keyboard mode off, the update leaves the code pending (section 4.3.13, step 3).
Then only the F2, Ctrl+F9 and `~` rules, or a quick key or hot key of that layer that matches it (section 4.3.11),
takes the oldest code; any other code stays at the head, and the codes behind it wait.

When a pass turns the flag off, the next step 4 (that of the next frame after step 6, that of F after a pass before
step 1 of F) handles the oldest code still pending, one per frame as at any time. (Unrecorded: `ui-dialogs` and `view-shadow-again` make no code while the flag is on; their only key event then is
F2's release, which makes none.)

#### 4.8.3 The options panel and its pages

**Opening** (the `PREFS` button), in this order:

1. A target `FLIPSURFACE` the size of the options menu's panel (128 by 352) is made and given that layer's pixels as
   they stand at this moment: `PictureFromTarget` makes the picture `FLIPSURFACE` from the rectangle 0 0 to 127 351,
   both corners included, of the options menu layer's target (`ARMOPT.GUI`) as every item drawn on it so far, this
   frame's included, has left it (offsets 0 0, transparent index 0; `kit:docs/presentation-interface.md`,
   "`PictureFromTarget`"), then `Pixels` of that picture at 0 0 on `FLIPSURFACE`:
   `pixels FLIPSURFACE 0 0 128 352 @FLIPSURFACE:128x352:c634ef960d7b13d5` (`ui-dialogs`, frame 33; `view-shadow-again`,
   frame 28; `view-picture-again`, `view-shadows-off`, `view-shading-off` and `view-anti-alias-off`, frame 28; `ui-message-keys`, frame 128; `ui-score-panel`, frame 278: the same hash). Each of these lists gives all
   45,056 bytes in the `picture` line before the item (`kit:docs/display-log.md`, "The display list"). The `quad` items of
   the light bar name `target:FLIPSURFACE`. These eight are the stored scenarios that open the options panel.
2. A target `BKUPSURFACE` of 300 by 480 takes the screen: `blit BKUPSURFACE 0 0 300 480 screen 0 0`.
3. The **light bar** starts: position X = 0, limit L = the options menu's panel width - 1 (127), base Y = that panel's
   y (128), lift A = 0.
4. `PREFS.GUI` opens with the no-background mode, the options flag turns on, key commands turn on, in `gameType` 1
   and 2 the pause request turns on (already on from the options menu), the layer's
   keyboard mode turns on, it is redrawn without its background, and the panel plays `PANEL`. `MUSIC` is grayed when
   the host has no music device, a fact the kit does not give (decided in ozgb/byte-tactics-moddable#1632): the module takes the device as
   present, as in every stored run of a match (`ui-dialogs`, frame 33; `ui-options-music-page`, frames 11 and 12, kit v187: `MUSIC` is drawn as the other buttons, with no `gray` item; a host
   without one: Unrecorded). The current option values, the speed held among them, are kept as the **backup** for
   Cancel and Undo.
   `ui-dialogs`, frame 33: `blit PREFS.GUI 0 0 128 354 screen 0 -126`, `SAVE%20UNDER#3`, the picture `IGOPT`, six
   `BUTTONS0` buttons, and, key commands being on, the selection box around the whole panel in the first pass.

**The light bar**, each frame while it runs, after the layers are blitted: if X < 277, X increases by 21, and on
reaching 277 or more X becomes 277 and the module plays `OPTIONS`; when X passes L in that step (X > L, the old X < L),
frame 2 of the common archive's `LIGHTBAR` is drawn into `FLIPSURFACE` at (0, 0) with its offsets taken as 0
(`Sprite("anims/commongui.gaf:LIGHTBAR:2:0,0", 0, 0)`), as frame 1 is for the status panel (the battle spec's 4.A.8). The frame is an
empty panel of 149 by 354, so it covers the whole surface: the back of the page that swings open, which stays at x 127 to 277 beside
the options panel. (Unrecorded: no stored scenario runs the bar beyond L. The file's offsets, (121, 141), would leave most of the options menu's buttons
on the page.) Then A increases by 6 while
X < L, else decreases by 6 (not below 0). Then a `quad` on `screen` of the whole of `FLIPSURFACE` (source corners
`1,1,127,1,127,351,1,351`, i.e. (1, 1) to (width - 1, height - 1)) onto:

```text
X <= L:  (X, Y - A), (127, Y), (127, 479), (X, 479)
X >  L:  (L, Y), (X, Y - A), (X, 479), (L, 479), and then X increases by 1 when X < 277
```

and the changed flag is set (so the top layer is redrawn in full every such frame). `ui-dialogs`, frames 33, 34, 35:
`quad screen 21 122 128 480 target:FLIPSURFACE 21,122 127,128 127,479 21,479 ...`, then `42,116`, then `63,110`; the bottom row is 479 at every screen size (section 4.11).
The update after the opening redraws the layer without its background (section 4.3.13, step 5: the mode of step 4 above is kept), and
every update after it does the same while the light bar or the selection box sets the flag. Its items are the 53 of the layer, in this
order, and no background (no `BackTile` item):
the picture `IGOPT` (1 `sprite`); the six buttons in index order, each its `BUTTONS0` `sprite`, the glyph `sprite`s of its text and the
`line` under its quick key (6 `line`s); the selection box (6 `outline_lit`): 41 `sprite`s, 6 `line`s and 6 `outline_lit`s. The frame's other
items are the top bar, the minimap, the bottom panel's tile, the light bar's `quad` and the layer's `blit`: `view-shadow-again`, frames 29
and 30: 72 items in all, 19 of them on `screen`;
`view-picture-again`, `view-shadows-off`, `view-shading-off` and `view-anti-alias-off`, frame 29: 72 too; `ui-message-keys`, frame 129: 58
(the same 53 and 5 on `screen`: `PANELBOT`, the minimap's `blit` and `outline`, the light bar's `quad` and the layer's `blit`).
The light bar stops when a page opens, when the options panel closes (`PREV`, `CANCEL`) and when the options menu
closes. On a page opening and on the panel's close, `blit screen 0 0 300 480 BKUPSURFACE 0 0` puts the saved screen
back and both targets are freed (`ui-dialogs`, frame 36; `view-shadow-again`, frame 31, after the visual page's
items; the panel's close with no page opened is Unrecorded); on the
options menu's close the targets are freed without the blit. The bar beyond L and
the `OPTIONS` at 277 (Unrecorded).

**The panel's buttons** are radio buttons: a selected one stays pressed (status 1).

| Gadget | Plays | Effect |
| --- | --- | --- |
| `SPEEDS` | `OPTIONS` | the speed page (below) |
| `VISUALS` | `OPTIONS` | the visual page (below; `view-shadow-again`, frame 31) |
| `SOUND`, `MUSIC` | `OPTIONS` | the sound and music pages (`SOUNDSRT.GUI`, `MUSICRT.GUI`, merged as the speed page is: `ui-options-sound-pages`, frame 15, and `ui-options-music-page`, frame 14, kit v187, the first visits, with `SOUND` or `MUSIC` drawn pressed (`BUTTONS0:25`) and the layer named `SOUNDSRT.GUI#2` or `MUSICRT.GUI#2` when the page opens again after `UNDO`; their gadgets and effects: the frontend spec's 4.D.5 "The sound, music and visual pages") |
| `PREV` | `OPTIONS` | the option values are saved as the player's settings; the panel closes |
| `CANCEL` | `Previous` | every option value goes back to the backup (below); the panel closes |

**What `CANCEL` restores**, from the backup taken when the options panel opened (after `PREV` and a new opening, the
values of that opening): the interface type, the message lines, the text scroll, the scroll speed, unit chat and unit
chat text; the game speed, by `RestoreSpeed` (below); the visual values as the visual page's `UNDO` restores them
(below), with no kept picture dropped; and the sound and music values (the frontend spec's 4.D.6; recorded by `ui-options-sound-pages` (kit v187), the third visit's `CANCEL` (`PREVIOUS` at tick 17), after which the move order of tick 44 plays its acknowledgement, and by `ui-options-music-page` (kit v187), the third visit's `CANCEL` (`PREVIOUS` at tick 10), after which the page of the fourth visit shows the values of the third visit's opening, frame 171; the visual values: `ui-options-visual-restore`, frame 127, kit v187).

**Cancel and the speed.** `CANCEL` calls `RestoreSpeed` with the speed held when the options panel opened, whether or
not it has changed since; that speed becomes the speed held, the host writes no `speed` record and no line is added.
`ui-score-panel`: `271 speed 10` (the speed page's opening), `271 speed 1` (the drag of section 4.3.8), then
`271 play PREVIOUS` and no third record.

**The speed page.** In the frame that handles `SPEEDS`: `PREFS.GUI` opens again with the no-background mode (the
options flag turns on again) and at once loses its targets (`blit PREFS.GUI#2 0 0 128 354 screen 0 -126` ... `blit screen 0 126 128 480 SAVE%20UNDER#4 0
126`); its panel widens by 150 (to 278) and gains a sub-panel `PANEL` at x 128, y 0, 150 wide, as high as the panel,
with the panel's background; `SPEEDSRT.GUI` is merged into it (section 4.3.3, "Merging": centred in `PANEL`, no
save-under), so the layer is named `SPEEDSRT.GUI` and its target is 278 by 354 (`ui-dialogs`, frame 36: `blit
SPEEDSRT.GUI 0 0 278 354 screen 0 -126`, the picture `SPEEDSRT` at 128, the sliders and buttons of the page). Key
commands turn on, `SPEEDS` is pressed, every label gets `attribs` 8, the layer's keyboard mode turns on, and it is
redrawn.

Its controls (sliders have the value rule of section 4.8.6):

| Gadget | Kind | Range | Effect |
| --- | --- | --- | --- |
| `GAME` | slider | 1 to 21 | unless the local player is in watch mode: `Speed(s)`, s being max(1, value) and at most 20, which becomes the speed held. A value of 21, the right end, also adds the speed line of 20 (`Game Speed  +10`) to the message log, also when the speed held was 20; the values 1 to 20 add none (the line and its place: section 4.7, "The game speed"). `ui-dialogs`: the change rule run at the page's opening (below) gives `21 speed 10` and no line; `ui-message-keys`, tick 121: the drag of section 4.3.8 to the end gives `121 speed 20` and the line |
| `SCREEN` | slider | 1 to 65 | scroll speed := max(1, value) (Unrecorded) |
| `MAXLINES` | slider | 0 to 30 | message lines := value; nothing is drawn for the number (no digit is drawn near these two sliders in frames 36 to 52 of `ui-dialogs`, the opening and the click on the `MAXLINES` bar included: the page's texts there are the static labels `Text Lines` and `Text Delay (secs)`) |
| `TXTSCROL` | slider | 0 to 20 | text scroll := value; nothing is drawn for the number |
| `LEFTCLICK` | stage button | | plays `OPTIONS`; interface type := its stage (`ui-dialogs`, frames 40 and 41: `stagebuttn2:3` pressed, then `stagebuttn2:1`) |
| `UNITCHAT` | stage button | | plays `OPTIONS`; unit chat text := 5 × its stage |
| `UNDO` | button | | plays `OPTIONS`; the speed values go back to the backup; the page closes and opens again, and the reopened `GAME` slider asks for the speed; in watch mode, in which it asks nothing, `RestoreSpeed` of the backup's speed instead (`ui-watch-speed`, frame 367, records only that no `Speed` is asked; the call itself is Unrecorded; the frontend spec's 4.D.4). `ui-options-speed-undo` (kit v187), frames 33 to 35: pressed in frame 33; in frame 34 the page closes and opens again (`SPEEDSRT.GUI#2`: its full draw and its redraw), `UNITCHAT` and `LEFTCLICK` showing the backup's stages again (`Medium`, `Left Click`) after both were stepped, and the reopened `GAME` slider asks `Speed(10)` (the second `speed` record of tick 11; the speed held was 10 throughout); the interface type is the backup's again (a right click orders nothing and the left-click move order is sent: the frontend spec's 4.D.4) |
| `RESTORE` | button | | plays `OPTIONS`; the speed values take the Restore values; the page closes and opens again, and the reopened `GAME` slider asks; in watch mode, `RestoreSpeed(10)` instead (`ui-watch-speed`, frame 371, records only that no `Speed` is asked; the call itself is Unrecorded; the frontend spec's 4.D.4) |
| a button of the panel part (`PREV`, `CANCEL`, `SPEEDS`, ...) | button | | the page closes, then the panel acts on that button as in its table |

Every slider change sets the changed flag. At opening each slider's knob is set from the option's value (section
4.8.6) and each slider's change rule runs once, which sets the options (and makes the `GAME` slider's `Speed` call); the
`GAME` slider's option value is the speed held. The page's stage buttons start at `UNITCHAT` = unit chat text / 5 and `LEFTCLICK` = interface type. When
the page closes, the options flag turns off (QD1). `ui-dialogs`: frame 48 shows `PREV` pressed, frame 49 closes the
page (no save-under) and then the panel (`blit screen 0 126 128 480 SAVE%20UNDER#3 0 126`), leaving the options menu
(blitted in frames 49 to 52).

**The visual page.** In the frame that handles `VISUALS`, the page opens as the speed page does, with `VISUALRT.GUI`
in place of `SPEEDSRT.GUI` and `VISUALS` pressed: `PREFS.GUI` opens again and loses its targets, the 150 by 352 page is
merged into `PANEL` (its gadgets moved by (128, 1)), the layer is named `VISUALRT.GUI`, 278 by 354, and is drawn in
full (the page's picture `VISUALSRT` at (128, 1) included) and then redrawn with the controls set from the option values
(`view-shadow-again`, frame 31: the full draw shows `SHADING`, `ANTI` and `BSHADOWS` at `stagebuttn1:0` and the
`GAMMA` knob at x 153, the redraw `stagebuttn1:1` at (141, 64), (141, 109), (141, 153) and the knob at x 206). The layout
of its gadgets is the frontend spec's 4.D.5 "The sound, music and visual pages" (its paragraph "The visual page"). Its
**visual values** in a match:

| Value | At a test-mode run's start | The page's control | `RESTORE` in a match |
| --- | --- | --- | --- |
| shading | on | `SHADING` | on |
| anti-alias | on | `ANTI` | on |
| shadows (the battle spec's 4.C.9, "The three shadow options") | on | `BSHADOWS` | on |
| unit shadows (the same section) | on | `BSHADOWS` | on |
| feature shadows (`B-Opt-1`) | on | `BSHADOWS` | on |
| gamma | 12 | `GAMMA` | 12 |
| dithered fog (`B-Opt-2`) | off | none | left as it is |
| display size | 640 by 480 | none (a match's page shows no screen-size control) | left as it is |

**The layer of the visual page** (`view-shadow-again`, `view-picture-again`, `view-shadows-off`, `view-shading-off` and
`view-anti-alias-off`, frame 31, the same interface items in the five): the gadgets, in index order, are the
picture `IGOPT` and the panel's buttons `SOUND`, `SPEEDS`, `VISUALS`, `PREV`, `CANCEL`, `MUSIC` (in the file's order, at
(13, 24), (13, 108), (13, 150), (13, 251), (13, 293) and (13, 66), each `BUTTONS0:24`), then the page's:
the picture `VISUALSRT` (128, 1), the label `Shading` (text at 141, 48), `SHADING` (141, 64), the label `Antialias` (text at
141, 92), `ANTI` (141, 109), the slider `GAMMA` (141, 25), the label `Gamma` (text at 141, 9), `RESTORE` (141, 270,
`BUTTONS0:8`, text `Restore Defaults`), `UNDO` (141, 305, `BUTTONS0:8`, text `Undo Changes`), the label `Shadows` (text at
141, 136), `BSHADOWS` (141, 153), and last the two end buttons of `GAMMA` (`SLIDERS:16` at (141, 25) and `SLIDERS:18` at
(252, 25); the bar from 150 to 251 and 102 wide, 88 of range). The three stage buttons are `stagebuttn1` with the stage text
at their left (`Off` at (144, 66) in the full draw, `On` in the redraw) and have no quick key. The labels are in the
small font. The buttons' quick keys, chosen as section 4.3.3 "Merging" says, are `S` (`SOUND`), `I` (`SPEEDS`), `V`
(`VISUALS`), `O` (`PREV`, the underline under the first glyph: `line VISUALRT.GUI 53 272 61 273 53 272 60 272 2`), `a`
(`CANCEL`), `M` (`MUSIC`), `R` (`RESTORE`) and `U` (`UNDO`): the `PREV` of the speed page is not the one of this page.
Frame 31 lists 464 interface items in this order: the changed-flag redraw of `PREFS.GUI` without background (53: the
layer's items of the list above, the box on `PREV`) and the press, which draws `VISUALS` pressed (9: `BUTTONS0:25` at
(13, 150), its text one pixel right and down, its underline in colour 0); the reopened `PREFS.GUI#2`
(`blit PREFS.GUI#2 0 0 128 354 screen 0 -126`, `blit SAVE%20UNDER#3 0 0 128 354 PREFS.GUI#2 0 0`, its 53 items with the
box around the whole panel, `blit screen 0 126 128 480 SAVE%20UNDER#3 0 126`: 56); `blit VISUALRT.GUI 0 0 278 354 screen 0
-126`; the full draw of `VISUALRT.GUI` (164: 30 tiles of its background, 128 items of the gadgets, the 6 of the box on `PREV`)
and its redraw (161: 30 tiles, 125 items, the 6 of the box; the stage texts `On` have one glyph less than the `Off` of the
full draw each); `blit screen 0 0 300 480 BKUPSURFACE 0 0`; the 14 items of the top bar; `PANELBOT`; the minimap's `blit`
and `outline`; the layers' two `blit`s (`PREFS.GUI`, `blit screen 0 126 128 480 PREFS.GUI 0 126`, then `VISUALRT.GUI`,
`blit screen 0 126 278 480 VISUALRT.GUI 0 126`). Frame 32 lists 176 interface items: the redraw of the layer alone (161, with its
background), the 14 of the top bar and the layer's `blit`.

At the opening `SHADING` and `ANTI` take stage 1 (`On`) when shading and anti-alias are on, `BSHADOWS` when feature shadows
are on (the other two shadow options do not decide it), else stage 0 (`Off`); `GAMMA` has top 20, and its knob is set from the lesser of the gamma and 20 as section 4.8.6 sets
a knob (53 of range 88 for 12). The opening runs no change rule. Its effects:

- `SHADING`, `ANTI`, `BSHADOWS`: each plays `OPTIONS`, sets its value from its new stage (`BSHADOWS` sets all three shadow
  options, shadows, unit shadows and feature shadows, to the stage's state: on for stage 1), and, the options flag being on,
  drops every kept picture of the battle view (the battle spec's 4.C.9 "The debug overlay's mode, the light and the
  options"); the changed flag is set and the page stays. `view-shadow-again`, `BSHADOWS`: pressed
  (`stagebuttn1:3`) in frame 35, the release in frame 36 steps it to `Off` (`stagebuttn1:0`) and plays `OPTIONS`; the
  drop comes before that frame's draw (section 4.1, "Input passes": a pass before step 1 handles the release), so
  every `model` item of frame 36 has `cache` `n`, and no feature shadow is drawn from frame 36 to frame 41. The same
  frames hold for the other switches: in `view-shading-off` the click is on `SHADING` (at (141, 64): `stagebuttn1:3` in frame
  35, `stagebuttn1:0` in frame 36, `ANTI` and `BSHADOWS` staying at `stagebuttn1:1`), in `view-anti-alias-off` on `ANTI`
  (at (141, 109)) and in `view-shadows-off` and `view-picture-again` on `BSHADOWS` (at (141, 153)), and in each of the four
  every `model` item of frame 36 has `cache` `n` and returns to `k` in frame 37. The value set stays: the draw letters that
  an option decides are the kit's (`kit:docs/display-log.md`, "The display list", the `draw` field; `kit:interfaces/presentation.h`,
  `DISPLAY_MODEL_DRAW_NEW_PICTURE`, `_NO_SHADING` and `_NO_ANTI_ALIAS`: `p`, `l` and `a`), and from frame 36 to the end of `view-shading-off` the
  items of the structures (`armrad`, `armsolar`) read `l` after `smtzu` (`smtzul`) and those of `view-anti-alias-off` `a`
  (`smtzua`), with the shadows-off `n` after `tzu` for every item of `view-shadows-off`. The pass of a release only sets the
  option and drops the pictures; this part decides nothing else of those letters.
- `UNDO`: plays `OPTIONS`; shading, anti-alias, shadows, unit shadows, feature shadows, dithered fog and the gamma go
  back to the backup, taken when the options panel opened (after `PREV` and a new opening, the values of that opening);
  the display size is not touched in a match; no kept picture is dropped; the page closes and opens again.
  `view-shadow-again`: pressed (`BUTTONS0:9`) in frame 41; in frame 42 it is drawn
  released, the page closes (no save-under) and opens again (`PREFS.GUI#2` with `SAVE%20UNDER#3`, which loses its
  targets, then `VISUALRT.GUI#2`, the new page's target: section 4.3.5), with `BSHADOWS` at
  `On`; the battle items keep `cache` `k`, the feature shadows are drawn again, and the items of the `armrad` and the
  `armsolar` have `r` (the battle spec's 4.C.6a). `ui-options-visual-restore` (kit v187) changes the shadow options and the dithered fog by console lines between three visits: `UNDO` puts back the values of its own visit's opening and drops no kept picture (`cache` `k` on every `model` item). At the first visit the unit shadows were off and stay off after `UNDO` (frame 60: `n` ends the units' `draw` and not the structure's, which has `r`); at the second the shadows were off and stay off (frame 119: `n` ends all three).
- `RESTORE`: plays `OPTIONS`; sets the values of the table's last column (shading, anti-alias and the three shadow options
  on, the gamma 12; dithered fog and the display size as they are), with no drop; the page closes and opens again. `ui-options-visual-restore` (kit v187): `RESTORE` in frame 68 (first visit, after `BSHADOWS` turned the three shadow options off) and in frame 165 (third visit, with the shadows and the unit shadows off) turns the three on (`n` gone from every `draw`), keeps the dithered fog as it was (the `dither` items stay), drops no kept picture (`cache` `k` on every `model` item), and the reopened page shows `BSHADOWS` at `On` (frame 166); the gamma: Unrecorded.
- `GAMMA`: a change of the knob sets the gamma to the slider's value (section 4.8.6, "A slider's value"); no call to
  the host, where 3.1c sets the host's palette and mixer volumes (Unrecorded). `UNDO`, `RESTORE` and Cancel make no
  gamma or volume call either. The page's `UNDO` and `RESTORE` leave the speed as it is.
- a button of the panel part: as on the speed page (`view-shadow-again`, frame 48: `PREV` closes the page, then the
  panel).

The page sends no command (`view-shadow-again`'s command log is empty, as are those of `view-picture-again`,
`view-shadows-off`, `view-shading-off` and `view-anti-alias-off`).

The values stay as the page's controls left them when the page closes by `PREV` and when the options menu closes by `OK`:
only `UNDO`, `RESTORE` and the panel's `CANCEL` put values back. `view-shadows-off`, `view-shading-off` and
`view-anti-alias-off` click one switch in frames 34 to 36, then `PREV` in frames 40 to 42 and the menu's `OK` in frames 50 to
52, and the option stays off to the end of the run (every later frame keeps the letter `n`, `l` or `a` in `draw` of the
structures' items, as above; the `cache` `n` that frame 52 shows on the `armsolar` item is not decided by this part).

`ui-dialogs`'s six clicks of tick 21 (each a move, a button-down and a release, in the records of three successive frames) and
their sounds, which the sound log has as `OPTIONS`, `PANEL` and four `OPTIONS`:

| Click | Frames | Gadget | Sound |
| --- | --- | --- | --- |
| 61 248 | 31 to 33 | `PREFS` of `ARMOPT.GUI`: the release opens the options panel | `OPTIONS` and the panel's `PANEL`, frame 33 |
| 61 249 | 35 to 37 | `SPEEDS` of `PREFS.GUI` (text `INTERFACE`), a radio button: the press selects it and opens the speed page | `OPTIONS`, frame 36 |
| 201 356 | 39 to 41 | `LEFTCLICK`: pressed (`stagebuttn2:3`) in frame 40; the release steps it to `Right Click` (`stagebuttn2:1`) | `OPTIONS`, frame 41 |
| 230 277 | 43 to 45 | the `MAXLINES` bar, right of the knob: the press takes the focus, the release steps the knob by one (182 to 183, frame 45) | none |
| 61 392 | 47 to 49 | `PREV` (text `OK`): the release closes the page and the panel | `OPTIONS`, frame 49 |
| 62 434 | 51 to 53 | `OK` of `ARMOPT.GUI` (text `Resume`): the release closes the menu | `OPTIONS`, frame 53, stored stamp 21, the module's 22 (decided in ozgb/byte-tactics-moddable#1633) |

`view-shadow-again` opens the menu with F2 at tick 20 (frame 24 draws it, with `steps` 1; frames 25 to 51 have
`steps` 0) and makes six clicks at tick 21, which the sound log has as `OPTIONS`, `PANEL` and five `OPTIONS`:

| Click | Frames | Gadget | Sound |
| --- | --- | --- | --- |
| 61 248 | 26 to 28 | `PREFS` of `ARMOPT.GUI`: the release opens the options panel (`FLIPSURFACE`; the light bar in frames 28 to 30) | `OPTIONS` and the panel's `PANEL`, frame 28 |
| 61 291 | 30 to 32 | `VISUALS` of `PREFS.GUI`, a radio button: the press selects it and opens the visual page | `OPTIONS`, frame 31 |
| 200 289 | 34 to 36 | `BSHADOWS`: pressed (`stagebuttn1:3`) in frame 35; the release steps it to `Off` (`stagebuttn1:0`) and drops the kept pictures | `OPTIONS`, frame 36 |
| 200 441 | 40 to 42 | `UNDO` (text `Undo Changes`): pressed in frame 41; the release puts the shadows back on and reopens the page | `OPTIONS`, frame 42 |
| 61 392 | 46 to 48 | `PREV` (text `OK`): the release closes the page and the panel (`blit screen 0 126 128 480 SAVE%20UNDER#2 0 126`) | `OPTIONS`, frame 48 |
| 62 434 | 50 to 52 | `OK` of `ARMOPT.GUI` (text `Resume`): the release closes the menu | `OPTIONS`, frame 52 (tick 22), stored stamp 21, the module's 22 (decided in ozgb/byte-tactics-moddable#1633) |

**The sounds of the other stored options menus.** Every click below is a move, a button-down and a release in the records of three
successive frames, as those of `ui-dialogs`, and every sound is stamped with the tick of its menu, the sound spec's rows being the
tables above (a sound of a release is counted in the frame that lists the release, that of a press in the frame of the press, while
`steps` is 0):

| Scenario | The clicks and the frames of their sounds | Sounds, in order |
| --- | --- | --- |
| `view-picture-again` (F2 at tick 20, menu clicks at 21) | the six clicks of `view-shadow-again`, with the same gadgets, frames and sounds (28, 31, 36, 42, 48, 52) | `OPTIONS`, `PANEL`, `OPTIONS` five times, all stamped 21 |
| `view-shadows-off` (F2 at tick 20) | `PREFS` (frame 28: `OPTIONS` and `PANEL`), `VISUALS` (press, frame 31), `BSHADOWS` (release, frame 36), `PREV` at 61 392 (release, frame 42), `OK` at 62 434 (release, frame 52, tick 22, stamp 21): no `UNDO` click | `OPTIONS`, `PANEL`, `OPTIONS` four times, all stamped 21 |
| `view-shading-off`, `view-anti-alias-off` (F2 at tick 20) | as `view-shadows-off`, with `SHADING` (200 201) or `ANTI` (200 246) in place of `BSHADOWS`: the release in frame 36, `PREV` at frame 42, `OK` at frame 52 (tick 22, stamp 21), no `UNDO` click | `OPTIONS`, `PANEL`, `OPTIONS` four times, all stamped 21 |
| `ui-message-keys` (F2 pressed at tick 120, released at 121) | `PREFS` (frame 128: `OPTIONS` and `PANEL`), `SPEEDS` (press, frame 131: `OPTIONS`), the drag of the `GAME` slider (press frame 135, release frame 139: no sound), `PREV` (frame 144: `OPTIONS`), `OK` (frame 148, tick 122, stamp 121: `OPTIONS`) | `OPTIONS`, `PANEL`, `OPTIONS` three times, all stamped 121 |
| `ui-score-panel` (F2 pressed at tick 270, released at 271) | `PREFS` (frame 278: `OPTIONS` and `PANEL`), `SPEEDS` (press, frame 281: `OPTIONS`), the drag of the `GAME` slider to 1 (press frame 285, release frame 289: no sound), `CANCEL` at 61 434 (release, frame 294: `Previous`), `OK` (frame 298, tick 272, stamp 271: `OPTIONS`) | `OPTIONS`, `PANEL`, `OPTIONS`, `PREVIOUS`, `OPTIONS`, all stamped 271 |
| `ui-options-speed-undo` (F2 pressed at tick 10, released at 11; kit v187) | the releases of tick 11: `PREFS`, `SPEEDS`, `LEFTCLICK`, `UNITCHAT`, `UNDO`, `PREV` and the menu's `OK` | `OPTIONS`, `PANEL`, `OPTIONS` six times, all stamped 11 |
| `ui-options-visual-restore` (F2 at ticks 40, 72 and 95; kit v187) | first visit: `PREFS`, `VISUALS`, `BSHADOWS`, `UNDO`, `BSHADOWS`, `RESTORE`, `PREV`, `OK`; second: `PREFS`, `VISUALS`, `UNDO`, `BSHADOWS`, `CANCEL`, `OK`; third: `PREFS`, `VISUALS`, `RESTORE`, `PREV`, `OK` | `OPTIONS`, `PANEL`, `OPTIONS` seven times, stamped 41; `OPTIONS`, `PANEL`, `OPTIONS` three times, `PREVIOUS`, `OPTIONS`, stamped 73; `OPTIONS`, `PANEL`, `OPTIONS` four times, stamped 96 (the console lines' `SMALLBUTTON`s between the visits are not the menu's) |

The sound logs of `ui-options-sound-pages` and `ui-options-music-page` (both kit v187) follow the same rule: each visit starts with `OPTIONS` and `PANEL`, every button of a page plays `OPTIONS` except the grayed ones and the ones the frontend spec's 4.D.5 names, the panel's `CANCEL` plays `PREVIOUS`, and the sequences are in that section.

The tables and sequences above list the plays alone. Since interface 1.19 a click that applies the options' volumes also makes the music part's `music_volume` lines, in the frame of the click and after the click's own sound (`specs/presentation-music.md`, 4.7, says which clicks make them and how many): one after the `UNDO`'s `OPTIONS` in frame 42 of `view-shadow-again` and `view-picture-again`, one after each `UNDO` and `RESTORE` and three after the `CANCEL`'s `PREVIOUS` in `ui-options-visual-restore`, three after the `CANCEL`'s `PREVIOUS` in frame 294 of `ui-score-panel`, and more on the sound and music pages.

The pause key (code 248, section 4.7), the opening of a menu by F2 and the pressing of a slider ask for no sound in any stored run.

#### 4.8.4 The exit menu and the yes-or-no question

**The exit menu** (the options menu's `EXIT`): `EXITMENU.GUI` opens with the view-centred and dim modes (at (309, 162)
for its 150 by 155 panel: `ui-dialogs`, frame 96). In `gameType` 1 and 2 `RESTART` is made active with the text
`Restart` (`ui-restart-dialog`, kit v187, frame 28: the button at (15, 81), drawn after the other three); otherwise, when the match came from the multiplayer lobby, `MAINMENU` is made inactive. The kit does not
give that fact (decided in ozgb/byte-tactics-moddable#1632): the module takes every match as not from the lobby, so
`MAINMENU` stays active (a match from the lobby: Unrecorded). The layer's keyboard mode turns on
and it is redrawn (frame 96: the first pass with the selection box around the panel, the second with `Restart` and the
box on `MAINMENU`, the first button).

| Gadget | Plays | Effect |
| --- | --- | --- |
| `MAINMENU` (`Exit to Menu`) | `OPTIONS` | the menu closes; the question opens with **intent** "to the main menu" |
| `EXITGAME` (`Exit Game`) | `OPTIONS` | the menu closes; the question opens with intent "to the desktop" |
| `RESTART` | `OPTIONS` | the menu closes; `RESTART.GUI` opens (view-centred; `ui-restart-dialog` (kit v187), frame 32, in `gameType` 1) |
| `CANCEL` | `OPTIONS` | the menu closes (auto-close) |
| any other | `OPTIONS` | stays |

**The restart dialog** (`RESTART.GUI`, opened by the exit menu's `RESTART`; recorded in `gameType` 1 by `ui-restart-dialog`, kit v187, apart from what `Difficulty` and `RESTART` do, which no stored run selects: Unrecorded): a layer with its own handling, not the exit question's: it has no intent and no `CHOICE1`. Its buttons are `Difficulty` (a stage button, `Easy|Medium|Hard`, section 4.3.7), `CANCEL` and `RESTART`; the file's Enter and Escape buttons are `CANCEL` and its default focus is `Difficulty`; its keyboard mode is on. A button hit plays `OPTIONS`. `CANCEL` closes it (auto-close). `Difficulty` plays `OPTIONS` once more (so twice in all) and the hot gadget is cleared, so the dialog stays. `RESTART` closes the dialog (auto-close): in `gameType` 1 and 2 the reference also sets the difficulty from `Difficulty`'s stage and restarts the mission, in any other `gameType` it only plays the sound and closes. The interface has no call that restarts a match (section 4 of `kit:docs/presentation-interface.md` lists none; `LeaveMatch` ends a match and does not restart one), so the module asks for nothing: `RESTART` plays `OPTIONS` and closes the dialog, never leaving the game and never sending `PLAYERS_LEAVE_GAME`: the module's choice, not the reference's behaviour. Any other gadget: the hot gadget is cleared and the dialog stays.

`ui-restart-dialog` (kit v187; `gameType` 1, difficulty 0, the mission `Com Pattern Five`): the release on `RESTART` is handled in frame 32, which holds the exit menu's last redraw, its close (`blit screen 309 162 459 317 SAVE%20UNDER#3 309 162`), the redraw of `ARMOPT.GUI` (78 items), `blit RESTART.GUI 0 0 252 221 screen -258 -129` (no `fade`: there is no dim mode), `blit SAVE%20UNDER#4 0 0 252 221 RESTART.GUI 0 0`, the full draw (the panel at (258, 129), 252 by 221; the selection box around the whole panel, key commands being on), `blit RESTART.GUI 0 0 252 221 bitmaps\drestart.PCX 0 0`, the redraw with the box on `Difficulty` (the file's default focus: `outline_lit RESTART.GUI 66 126 188 148 66 126 187 147 31` to `61 121 193 153 61 121 192 152 6`) and the layers' last `blit` (`blit screen 258 129 510 350 RESTART.GUI 258 129`). `Difficulty` is drawn as `stagebuttn3:0` with `Easy`, the stage of the difficulty 0, at (67, 127); `CANCEL` and `RESTART` are `BUTTONS0:20` at (43, 178) and (134, 178) with their quick-key underlines; the labels and the mission's name are the frontend spec's 4.D.10. The opening sets the cursor mode to 19: the cursor line is `cursormove` in frame 32 and `cursornormal` in frames 33 to 36. The click on `CANCEL` is pressed in frame 35 (`BUTTONS0:21`) and the layer closes in frame 36 (`blit screen 258 129 510 350 SAVE%20UNDER#4 258 129`, then `blit screen 0 128 128 480 ARMOPT.GUI 0 128`); the exit menu is not reopened and frame 37 redraws `ARMOPT.GUI` (78 items) as the redraws after the exit menu's close do (section 4.3.4). The sound log holds `OPTIONS` four times at tick 21 (`EXIT`, `RESTART`, `CANCEL` and the menu's `OK`) and the commands list is empty.

`ui-dialogs`, tick 61: `EXIT` (frame 96), `CANCEL` (closes, frame 100), `EXIT` again (frame 104), `EXITGAME` (frame
108), `No`, `EXIT`, `EXITGAME`, `Yes`; the sound log holds their eight sounds in that order: `OPTIONS` four times,
`EXIT`, `OPTIONS` twice, `EXIT`. The lines that follow them at tick 61 (the music part's `music_category 4` in frame 124 and its `music_stop` after the last frame, `specs/presentation-music.md`, 4.6, then `MessageArrived`, `xplomed2`,
`MessageArrived`) are not this section's.

**The window's close request** (`PRESENTATION_INPUT_CLOSE`, input kind 11, since interface 1.16; `a` and `b` are 0): the host delivers it only while a battle is on, at any other time it ends the session itself and the module never sees it. The frame whose input lists it opens the question with the **desktop intent**, as `EXITGAME` does but with no exit menu first: the layer, its texts (`Surrender this battle and exit to Windows?`), its gadgets and its current gadget `CHOICE2` are those of the question below, and no menu closes before it opens, no `OPTIONS` sound is asked, and no sound and no command comes of the request itself. The request neither sets nor clears the pause. The question opens whatever layers are open when the request is handled, over them. `Yes` then sends `PLAYERS_LEAVE_GAME` and `Frame` returns 1 as the desktop intent's row says, and `No` closes the question. (Unrecorded: no test-mode run can deliver a close request, so no stored scenario shows it; the frame's pass in which the module handles the event is the module's choice. For a second request while the question is open, the module opens a second question over the first, with the desktop intent as the request's question has, and the first keeps its own intent (the module's choice; no stored scenario shows what the reference does, Unrecorded). In the leave state of the frontend spec's 4.F.1, between the click that left a match and the core's unload of the match, what the module does with a request is Unrecorded.)

**The question**: `YESORNO.GUI` opens with the view-centred mode only (no dim; at (184, 190) for 400 by 100: frame
108). Its keyboard mode turns on; both the Enter gadget and the Escape gadget are `CHOICE2`; `CHOICE1` := `Yes`,
`CHOICE2` := `No`; `TITLE` := `Surrender this battle and return to main menu?` for the main-menu intent, and for the
desktop intent `Surrender this battle and exit to Windows?` (`Exit the Battle` when the match came from the multiplayer
lobby, which the module takes no match to have, decided in ozgb/byte-tactics-moddable#1632) (Unrecorded); all
translated. `CHOICE2` becomes current and the layer is redrawn (frame 108: the first pass shows the file's `Title`,
the second the question and the box on `No`).

**Frame 108's items** (`ui-dialogs`, the release on `EXITGAME`; 247 interface items, in this order): the 64 of
`EXITMENU.GUI`: its changed-flag redraw with the box on `MAINMENU` (9 tiles, the four buttons with `EXITGAME` still pressed
as `BUTTONS0:9`, the 6 of the box: 54), then `EXITGAME` drawn released (10); the close's `blit screen 309 162 459 317
SAVE%20UNDER#3 309 162`; the 78 of the redraw of `ARMOPT.GUI` with its background and the box on `EXIT`, the button the click selected (`outline_lit ARMOPT.GUI 12 230 110 263 12 230 109 262 31` to `7 225 115 268 7 225 114 267 6`; section 4.3.4);
`blit YESORNO.GUI 0 0 400 100 screen -184 -190` and `blit SAVE%20UNDER#4 0 0 400 100 YESORNO.GUI 0 0`; the 99 of the
question (its full draw: 14 tiles, `CHOICE1` with `Yes`, `CHOICE2` with `No` and `TITLE` with `Title`, the box around the
whole panel: 28 and 6; its redraw: the 14 tiles, the two buttons, the 36 glyphs of the title and the box on `CHOICE2`: 59 and
6); and, after the battle view's items, `PANELBOT` (the bottom panel's snapshot changes as in frame 100: the close clears the
hovered button, section 4.5, "The bottom panel"), `blit screen 0 128 128 480 ARMOPT.GUI 0 128` and `blit screen 184 190 584
290 YESORNO.GUI 184 190`, the layers from the bottom to the top. The menu closes before the question opens, so the close's
items come first. The `TITLE` label is centred (section 4.3.9: `Title` at x 188, the question at x 76 for a width of 248);
the `b` of `battle` has the x offset -1 (`...:98:-1,-1 165 25`, area 166 26 172 36). `CHOICE1`'s quick key is `Y` and
`CHOICE2`'s `N` (underlines at 117 and 266). Frame 120 repeats all of it.

| Gadget | Plays | Effect |
| --- | --- | --- |
| `CHOICE1` (`Yes`) | `EXIT` | both intents: right after `EXIT`, the music part's change of category to 4 and its stop (`specs/presentation-music.md`, 4.6: `music_category 4` in `ui-dialogs` frame 124 and `ui-exit-to-menu` frame 38 at `reference-traces-v119`, followed in `ui-exit-to-menu` frame 38 by `music_stop`; with the desktop intent the stop is made at `Shutdown`, after the last frame); then, desktop intent: `Send` `PLAYERS_LEAVE_GAME` (`kit:docs/commands.md`, section 8), then the game ends: the screen is blanked (`clear screen 0 0 640 480 0`, after the items of the handling), the frame has no draw of its own and ends with its cursor line, and `Frame` returns 1 (`ui-dialogs`, frame 124, the recording's last: the question's redraw, the blank and `cursornormal 312 255`, no battle item; the command stamped 62); main-menu intent (`ui-exit-to-menu`): the release plays `EXIT` (`11 play EXIT` in the sound log), the question closes (its saved background is put back), the module closes the layers beneath it as the frontend spec's 4.F.1 says, and it calls `LeaveMatch` (`kit:docs/presentation-interface.md`, section 4, "Leaving a match", since interface 1.16; the order of the call and the closings is not recorded) and sends nothing else: no `Send`, no `Console`, no `Pause`, and `Frame` returns 0, the session going on in the menus. The reference ends the battle at once and shows the main menu; what the frames after the call draw is the frontend spec's 4.F.1, "Leaving a match early" |
| `CHOICE2` (`No`) | `EXIT` | the question closes (auto-close); the options menu is the top layer again |
| any other | `EXIT` | stays |

#### 4.8.5 The tab menu

In `gameType` 3, in the frame that handles the key code of Tab (character 9) when the chat line is not open: the module
plays `SMALLBUTTON`, then, if the tab menu is open, it closes when it is the top layer; otherwise `TABMENU.GUI` opens
with the dim mode (at its file position (130, 447), 510 by 33: `display-tab-menu`, frame 14). `ALLIES` and `SHARE` are
active when some player slot of the ten, active or not, is neither a local human (`ViewPlayer.type` 1 and `active`) nor
in watch mode (section 2, "What the interface reads"); `CONTROL` is active when the game is not locked and this machine
is the host, whatever the other players (both always so in the stored data); with `gameType` values other than 3, and
while the local player is in watch mode, all three are inactive (Unrecorded). Key commands turn on and the layer is
redrawn (frame 14: the first pass without a
box, the second with the box on `OPTIONS`, the first button; key commands keep it redrawn every frame, frames 15 to
23). With other `gameType` values Tab acts as F2 (section 4.8.2).

| Gadget | Plays | Effect |
| --- | --- | --- |
| `OPTIONS` | `BigButton` | the options flag turns on and the options menu opens over it (section 4.8.2); stays |
| `SHARE` | `BigButton` | the share dialog opens over it; stays |
| `ALLIES`, `CONTROL` | `BigButton` | `ALLIES`: the allies dialog (Unrecorded). `CONTROL`: the control dialog, over the tab menu, which stays (the frontend spec's 4.G.4.2, which says what its Watching button sends; `ui-share-flag` and `ui-watch-prompt`, kit v187: `BIGBUTTON` at tick 10, the dialog open from frame 14) |
| `CANCEL` | none | the menu closes |

When it closes, key commands turn off and the tab menu counts as closed. `display-tab-menu`: Tab at tick 10, the menu
open from frame 14, `SMALLBUTTON` at tick 11 in the sound log.

#### 4.8.6 The share dialog

**Opening.** In `gameType` 3, the key `h` (character 104) or the tab menu's `SHARE`, unless the local player is in
watch mode: `SHARE.GUI` opens with the dim mode (`ui-share-chat`, frame 19: `fade
ARMGEN.GUI 0 0 128 352 -24`, `blit SHARE.GUI 0 0 233 396 screen -324 -51`; the panel is placed by its file: x 324 and y 51 at 640 by 480, the file's own `xpos` and its `ypos` counted from the bottom (section 4.3.3), 233 by 396). The layer below is the one dimmed: with the tab menu open it is the tab menu, and the Watching option of the local slot, turned on in the control dialog, changes nothing of the dialog (`ui-share-flag`, kit v187: `h` at tick 30 over the tab menu opened at tick 5, frame 34: `fade TABMENU.GUI 0 0 510 33 -24`, the same two `blit`s, the list `PLYRLIST` with the two rows `Player 1 First` and `Player 2 First`, and the `OK` of tick 62 sends its four events, `PLAYERS_TRANSFER` twice, `PLAYERS_GIVE_UNIT` and `LOS_RADAR_SHARE_MAP`, stamped 63).

- The sliders `METAL` and `ENERGY`: knob size := the slider's height, range := its width - knob size (after the widgets'
  layout: 102 - 16 = 86 in the stored layer), **top** := the controller's `metal` (or `energy`) truncated to an
  integer, knob := 0; each change sets `METAL#` (`ENERGY#`) to its value as a decimal number, which sets the changed
  flag.
- `PLYRLIST` (a list of text rows): the names of the players, in slot order, that are `active`, of `type` 2 or 3, not
  in watch mode, and not defeated (`unitCount` not 0, or `unitsCreated` 0), each its `PlayerView.playerNames` entry. With no such player the dialog closes at once.
- `METAL#` and `ENERGY#` := `0`; the changed flag is set; the layer's keyboard mode turns on; the layer is redrawn.

The first frame of the dialog holds three draws (`ui-held-timers`, frame 179, tick 176, 702 interface items): the full draw (section 4.3.5: `blit
SHARE.GUI 0 0 233 396 screen -324 -51`, `blit SAVE%20UNDER 0 0 233 396 SHARE.GUI 0 0`, the background tiles, then the
gadgets) with the list still empty and the list's bar drawn with knob size 10 (section 4.3.8: 11 `sprite`s, `SLIDERS:0` at 66, `SLIDERS:1`
at 82, 98, 114 and 130, `SLIDERS:2` at 135, `SLIDERS:3` at 69, `SLIDERS:4` at 70, 73 and 75, `SLIDERS:5` at 78; then the 4 end buttons of the
sliders `METAL` and `ENERGY` below, and the 2 of the list's bar, `SLIDERS:6` at (176, 56) and `SLIDERS:8` at (176, 151)); then the bar alone
again, because the opening has filled the list and its knob became 54 (section 4.3.8, "Knob size from the list"): 26 `sprite`s and no end
buttons (`SLIDERS:0` at 66, `SLIDERS:1` at 82, 98, 114 and 130, `SLIDERS:2` at 135, `SLIDERS:3` at 69, `SLIDERS:4` at 70, 73, 76, ..., 115, 118
and 119, `SLIDERS:5` at 122); and the redraw after these
rules, with the list at (39, 59), 133 by 96 (its tiles from (36, 56)), 9 rows (the players 1 to 9, none of them defeated)
at a step of 15 (rows at y 61, 76, 91, 106, 121 and 136, so 6 shown), row 0 selected (`fade SHARE.GUI 41 61 173 77 30`), the
bar at x 176 from y 66 to 151 (knob 54, range 28, drawn at 69), and the sliders `METAL` and `ENERGY` at knob 0 with their
end buttons (`SLIDERS:16` at 49 and `SLIDERS:18` at 160, on y 188 and 222). The list's scroll mark (section 4.3.9) is the
clock of that draw. The list scrolls while the pointer is held above or below it, and the bar's end buttons repeat while
held, as sections 4.3.9 and 4.3.7 say (`ui-held-timers`: the hold below the list from tick 182 to 200 and above it to 216,
the press on the `METAL` end button of tick 221 to its release at 262; the click on row 0 at ticks 264 and 265 and on `OK`
at 267 and 268 send the two transfers of the table below, `from 0 to 1`, at tick 269).

**The gadgets of `SHARE.GUI`, in file order** (the order of every draw below; the stock file's, section 4.2): 1 label `TEXT`,
`TRANSFER RESOURCES` (attribs 18, centred); 2 button `CANCEL`; 3 button `OK`; 4 slider `METAL`; 5 label `Metal`; 6 slider
`ENERGY`; 7 label `Energy`; 8 stage button `SHARUNIT`; 9 label `METAL#` (text `METAL#`, at 174, 191); 10 label `ENERGY#` (text
`ENERGY#`, at 175, 223); 11 list `PLYRLIST` (at 39, 59, 133 by 101, group 50: the full draw cuts its height to 96 = 101 - 101 mod 16);
12 label `Select Player:`; 13 stage button `MAPINFO`; 14 slider `SLIDER`, the list's bar (group 50, at 176, 56, 16 by 105, knob size 10
in the file; 85 high from y 66 after layout); then the end buttons that layout adds, in the order of their sliders: `METAL`'s two,
`ENERGY`'s two, `SLIDER`'s two (`SLIDERS:6` and `SLIDERS:8`). So the list's bar is drawn after `MAPINFO`, not beside the list, and its
two end buttons are the last two items of a draw that has them. `METAL#` and `ENERGY#` are labels (section 4.3.9), not text inputs: until
the opening writes them, a draw shows the file's texts, the 6 glyphs `METAL#` from (174, 191) and the 7 of `ENERGY#` from (175, 223)
(`sprite SHARE.GUI 174 192 181 202 anims/hattfont11.gaf:Haettenschweiler%20(120):77:0,-1 174 191` is the `M`); after it, the readout
`0` (`sprite SHARE.GUI 174 192 180 202 anims/hattfont11.gaf:Haettenschweiler%20(120):48:0,-1 174 191` and `... 175 224 181 234 ...:48:0,-1
175 223`).

**The three draws of the opening, with their item counts** (`ui-held-timers` frame 179 holds items 8 to 533 of its 702 as these;
`ui-share-chat` frame 19 holds items 4 to 427 of its 446; the minimap composition comes before, the top bar, the minimap copy, the score
panel and the layers' copies after, as sections 4.1 and 4.3.5 say). After the dim `fade` and the two `blit`s (3 items):

1. **The full draw: 210 items in both frames**: the 28 background tiles, then the gadgets above in file order drawn in the state the file
   gives (the list with no row: its 63 tiles and nothing else; the labels `METAL#` and `ENERGY#` with the file's texts; the bar of
   `SLIDER` with knob size 10, active as its file says), then the 6 end buttons.
2. **The list gets its rows** (the opening's `PLYRLIST` step). The list's first row and selected row become 0, its row step is
   max(its `itemheight`, LH + 1) = 15, and its last first row is its number of rows less the rows that fit, floor(h / step) = 6 (9 rows,
   so 3; 0 when they all fit). When the rows do not all fit (rows × step > h = 96: `ui-held-timers`, 9 × 15 = 135), the bar `SLIDER` and the end
   buttons of its group become active and the bar alone is drawn, with the knob size of section 4.3.8 ("Knob size from the list"), 54:
   **26 items** in frame 179 (and no end buttons). When they do fit (`ui-share-chat`, rows of the slots 1 and 2, 2 × 15 = 30), the bar
   and its two end buttons become inactive and **nothing is drawn**: frame 19 has no item between its full draw and its redraw. Either way
   the changed flag is set.
3. **The redraw** (section 4.3.5, "A redraw", after `METAL#` and `ENERGY#` became `0` and the layer's keyboard mode turned on):
   **287 items in frame 179** (28 tiles, the gadgets, 6 rows with the `fade` after row 0's text, the bar's 26 items, and 6 end buttons:
   `METAL`'s `SLIDERS:16` at (49, 188) and `SLIDERS:18` at (160, 188), `ENERGY`'s at y 222, then `SLIDERS:6` at (176, 56) and `SLIDERS:8`
   at (176, 151)) and **211 in frame 19** (2 rows, the `fade` after row 0, no bar item, 4 end buttons). No draw of the dialog has a selection
   box when key commands are off, as in these two: the opener leaves key commands as they are (section 4.3.10), though the file's `defaultfocus` is `OK`; only the layer's keyboard mode turns on. With key commands already on (the tab menu turned them on: `ui-share-flag`, kit v187, frames 34 to 36) the full draw ends with the box around the whole panel (six `outline_lit`, `-1 -1 233 396 31` to `-6 -6 238 401 6`) and the redraw with the box on `OK` (`64 311 162 344 64 311 161 343 31` to `59 306 167 349 59 306 166 348 6`), so the draws hold 216 and 217 items, and every later frame redraws the layer in full (section 4.3.10, QW7: frames 35 and 36, 217 items).

The pass of the same frame redraws the layer once more (the changed flag, section 4.3.13): its items open the next frame's list
(`ui-share-chat` frame 20: the 211 items of frame 19's redraw again; `ui-held-timers` frame 180: the 287 of frame 179's redraw again, then the frame's 173 other interface items).

**A slider's value** is trunc(knob / (range - 1) × top), with the division and the product in single precision
(0 when range <= 1). Setting a knob from a value v (the speed page): v is limited to the top, f = v × (range - 1) ×
(1 / top) in single precision (the reciprocal as the single nearest to it), and the knob is f truncated, plus 1 when f
is not a whole number.

**Its controls**:

| Gadget | Plays | Effect |
| --- | --- | --- |
| `SHARUNIT`, `MAPINFO` (stage buttons `Chosen Units`, `Map Info`) | `OPTIONS` | the stage flips; changed; stays (`ui-share-chat`: frames 40 and 41, `stagebuttn1:3` then `stagebuttn1:1`; frames 45, 46) |
| `OK` | `OPTIONS` | `OPTIONS` is asked first, whether or not a row is selected (Unrecorded with none: the stored runs select a row first); then, with a selected row r (r >= 0), for the player P of that row: if P is still `active`, of `type` 1, 2 or 3, not in watch mode and not defeated: `Send` `PLAYERS_TRANSFER` from the controller to P with `resource` 1 and `amount` the `METAL` value, `announce` 1; then the same with `resource` 0 and the `ENERGY` value; then, when `SHARUNIT`'s stage is not 0, `PLAYERS_GIVE_UNIT` with P for each selected unit that is not a commander (its type's category names `COMMANDER`), not being built, not carried and carrying no unit, in the selection's order; then, when `MAPINFO`'s stage is not 0, `LOS_RADAR_SHARE_MAP` from the controller to P (payloads: `kit:docs/commands.md`, section 8). The dialog closes (auto-close) |
| `CANCEL` | `Previous` | the dialog closes |
| any other | none | stays |

The dialog's opening, a click on a row of the list, and the presses and holds of the sliders ask for no sound: the first sound of
`ui-share-chat` is `37 play OPTIONS`, and in `ui-held-timers` the list's scrolling (ticks 180 to 216), the slider's hold (ticks 220 to 262)
and the click on the row (ticks 264 and 265) have none, where the release on `OK` at tick 268 (frame 271) gives `268 play OPTIONS`,
counted in frame 272.

When it closes, its list of names is dropped. `ui-share-chat`: `h` at tick 15 (opens frame 19, whose list holds the two rows
`Player 1 First`, slot 1 of `type` 3 with no unit created yet, and `Player 2 First`, slot 2); row 0 of the list (player 1) at tick 21; a click on `METAL` right of the knob at tick 26 moves the knob to 1 (frame 31,
`SLIDERS:13` at 62) and `METAL#` to `1176` (frame 32); the same on `ENERGY` (frames 36, 37); `SHARUNIT` and `MAPINFO`
on (sounds at ticks 37 and 42); `OK` (sound at 47) sends the four events stamped 48
(`kit:reference/commands/ui-share-chat.txt`): `amount 1150484480` is the single 1176.0, and `PLAYERS_GIVE_UNIT unit 2 player 1`. The dialog's
close at frame 51 redraws the uncovered `ARMGEN.GUI`.

#### 4.8.7 The question after a defeat

A `SIM_EVENT_WATCH_PROMPT` (`kit:docs/sim-events.md`) whose argument 0 is the controller opens `YESORNO.GUI` with the
centred and dim modes (at (120, 190) for 400 by 100), in step 1 of section 4.1 at the event's place among its tick's
events. Its keyboard mode turns on; `CHOICE1` is its Enter gadget and `CHOICE2` its Escape gadget;
`CHOICE1` := `Yes`, `CHOICE2` := `No`, `TITLE` := `You're out!  Continue Watching?` (two spaces), all translated; the
layer is redrawn. A selected gadget plays `BigButton`: `CHOICE1` closes the question (auto-close) and sends no command;
`CHOICE2` sends `PLAYERS_LEAVE_GAME` and closes it (auto-close); any other stays. Its closing does nothing more. It is
not one of the dialogs that make a back to the main layout fail (section 4.4.2), so such a pop closes it. Recorded by `ui-watch-prompt` (kit v187; `gameType` 3, the Watching option on, a remote player in the game and no computer player): the event comes in tick 360, and frame 363 (`steps` 1: nothing is paused) holds, after the minimap composition, `fade ARMMAIN2.GUI 0 0 128 352 -24`, `blit YESORNO.GUI 0 0 400 100 screen -120 -190`, `blit SAVE%20UNDER 0 0 400 100 YESORNO.GUI 0 0`, the full draw (28 items: the file's `Title`, `Yes` and `No` with their quick-key underlines) and the redraw with the title the event sets (50 items), with no selection box (key commands are off), the battle items, and `blit screen 120 190 520 290 YESORNO.GUI 120 190`; frame 364 redraws the layer once more (50 items). The click on `No` (ticks 380 to 382) plays `BIGBUTTON` (tick 382) and sends `PLAYERS_LEAVE_GAME` (stamped 383); the stored display list ends at frame 378, before it. `Yes` and the closing: Unrecorded.

**The watch mode notice.** A `SIM_EVENT_WATCH_MODE_NOTICE` whose argument 0 is the controller opens the generic message
box (the frontend spec's 4.F.9, "The message box"), in step 1 at the event's place among its tick's events: `MSGBOX.GUI`
with the dim mode, the translated text
`You are placed in watch mode because you are hosting AI players which are still alive.  If you exit, they will be terminated.`
(two spaces before `If`) wrapped at 500 pixels, the box's width fitted to its lines, its `OK` shown and both its Enter
and its Escape gadget, its keyboard mode on. The opening makes the box's full draws (section 4.3.5), which drop every
pending code, and it ends with one whole update of section 4.3.13. That update therefore finds no key,
and of the input it has only the mouse (step 2, from the mouse queue and the current mouse event as the passes so far
left them; the events that step 6 of this frame handles are not yet among them). No code that waited reaches step 4
(Unrecorded). Selecting `OK` closes the box and does nothing more. The event pauses nothing, plays no sound and sends no
command; the box is not one of the dialogs that make a back to the main layout fail (section 4.4.2), so such a pop closes
it. With another argument the event does nothing (Unrecorded). Recorded by `ui-watch-notice` (kit v187; `gameType` 3, a remote player and a computer player in the game, the commander lost): frame 333 (tick 330, `steps` 1) holds, after the minimap composition, `fade ARMMAIN2.GUI 0 0 128 352 -24`, the first draw of `MSGBOX.GUI` at the file's size (`blit MSGBOX.GUI 0 0 372 272 screen -116 -82`, 34 items on the layer, the `blit`s apart, closed again by `blit screen 116 82 488 354 SAVE%20UNDER 116 82`), and the box at the fitted size, `MSGBOX.GUI#2`: 522 by 110 at (59, 185), the text in two lines (the break after `which`), `OK` at (427, 75), the full draw and the redraw of 124 items each, then the battle items and `blit screen 59 185 581 295 MSGBOX.GUI#2 59 185`; the frames after it keep `steps` 1. The click on `OK` (525, 270; ticks 340 to 342) draws it pressed in frame 345 (`BUTTONS0:21`) and the box closes in frame 346 (`blit screen 59 185 581 295 SAVE%20UNDER#2 59 185`); no sound and no command at any point.

#### 4.8.8 The unit information dialog (F1)

**Opening.** Code 226 without Shift (section 4.7, "The game keys") opens `UNITINFOx.GUI` for the unit type it finds. The dialog pauses nothing (`steps` is 1 in every frame of `ui-unit-info`), plays no sound when it opens, and sends no command. Unrecorded: a clear of the selection while it is open.

**A second dialog over the first.** Each F1 that finds a unit type (section 4.7, "The game keys") opens one more `UNITINFOx.GUI` over the layers there are, whether or not a dialog is already open, and nothing closes an earlier one. The target names follow section 4.3.5's rule: the first dialog is `UNITINFOx.GUI` with the save-under `SAVE%20UNDER#2` (frame 24, as in frame 28 of `ui-unit-info`), and, while it lives, the second is `UNITINFOx.GUI#2`, with the save-under `SAVE%20UNDER#3`, and the third `UNITINFOx.GUI#3` with `SAVE%20UNDER#4` (frames 54 and 84). Each dialog reads its own type: its picture target is named for that type (`unitpics\CORAK.PCX` for the second, `unitpics\ARMPW.PCX` for the third), its `NAME` and its sixteen labels are that type's, and its opening items are those of "What the opening also sets" above, in the frame that handles F1 (recorded for the second and third dialogs by their items; any other state of a lower dialog is Unrecorded). The unit is the one under the pointer even when the pointer is inside an open dialog's rectangle, on a spot with no gadget: `ui-unit-info-picture` has the pointer at (524, 330) inside the first dialog's rectangle and the second F1 opens the dialog for the `CORAK` there (a pointer on a gadget of the dialog: section 4.7). `ui-unit-info-picture` (the Arm constructor `ARMCK`, the Core `CORAK` and the `ARMPW`, each standing still on The Pass, the pointer resting on each in turn at (384, 330), (524, 330) and (384, 400), F1 at ticks 20, 50 and 80, `key down esc` at ticks 30, 60 and 90; the dialogs open in frames 24, 54 and 84, each F1's event being in the record of the frame before): the first opens in frame 24 for `ARMCK`, as frame 28 of `ui-unit-info` has it for `ARMPW` with the same save-under `SAVE%20UNDER#2`; the second opens in frame 54, whose list holds, in this order, the first dialog's picture `blit UNITINFOx.GUI 20 32 116 128 unitpics\ARMCK.PCX 20 32` (the first dialog was the top layer in the previous update), the minimap composition, the second dialog's opening items (`blit UNITINFOx.GUI#2 0 0 325 190 screen -221 -145`, `blit SAVE%20UNDER#3 0 0 325 190 UNITINFOx.GUI#2 0 0`, the 18 tiles, `DONE`'s 4 items and the `fill`: 25 in all), then the battle items; and its last items are one `blit screen 221 145 546 335 <layer> 221 145` for each dialog from the lowest to the highest (`UNITINFOx.GUI`, then `UNITINFOx.GUI#2`; three in frames 84 to 126, ending with `UNITINFOx.GUI#3`), before the cursor line. Frame 55, the first update with the second dialog on top, is frame 29's counterpart: the second dialog's redraw (the 18 tiles, `DONE`, the `fill`, the glyphs of its `NAME` and the 98 lit glyphs of its labels, all of the second type) and then `blit UNITINFOx.GUI#2 20 32 116 128 unitpics\CORAK.PCX 20 32`; every later update (frames 56 to 83) draws that blit and no redraw. The lower dialogs draw nothing but their final `blit` while another dialog is above them: from frame 55 on there is no picture `blit` for the first, and from frame 85 on none for the second; the third dialog's picture is `blit UNITINFOx.GUI#3 20 32 116 128 unitpics\ARMPW.PCX 20 32` from frame 85, after its redraw in frame 85. The stored run's `key down esc` events (ticks 30, 60 and 90) make no key code (section 4.7, "Key codes": every key press other than the listed ones makes no code, Escape's included, and the run sends no character event), so they change nothing: the layers stay, the picture is drawn in the following updates as before, and the list has no item of its own (no close, no `blit` back from a save-under); the dialogs of this run are never closed. A real Escape, whose character event makes code 27 (section 4.7, row 27), is Unrecorded here. **The pointer and the cursor.** The dialog's own panel (the background gadget) is never the hovered gadget: with the pointer on a spot inside a dialog's rectangle that has no other gadget the hover gadget is none and the hover unit is the unit under the pointer (the bottom panel of frame 44 is the Core unit's, with the first dialog on top). The cursor line is `cursornormal` in every frame from the one after an opening while the pointer is inside the rectangle (section 4.3.13, step 6: frames 25 to 73; frame 24, whose draw comes before the opening's pass, shows `cursorselect`) and the battle's mode once it is outside (`cursorselect` over a unit from frame 74, the pointer at (384, 400)). Unrecorded: the close of a dialog that has one above it, `DONE` on a lower dialog, F1 with the pointer on a label, `HOTR` or `NAME` of a dialog (the gadget's name is no unit type, so nothing opens, as row 226 says of any hovered gadget), a second F1 for the same unit type while one is open, and a fourth dialog.

**The layer.** The layer's name in the items is `UNITINFOx.GUI`, with a lower case `x`; its file is `guis/Unitinfox.GUI` (a name is looked up without regard to case). Its gadgets, in file order, are the panel (325 by 190 at (203, 105), with no background name, so the tiling of section 4.3.6; `crdefault`, `escdefault` and `defaultfocus` all `DONE`), 1 `DONE` (a button at (20, 145), 96 by 20, attribs 2, text `OK`), 2 `HOTR` (a hot spot at (20, 32), 96 by 96, not clickable) and 3 `NAME` (a label at (20, 14), 257 by 12, attribs 1, text empty). It opens in the view-centred mode with no dimming, at (221, 145) (`(640 - 128 - 325) / 2 + 128` and `(480 - 190) / 2`); key commands and the layer's keyboard mode stay off (no `outline_lit` is drawn although `defaultfocus` names `DONE`). `ui-unit-info`, frame 28 (the opening comes after the minimap composition and before the `terrain`, section 4.1, step 4): `blit UNITINFOx.GUI 0 0 325 190 screen -221 -145`, `blit SAVE%20UNDER#2 0 0 325 190 UNITINFOx.GUI 0 0`, the 18 tiles of the background (`anims/commongui.gaf:BackTile`, frames 0, 1 four times, 2; 3, 4 four times, 5; 6, 7 four times, 8, at x 0, 64, 128, 192, 256, 261 and y 0, 64, 126), `DONE` (`sprite UNITINFOx.GUI 20 145 116 165 anims/commongui.gaf:BUTTONS0:12:0,0 20 145`, the glyphs of `OK` at 60 and 68 and `line UNITINFOx.GUI 60 160 68 161 60 160 67 160 2`) and the hot spot's `fill UNITINFOx.GUI 20 32 116 128 85` (it has no picture yet: section 4.3.9; 85 is `C[7]` of the stored palette): 25 items; and, as in every frame of the dialog, `blit screen 221 145 546 335 UNITINFOx.GUI 221 145` (section 4.3.5, "The layers' blits") before the cursor line.

**What the opening also sets after the full draw**, in the frame that handles the code (their order is not observable):

1. The unit's picture (the gadget `HOTR` keeps its `fill`; the picture reaches the screen only through the blit below): the file `unitpics/<UnitName>.PCX` (the type's unit name as its FBI file spells it: `ARMPW`, `ARMLAB`) is decoded as the frontend spec's 4.A.5.1 says (the file `unitpics/<UnitName>.PCX` in place of `bitmaps/<name>.PCX`, the file's own size, 96 by 96 here, and no setting of the screen's palette), without the picture cache and with no `pixels` item, into a picture target named `unitpics\<UnitName>.PCX`: the module makes the target (the file's size, 96 by 96 here, and the name above) and makes no `Pixels` call for it, as the frontend spec's C-Q1 says of its backing pictures. A missing file is Unrecorded.
2. Sixteen labels are added to the layer after `NAME`, each named `TEXT`, 15 high, `325 - x - 5` wide, left aligned (attribs 0x411) and with flash level 15. They are not laid out (section 4.3.3), so they keep flash level 15 and draw every glyph as `sprite_lit` with light row 15. First the eight headings, translated as section 4.2 says (each heading, `m/s`, `m/s/s`, `deg/s` and `N/A` is its own English text as the key): `Cost` at (130, 32), `Energy` (140, 47), `Metal` (140, 62), `Build Time` (140, 77), `Statistics` (130, 92), `Max Velocity` (140, 107), `Acceleration` (140, 122) and `Turn Rate` (140, 137). Then the eight values, each at x 240 and y `32 + 15 k`, k from 0 to 7:

   | k | text |
   | --- | --- |
   | 0 | a line feed (no glyph, no item) |
   | 1 | the type's `buildcostenergy`, truncated, as `%d` |
   | 2 | its `buildcostmetal`, truncated, as `%d` |
   | 3 | its `buildtime`, truncated, as `%d` |
   | 4 | a line feed |
   | 5 | when the low byte of the type's `BMcode` is not 0, `%.1f %s ` (with a trailing space) of A and `m/s`; else `N/A` |
   | 6 | `%.2f %s` of B and `m/s/s`; else `N/A` |
   | 7 | `%.0f %s` of C and `deg/s`; else `N/A` |

   With v the type's `maxvelocity` and a its `acceleration`, each as the 16.16 integer of the FBI number (the number times 65536, truncated), and t its `turnrate` as an unsigned 16-bit integer, in double precision: A = 30 x single(single(v) x 1.52587890625e-05) x 0.4, B the same with a, and C = 30 x t x 0.0054931640625. The strings `m/s`, `m/s/s`, `deg/s` and `N/A` are translated, and `%.1f`, `%.2f` and `%.0f` round as the C library's do. `ui-unit-info`: `ARMPW` gives `697`, `53`, `1452`, `21.6 m/s ` (v 117964), `1.20 m/s/s` (a 6553) and `185 deg/s` (t 1120); the Kbot Lab (`BMcode` 0) gives `1130`, `705`, `6760` and `N/A` three times.
3. The text of `NAME` becomes the type's `Name`, translated (`Peewee`, `Kbot Lab`).
4. The changed flag is set.

Nothing is drawn after the full draw in that frame: the redraw is the update's (section 4.3.13, step 5) in the pass of the same frame, so its items open the next frame's list. `ui-unit-info`, frame 29 holds, in this order, the 18 tiles, `DONE` (4 items), the hot spot's `fill`, the 6 glyph `sprite`s of `NAME` (`Peewee`, from (20, 14)), the 98 `sprite_lit` glyphs of the sixteen labels (65 of the headings and 33 of the values; `Cost` and `Statistics` have no value), then the picture's `blit` (below), the minimap's composition, the bottom panel's items and the final blit of the dialog. Frame 63 (the Kbot Lab, 7 glyphs of `Kbot Lab` and 85 lit glyphs) is the same.

**The picture.** Each update whose top layer is this dialog draws the picture once, with one item, `blit UNITINFOx.GUI 20 32 116 128 unitpics\ARMPW.PCX 20 32`, unless the pass selected `DONE` first. It comes after the redraw's items when the pass redraws (frame 29), and, when it does not, it is the first item of the next frame's list, after the `picture @RADAR%20MAPPED` line when the frame has one (frame 33) and before that frame's `blit RADAR%20FINAL` run (frames 30 to 39); in frames 40 and 86 (the press of `DONE`) the pressed button's items come before it. It is not drawn while another layer is the top layer (frames 75 and 76, with the chat open); the redraw that closes the chat over the dialog (frame 77) draws the `fill` and no picture, and the next update's blit comes in frame 78.

**`DONE`.** Section 4.3.7 as for any button: pressed in the pass of the button-down (frame 39), so frame 40's list starts with `BUTTONS0:13`, the glyphs at 61 and 69 and `line UNITINFOx.GUI 61 161 69 162 61 161 68 161 0`, then the picture's blit. A release on it selects it: it plays `SMLBUTTON` (the sound table's `smlbutton`, no position) and the layer closes. `ui-unit-info`: `37 play SMLBUTTON -585 - - -` for the release listed in frame 40 and `83 play SMLBUTTON -585 - - -` for frame 86's, each counted in the next frame. Every other gadget of the layer does nothing.

**The close** is section 4.3.4's: the picture is freed, the layer's hot gadget, focus and hover are cleared, `blit screen 221 145 546 335 SAVE%20UNDER#2 221 145` is made, and the layer below becomes the top layer and is dirty. `ui-unit-info`, frame 41: the 4 items of the released `DONE` and the close's `blit` start the list, before the minimap composition; then, with no hover unit, the bottom panel's tile alone (`sprite PANELBOT`, section 4.5); and `blit screen 0 128 128 480 ARMLAB1.GUI 0 128` before the cursor line. It has no picture's blit and no final blit of the dialog. Frame 87 is the same.

**The mouse and the bottom panel while it is open.** A button event inside the dialog's rectangle ((221, 145) to (545, 334)) is taken by the dialog's update (section 4.3.13, step 2), whatever lies under it. For a press the battle view then handles the current mouse event, which is a move, so no box starts; the release is handled as itself and does nothing, since no box is held (section 4.7, "The left button"). So a click on `DONE` makes no `outline`, no command and no change of the selection (`kit:reference/commands/ui-unit-info.txt` holds only its header). While the dialog is the top layer (with the chat open, frames 75 to 77, the cursor is the battle's mode), each pass of the update with the pointer inside the rectangle sets `cursornormal` (section 4.3.13, step 6); only a pass that takes in a move input leaves the battle's mode instead (the battle view's handling of the move comes after the update), and a pass that takes a press, a release or nothing leaves `cursornormal`: `ui-unit-info`, the move into the rectangle at tick 35 (frame 38; the draw of a frame comes before its pass) shows `cursornormal` in frame 38, `cursormove` in frame 39 and `cursornormal` in frames 40 and 41 (the layer closes in frame 40's pass, and frame 42 shows `cursormove` again); the move at tick 80 (frame 83) gives `cursormove` in frame 84, `cursornormal` in frames 85 to 87 and `cursormove` again from frame 88. The hovered gadget is the active gadget of the layer under the pointer (step 7, labels and `HOTR` included). The bottom panel names a unit only for a gadget whose name is a unit type, so over `DONE` it draws its tile alone (frame 39), and with the pointer on no gadget it shows the hover unit again (frame 29: `Kbot Lab`). Opening the dialog clears the hovered button that the side panel had (frame 29's bottom panel is the hover unit's, `Kbot Lab`, and holds no `Peewee` text).

**Keys while it is open.** The layer's keyboard mode is off, so the keys are the game keys of section 4.7. Enter opens the chat over the dialog (`SMALLBUTTON`, stamped 71; the Enter stamped 91 comes after the dialog's close and opens the chat over the page below, frame 94): frame 74 of `ui-unit-info` holds `fade UNITINFOx.GUI 0 0 325 190 -24`, `blit TALK.GUI 0 0 512 33 screen -128 -447` and `blit SAVE%20UNDER#3 0 0 512 33 TALK.GUI 0 0` (`#2` is the dialog's). The typed `h` and `i` go to the chat, its Enter sends the line and the chat closes in frame 77: `blit screen 128 447 640 480 SAVE%20UNDER#3 128 447`, then the dialog's redraw (115 items: the 18 tiles, `DONE`'s 4, the `fill`, `NAME`'s 7 and 85 lit glyphs, no picture), then the battle items and the final blit of the dialog. Unrecorded: a click outside the dialog's rectangle while it is open, Space and the other game keys, the quick key of `DONE`, the forms with Ctrl, a missing picture file, and a hover unit the viewer does not see.

### 4.9 What the battle view reads of this part

The battle spec draws some of its items from this part's state (its 4.A.5 "Selection boxes, the drag box and the placement box", 4.A.6 "The order overlays (markers)" and 4.A.8 "Hit point bars, group digits and the other stage items", and its "Pointers"), and
gives no rule for that state. Each value is as it stands when the battle view draws, in step 5 of section 4.1: after
the pass before step 1, where the frame has one, the ticks of step 1, the deselection of step 3 and the pending key of
step 4, and before the pass of step 6. So in a frame whose events a pass before step 1 handles (section 4.1, "Input
passes") the draw shows what they set; in any other frame its events are not yet handled, the held states apart
(section 4.1, "Words used in this part").

| Value | What it is | Section |
| --- | --- | --- |
| the selection | the set of unit ids section 4.7 keeps; a key of step 4 that changes it shows in the same frame, though its `Select` record has a later frame's tick, the next one's in a running game (`ui-scroll-groups`, frames 305, 325 and 655) | 4.7 |
| the unit index | the side panel's focus unit, the unit of its build page, or none | 4.4.2 |
| the hovered unit | the hover unit, or none | 4.7, "The hover unit" |
| the order mode | 1, or the mode of section 4.7's words (14 while a build site is placed) | 4.7 |
| the definition being placed | the unit type of the build button that set order mode 14 | 4.4.5, 4.4.7 |
| the build site | its cell, its validity and its height `h` | 4.4.7 |
| a box in progress, and its start and end points | whether a box is held, and its start and end (PX, PY, PZ) in whole pixels | 4.7, "The left button" |
| Shift held | the held state of key 16, from the frame's input events as section 4.1 counts them | 4.1 |
| the pause | on while the Pause key's pause, the options menu or the exit menu holds the game | 4.8.1, 4.8.2, 4.8.4 |
| the health bars | the option the keys `!` `#` `*` `` ` `` `~` toggle | 4.7, "The game keys" |
| the console lines | each `+` line of the chat line, which the battle spec's console commands (`+showranges`, `+dither`, `+fshadow`, `contour`, `light`, `+clock`, `ScreenChat`, `SelBoxes`, `NoShake`, `Shading`, `AntiAlias`, `Shadow`, `TShadow`, `RCache` and `Logo` among them) read in the frame the line is sent | 4.7, "The chat line and `Console`" |
| the message log's options | the message lines and the text scroll: 10 and 10 at a test-mode run's start, then as the speed page's `MAXLINES` and `TXTSCROL` sliders, its `UNDO` (the backup's values) and `RESTORE` (10 and 10) and the panel's `CANCEL` (the backup's values) set them | 4.8.3, "The speed page" |
| the squad numbers of a squad key's frame | in the frame that takes a squad key, the numbers the key gives (n for each selected unit it sends n for, none for each unit it sends 0 for); the views hold them from the next frame | 4.7, "The game keys" ("Make group n") |
| the game speed | the options menu's requests (`Speed`, and the speed line at the slider's right end) and its restores (`RestoreSpeed`), which with the speed keys make the speed held | 4.8.3; 4.7, "The game speed" |
| the visual options | shadows, unit shadows (the battle spec's 4.C.9, "The three shadow options") and feature shadows (`B-Opt-1`), shading, anti-alias and dithered fog (`B-Opt-2`), as the visual page's controls, its `UNDO` and `RESTORE` and the panel's `CANCEL` set them (`BSHADOWS` sets the three shadow options together), besides the console lines; and the drop of every kept picture that `SHADING`, `ANTI` and `BSHADOWS` make (`view-shadow-again`, `view-picture-again`, `view-shadows-off`, `view-shading-off` and `view-anti-alias-off`: `cache` `n` on every `model` item of frame 36; `view-shadow-again` and `view-picture-again` also have no feature shadow in frames 36 to 41) | 4.8.3, "The visual page" |
| debug mode, debug info and the debug overlay number | the keys F11, `i` and `m` (the battle spec's 4.A.4 "The map debug overlay and the cursor cross" states what they set) | 4.7, "The debug keys" |
| Space held, and whether a text input has the focus | the status panel's test | 4.1, 4.3.10 |
| whether a text line is open | a text input that has the focus, the chat line's among them, takes the waiting keys | 4.3.9, 4.7 |
| the open dialogs | the layers of section 4.3 that are open over the battle view | 4.3, 4.8 |

**The box's frames.** A left press on the battle view in order mode 1 starts the box in the input pass of its frame
(section 4.7, "The left button"), with start and end at the pressed point, so the draw of the next frame shows a box of
one pixel, whether the press is the start of a click or of a drag. Each later pass moves the end to the point of its own
event, and the release does not move it. So a click is a box of one pixel from the frame after the press to the frame
of the release, and the selection it makes is drawn (its selection boxes, the battle spec's 4.A.5) one frame after the
release's frame. `ui-click-select`: the press is listed in frame 14 (tick 11) and the release in frame 15 (tick 12);
frame 15 holds `outline screen 384 240 385 241 384 240 384 240 255`, the one-pixel box (the pointer at 384 240), frame
16 holds the four `line` items of unit 1's selection box and the two range `circle` items of its minimap picture, and
the UI log has `13 select 1`. `view-overlays`: the press is listed in frame 116 (tick 113) at 300 270, frame 117 holds
the one-pixel box (`outline screen 300 270 301 271 300 270 300 270 255`), the move of frame 117 (340 300) gives the two
`outline` items of frame 118 (the second, in colour 0, one pixel inside the first), and the release is listed in frame
133, whose draw still holds the box (end 430 350).

**What the minimap reads.** The minimap composition of step 1 reads the hover unit and the selection as the pass of
step 6 of the frame before, or the pass before step 1 of its own frame, left them: steps 2 to 4 of its own frame come
after it. So a hover or a selection that a pointer move or a click makes in step 6 of frame F is in the minimap's
`radlogohigh` and range rings of frame F + 1, the frame that also draws its cursor and its selection boxes
(`ui-click-select`: the move listed in frame 13 gives the cursor `cursorselect` and the `radlogohigh` of unit 1 in frame
14; the release listed in frame 15, the range `circle`s in frame 16). A selection that a key makes in step 4 is in the
battle draw of its own frame (the first table row) and in the minimap's rings one frame later, and the same holds for a
deselection of step 3 (Unrecorded: no stored selection by a key is of a unit that has a range ring).

Stored `battle` items that show this state: the placement box of `view-overlays` (frames 66 to 107, both colours), of
`ui-build-place` and of `ui-view-place`; the selection boxes of every scenario with a selection; the drag box of a left
press in the view (`view-overlays`, frames 117 to 133: one pixel in frame 117, then two `outline` items, a drag); and the order overlays of the selected, hovered and
unit-index units while Shift is held (`ui-scroll-groups`, frame 46).

### 4.10 The camera's followed shot (view 3.2)

This section completes the battle spec's 4.E.4 "The per-tick step of the camera" (its step 1, the follow position) and its
E-U3 "The camera follows a projectile" for a followed shot. E-U3 has the module look for the shot's row in
`PlayerView.projectiles` (its Gap), keep a pinned count set from the weapon's hold time, and says that no stored scenario
follows a shot of a weapon with a hold (stale since `reference-traces-v95`); `view-follow-held-shot` does, and the shot leaves `projectiles` while it is still followed.
Version 3.2 of the view gives the module the point the camera follows (`kit:docs/view.md`, "The world"), so that **the module needs no search for a row, no weapon definition and no pinned count of its own**:
the rule below replaces E-U3's way of finding the point and of counting the hold, and every other part of 4.E.4 stands as
the battle spec states it: from the point `P` the target, the approach, the shake and the clamp (its steps 2 to 5), and
the followed unit when there is no `P` (its step 1, second case). The unit the camera follows is still the battle spec's
(its 4.E.6 and 4.E.7: `t`, `T`, Ctrl+C), and the interface's keys of "The game keys" reach it as before. Which unit fires
the shot and which weapon it is no longer matter to the module: the view says whether a shot is followed.

**The fields.** `followShot`, `followHold`, `followX`, `followY` and `followZ` of the `PlayerView` of a tick are the state
the camera's step of that tick **left**: the step of a tick runs before the view of that tick is filled. `followHold` is the
ticks of the hold still to be taken after that step. `followX`, `followY` and `followZ` are 16.16 values, as the position of
a unit and of a shot are. Exactly one of three cases holds in each view (`kit:docs/view.md`): `followHold` not 0 (the point is
the place the shot ended at; `followShot` is 0); else `followShot` 1 (the point is the shot's position at this tick); else
all five are 0.

**The follow position of a tick's step.** In the step of tick `t`, with `H(t)` the `followHold` of the view of tick `t`, the
follow position `P` of 4.E.4's step 1 is, in this order:

1. when `H(t)` is not 0: `P = (followX, followY, followZ)` of the view of tick `t`: the held place, whatever else is
   followed or tracked;
2. else when `H(t - 1)` was 1 (the view of the tick before holds one tick of the hold left, which the step of tick `t` takes
   and so ends: the view of tick `t` already shows `followHold` 0 and no point, or the point of a new shot that the
   followed unit fired in that tick, which the hold outranks: Unrecorded): `P` is the point of the view of tick
   `t - 1`, the same held place; no hold remains after it;
3. else when `followShot` of the view of tick `t` is 1: `P = (followX, followY, followZ)` of that view, the shot's position
   (the row of `projectiles` is not read: the shot may be out of sight and have no row);
4. else, as 4.E.4 says: the followed unit's position when a unit is followed and alive, else no `P`.

4.E.4's steps 2 to 5 then run with that `P`: the target is `Clamp(s16(px >> 16) - HX, s16((pz - (py >> 1)) >> 16) - HY)`,
with the height halved before the whole part is taken (so a held place below the ground, `followY` negative, raises the
target's row by half of it), then the approach, the shake and the clamp. The tick of a hold therefore counts as the battle
spec's pinned ticks do: a weapon whose hold time is 1 second holds the place for 30 ticks, the first 29 of them at
`followHold` 29 down to 1 (rule 1) and the 30th, with `followHold` 0, by rule 2. The place held is the shot's position at the
tick that ends it (the tick whose view first shows `followHold`, with `followShot` 0), which is not the position of the
tick before: the shot's last position can lie below the ground (`followY` -86348 at tick 102 of `view-follow-held-shot`).

**What the module keeps.** From the view of the tick before, only `followHold` and the three coordinates, for rule 2: no
pinned count, no pinned position and no followed shot of its own. A call of the battle spec's `StopFollow` (4.E.7: the
centre on the pointer or on the minimap, `Restore`, the start of a mouse-scroll, the commander focus) clears the hold as it
clears the followed unit: when one was made since the step of tick `t - 1`, rule 2 does not apply (the later views show
`followHold` 0 as the step of the next tick would leave it; Unrecorded: no stored scenario stops the follow while a shot
is followed or held). A `Follow` (`t`, `T`, Ctrl+C) leaves the hold and the shot as they are, and the view shows them.

**A frame of several ticks and a hold of one tick.** A frame with `steps` above 1 has the view of its last tick alone: the
module reads that view at every step of the frame, as the battle spec's E-U25 says (Unrecorded: neither stored scenario with
such frames follows a shot). A weapon whose hold time in seconds times 30, truncated, is 1 leaves a view that shows
`followHold` 0 and no point in the tick that takes the held place, so rule 2 has nothing to read (Unrecorded: no stock
weapon has a hold of 1 tick, the battle spec's E-U3 giving the stock holds as none or 1 second).

**The stored evidence.** Every stored view and recording of `view-follow-held-shot` is of the 3.2 view: a selected Big
Bertha (unit 2, `13 select 2`, `ViewUnit.immobile` 1, `x` 39321600, `y` 65536, `z` 19398656) is followed after the key `t`
of tick 20 (the battle spec's 4.E.6), and fires one shell at tick 70 (`order` of tick 30). The map is `The Pass`:
`playWidth` 3552 and `playHeight` 1504, so the clamp's limits are 3040 and 1088, which no target here reaches.

| Ticks | `followShot` | `followHold` | The point | The follow position |
| --- | --- | --- | --- | --- |
| 1 to 69 | 0 | 0 | none | none for ticks 1 to 21; from tick 22 the Bertha (rule 4) |
| 70 to 101 | 1 | 0 | the shell: `39284511 3369252 24255228` at 70 to `37968561 148042 78324064` at 101, `followX` falling 42450 and `followZ` rising 1744156 each tick | the shell (rule 3) |
| 102 | 0 | 29 | the place the shell ended at: `37926111 -86348 80068220` | the held place (rule 1) |
| 103 to 130 | 0 | 28 down to 1, one less each tick | the same point | the held place (rule 1) |
| 131 | 0 | 0 | none | the held place of tick 130 (rule 2) |
| 132 to 149 | 0 | 0 | none | the Bertha (rule 4) |

`projectiles` holds the shell (`spawnTick` 70, `weaponIndex` 72, `attackerOwner` 0) at ticks 70 to 75 only, its `x`, `y`
and `z` equal to the point there, and no row from tick 76 to the tick of its end, 101 (the stored views of ticks 90, 110, 130
and 145 have `projectileCount` 0 and, in that order, `followShot` 1, `followHold` 21, `followHold` 1 and all five 0).

Steps 1 to 5 with these views reproduce **every** `scroll` record of `view-follow-held-shot` (the 56 of its UI log: the
start `1 scroll 304 32`, ticks 22 to 27, 70 to 107 and 132 to 142), and every tick without one leaves the scroll as it
was (ticks 28 to 69, 108 to 131 and from 143: the scroll is one pixel from the target on an axis, which the approach does not
move, as the battle spec's step 3 says). Without rule 2 the records from 131 on come one tick early (`131 scroll 333 693`,
where the stored record is `132 scroll 333 693`, and every later record of the return comes a tick early), while the
records up to tick 130 agree with or without it. The same rules, with rule 3 in place of E-U3's row search, reproduce the 105 records after
the first of `view-follow-structure` (36 ticks with `followShot` 1, never a hold), where E-U3's search agreed with them
too. Section 7.20 works the ticks 22, 70, 76, 102, 131 and 132.

### 4.11 Screen sizes other than 640 by 480

Five stored scenarios of the kit `interfaces-v236` / `reference-traces-v115` run the match at another size, set by the scenario's
`screen` line (`kit:docs/scenario-format.md`, section 3.7): `screen-panels-1024` (1024 by 768, a finished Arm lab selected, its build
menu, then F1 over a build button and the dialog's OK), `screen-options-1024` and `screen-options-1600` (the options menu and
the pages of its panel, the game paused, at 1024 by 768 and at 1600 by 1200), `screen-hover-1600` (1600 by 1200, the mouse
resting on an own unit, an enemy unit and an own plant just begun, with nothing built) and `screen-chat-1024` (1024 by 768, the chat line, the tab
menu and the share dialog opened and closed in turn). W and H of this chapter are `PresentationLoad.width` and
`height` of the match; the menus and the loading screen before it stay at 640 by 480. **Which sizes:** 3.1c offers 640 by
480, 800 by 600, 1024 by 768, 1280 by 1024 and 1600 by 1200. Every rule below that names a recording is recorded at the sizes of
that recording only; the same rules are the module's own choice at 800 by 600 and 1280 by 1024 (Unrecorded). At a size 3.1c
does not offer (2100 by 900, say) nothing is recorded and the module's choice is its own.

**The first frames.** Frames 1 and 2 (tick 0, the load screen: the frontend spec's 4.A) are drawn at 640 by 480 at every size and
are the items of the other scenarios that start in their match (frame 1: `clear screen 0 0 640 480 0` and the hourglass cursor; frame 2: the load
screen's pictures, `pixels bitmaps\loadgame2bg.PCX 0 0 640 480 ...` and `clear screen 0 0 640 480 0`): the display digest of frame 1 (`kit:reference/display`) is that of every scenario that starts in its match, and that of frame 2 is `6a45bc40a9a3cf98` in the five of this section and in most scenarios on The Pass: it depends on the map (its radar picture), the viewer's side (its panel picture) and the match's other settings, as at 640 by 480, and not on the size. Its six items, in the stored order, are the pictures of the frontend spec's load screen: the `RADAR MAPPED` picture at (11, 0), 19 by 16, `bitmaps\loadgame2bg.PCX` at (0, 0) 640 by 480, `RADAR PICTURE` at (0, 0) 126 by 53, `RADAR FINAL` at (11, 0), 19 by 16, `ARMMAIN2.GUI` at (0, 0) 128 by 352 and `clear screen 0 0 640 480 0`: the other digests of The Pass (11 of its 102 scenarios) come from the settings of those matches, as at 640 by 480 (the frontend spec's 4.A.6 and the battle spec's 4.E.14 give the six items). Frames 1 to 3 are in the `frontend` scope (the display digest of each is the scope's digest), not in the `battle` or `interface` scope. **The screen of a module at another size.** `TargetCreate` of `screen` is legal in `Load`, outside a frame, as well as in a frame. No `screen` exists when `Load` runs: one made by a `TargetCreate` in `Load` has that size, and when the module has made none, the first frame makes it with the match's size (the host of a test-mode run takes the size from the load record). `TargetCreate` of it only grows it: a request that is bigger on neither axis does nothing, a request bigger on at least one axis takes the larger of each axis and clears the surface; it never shrinks it. The logged `clear` takes the size `screen` has at that moment, whatever the clip. Frames 1 and 2 are recorded at 640 by 480 (frame 1 of `screen-hover-1600`, `screen-options-1024` and `screen-panels-1024`: `clear screen 0 0 640 480 0`), so for a match at another size the module makes `screen` 640 by 480 in `Load`, before anything has drawn (no call at 640 by 480), and makes it the match's size (`TargetCreate` of `screen` at `W` by `H`) before frame 3's `clear`. A live host sets the size of `screen` exactly instead, so the same two calls give it 640 by 480 and then the match's size.
Frame 3 (tick 0, no view) is the first that
holds the size: `clear screen 0 0 W H 0`, then the first tile of `PANELTOP` at (129, 0), of `PANELBOT` at (129, H - 32) and
`PANELSIDE` at (0, 0), each at that position plus the frame's offsets, then the cursor line, still
`cursor anims/cursors.gaf:cursorhourglass 320 240`: the cursor is drawn at (320, 240) at every size, and the cursor lines of the frames after it (`cursorhourglass 320 240` in frames 3 and 4 and `cursornormal 320 240` from frame 5, in all five scenarios) keep it there until the first mouse move. At 1600 by
1200: `clear screen 0 0 1600 1200 0`, `sprite screen 129 0 642 32 anims/armint.gaf:PANELTOP:0 130 0`, `sprite screen 129 1168 642
1200 anims/armint.gaf:PANELBOT:0 129 1135`, `sprite screen 0 0 129 480 anims/armint.gaf:PANELSIDE:0 0 0`; at 1024 by 768 the clear
is `0 0 1024 768`, the bottom tile `129 736 642 768 ... 129 703`. Its display digest therefore differs from that of
640 by 480 (the clear and the bottom tile hold the size), and so does every frame after it; it also depends on the viewer's side (`armint` or `corint`, section 4.5, "The light bars"), as at 640 by 480, where among the 155 scenarios of kit v235 that start in their match at 640 by 480 and are not a loaded saved game, 13 (Core viewers) hold `78a12a5bfca74b2e` and 142 (Arm viewers) hold `3976862d1e199a9a`; at 1600 by 1200 it is `ece1f370860ad7ec` and at 1024 by 768 `8feb82757868f330` (Arm viewers). Only the first tile of each is drawn
in frame 3: the later tiles come with frame 4.

**The top bar and the bottom panel.** The tiles of section 4.5 run to W: at 1600 by 1200, frame 4 draws `PANELTOP` at 129 to 642,
then `sprite screen 642 0 1155 33 anims/armint.gaf:PANELBOT:0 642 -33` and `sprite screen 1155 0 1600 33
anims/armint.gaf:PANELBOT:0 1155 -33`; at 1024 by 768 the second (and last) tile is `642 0 1024 33`. The bottom panel's tiles are `129 1168 642 1200`,
`642 1168 1155 1200` and `1155 1168 1600 1200` (`... PANELBOT:0 129 1135`, `642 1135`, `1155 1135`) and, at 1024 by 768, `129 736 642 768` and `642 736 1024 768`.
The other items of the top bar are at their 640 places (the logo `quad screen 132 5 153 26`, the bars, the figures at x 609): the bar
is not centred and not spread. **yOffset** is H - 480 (the stock `SIDEDATA.TDF` has no `baseheight`): 720 at 1600 by 1200 and 288
at 1024 by 768. Every item of the bottom panel is at its 640 y plus yOffset, the x unchanged. `screen-hover-1600` (frames 24, 44 and 74, ticks 21, 41 and 71, after the mouse moves at ticks 20, 40
and 70): own `Peewee` at `text screen 226 1172 264 1183 console 83 254 254 226 1172 Peewee`, the health bar's fill at `200 1183 291 1186` in colour 233, the
logo quad `132 1175 153 1196` of the first logo frame (`32xlogos:0`), the figures at `350 1178`, `400 1178`, `350 1188` and `400 1188`, and the order's name `Standby` at `363 1169`;
the enemy `A.K.` at `235 1172`, its health bar at `200 1183 291 1186` and its logo `32xlogos:1` (the second frame) at the same place and with no figures (not the viewer's);
the own plant just begun (frame 74; its health is 0 and its build left 1 in every frame in which it is listed, from frame 8): `Vehicle%20Plant` at `207 1172 283 1183`, the bar in two fills (`200 1183 201 1186` in colour 233 and `201 1183 291 1186` in colour 213), the
logo `32xlogos:0` at the same quad, the four figures, `Under%20construction` at `332 1169` and the builder's row, `Construction%20KBot` at `505 1172` with its bar `510 1183 601 1186`.
In frame 4, before any pointer move, the hover feature is the one the match starts with (section 4.7, "The hover feature"; `Metal` on The Pass): frame 4 has `text screen 132 1172 162 1183 console 83 254 254 132 1172 Metal`, at 132 740 at 1024 by 768. At 1024 by 768 the hovered lab of `screen-panels-1024` (frame 14) is the same
panel plus 288: `Kbot%20Lab` at `220 740`, the logo quad `132 743 153 764`, the figures at `350 746`, `400 746`, `350 756`, `400 756` and `Ready` at `368 737`.
**Redraws of the panel.** The snapshot rule of section 4.5 decides when the whole panel is drawn again with the same kind of items. `screen-hover-1600` frame 33 (tick 30, no input event at tick 30 and no mouse move since tick 20) draws the panel of the own `Peewee` again with the items of frame 24, and frames 25 to 32 and 34 draw nothing of it: it is the change test of 4.5, whose snapshot holds the hover unit's four rates (`metalMake`, `metalUse`, `energyMake`, `energyUse`, which the view gives in `ViewUnit` for every unit, compared by their bits). The panel is not drawn on a timer, and not because the pointer rests on the unit: it is drawn when the snapshot differs from the one of the last drawing, here frame 24 (tick 21, the first frame after the mouse moved onto the unit at tick 20). The views of the recording (`kit:reference/presentation/screen-hover-1600`) decide which rate it is: the `Peewee`'s `energyMake` is 0 in frames 5 to 32 and 0.300000012 from frame 33 (tick 30), and its other three rates, its health, its kill count and its order do not change in any frame, so the shown figures `+0.0 +0 -0.0 -0` are equal and the panel is drawn in full. Frame 63 (tick 60) draws none, the rates being the same at the stored ticks 30, 50 and 80, and the other hovers of the recording draw once, in the frame after the pointer moves onto the unit (frames 44 and 74, ticks 41 and 71). Frame 33 of `view-bars-builds` and of `ui-unit-info-picture` also draws the panel again at tick 30, with figures that change, so the list explains those by a changed item; the rates of the units change in the view at multiples of 30 ticks. A module that keeps the snapshot of 4.5 and draws the panel when it differs reproduces these frames; a module that draws the panel in every frame does not (the pixels are the same, the list is not). `screen-panels-1024` frame 35 (tick 32) draws the lab's panel with the items of frame 14 and `Nanolathing` at `353 737` in place of `Ready` at `368 737`: the lab's first order has been kind 12, `Nanolathing`, since tick 23 (frame 26, which draws the hovered button's text), and at frame 35 the dialog opened by F1 in frame 34 is the top layer, no button of the panel is hovered, so the snapshot's hovered button differs and the unit panel is drawn with the order's name (4.5, "The change test").
Frame 4 has the same display digest in the two 1600 by 1200 scenarios (`242f007ead27806f`) and in `screen-options-1024` and `screen-panels-1024` (`27a0d028b9f8259d`); `screen-chat-1024` has `34443a4801c46cc8`, since its match (game type 3) has other figures in the top bar.
**The frames of the options and dialog scenarios.** `screen-options-1024` and `screen-options-1600` draw the same layer items at every frame (the panel layers are at the same place at both sizes, and the bottom panel's bare tile is drawn in the same frames at both). Each input pass handles one event (section 4.1), and the recording lists them one to a frame: the key release in frame 8, then six clicks of tick 5 in frames 10 to 32, each a move, a press and a release in three consecutive frames, followed (but for the last) by a frame that lists no event. A frame with no listed event still runs its pass for the event before it. The clicks are on the options button (frames 10 to 12, 61 248), SOUND (14 to 16, 61 165), MUSIC (18 to 20, 61 207), VISUALS (22 to 24, 61 291), PREV (26 to 28, 61 392) and OK (30 to 32, 62 434). "As `<scenario>` frame N" below means the same layer items in the same order, with the same `SAVE%20UNDER` numbers and the same presence of the bottom panel's bare tile.

- Frame 8 opens the options side panel (`ARMOPT.GUI`; as `ui-options-music-page` frame 7). Frame 9 draws only `blit screen 0 128 128 480 ARMOPT.GUI 0 128` (as `ui-options-sound-pages` frame 9, no tile). Frames 10 and 11 (the move onto the options button, then the press) draw the same layer blit; frame 10 adds the tile and frame 11 does not (as `ui-options-sound-pages` frames 10 and 11).
- Frame 12 (the release) opens the options menu (`PREFS.GUI`; as `ui-options-music-page` frame 11: `blit BKUPSURFACE 0 0 300 480 screen 0 0`, `blit PREFS.GUI 0 0 128 354 screen 0 -126`, `blit SAVE%20UNDER#2 0 0 128 354 PREFS.GUI 0 0`, the side panel's blit, `blit screen 0 126 128 480 PREFS.GUI 0 126`, no tile) with the light bar at 21 (bottom row 479). Frames 13 and 14 draw the light bar at 42 and 63, the minimap restore, the menu's blit and the tile (as `ui-options-music-page` frames 12 and 13).
- Frame 15 (the press on SOUND) opens the sound page: `blit PREFS.GUI#2 0 0 128 354 screen 0 -126`, `blit SAVE%20UNDER#3 0 0 128 354 PREFS.GUI#2 0 0`, `blit screen 0 126 128 480 SAVE%20UNDER#3 0 126`, `blit SOUNDSRT.GUI 0 0 278 354 screen 0 -126`, `blit screen 0 0 300 480 BKUPSURFACE 0 0`, the tile, the minimap restore, the menu's and the page's blits. It is `ui-options-sound-pages` frame 15 with `SAVE%20UNDER#3` where that has `#4`. Frames 16 to 18 (the release, no event, the move onto MUSIC) redraw the sound page and blit it, with the tile in frame 18 only (as `ui-options-sound-pages` frames 16 to 18).
- Frame 19 (the press on MUSIC) switches the page: it draws the sound page's items without blitting them, draws the menu's items, among them the menu's button of the page that closes, drawn released (frame 19: `SOUND`, `BUTTONS0:24` at 13 24 with its underline; frame 23: `MUSIC`): a press on the button of another page, on an open page, sets the menu's pressed button to that page's, which releases and draws the previous one, recorded for `SOUND` (frame 19) and `MUSIC` (frame 23) as the page that closes, and not for `PREV` (frame 28 has no such `PREFS.GUI` button item; the page's own `PREV` button is drawn released there); `VISUALS` and `SPEEDS` (the same group as those two) and `CANCEL` (like `PREV`) are not reached as the closing page by a stored scenario (Unrecorded); then `blit PREFS.GUI#2 ...`, `blit SAVE%20UNDER#3 0 0 128 354 PREFS.GUI#2 0 0`, `blit screen 0 126 128 480 SAVE%20UNDER#3 0 126`, `blit MUSICRT.GUI 0 0 278 354 screen 0 -126`, the tile, and the menu's and the music page's blits, with no `BKUPSURFACE` blit and no minimap restore (unlike frame 15). Frame 20 (the release) redraws and blits the music page and draws the tile. Frame 21 blits the page with no tile, and frame 22 (the move onto VISUALS) blits it and draws the tile (as `ui-options-music-page` frames 16 and 17).
- Frames 23 to 26 do the same for VISUALS: frame 23 (the press) is frame 19's pass with the music page drawn without a blit and `VISUALRT.GUI` opened (`SAVE%20UNDER#3`, the tile); frame 24 draws the tile and frame 25 does not; frame 26 (the move onto PREV) draws it. Frames 25 and 26 are `ui-options-visual-restore` frames 53 and 54.
- Frame 27 (the press on PREV) redraws and blits the visuals page with no tile (as `ui-options-visual-restore` frame 71). Frame 28 (the release) draws the page's items without a blit, then closes the page and the menu: `blit screen 0 126 128 480 SAVE%20UNDER#2 0 126`, the tile and `blit screen 0 128 128 480 ARMOPT.GUI 0 128` (`ui-options-visual-restore` frame 72 with `#2` where that has `#3`). Frame 29 (no event) draws the side panel's blit and the tile (as `ui-options-visual-restore` frame 73).
- Frames 30 and 31 (the move onto OK, the press) draw the side panel's blit, with the tile in frame 30 only (as `ui-options-sound-pages` frames 72 and 73). Frame 32 (the release, tick 6) closes the side panel: `blit screen 0 128 128 480 SAVE%20UNDER 0 128`, the radar blit and logo, the tile, the minimap restore and `blit screen 0 128 128 480 ARMMAIN2.GUI 0 128` (as `ui-options-music-page` frame 97). Frames 33 to 36 draw only the radar blit and logo and the minimap restore, with no tile; frame 33 also draws the main panel's background sprite (`ARMPAN2`) into its own surface without blitting it (as `ui-options-music-page` frame 98 for frame 33).

The bottom panel's bare tile is drawn in frames 10, 13 to 15, 18 to 20, 22 to 24, 26, 28 to 30 and 32, and in no other frame of 8 to 36. Frames 20 and 24 draw it where the passes after the press that opens the page from the menu in the 640 by 480 scenarios (`ui-options-music-page` frame 15, `ui-options-visual-restore` frame 52) draw none. The pointer and the scroll do not change between frames 19 and 20, so the hovered ground feature cannot change: the difference is the hovered button, which the page switch of frame 19 clears and the next pass sets again (section 4.5, "The bottom panel"). No 640 by 480 scenario switches from one page to another (the pairs named open a page from the menu), so this rule is 4.5's, applied to frames 19 and 20 and to 23 and 24; the stored lists decide only that the tile is drawn there. The 640 by 480 re-openings of a page (a release on the page in `ui-options-music-page` frames 80 and 81, `ui-options-visual-restore` frames 60 and 61) draw the tile in both frames of each pair likewise. `screen-panels-1024` frame 44 lists the left press on the dialog's OK but draws the pass of frame 43's move (no redraw, the picture blit, the final dialog blit, the cursor move and the bare tile; as `ui-unit-info` frame 39), and frame 46 lists no event and draws the pass of frame 45's release: the dialog's close (`blit screen 413 289 738 479 SAVE%20UNDER#2 413 289`, `blit screen 0 128 128 480 ARMLAB1.GUI 0 128`) and the bare tile, with no dialog blits (as `ui-unit-info` frame 41).
The score panel at another size (L = W - s, section 4.5) is Unrecorded: no frame of these scenarios holds it.

**The side panel.** It does not grow: the panel layers (the build menu, the orders and the options side panel) are at (0, 128) with their own sizes, and the options menu's panel with its pages is at y 126 (`blit screen 0 126 128 480 PREFS.GUI 0 126` and the 278 wide `blit screen 0 126 278 480` of `SOUNDSRT.GUI`, `MUSICRT.GUI` and `VISUALRT.GUI`), `blit screen 0 128 128 480 ARMLAB1.GUI 0 128`
and `blit screen 0 128 128 480 ARMOPT.GUI 0 128`, the minimap at (0, 36) with its own size, at 1024 by 768 and at 1600 by 1200 (`screen-panels-1024` frame 25, `screen-options-1600` frames 8, 13 and 14).
**The options panel's light bar** has its bottom corners at row 479 at every size: `quad screen 21 122 128 480 target:FLIPSURFACE 21,122 127,128 127,479 21,479 1,1,127,1,127,351,1,351`,
then `42 116 128 480` (`42,116 127,128 127,479 42,479`) and `63 110 128 480`, at 1600 by 1200 and at 1024 by 768 as at 640 by 480 (`screen-options-1600` frames 12 to 14; section 4.8.3). The
layer's restore is `blit screen 0 126 128 480 PREFS.GUI 0 126`, and no item of the panel lies below row 480.

**The dialogs.** A dialog that centres itself in the view (the view-centred formula of section 4.3.3, which takes W and H): the unit information dialog (325 by 190) of `screen-panels-1024` is at (413, 289):
`blit UNITINFOx.GUI 0 0 325 190 screen -413 -289`, the save-under `blit SAVE%20UNDER#2 0 0 325 190 UNITINFOx.GUI 0 0`, `blit screen 413 289 738 479 UNITINFOx.GUI 413 289`, and its close
`blit screen 413 289 738 479 SAVE%20UNDER#2 413 289` (frames 34 and 46): `x = (1024 - 128 - 325) / 2 + 128`, `y = (768 - 190) / 2`. Dialogs at 1600 by 1200 and every other dialog
and menu at another size are Unrecorded, except the chat line, the tab menu and the share dialog at 1024 by 768 (section 4.3.3). The exit menu's blank after a leave (section 4.8.4) is recorded at 640 by 480 only (`clear screen 0 0 640 480 0`); at another size what it clears is the module's choice (Unrecorded).

**The minimap's view rectangle** uses the view's size at W by H: the battle spec's 4.A.10.

**Unrecorded at these sizes.** `Weapon` at a nonzero yOffset, and every dialog and menu at another size but the unit information dialog at 1024 by 768 (`screen-panels-1024`) and the chat line, the tab menu and the share dialog at 1024 by 768 (`screen-chat-1024`, section 4.3.3).

## 5. Exactness

Each rule below is stated because an output depends on it: computed another way, some drawn item, record, sound or
command would differ for some input. The module may compute each one in any way that gives the same results.

- Every division of the widgets is on integers and rounds toward zero, except those named floor (whose operands are not
  negative in the stored data). The panel centring, the button text position, the nine-part tiling and the bar
  positions are integer arithmetic on 32-bit signed values; gadget positions and sizes are 16-bit signed.
- The slider and list ratios (knob size, first row from knob, knob from first row, progress bar width) are computed
  in double precision and truncated toward zero.
- The colour table compares sums of absolute differences in integers and keeps the lowest index on a tie.
- The quick-key and name comparisons: names by their first 16 bytes, case-sensitive; layer names, GAF entry names,
  the `OK`, `NEXT`, `PREV`, `Cancel` prefixes and quick keys case-insensitively (ASCII).
- The hit tests include both edges of G.

- The site cell: `X - fx * 524288 + 524288` is 32-bit signed, shifted right by 20 rounding down (arithmetic), and cut to
  a signed 16-bit cell number; `pos` is computed in 32 bits.
- `h` is taken modulo 256 (0 to 255), and so is the sea level minus `draft`.
- The count texts are decimal with no padding; a negative queued count would print its minus sign after the `+`
  (Unrecorded).
- A page number is taken modulo 8 (0 to 7) wherever a rule sets it: with a page count above 8, a step from page 7 gives
  page 0 (Unrecorded).
- The side panel and the steps of section 4.1:
  - A frame shows the panel as its pass before step 1, its own ticks and its pending keys (steps 1 to 4) leave it. A
    selection change, a page key or a `SIM_EVENT_SELECTION_ORDERS_DIRTY` of those is shown by that frame's draw (when
    the refresh runs: section 4.4.2, "The refresh"). What the pass of step 6 sets (a click that selects, a gadget's page
    request) is shown by the next frame's draw.
  - In an input pass that both makes a page request (section 4.4.6) and gives the battle view a mouse event, the request
    is taken first: its `nextbuildmenu` comes before that event's sounds in the sound order.
  - In a frame whose ticks leave the focus unit not live, that frame's draw still shows its page. When no dialog is
    open and no refresh runs in that frame, the main layout shows from the next frame unless the next frame's refresh
    opens a page (section 4.4.2, "The focus unit dies"). When the refresh runs, its step 1 makes the focus unit none,
    and the page stays until a later change of the panel. While a dialog is open the page stays too (section 4.4.2,
    "Back to the main layout" and "The refresh").
- A download entry's `MENU` and `BUTTON` are taken modulo 256 (0 to 255) before they are compared or used: `MENU` 257
  acts as 1 (Unrecorded).

- The approach of the top bar works on whole numbers: both values truncated toward zero, the difference divided by
  8 toward zero, a step of at least 1 in the difference's direction, the result converted to single precision.
  It runs once per frame, not per tick.
- The bar ends r and the share mark m are computed in double precision: the integer width times the single value
  (converted to double), divided by the single capacity (converted to double), plus the integer x1, then truncated.
- The change tests compare bytes: singles by their bits, so 0.0 and −0.0 differ, and a NaN differs from every
  value, itself included.
- The top bar and the bottom panel (section 4.5) draw their numbers as printed here, each digit a glyph item. `%.1f` and
  `%.0f` print the single converted to double, rounded to the nearest number with that many decimals. An exact tie
  rounds away from zero: the magnitude rounds half up on its decimal digits, and the sign is printed apart. So 0.25
  prints `0.3`, 2.5 prints `3`, 0.5 prints `1`, and −0.25 prints `-0.3` (Unrecorded: no stored value is a tie). Below
  10^17, a single that is not an exact tie is never close enough to one for the printed digits to differ from rounding
  its exact value. A magnitude of 10^17 or more prints 17 significant digits and zeros after them. The 17 digits are the
  nearest (no single there is a tie), except for 22 singles, which print a last digit one less than the nearest: the
  singles whose bits, sign bit aside, are 0x6b7b8099, 0x6bc841c9, 0x6c2ea261, 0x6d402b8c, 0x703fde96, 0x712812dd,
  0x7137f003, 0x72040114, 0x729a0142, 0x72f201fa, 0x74802b2f, 0x75dbc100, 0x76004b95, 0x7612b6aa, 0x76378cd4,
  0x764a99e7, 0x778958a0, 0x781bc3b5, 0x792baec8, 0x7ad69a7a, 0x7afcb0a5 and 0x7f60c510. So 0x6c2ea261
  (844479621269382035000000512) prints `844479621269382030000000000` (Unrecorded).
- The unit panel's bar: r = x1 + ((x2 − x1) × v) ÷ m in 32-bit integers, the division rounding toward zero.
- Every division in this part is of 32-bit whole numbers and truncates toward zero, also for negative values. Every
  product is taken before its division, in the order the formulas write it.

- The pick size's products are 64-bit, so none of them wraps. The distance test (section 4.7, "Reach to a unit")
  decides floor(dx'²) + floor(dz'²) ≤ R², where R² is R × R as a 32-bit product (it wraps for a `range` above 46340;
  Unrecorded) and dx' and dz' are the differences in whole units with their fractions
  (the 16.16 values divided by 65536): each square loses its fraction before the two are added, so a target whose
  exact squared distance is above R² by less than 2 can pass. Each floored square is at most 2^30, and their 32-bit
  sum wraps (and passes) only when both differences are −32768 whole units (Unrecorded).
- The launch test runs in double precision; A is a 32-bit float compared with doubles; V is truncated from the double
  product.
- The event's time is that of section 4.7, "Which mouse event": the click's 25 and the box's 32 compare ticks and whole
  pixels.

- The slider value: trunc((single) knob ÷ (single)(range - 1) × top), each operation rounded to single precision,
  truncated toward zero; `PLAYERS_TRANSFER`'s `amount` is that integer as a single.
- The knob from a value: f = v × (range - 1) × r in single precision, where r is the single nearest 1/top (for the speed
  page, r is 1/21, 1/65, 1/30, 1/20 rounded to single); knob = trunc(f), plus 1 when f is not whole, wrapped to a signed
  16-bit number (no slider's range comes near it).
- The light bar's numbers are integers: steps of 21 and 6, the end 277, the extra 1 beyond L.
- The tab menu, exit menu and question positions follow section 4.3.3 ("Position").

## 6. Quirks

- **QW1** A sub-panel (kind 11) whose background entry has one frame draws it at the layer's (0, 0), not at the
  sub-panel's position.
- **QW2** A stage button is fitted to its width by stage 0's string, whatever stage it shows (section 4.3.7, "The
  text"). When stage 0's string must lose its last k characters to fit, every drawing of the button shows that string
  without its last k characters at stage 0, no text at stages 1 to k, and the string of stage n − k at a later stage n
  (Unrecorded). A button without stages shows, in every drawing, its text without the last characters that do not fit.
- **QW3** A slider is drawn by its shape (horizontal when w > h), but it is dragged and stepped by its `attribs`
  (along x with 1, else along y; section 4.3.8, "Dragging"). A slider wider than it is high and without `attribs` 1 is
  drawn horizontal. A press starts its drag only inside the rectangle a vertical knob would have, (x + 1, y + knob + 2)
  to (x + w − 1, y + knob + 2 + knob size), and the knob then follows the pointer's vertical moves.
- **QW4** A label's hot-key underline is placed from G's left edge, not from the aligned text.
- **QW5** A clickable hot spot at (x, y), w by h, in its `.GUI` file answers to a press and a release at screen points
  from (x, y) to (x + w − 1, y + h − 1), wherever its layer is. In a layer whose panel is at (px, py), the hot spot is
  drawn at screen (px + x, py + y), but it is selected by a press and release at screen (x, y) to (x + w − 1, y + h − 1).
- **QW6** For Up and Down, a gadget takes the column of an earlier gadget (section 4.3.10) only when that gadget comes
  before the layer's first gadget with column 0 (a gadget at x 0 that took no earlier column). A gadget within 9 of that
  one, or of any gadget after it, does not share its column: it takes its own x, unless a gadget before that one matches.
- **QW7** While key commands are on and the top layer has a current gadget, every frame's list holds the whole top
  layer again: every gadget's items, then the selection box. This happens also in frames where nothing on the layer
  changed (`ui-dialogs`, frames 29 to 52; `display-tab-menu`, frames 14 to 23).
- **QW8** While the top layer's keyboard mode is on, a key that presses a button by its quick key, or clicks a label by
  its hot key, also uses up the next key typed, if one waits: that key presses nothing, and neither the layer nor the
  battle's keys ever see it. With keyboard mode off, only the matching key is used.
- **QW9** A bottom-text button (`attribs` 0x20) whose string holds its quick key shows, from its second drawing on,
  only the text before the key character (a stage button: section 4.3.7, "The text"); a centred button shows its whole
  text.

- **QS1** With a focus unit set, a refresh of the side panel shows the order buttons, and starts the next toggle, from
  the order bits (section 4.4.3) as the last computation or toggle made them, even when the unit's standing orders or
  activation have changed since.
- **QS2** The repair ability follows `canreclamate`; no FBI key of its own is read.
- **QS3** A second unit with the cloak ability makes cloak mixed (2) even when its cloak equals the first's.
- **QS4** The `target` of the standing orders, `ACTIVATE`, `DEACTIVATE`, `CLOAK_ON`, `CLOAK_OFF` and `STOP` sent from the
  side panel is the hover unit last picked over the battle view or the minimap, though the cursor is on the panel.
- **QS5** On a build page other than page 0 (section 4.4.5, step 7), a build button that is the file's last gadget is
  grayed or not whatever its name. It is grayed when the file grays it and no download entry names it, even when its
  name is a unit type. It is not grayed when a download entry names it, even when that name is not a unit type, and
  not grayed when the file does not gray it, even when its name is not a unit type. Every other build button on such a
  page is grayed exactly when its name is not a unit type.
- **QS6** The next and previous page requests and the `.` and `,` keys play `nextbuildmenu` even with no focus unit.
- **QS7** A left button-down in order mode 14 outside the battle view that the widgets do not take (over the minimap,
  say; one inside the top layer's rectangle is theirs, section 4.3.13) orders the cell of that click's own ground point,
  with the validity and the height as they last stood (section 4.4.7). A
  layer over the battle view does not stop the site from following the mouse there.
- **QS8** `SIM_EVENT_GUI_CHANGED_IF_SCREEN` is ignored (it draws nothing and changes nothing) unless the top layer is
  named `BUILDER.GUI`. No layer of the stock data has that name, so with the stock data, and in every stored scenario,
  the event is ignored. With a top layer of that name, the event has the top layer drawn in full at the next update
  (section 4.3.13, step 5).

- **QP1** the top bar's shown values move once per frame, also on frames with 0 steps, so a paused game still shows
  the stores rising (`ui-dialogs`, frames 15 and 16).
- **QP2** the bottom panel is drawn again whenever its snapshot changes, also when no drawn value changes (a
  hovered enemy's resource values or reload timers), and each drawing is a full set of items.
- **QP3** the energy use is written with a `K` only below −99999.0, which a use never is: a use above 99999 is
  written in full.
- **QP4** the four income and use readouts change only when `displayTimer` changes, and they, the owner and the
  readout marks keep their values across a match load.
- **QP5** in debug mode the bottom panel shows the resource values and kills of any player's unit.
- **QP6** a hovered unit with a weapon being built that is not the viewer's shows no target.
- **QP7** a feature that is `indestructible` shows its name only, without metal or energy, and a feature with
  neither metal nor energy shows its name followed by one space.
- **QP8** the bottom panel's change test sees the order's name, not its kind: a unit that goes from one order kind
  to another kind with the same name (`Nanolathing`, `Attacking`, `Standby` and the others of the table) does not
  redraw the panel.
- **QP9** the score panel's flashes decay on a clock in thirtieths of a second (section 4.5, "The score panel"),
  not on the game tick: they fade while the game is paused, at a rate that does not follow the game speed. The
  clock is the frame clock of a test-mode run (`kit:docs/display-log.md`, "Three timers of the interface"). `ui-held-timers`
  shows the decay (section 4.5, step 1); the panels of `view-speed`, `view-overlays` and `ui-score-panel` show no flash
  above 0; the slide steps once a frame and does not use this clock (section 4.5).
- **Qi2** the sight cell of the reclaimable-feature test is the row of the screen point (z − y / 2), not of z.
- **Qi3** while the mouse is on neither the battle view nor the minimap, the keys, the orders and the bottom panel
  that name the hover unit take the unit last hovered over one of them.
- **Qi4** an order is sent with an empty selection, its `units` all 0.
- **Qi5** in debug mode the quick keys of section 4.3.11 are off, as the speed keys are (the battle spec), so `=` only
  sends the stores and `m` only cycles the debug overlay, not the move order of section 4.4 (the quick-key half
  Unrecorded).
- **Qi6** the groupsel record lists every live unit of the group, selectable or not.
- **Qi8** an order a key gives (self-destruct) takes its `queue` from the Shift of the last input pass's mouse event,
  not from the keyboard's Shift when the key code is handled.

- **QD1** Closing the speed page with `PREV` or `CANCEL` leaves the options menu open with the options flag off
  (Unrecorded). F2 then does not close it. Step 4 of section 4.1 and the menu's update (section 4.3.13, step 3) both
  take pending codes again, in turn, one in each step 4 and one in each pass's update; a newly made code meets an update
  first (section 4.1, "Pending keys", and section 4.3.13: the update is the first thing of each input pass). An F2 the
  update takes is removed, since no gadget of the menu takes it, and nothing happens. An F2 that step 4 takes (for
  example one made by the same pass right behind another code, which the update removes) is code 227: without Shift it opens a second options menu over the first.
- **QD2** The share dialog lists only players of type 2 and 3, but its `OK` accepts a player of type 1 too.

## 7. Examples

### 7.1 A centred button with a quick key (section 4.3.7)

`ui-dialogs`, frame 29. `ARMOPT.GUI` button at (14, 291), 96 by 31
(`BUTTONS0` frame 24), text `Resume`, quick key `R`, released. Glyph widths R 7, e 7, s 7, u 7, m 10, e 7: W = 45. LH =
14. G: left 14, right 109, top 291, bottom 321. y = floor((321 - 14 - 291) / 2) + 0 + 291 = 299; x = floor((109 - 45 -
14) / 2) + 0 + 14 + 1 = 40. Items: `sprite ARMOPT.GUI 14 291 110 322 anims/commongui.gaf:BUTTONS0:24:0,0 14 291`; the
`R` glyph at origin (40, 299), area 40 300 47 312 (offsets 0, -1); `line ARMOPT.GUI 40 312 47 313 40 312 46 312 2`
(y = 299 + 14 - 1, colour C[2] = 2); then `e` at 47, `s` 54, `u` 61, `m` 68, `e` 78, each with origin y 299. The
selection box follows at the end of the second pass: `outline_lit ARMOPT.GUI 13 290 111 323 13 290 110 322 31` down to
`8 285 116 328 8 285 115 327 6`.

### 7.2 The nine-part background of a low panel (section 4.3.6)

`display-tab-menu`, frame 14. `TABMENU.GUI` at (130, 447),
510 by 33, `BackTile` 64 by 64. One row: yoff = 0, but 0 + 64 > 33, so yoff = 33 - 64 = -31, base 0. Columns x = 0
(offset 0), 64, 128, ..., 384 (offset 1); at x = 448, 448 + 64 >= 510, so x = 446 with offset 2. Items `sprite
TABMENU.GUI 0 0 64 33 anims/commongui.gaf:BackTile:0:0,0 0 -31` ... `sprite TABMENU.GUI 446 0 510 33
anims/commongui.gaf:BackTile:2:0,0 446 -31` (areas cut to the target). The layer was opened dimmed: `fade ARMMAIN2.GUI 0
0 128 352 -24` comes first, and the frame ends with `blit screen 0 128 128 480 ARMMAIN2.GUI 0 128` then `blit screen
130 447 640 480 TABMENU.GUI 130 447` (bottom layer first).

### 7.3 A press and release on a build button (section 4.3.7)

`ui-build-menu`, frames 24 to 27. `ARMLAB1.GUI` at (0, 128); the
pointer at screen (96, 187) is layer (96, 59), inside `ARMPW` (64..127 by 27..90). The button-down is frame 24's event
(tick 21), handled after frame 24's draw, so its items are in frame 25's list: status 1, frame B + 1, `sprite ARMLAB1.GUI 64 27 128 91 anims/armlab1.gaf:ARMPW:1 65 27`, and the layer is
blitted (`blit screen 0 128 128 480 ARMLAB1.GUI 0 128`). The release is frame 25's event (tick 22), and frame 26's list holds its items: `ARMPW:0`, the button is
selected and the side panel (section 4.4.5) keeps the layer. In frame 27 the full redraw shows its text `+1` (attribs
0x20, W = 7 + 6 = 13): x = floor((127 - 13 - 64) / 2) + 0 + 64 + 1 = 90, y = 90 - 4 - 14 + 0 = 72. Pressed (frame 35), the same
text is at (91, 73) by the +1 shift of t and f.

### 7.4 A horizontal slider (section 4.3.8)

`ui-share-chat`, frame 20. The file's slider is at (49, 188), 120 wide; style 10;
frame 16 is 9 wide, so the less end sits at 49 with `SLIDERS:16`, the slider moves to x = 58 and narrows to 102, the
more end at 49 - (9 - 120) = 160 with `SLIDERS:18`. Limit 58 + 101 = 159. Frame 10 at 58 (16 wide); frame 11 at 74, 90,
106, 122, 138 (154 + 16 > 159 stops); frame 12 at 159 - 16 + 1 = 144; knob 0: frame 13 at x = min(0 + 58 + 3, 159 -
10 - 2) = 61, y = 188 + 8 - 5 = 191.

### 7.5 A queue build (section 4.4.5)

`ui-build-menu`. The lab (unit 2, `ARMLAB`, owner the viewer, `immobile`) is the focus
unit, page 1, `ARMLAB1.GUI` on top. The release on `ARMPW` (frame 25's event, no Shift, the left button): `ARMPW` is a unit type
whose FBI `BMcode` is 1 (`ARMLAB` and `ARMSOLAR` have 0), so none of the rows before the last applies; the lab is selected; `n` = 1. Send
`ORDERS_QUEUE_BUILD`, ref of unit 2, `count` 1, `name` `41524d5057` then 27 zero bytes; sound `addbuild` (logged
`ADDBUILD`, -585). The lab is immobile, so the count texts are written, in the next pass: the view of frame 25 holds no build order of the lab,
and the view of frame 26 holds the lab's one order, kind 12, `buildDefIndex` 95 (`ARMPW`), `count` 1, flags 0x10110d, so the queued count of
`ARMPW` is 1 and the text `+1`. The released button's redraw (frame 26) has no text; the changed flag's redraw of frame 27, made
by the pass of frame 26, draws `+1`. The release with Shift held (frame 35's event) adds
5: frame 36 still shows `+1` (the button's redraw, made by the pass of frame 35), the pass of frame 36 writes the sum over the view of frame 36 (the one order, `count` 6),
and frame 37 draws `+6`, at x 89 to 103 (`+` 7 pixels, `6` 7 pixels wide). The release on `ARMCK` (frame 45's event) makes the view of frame 46 hold two orders, `buildDefIndex` 95
with `count` 6 and 32 with `count` 1, and frame 47 draws `+1` on `ARMCK` and `+6` on `ARMPW`.

### 7.6 A build site (section 4.4.7)

`ui-build-place`, the button-down of frame 35's record (tick 32). A frame of tick t stamps the `Send` events of its step 6
t + 1 (section 4.1, "The order of one frame", step 6), so the three button-downs that place a site, at ticks 32, 35 and
61 in the UI log, give the commands stamped 33, 36 and 62 (`kit:reference/commands/ui-build-place.txt`). The scroll is 304,
32 (UI log); the cursor at screen 464, 300
over ground of height 1 has the world position X = 640, Z = 300 (whole units). `ARMSOLAR`: `fx` = `fz` = 5.

```text
cx = (640 - 40 + 8) >> 4 = 608 >> 4 = 38        cz = (300 - 40 + 8) >> 4 = 268 >> 4 = 16
pos = ((5 + 76) * 8, 1, (5 + 32) * 8) = (648, 1, 296)
```

in whole units, that is `pos` 0x02880000, 0x00010000, 0x01280000; Shift held, so `queue` 1 and the mode stays 14. At
tick 35 (screen 400, 340: X = 576, Z = 340): `cx` = (576 - 32) >> 4 = 34, `cz` = (340 - 32) >> 4 = 19, `pos` (584, 1,
344). At tick 61 `ARMWIN` (`fx` = `fz` = 4, screen 464, 380: X = 640, Z = 380): `cx` = (640 - 24) >> 4 = 38, `cz` = (380 -
24) >> 4 = 22, `pos` (640, 1, 384), `queue` 0, `params[0]` 135.

### 7.7 The orders page of one Peewee (section 4.4.3)

`ui-click-select`, frame 26. The panel's units: the Peewee, with
`firestandorders` and `mobilestandorders` 1, `fireOrder` 2, `moveOrder` 1, `canmove`, `canstop`, `canattack`,
`canguard`, `canpatrol` 1 and the other abilities 0. Order bits: fire 2, move 1, onoff 3, cloak 3, can load 0, can d-gun 0.
Applied to `ARMGEN.GUI` with the Peewee (no build pages): `ARMBUILD` and `ARMORDERS` grayed; `ARMCLOAK`, `ARMONOFF`
grayed; `ARMMOVEORD` status 1, `ARMFIREORD` status 2; `ARMRECLAIM`, `ARMREPAIR`, `ARMCAPTURE` grayed; `ARMLOAD` inactive,
`ARMUNLOAD` and `ARMBLAST` grayed.

### 7.8 The top bar's approach (section 4.5)

`ui-build-menu`, frames 4 to 6. The viewer's energy and metal are 1000 and the shown
values start at 0 after the load. Frame 4: d = 1000, step 125, shown 125; r = truncate(127 × 125 ÷ 1000 + 471) =
truncate(486.875) = 486, the item `fill screen 471 12 487 15 208`. Frame 5: d = 875, step 109, shown 234; r =
truncate(127 × 234 ÷ 1000 + 471) = truncate(500.718) = 500, `fill screen 471 12 501 15 208`. Frame 6: d = 766,
step 95, shown 329; r = 512, `fill screen 471 12 513 15 208`. The metal bar, width 345 − 218 = 127, gives
`218 12 234 15`, `218 12 248 15` and `218 12 260 15` in 224. The capacity text `1000` is 24 wide, so it starts at
595 − 24 = 571.

### 7.9 A hovered building (section 4.5)

`ui-antinuke-range`, frame 3610. The hover unit is the viewer's Fortitude Missile Defense
at full health, its `orderKind` 0 (`Ready`), `metalUse` 1.0 and `energyUse` 84. Items after the tiles: the title, 143
wide, centred at 245, starts at 245 − 71 = 174: `text screen 174 452 317 463 console 83 254 254 174 452
Fortitude%20Missile%20Defense`; the bar with v = m, r = 200 + 90 = 290: `fill screen 200 463 291 466 233` and no
second fill; the logo `quad screen 132 455 153 476`; `+0.0` at 350 458 and `+0` at 400 458 in 233; `-1.0` at 350 468
and `-84` at 400 468 in 211; `Ready`, 34 wide, centred at 385: 368 449.

### 7.10 A target bar (section 4.5)

`ui-scroll-groups`, frame 90. The hovered factory's order target is a Peewee just started: the
name, 38 wide, centred at 555, starts at 536; the bar gives r = 510 (the health out of `maxdamage` times 90 is below
1), so `fill screen 510 463 511 466 233` and `fill screen 511 463 601 466 213`. In frames 93, 99, 105 and 111 r grows
to 511, 512, 513 and 514 as the health grows (1 in frame 90, then 3, 6, 9 and 12, against a `maxdamage` of 250: 90 x health
/ 250 is 0.36, 1.08, 2.16, 3.24 and 4.32), each frame a full redraw of the panel.

### 7.11 A click in an order mode (section 4.7)

`ui-keys`, frame of tick 22: the scroll is 304 32 and the left press is at 470 310 in order mode 3. X = 304 + 470 −
128 = 646, Z = 32 + 310 − 32 = 310; the ground is flat at height 1, so P = (646, 1, 310). The command is
`ORDERS_GROUP_COMMAND`, `mode` 3, `queue` 0, `target` 0, `hasPos` 1, `pos` 646 × 65536, 65536, 310 × 65536 (bytes
`000086020000010000003601`), `units` bit 0 for unit 1 with F = 1, stamped 23.

### 7.12 The debug key `=` (section 4.7)

`ui-debug-keys`, `=` at tick 45 in debug mode: players 0 and 1 are active, each with capacities 1000.0 (bits
0x447A0000 = 1148846080): four `PLAYERS_SET_STORE` stamped 47, energy then metal for player 0, then for player 1.

### 7.13 The share dialog's metal (section 4.8.6)

`ui-share-chat`, frames 31, 32 and tick 48. `METAL` after layout: x 58, 102
wide, 16 high; knob size 16, range 86. One step of the knob to 1. The value is trunc(1 / 85 × top), with top the controller's
`metal` when the dialog opens, 100000.0 (`players[0].metal` is 100000.0 in every view from tick 18 to tick 47, and the transfer of tick 48 leaves 98824.0 in the view of tick 48 and after; the energy's top is its `energy`, also 100000.0): 1 / 85 × 100000 is 1176.47,
which truncates to the stored readout `1176` and to `amount 1150484480` (the single 1176.0, hexadecimal 44930000). The knob
picture moves from x 61 to 62 (knob + slider x + 3).

### 7.14 The light bar (section 4.8.3)

`ui-dialogs`, frames 33 to 35. L = 127, Y = 128. Frame 33: X = 0 + 21 = 21, X < L so
A = 6: corners (21, 122), (127, 128), (127, 479), (21, 479). Frame 34: X 42, A 12: (42, 116). Frame 35: X 63, A 18:
(63, 110). The quad's area is the box of the corners: `21 122 128 480`.

### 7.15 The merged speed page (section 4.8.3)

`ui-dialogs`, frame 36. `PREFS.GUI`'s panel is 128 by 354 at (0, 126); it widens
by 150 to 278 and gains `PANEL` at (128, 0), 150 by 354; `SPEEDSRT.GUI` is centred in `PANEL` (dx = (150 - its panel
width) / 2 + 128); the target `SPEEDSRT.GUI` is blitted as `blit screen 0 126 278 480 SPEEDSRT.GUI 0 126`.

### 7.16 The paused title (section 4.8.1)

`ui-dialogs`, frame 14. Screen 640 by 480: origin ((640 + 128) / 2, 480 / 2) = (384,
240); with `igpaused`'s offsets the item is `sprite screen 328 228 445 257 anims/igtitles.gaf:igpaused:0 384 240`,
an item of the battle view (section 4.8.1).

### 7.17 A held list scroll (section 4.3.9)

`ui-held-timers`, frames 179 to 210. The share dialog's list has 9 rows with 6 shown, so its last first row is 3, and the
knob of its bar (range 28, size 54, bar at y 66) is trunc(28 x first row / 3), drawn at y0 = min(knob + 66 + 3, 150 - 54 -
2) = min(knob + 69, 94). The menu clock of the pass of frame F is 33 x F x 30 / 1000 rounded down, and the mark is 176, the
clock of the draw of frame 179 (33 x 178 x 30 / 1000 = 176.2). The pointer is below the list from the pass of frame 185
(clock 183, above 176): first row 1, mark 183 + 2 = 185. Frames 186 and 187 (clocks 184 and 185) do not scroll; frame 188
(186): first row 2, mark 188; frame 191 (189): first row 3, mark 191, and no later pass scrolls down. A scroll redraws the
bar in the next frame: `SLIDERS:3` at x 179 and y 78, 87 and 94 in frames 186, 189 and 192 (knobs 9, 18 and 28; 28 + 69 =
97 is past 94). The pointer is above the list from the pass of frame 203 (clock 200, above 191): first row 2, mark 202;
frame 204 (201) does not scroll; frame 206 (203): first row 1, mark 205; frame 209 (206): first row 0, mark 208; `SLIDERS:3`
at y 87, 78 and 69 in frames 204, 207 and 210.

### 7.18 A recall of a control group (section 4.7)

`ui-groups`, groups 1 (units 2 and 3) and 2 (unit 4), made at ticks 21 and 41. Alt goes down in frame 63 (tick 60) and up
in frame 66 (tick 63). Frame 64 (tick 61) lists the key `1` down, which no gadget takes; step 4 of frame 65 (tick 62)
handles its code with Alt held: recall group 1. `Groupsel` gets the live units of the controller whose `group` is 1 in
that frame's view, 2 and 3 (`62 groupsel 1 2,3`), and `SELECTSQUAD` is played (`62 play SELECTSQUAD`, counted in frame 65).
Units 2 and 3 are `ARMPW`, whose `Category` (`ARM KBOT LEVEL1 WEAPON NOTAIR NOTSUB CTRL_W`) has no `CTRL_F`, so the recall
is whole (their `flags` 0x90240321 have bit 0x80000000 set, which matters only next to a `CTRL_F` unit). Both are
selected; the selection was empty (`53 select -`), so none leaves. Step 2 of frame 66 (tick 63) reports `63 select 2,3`, and
the right-button order of tick 71 has `units` 0x06, bits 1 and 2 (`72 ORDERS_GROUP_COMMAND`). The key `2` of frame 84
(tick 81) is handled in step 4 of frame 85 (tick 82): `82 groupsel 2 4`, `82 play SELECTSQUAD`; group 2 is unit 4, an
`ARMPW` too, so the recall is whole, and units 2 and 3, own, selected and not in the group, leave the selection as Shift
is not held: `83 select 4` (frame 86), and the order of tick 91 has `units` 0x08, bit 3 (`92 ORDERS_GROUP_COMMAND`).

### 7.19 A build site seen by the viewer only (section 4.4.7)

`ui-view-place`: the scroll is 304 32 (UI log), the viewer is player 1 and the controller player 0, the type placed is
`ARMSOLAR` (`fx` = `fz` = 5). The button-down of tick 130 at 604 420 is frame 133's event: X = 304 + 604 - 128 = 780,
Z = 32 + 420 - 32 = 420, the ground flat at height 1 (`hc` 1 on the cells 46 24 to 47 25 of `maps/The Pass.tnt`).

```text
cx = (780 - 40 + 8) >> 4 = 748 >> 4 = 46        cz = (420 - 40 + 8) >> 4 = 388 >> 4 = 24
tx = (8 (5 + 92)) >> 5 = 776 >> 5 = 24          ty = (8 (5 + 48) - (1 >> 1)) >> 5 = 424 >> 5 = 13
pos = ((5 + 92) * 8, 1, (5 + 48) * 8) = (776, 1, 424)
```

The sight cell (24, 13) of the 112 wide grid holds 0x02 in frame 133's view: in sight for the viewer, without
`VIEW_SIGHT_CONTROLLER_EYE`; `sightOptions` is 7 (mask 0x2 set) and the controller is not the viewer, so S = 0. All 25
cells of the footprint hold 0x80fc (the cell flag, unit 252, the Core Solar Collector spawned at tick 116); with S = 0 the
solid and yard bytes refuse nothing (step 3), so the site is valid, `h` 1. Stamps (section 4.1, "The sound column and stamp
of an input", first row, t = 130, F = 133): `130 play OKTOBUILD`, counted in frame 134's sound column, and
`131 ORDERS_GROUP_BUILD` (`queue` 0, `params[0]` 112, `pos` bytes `00000803 00000100 0000a801`). The button-downs of frame 74
(tick 71, cursor 464 380: cell 38 21, sight cell (20, 11) holds 0x80) and frame 113 (tick 110, 300 300: cell 27 16, sight cell
(14, 9) holds 0x80) are refused at step 2: `71 play NOTOKTOBUILD` and `110 play NOTOKTOBUILD`, counted in frames 75 and 114,
and no command. The button-down of frame 84 (tick 81, cursor 40 40: the minimap, the move of frame 83 having put it there, interface
type 1) is the third refusal and has no step 2 of its own: no pass makes site values while (mx, my) is outside the battle view, so the
validity is the last one made, by the pass of step 6 of frame 82 for the cell 38 21 at 464 380 (not valid, as at tick 71): `81 play
NOTOKTOBUILD`, counted in frame 85, no command, and the order mode stays 14 (frames 84 to 87 draw the cursor `cursorfindsite`).

### 7.20 A followed shell and its hold (section 4.10)

`view-follow-held-shot`, `HX` 256 and `HY` 208 (the battle spec's 4.E.1), the scroll 304 32 from tick 1. The Bertha (unit 2) is
at `x` 39321600, `y` 65536, `z` 19398656 for the whole run. A target is
`Clamp(s16(px >> 16) - HX, s16((pz - (py >> 1)) >> 16) - HY)`, an approach moves an axis by half the distance, truncated
toward zero, and by 320 when it is more than 320 (the battle spec's 4.E.4, steps 2 and 3).

```text
tick 22   rule 4, the Bertha: px >> 16 = 600, pz - (py >> 1) = 19365888, whole 295         target (344, 87)
          x: 304 - 344 = -40 -> 304 + 20 = 324      y: 32 - 87 = -55 -> 32 + 27 = 59      stored: 22 scroll 324 59
tick 70   rule 3 (followShot 1, followHold 0), P = 39284511 3369252 24255228:
          whole x 599, pz - (py >> 1) = 24255228 - 1684626 = 22570602, whole 344             target (343, 136)
          x: 343, no change   y: 86 - 136 = -50 -> 86 + 25 = 111                             stored: 70 scroll 343 111
tick 76   rule 3, P = 39029811 3357417 34720164 (no row in projectiles since tick 75):
          whole x 595, 34720164 - 1678708 = 33041456, whole 504                              target (339, 296)
          x: 341 - 339 = 2 -> 340   y: 242 - 296 = -54 -> 242 + 27 = 269                     stored: 76 scroll 340 269
tick 102  rule 1 (followShot 0, followHold 29), P = 37926111 -86348 80068220:
          whole x 578, 80068220 - (-43174) = 80111394, whole 1222                            target (322, 1014)
          x: 324 - 322 = 2 -> 323   y: 957 - 1014 = -57 -> 957 + 28 = 985                    stored: 102 scroll 323 985
tick 107  scroll (323, 1013): each axis is one pixel from the target (322, 1014), no record from tick 108 to 131
tick 131  followHold 0, no point; followHold of tick 130 was 1: rule 2, P = the same place, no change
tick 132  rule 4, the Bertha, target (344, 87): x: 323 - 344 = -21 -> 333
          y: 1013 - 87 = 926 > 320 -> 1013 - 320 = 693                                       stored: 132 scroll 333 693
tick 133  y: 693 - 87 = 606 > 320 -> 373, x: 333 - 344 = -11 -> 338                          stored: 133 scroll 338 373
```

The ticks 134 to 142 go on by halves (`134 scroll 341 230`) to the last record, `142 scroll 343 88`, one pixel
from the target (344, 87) on both axes.

### Not covered by any recording

Each rule listed here is the reference's behaviour, as exact as the recorded ones, but no stored scenario shows it, so
the gate does not judge it, with these exceptions, which are the module's own choices. They make no call where 3.1c makes a platform call: Ctrl+F9
and `~` (section 4.8.2), where it writes a picture file or switches window mode; Insert and Ctrl+V in a text input
(section 4.3.9), where it reads the host's clipboard; and, in a match, every rule that sets the gamma or a volume (the `GAMMA`,
`FXVOL` and `MUSICVOL` sliders, the sound page's opening (which runs `FXVOL`'s change rule), the `UNDO` and `RESTORE` buttons of the visual, sound and music pages, and Cancel's restore of the gamma and the volumes:
section 4.8.3 and the frontend spec's 4.D.5 and 4.D.6), where it sets the host's palette and mixer volumes; and the `RESTART` of the restart dialog (section 4.8.4), where 3.1c restarts the mission and the interface has no call for that. No log holds
the palette's gamma or a mixer volume, so the recorded `UNDO` of `view-shadow-again` and the recorded Cancel of
`ui-score-panel` do not judge them either. The module's choices about input passes are named under section 4.1 below.

Section 4.1: a frame with more than one key or mouse event (no stored frame has one; the two host events of frame 4 of seven
recordings change no held state), so the held states taking every event of
a frame before step 1, and the pending keys holding more than one code or reaching 29, are unjudged, and so is a
selection changed while no tick runs. Unjudged too, and the module's choices, not the reference's behaviour: what the
second pass of a run's first frame with `steps` 0 does beyond the Pause key's release; an event of an `input t` line,
other than the Pause key's release, in the frame that ends such a run; and an event of an `input t.f` line when its frame
and frame f both have `steps` above 0. A command or a speed request of a pass before step 1 in the frame that ends such a
run is unjudged as well (decided in ozgb/byte-tactics-moddable#1633).

Section 4.3: keyboard commands other than Enter in a text input, quick and hot keys, list clicks other than row 0, Insert and Ctrl+V in a text input (no call, where 3.1c reads the host's clipboard: the module's choice, not the reference's behaviour), the cases of slider dragging that section 4.3.8 marks (a vertical or list-linked slider's drag among them), a list's keys Up and Down and its double click, the held end buttons other than the recorded one (the press on the `more` end of the share dialog's `METAL` slider, tick 221 of `ui-held-timers`, is the only press on a slider end button in any stored scenario): a held `less` end button (the upper or left one, which steps the knob down by one while the knob is above 0), the end buttons of a list's bar (the pass that steps the knob also moves the linked list's first row, section 4.3.8, "The list to the bar", and redraws the list), a held end button of the other slider of the dialog (`ENERGY`), a held end button whose slider is at its first or last knob place (the knob stays; the bar is still redrawn and the change rule still runs, as section 4.3.7 says), and a grayed end button (a grayed button takes no press and no hold, and is drawn with the picture of the table of section 4.3.7 (grayed, slider end button); no stored scenario grays a slider), labels, hot spots, progress bars, lines, FNT text, help text, button flash, the no-background fallbacks and picture rows.

Section 4.4: an order button selected with the mouse, `DEFEND`, `REPAIR`, `RECLAIM`, `CAPTURE`, `LOAD` and `UNLOAD` selected at all (the stored runs select only `MOVE`, `STOP`, `ATTACK`, `PATROL` and `BLAST`, by their quick keys), the four toggles (`MOVEORD`, `FIREORD`, `ONOFF`, `CLOAK`), a wrap by `.`, next or previous (`ui-download-pages` steps once from page 1 to page 2), `.` and `,` with the pages closed, a page step without a focus unit, a build site tested on a cut view (the module's choice, not the reference's behaviour), the digit pages, the `BUILD` and `ORDERS` buttons, a download entry with no `UNITMENU` match, one whose `BUTTON` is above 5 (it names a gadget of `ARMDL.GUI` that is no `IGPATCH` place), one whose `UNITNAME` is longer than 16 characters, two entries naming one `BUTTON`, a download button whose `anims/<name>_gadget.gaf` is missing or lacks the entry, a download entry of page 1 (`MENU` 2) on a type with no `<N>1.GUI`, page 0, closing a layer by `SIM_EVENT_POP_TO_GAME_LAYOUT`, and the refresh refused while a dialog is open.

Section 4.5: a gap closed in the score panel next to a frame with `steps` 0 or in the frame that brings its slide to 0, and Space held while a text
input has the focus.

Section 4.6: the hover from the minimap; minimap orders with interface type 1 or in the default order mode.

Section 4.7: which mouse event the battle view handles when the mouse queue holds more than one event, and a button event left in the queue for a later frame; the category keys other than `CTRL_C` and `CTRL_V`, squad 0, recall with Shift, the debug keys `i`, `P`, `p` and `\`, Ctrl+F10, a `PRESENTATION_INPUT_DEBUG_KEYS` event with `a` 0 or one in the frame of a key event, the select speech of a selection made while the controller is not the viewer, the game speed changed by another machine, chat targets, an empty-selection order, a right-button order on the minimap.

Section 4.8: the window's close request (4.8.4), the unit info dialog's other keys while it is open (a real Escape, Space, the quick key of `DONE`, the forms with Ctrl), a missing unit picture, a hover unit the viewer does not see, and a clear of the selection while it is open (section 4.8.8); options in `gameType` 3 (no pause), F2 or Escape closing the options menu, Ctrl+F9 and `~` (removed with no call, where 3.1c writes a picture file or switches window mode: the module's choice, not the reference's behaviour), the load, save, help, briefing and settings dialogs, the watch mode notice (a code waiting when it opens, and an event with another argument), a host without a music device, a match from
the multiplayer lobby, stored settings other than a test-mode run's, the host calls of the sound and music pages (their volume sliders, their `UNDO` and `RESTORE` and the sound page's opening make no call, where 3.1c sets the host's palette and mixer volumes: the module's choice, not the reference's behaviour), the visual page's `GAMMA` and the gamma that its `RESTORE` sets (`GAMMA` and `RESTORE` make no call, where 3.1c sets the host's palette and mixer volumes: the module's choice, not the reference's behaviour), Cancel's restore of the gamma and the volumes (no call, the same), the speed page's `RESTORE` outside watch mode, the scroll speed slider, the light bar beyond L, the restart dialog's `Difficulty` and `RESTART` (`RESTART` restarts the mission in the reference and does nothing here: the module's choice, not the reference's behaviour), the allies dialog, the share dialog's Cancel, and the question after a defeat apart from its opening and its `No` (section 4.8.7).

Every rule that turns on a player in watch mode is also unrecorded, except the speed page's (`ui-watch-speed`, the frontend spec's 4.D.4).

## 8. Kit version

Kit `interfaces-v236` and `reference-traces-v115`.

The music and the narration (the requests of `MusicCalls`, `kit:interfaces/presentation.h` 1.20, and the draws of its picks) are stated at `interfaces-v249` and `reference-traces-v119` in `specs/presentation-music.md`; where a passage of this spec points there, that spec's rule replaces what this one says. The pin above holds for the rest of this spec.

The NaNs rule of section 2 is stated at `interfaces-v237`, the first kit that has the canonical-NaN rule (ABI section
3.3). The pin above holds for the rest of this spec.

The gate judges this part, as amended by the leave and the graphics-runtime call, against `interfaces-v236` and `reference-traces-v115`; its other statements were written against the kit export of `interfaces-v191` and `reference-traces-v98`, and the amendment changes none of them:
`kit:interfaces/presentation.h`, version 1.17; `kit:interfaces/view.h`, version 3.2; `kit:interfaces/files.h`,
version 3.0; and the payload structs of `kit:interfaces/orders.h`, version 6.2, `kit:interfaces/players.h`, version 5.5,
`kit:interfaces/ai.h`, version 6.1, `kit:interfaces/los_radar.h`, version 5.1, and `kit:interfaces/units.h`, version 7.2. It
cites `specs/presentation-sound.md` (ozgb/btm main) for the sound table, its gates and the speech queue,
`specs/presentation-battle.md` (ozgb/btm main, pinned `interfaces-v180` and `reference-traces-v91`) for the camera, the
minimap and the battle view's items, and `specs/presentation-frontend.md` (ozgb/btm main) for the
screens with no view.

**Where the sound spec differs.** The stored sound logs of this kit hold facts that the sound spec's 4.7 "Requests of the
interface" (its table and its paragraph "The frame of an input's request") and its list "Not covered by any stored scenario"
(section 7) do not state. For these rows this spec, which states the stored recording, is the rule an implementer follows:
- `notoktobuild` is recorded: `ui-build-place` (`81`) and `ui-view-place` (`71`, `81`, `110`), where the sound spec has it unrecorded
  (section 4.4.7). `oktobuild` and `notoktobuild` are asked at the left button-down of order mode 14, which the frame after the
  button-down's frame counts, and not at the release.
- A click on a building type of a builder's build menu asks `addbuild`, which the sound spec has unrecorded: `ui-build-place` (`22`,
  `52`, `72`), `ui-view-place` (`32`), `view-overlays` (`58`) and, on a download button of a factory, `ui-download-pages` (`32`, `42`) (section 4.4.4).
- `nextbuildmenu` is recorded in `ui-score-panel` (seven lines, section 4.4.6) and `ui-download-pages` (`21`, the `.` of tick 20), not in `ui-build-menu`.
- The slides' `Panel` and `Options` are recorded in `ui-score-panel`, `ui-held-timers`, `view-speed` and `view-overlays` (section
  4.5), not in `ui-dialogs` or `ui-share-chat`. The sound spec's table has no row for the options menu, the options panel and its
  pages, or the exit menu: they ask `OPTIONS`, `PANEL`, `EXIT` and `PREVIOUS` as sections 4.8.2 to 4.8.4 of this spec say. Its
  share dialog row marks `Previous` for Cancel as recorded in `screen-chat-1024` (`PREVIOUS` at tick 52), where `ui-share-chat` has none; `PREVIOUS` is also recorded for
  the options panel's Cancel (`ui-score-panel`, tick 271).
- A quick key of an order button asks its sound in step 6 of the frame that lists its character, counted in the next frame and
  stamped with that character's tick, where a game key's sound is counted in the frame that handles its code (section 4.1, "The
  sound column and stamp of an input").
- The spoken answer to an order is a sim event raised when the command applies (section 4.7, "Giving an order"), not a line that
  follows a release.
- `view-steps` and `view-steps-pieces` have frames of three steps, where the sound spec has `steps` 0 or 1.

