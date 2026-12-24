# client-lua

This spec is part of Milestone 3 ("Mods", #1): the issue "Mods: Unsynced Lua and client mods" (#289) and the
presentation hooks of #336 that the four mods of section 4.12 need. It is behind the "mods" build feature: a build
without it has nothing of this spec. With it, nothing here runs unless the player has a client mod with a "lua" part,
or the mod set has a mod with an unsynced "lua" part that the player has not switched off (`specs/mods.md`, sections 4.16
and 4.17).

## 1. Role

The client Lua runtime runs mods' unsynced Lua scripts on one player's machine. A script sees the player's input before
the game does, reads the match as that player sees it, draws over the battle view or in its place, changes the player's
own interface (selection, camera, order mode), moves the points of the player's orders and build sites, and gives orders
as the player. It never writes match state: what it does to the match is only the commands a player could give, and they
go the way the player's own commands go. Another player's machine never runs it, and a match with it and one without it
that are given the same commands are the same match.

Terms:

- A **client script** is an unsynced "lua" part that is used: its "when", if it has one, is true for the player, and its
  mod's unsynced parts are not switched off. A **running mod** is a mod with at least one client script.
- A **script mod** is a mod of the set or a client mod of the player's with an unsynced "lua" part, used or not. The mod
  menu (section 4.10) can make it a running mod, and end that, during a match.
- The **running order** is the order running mods are called in: the mods of the set, in load order, then the player's
  client mods, in the order of the player's list.
- A **callback** is a function a script gave to `Client.on` (section 4.3).
- The **battle rect** is the part of the screen that shows the map: from (128, 32) to the screen's right edge and 32
  pixels above its bottom edge.
- The **host** is btm's core and its host program; the **presentation** is the presentation module's mods build
  (section 2).
- An **error** is a Lua error; a **trap** is a WebAssembly trap or running out of fuel.
- Unit numbers, type numbers, cells (16 world pixels) and 16.16 positions are those of `specs/hooks.md` and the player's
  view (`kit:docs/view.md`). **World pixels** are whole pixels: the high 16 bits of a 16.16 position.

## 2. Interface

Two sides meet in this section. **Side A** is the client Lua module, the core's host side, the mods session and the host
program. **Side B** is the presentation's mods build. The boundary between them is the import group `client` and the exports
`ClientTest` and `ClientOrders`, and nothing else.

| Side | Owns |
| --- | --- |
| A | the client Lua module: its own sources beside those of `lua/`, and its build; the host's implementation of the `client` group and its declaration in the core's manifest (as the `netlobby` group is declared), in a new file of `core/src/play/`; the script texts, settings and pixel data of the running mods, in `core/src/mods/`; the choice of the presentation build a machine loads; the build script's lines for every new module, those of the presentation's two mods builds included; the input kinds 64 to 66 in the host program and its headless script |
| B | everything in `presentation/`: the cargo feature "mods", which combines with "mp"; the manifest additions; the raises, the state record, the actions, `ClientTest` and `ClientOrders` |

### The client Lua module

- It is a WebAssembly module of btm's own, built from the same Lua 5.4.9 sources and configuration as `specs/lua.md`
  states. It is not in the module set, and no digest, record or save names it.
- **Each running mod has an instance of its own**, with a linear memory of its own that it does not share with the match,
  another mod or the presentation. The mod's Lua state lives in an arena of 16777216 bytes (16 MiB) there. The instance
  has no import that writes the shared memory.
- Its imports and exports are side A's own: no other module, and no mod, sees them.
- It meters itself by rule version 1 (ABI section 11) and keeps the canonical-NaN rule, version 1 (`specs/TEMPLATE.md`,
  section 2, "NaNs").

### The presentation's mods build

The same source as the plain presentation built with the feature "mods", or with "mods" and "mp". A machine loads one of
the two, by whether it plays with "mp", exactly when the session has at least one script mod; every other machine loads
the build it loads without this spec. With every raise answered as "no change", it draws, plays and sends what the
build without "mods" does.

It adds to the plain manifest: "client" 1 to `majors`, the group below to `imports`, and `ClientTest` and `ClientOrders`
to `exports` and `slots`.

| Import | Kinds | When the presentation calls it |
| --- | --- | --- |
| `client.Input` | `[linear, linear, int] -> int` | once a frame, before it looks at any input of the frame, in a frame that has a view and whose battle state is made (section 4.2), until the player has asked to leave the match |
| `client.Actions` | `[linear, int] -> int` | right after `Input`, again and again until it gives 0 |
| `client.Covers` | `[linear] -> int` | once a frame, right after the last `Actions` |
| `client.Draw` | `[linear, int] -> void` | at the four draw points (section 4.6) |
| `client.Selection` | `[linear] -> int` | for each selection box the battle view has (section 4.6), before its lines are made |
| `client.Nano` | `[int] -> int` | seven times a frame, before `Covers`: once for each colour of a nano particle, 161 to 167 |
| `client.BuildSite` | `[linear, int, linear] -> int` | section 4.7 |
| `client.OrderPoint` | `[linear, int, linear] -> int` | section 4.7 |
| `client.BuildCount` | `[linear, int, int] -> int` | section 4.7 |
| `client.View` | `[int, int] -> void` | twice a frame while a scale is not 1: before it draws the battle, and after the battle layer (section 4.14) |

- `Input(state, events, count)`: *events* is the frame's input array: *count* records of three i32, *kind*, *a*, *b*, as
  `specs/presentation-interface.md`, section 2, gives them. The host runs the "input" and "frame" callbacks, takes the
  consumed events out of the array in place, keeping the order of the others, and returns how many are left. The
  presentation then uses that count wherever it used the frame's.
- `Actions(buffer, size)`: the host writes the next queued action (below) at *buffer* and returns its length in bytes, or 0
  when none is queued. *size* is at least 24576. The presentation applies each action before it asks for the next.
- `Covers(state)`: 1 when the battle view is covered (section 4.6), else 0. The answer holds until the next `Covers`.
- `Draw(state, layer)`: *layer* 1 is the battle layer, 2 the screen layer, 3 the ground layer, 4 the world layer.
- `Selection(box)`: *box* is nine i32: the unit number, then x and y on the screen of the box's four corners, in the order of
  `specs/presentation-battle.md`, 4.A.5, step 3. It returns 1 when a mod stands for the box, and the presentation then makes
  none of its lines.
- `Nano(color)` returns the colour to draw the frame's nano particles of that colour in.
- `BuildSite(state, type, site)`: *site* is two i32, the site's cell *cx*, *cz* (its north-west cell). `OrderPoint(state,
  mode, point)`: *point* is five i32: *x*, *y*, *z* (16.16), the unit under the pointer or −1, and the packed cell of the
  feature under the pointer (*cz* × 65536 + *cx*) or −1. Each returns 1 when the host changed the record, else 0.
- `BuildCount(state, type, count)` returns the count to use.
- `View(w, h)` with both above 0 makes the **battle surface**, a target named `BATTLEVIEW` of *w* × *h* pixels, the current target, with
  the whole of it as the clip. `View(0, 0)` shows its battle rect in the screen's and makes the screen the target again, with the
  screen's battle rect as the clip.

**`ClientTest`**, kinds `[linear, int, int] -> void`, is called by the host only from inside one of the imports above:
`ClientTest(sites, type, count)` has *count* records of four i32 at *sites*, at most 256: *cx*, *cz*, *valid*, *height*. The
presentation fills *valid* (1 or 0) and *height* (whole pixels) of each with what its own site preview would show for the
type at that cell, as the view stands. It changes nothing else. *sites* is the state record's *buffer*. An import may so
be running while the export runs: the presentation holds no state across a raise that `ClientTest` could change or that
an answer could make stale.

**`ClientOrders`**, kinds `[linear, int, int, int] -> void`, is called under the same terms: `ClientOrders(order, mode, type, count)`
has at *order*, which is the state record's *buffer*, a place *x*, *y*, *z* (16.16), a target unit or −1, and then *count* unit
numbers of the player's, at most 512. The presentation puts in the place of each unit number 1 when its interface could give that
unit the order, were it selected alone, else 0. It changes nothing else.

| Mode | The interface could give it |
| --- | --- |
| 2 to 9, 12, 13 | the unit's order cursor for the mode, the target when the view shows it, and the place is below 17 (`specs/presentation-interface.md`, section 4.7) |
| 10 | the unit's type has `canstop`, so the stop button is not gray |
| 14 | *type* is a building, a build page of the unit's type has its button, and the unit is finished and mobile |
| 0 | *type* is not a building, a build page of the unit's type has its button, and the unit is finished |

A build page's buttons are those of its file and of the download entries.

**The state record** is 168 bytes in the presentation's memory, i32 little-endian, filled anew before each import that
takes it. It is read-only to the host, apart from the bytes at *buffer*.

| Offset | Field | Value |
| ---: | --- | --- |
| 0 | version | 1 |
| 4 | flags | 1: a text field has the keyboard; 2: a dialog, a menu or the chat line is open over the battle; 4: the battle view is covered; 8: the right-click interface; 16: a selection box is being dragged |
| 8 | modifiers | 1 Shift, 2 Ctrl, 4 Alt, as the presentation holds them |
| 12, 16 | pointer | x, y in view coordinates (section 4.14) |
| 20 | buttons | 1 left, 2 right |
| 24, 28 | screen | width, height |
| 32, 36, 40, 44 | battle rect | x, y, width, height, in view coordinates |
| 48, 52 | scroll | the world pixels, x and z, at the battle rect's top left corner |
| 56 | order mode | section 4.5 |
| 60 | build type | the type being placed in mode 14, else 0 |
| 64 | hover unit | the unit under the pointer, or −1; in mode 14 always −1 |
| 68 | hover feature | its packed cell, or −1 |
| 72, 76, 80 | ground point | x, y, z (16.16) under the pointer |
| 84 | ground valid | 1 when the pointer is over the battle rect or the minimap, else 0 |
| 88, 92, 96, 100 | minimap | x, y, width, height of the map's picture on the screen |
| 104, 108 | site cell | cx, cz in mode 14 |
| 112, 116 | site height, site valid | as the preview shows them |
| 120 | selection count | |
| 124 | selection address | that many i32 unit numbers, in the selection's order |
| 128, 132 | buffer | the address and size, at least 4096 bytes, that `ClientTest` and `ClientOrders` use |
| 136, 140, 144, 148 | selection box | x0, y0, x1, y1 in view coordinates, when flag 16 is set |
| 152, 156 | scales | the UI scale and the zoom that are in effect, in thousandths (section 4.14) |
| 160, 164 | screen pointer | x, y on the screen |

**An action** is i32 words: *kind*, *n*, then *n* words.

| Kind | Words | The presentation's effect |
| ---: | --- | --- |
| 1 | unit numbers, at most 5000 | the selection becomes those of them, in order and once each, that the player may select; the order mode goes back to 1 when the selection changes |
| 2 | x, z | the camera stops following and is placed with that world pixel at the battle rect's middle, inside the camera's limits |
| 3 | mode, type | the order mode becomes *mode*; *type* is the build type for 14. A mode the selection can't use changes nothing, nor does mode 11, which has no button. Mode 1 is the interface's own return to the default: the pressed order or build button is released too |
| 4 | x, y, z (16.16), unit or −1 | the **pointed place** (section 4.6) |
| 5 | (none) | no pointed place |
| 6 | scale | the UI scale, in thousandths (section 4.14) |
| 7 | zoom, or zoom, x, y | the zoom, in thousandths, and the place in view coordinates that stays where it is; without one, the battle rect's middle |

### Input kinds 64 to 66

The host program gives three input kinds beside those of `specs/presentation-interface.md`, only when the session has a
script mod of its active session, a match joined from the menus included: 64, the wheel, *a* its steps, positive away from the player; 65 and 66, the middle button down and up. *b*
is 0. A frame has at most one event of the wheel, whose steps are all those since the frame before it, beside its mouse event. They are offered to callbacks and the host always takes them out of the array, so no presentation sees them. A
headless script gives them with the lines `<frame> wheel N`, `<frame> mouse mdown` and `<frame> mouse mup`.

### Events

None. No sim event is recorded for anything here.

### Fuel and NaNs

Section 4.8 gives the client Lua module's fuel. The presentation's fuel and NaN rules are those of the plain build. Fuel
that a callback burns is not the presentation's: each call of `ClientTest` and `ClientOrders` has a frame's full fuel of its own, the presentation
goes on with what it had before the call, and it has the full fuel again with each action it is given. A trap in one of the two is the calling mod's trap.

### Arguments outside the block

- **The script's texts** are the bytes of the parts' files. There is no limit on their size but the arena.
- **The host's commands** are those the presentation's own `commands.Send` takes, with its checks.

## 3. State

- **Owned:** the mod menu's state, each running mod's Lua state, its images (section 4.6), its count of errors, and the queue of actions. All of
  it is the player's machine's own, outside the shared memory. It is never hashed, saved or recorded, and it ends with
  the match, but for the text of `Client.save`. What the player set in the mod menu stays until the program ends.
- **Read:** the player's view of the last tick, the map, the unit, weapon and feature definitions, and the files of the
  player's own namespace (`specs/mods.md`, section 4.4).
- **Between frames** the presentation keeps whether the view is covered and the pointed place.

## 4. Behaviour

Within one call, only the order of import calls is observable.

### 4.1 Starting and ending

- The running mods start in the first frame of a match that has a view, before that frame's input: for each, in the running
  order, its state is made and its scripts run, in the manifest's order, in that one state.
- A script that raises an error, doesn't compile, or reaches a limit while it loads drops its mod (section 4.8).
- A match loaded from a saved game starts them the same way, with `Client.startTick` the tick it starts at.
- A mod that the mod menu changes starts anew during the match (section 4.10), in the same way.
- They end when the match is left or its last frame is shown. The menus and the screens after a match have none.
- **Nothing runs** in a replay of a record, in a headless match with no presentation, or in a run that is judged against
  the kit.

### 4.2 The frame

In a frame with a view, in this order:

1. The host offers each input event, in order, to the mod menu (section 4.10), then to the "input" callbacks (section 4.4).
2. The mods that the mod menu changed in step 1 start anew, in the running order. Then the "frame" callbacks run, once each, and after each its mod's "frame2".
3. The presentation applies the queued actions, in the order they were queued, then asks whether the view is covered.
4. The presentation handles the events that are left, as it does without mods. "site", "point" and "count" callbacks run
   as it needs them.
5. It draws. When a building is being placed, it first works out the preview's site, so `siteX`, `siteZ` and `siteValid`
   are those of the preview at every draw point. "drawground", "selection", "drawworld", "draw" and "drawscreen" callbacks run at the draw points,
   and after each "draw" its mod's "draw2".

"frame2" and "draw2" can do all that "frame" and "draw" can, and what this spec says of these holds for them too. They give a mod with much to do
a second callback with a budget of its own (section 4.8). They run whether or not the mod has the first of the two, and after an error in it.

An action queued in step 4 or 5 is applied in the next frame's step 3. A command is sent when its function is called, so
it takes the same tick as a command the presentation sends in that frame.

### 4.3 Script API: `Client`

The libraries are those of `specs/lua.md`, section 4.5, with one difference: `math.random` is seeded by the host from a source
that is not the match's. The API of `specs/lua.md`, section 4.7, is not there, but `UnitDefs` and `WeaponDefs`, which section
4.5 here extends. Globals a script makes are seen by its mod's other scripts only.

| Name | What it is |
| --- | --- |
| `Client.on(name, fn)` | registers a callback. *name* is "input", "frame", "frame2", "drawground", "drawworld", "draw", "draw2", "drawscreen", "selection", "site", "point" or "count". A second one for the same name in the same mod replaces the first. Any other *name* is an error |
| `Client.startTick`, `Client.late` | the tick the scripts started at; `true` when it is more than 1 |
| `Client.tick()` | the tick of the view |
| `Client.time()` | milliseconds of a clock that never goes back, from 0 at the match's first frame with a view |
| `Client.setting(n)` | the value of the mod's *n*th setting, from 1, in declaration order, as `Mod.setting` of `specs/lua.md` gives it; for a client setting, the player's value |
| `Client.file(path)` | the bytes of a file of the player's namespace as a string, or `nil`. A mod's own icons and texts are unsynced "data" parts, read this way |
| `Client.save(text)` | keeps a string of at most 4096 bytes, any bytes, for the mod on this machine, in place of the one before. `true` when it is kept; `false` when it is longer or this run keeps nothing (below) |
| `Client.saved()` | the string kept last, in this match or in an earlier one, or `nil` |
| `Client.sound(path, volume[, x, z])` | plays a sound file of the player's namespace (below). `true` when it is played, `false` when it is not. *volume* is an amplitude, any finite number, held to 0 to 1; *x*, *z* a place in world pixels, both or neither |
| `Client.log(text)` | writes one line, the mod's name first, on the error stream |

**Kept texts.** Each mod has one, by its manifest's name, so a later version of the mod finds it. It is a file named from the name's letters and
digits and a digest of the whole name, in the folder that the environment variable `BTM_CLIENT_SAVES` names when it is set and not empty,
else in the folder `client-saves` beside the default mod store's `store` (`specs/mods.md`, section 4.2). Without the variable, a run with no
player at it (a headless one, in real time or not) keeps nothing and reads nothing. A changed text is written beside the frames, at most once a second for a mod, and at the
match's end; the file is replaced whole. A file that is missing, longer or can't be read counts as none, and one that can't be written
is a line on the error stream: neither is an error of the script. The text is the player's own: no other machine is told of it, and it is in no
hash, record or save of the match. A script that makes orders depend on it makes them as a player would.

**Sounds.** *path* is as in `Client.file`, so a mod's own sounds are unsynced "data" parts. The file is a RIFF WAVE file of at most 1048576 bytes with a
"fmt " chunk before its "data" chunk: format 1 (PCM), 1 or 2 channels, 8 or 16 bits a sample, 8000 to 48000 frames a second, and at least one frame. A
"data" chunk that is cut short plays as far as it goes. It is played once from its start.

- The result is `false`, and nothing plays, for a file that is missing or is not as above, when the scripts of all mods have started 8 sounds in this frame, and
  for a new path when 64 paths have been asked for in the match or the sounds kept would pass 16777216 samples. A path is read once a match, and that reading counts as one of `Client.file`.
- The amplitude is *volume* times the player's volume of the game's effects. With a place, it is also panned and fainter with distance as a sound of the
  game's own in the positional sound mode is, whatever the player's sound mode: the place it is given has the ground's height there, or the sea's where that is higher, and is taken
  from the middle of the battle rect as `specs/presentation-sound.md`, section 4.5, does it.
- At most 16 sounds of scripts play at once: one more cuts the oldest. They take none of the voices of the game's own sounds, which play as they do without
  them, and they end when the game stops all of its sounds.
- Each sound played is a line of the frame's sound log, after those of the presentation: the tick, `client_sound`, the mod's name, `/` and the path (a byte that is not
  printable ASCII as `?`), the volume in thousandths, then x, `-` and z of the place from the middle, or three `-`. A run with no window logs it and plays nothing. The counts and
  digests of the presentation's own sound requests leave it out.

### 4.4 Input

An "input" callback gets one table: `type`, `x`, `y` (the pointer after the event, in view coordinates), `screenX`, `screenY` (the same on the
screen, section 4.14), `shift`, `ctrl`, `alt`, and:

| `type` | Other fields |
| --- | --- |
| "keydown", "keyup" | `key`, the virtual-key code (`specs/host-window.md`, section 4.6); `repeated` on a "keydown" of a key already held |
| "char" | `char`, the character's code |
| "move" | none |
| "down", "up" | `button`: 1 left, 2 right, 3 middle |
| "wheel" | `steps` |

A callback that returns `true` **consumes** the event: no later mod is offered it, and the presentation doesn't get it.

- A key's or character's event is not offered while a text field has the keyboard. No event but "keyup", "up" and "move" is offered
  while a dialog, a menu or the chat line is open.
- A consumed "keydown" consumes the "char" events its press makes, without offering them.
- "keyup" and "move" are offered and never consumed, and so is "keydown" of Shift, Ctrl and Alt: what a callback returns
  for them is ignored.
- The "up" of a consumed "down" is offered to every mod and always consumed; the "up" of a "down" that was not consumed
  never is.
- The window's close request, the music's ends and the settings events are not offered.

`Client.held(key)` is `true` while the key of that code is held, whoever consumed its press. In an "input" callback the keys
are as the event it is given leaves them, and `shift`, `ctrl` and `alt` too; `UI.state()` is as the frame began.

### 4.5 Reads, the interface and orders

**Column reads.** A function below with *columns* takes a list of column names and returns a table with a list for each,
all of one length and order, and that length as `n`. An unknown column is an error. It is one host call whatever the
number of rows. A column, a definition's field or a state's field that says whether something is so is a boolean: `own`,
`allied`, `selectable`, `building`, `moving`, `sonar`, `seen`, `startSeen`, `splash`, `builder`, `flying`, `mobile`, `canHover`, `floater`,
`amphibious`, `reclaimable`, `indestructible` and `geothermal`, and the flags and buttons of `UI.state()`. `building` is true while the unit is under construction. A feature's
`cx`, `cz` are its north-west cell.

| Function | Rows | Columns |
| --- | --- | --- |
| `View.units(columns)` | the units the player's view shows: its own, those it controls, and those in sight. A unit the view marks unseen is left out | `id`, `type`, `owner`, `x`, `y`, `z` (world pixels), `heading`, `pitch`, `bank`, `moving`, `flying`, `speed`, `health`, `kills`, `own`, `allied`, `selectable`, `building`, `built`, `group`, `order` (the first order's kind, a standing one's too; 0 when it has none). Of a unit the player neither owns nor controls it gives what the interface's panel shows: `kills`, `group` and `order` are 0, and `health` is −1 when its type has `hidedamage=1`. The `health` of a unit that is dying is 0 |
| `View.contacts(columns)` | radar and sonar contacts with no row in `View.units` | `id`, `owner`, `x`, `y`, `z`, `sonar` |
| `View.projectiles(columns)` | projectiles in sight | `weapon`, `x`, `y`, `z`, `kind`, `startX`, `startY`, `startZ`, `startSeen`, `tick`, `color`, `own` |
| `View.explosions(columns)` | the explosions in sight, splashes included | `id`, `x`, `y`, `z`, `frame`, `size`, `splash` |
| `View.deaths(columns)` | the units that the player just saw blow up | `id`, `type`, `owner`, `x`, `y`, `z`, `byMe` |
| `View.hits(columns)` | the player's own shots that just hit an enemy unit it sees | `x`, `y`, `z`, `target`, `type`, `weapon`, `damage`, `kill` |
| `View.features(columns)` | features on cells the player has explored | `type`, `cx`, `cz`, `x`, `y`, `z`, `seen` (in sight now) |
| `View.orders(u, columns)` | the queue of a unit the player owns or controls; no row for any other | `kind`, `type` (a build's), `target` (−1 for none, or when the view doesn't show that unit), `x`, `y`, `z` (0 for an order with no place, and for one whose target the view doesn't show) |

A contact has no type, and its position is the one the radar shows, not the unit's. A feature's `x` and `z` are the middle of its
footprint, and `y` the ground there; its sight is that of the middle of its north-west cell.

A **death** is a unit that the view showed when the match's last view was read and shows no more, whose last place is in sight by the test of
`specs/presentation-battle.md`, section 4.B.7, while an explosion that is in sight too began near that place: at most 24 pixels away along each axis, and
16 more for each tick since. The explosion's picture is one of the four of the type's `explodeas` and `selfdestructas` weapons, on land and on water. So a unit
that goes out of sight, hides, is loaded, is captured or is reclaimed is none, and neither is one that dies with no such explosion: one that is unfinished, one whose
death weapon has no picture, and one whose death weapon a mod's hook replaces. `x`, `y`, `z` is where the unit was last shown. A death is given in one frame
only, the first after it. The first call of `View.deaths` by any mod starts the watch and gives no row.

A **hit** is worked out from the view alone, when the match's last view was *p* ticks ago. An own shot (`own`) of that view is gone: the shots of one weapon and firing tick
are told apart by where each was going. A unit of that view that is neither the player's own, nor allied, nor controlled by it was damaged since: its
`recentlyDamaged` is above what it was less *p* (and above 0), or it is one of this frame's deaths. The hit is on the nearest such unit to where the shot ended. That is an explosion that just
began, with the picture of the shot's weapon, at most 32 pixels over the ground from the way the shot would have gone in the *p* ticks; the unit is then at most half the weapon's `area`, or 16 pixels where that
is more, away from it. Without such an explosion it is that way itself, and 16 pixels. Both distances are over the ground and from the unit's middle, less 8 pixels for each cell of its footprint's longer side.

Each shot gives at most one hit, in one frame only. `x`, `y`, `z` is the explosion's place, or the unit's without one. `target` and `type` are the unit's. `damage` is the health that
the unit lost since the view before, shared evenly between the hits on it that came together, the first ones taking what is left over; for a unit that blew up it is all the health it had, and for a
type with `hidedamage=1` it is 0. `kill` is true when the unit's health
ran out in that step, or when it blew up in it with health left or with `hidedamage=1`; of hits that came together, only the last has it. It may blow up some ticks later: `View.deaths` tells that. So it is a good guess and no record: a shot that is fired and ends between two views is
missed, damage of others that came in the same ticks is counted with it, and only one of the units that a blast hits is told. The first call of `View.hits` or
`View.deaths` by any mod starts the watch and gives no row.

`byMe` of a death is true when a hit struck that unit in the last 30 ticks: the player had a hand in it, whoever's the last blow was. `own` of a projectile is true for one that the player fired.

`flying` is true for a unit in the air (bits 0 and 1 of the view's `flags` are 2), so not for an aircraft that has landed. `speed` is how fast the unit's place moved over the ground between the last two views, in pixels a
second of 30 ticks, rounded; it is 0 for a unit that the view before didn't show, and in the first frame in which a script asks for it. `built` is how far the unit is built, from 0 to 1000 for a finished one, rounded down.

A unit's `y` is its own height, in the air for an aircraft. `heading`, `pitch` and `bank` are its angles, 65536 to a turn: `heading` from 0 to 65535, the other two from
-32768 to 32767. `moving` is true when its own movement changed its place in the last tick; it is false for a structure and for a unit that is carried.

A projectile's `kind` is its weapon's shot kind, 0 to 7 (`specs/presentation-battle.md`, section 4.D.5): 0 a beam, 1, 3 and 6 a model,
2 a lens, 4 a shell, 5 a flame, 7 lightning. `startX`, `startY`, `startZ` are where it was fired from, the place of the weapon's muzzle piece, in world pixels, and `tick` the tick it was fired
at. A start that is not in sight would tell of a unit the player doesn't see: `startSeen` is then false and the start is the
projectile's own place. The start of a beam follows its end once the beam's `duration` is over (`specs/weapons.md`), so the muzzle is the start in the row's first ticks. `color` is the palette index that a beam or a lightning is drawn in, and -1 for the other kinds.

An explosion is a row of the view's debris that has a picture and whose place is in sight by the test of
`specs/presentation-battle.md`, section 4.B.7. The view holds the rows of unseen places too, and a script isn't given them. `id` is a
number from 1 that stays with the explosion and is not used again in the match. It is given when the explosion is first
read in sight, so an `id` that a script hasn't seen is a new explosion, and the numbers tell nothing of those that nobody saw. `frame` is the
number of its picture's frame, from 0, and `size` that frame's longer side in pixels, 0 when it isn't known. `splash` is true for a splash
of water.

| Function | Result |
| --- | --- |
| `View.player()`, `View.players(columns)` | the viewer's index; the players: `index`, `color`, `allied`, `metal`, `energy` (the last two 0 but for the viewer and the player it controls, as in the view: an ally's too) |
| `View.sight(x, z)` | 0 unexplored, 1 explored, 2 in sight, for a world pixel; 0 outside the map. With line of sight off every explored cell is 2 |
| `View.sightGrid()` | the whole grid: a string of one byte (0, 1 or 2) for each square of 32 pixels of the flat picture of the ground, where a point is at z − floor(y / 2), row by row, then its width and height |
| `Map.size()` | the width and height in cells, then the sea level |
| `Map.lava()` | `true` when the map's sea is lava: its `lavaworld` is not 0 |
| `Map.height(x, z)` | the ground's height at a world pixel |
| `Map.metal(cx, cz, w, h)` | the metal of each cell of that rectangle as a string of bytes, row by row; 0 outside the map |
| `UnitDefs[k]` | for each unit type *k* from 1 to the last, and `nil` past it: `custom` as in `specs/lua.md`, and `name`, `unitname`, `description`, `side`, `footprintX`, `footprintZ`, `energy`, `metal`, `health`, `builder`, `flying`, `mobile`, `canHover`, `floater`, `amphibious`, `waterline`, `minWaterDepth`, `movementClass`, `modelHeight`, `modelWidth`, `modelLength`, `buildRange`, `extractsMetal`, `radar`, `sonar`, `radarJammer`, `sonarJammer`, `cloakDistance`, `sight`, `weapons` (a list of weapon IDs), `categories` (a table with each category word, in upper case, as a key) |
| `WeaponDefs[i]` | `custom`, `name`, `range`, `coverage`, `area`, `reload` (in ticks), `kind` (a projectile's, above), `damage` (the default one), `velocity` (pixels a tick), `shake` (the key `shakemagnitude`), and the booleans `ballistic`, `startSmoke`, `targetable` and `interceptor`, the weapon file's keys of those names |
| `FeatureDefs[k]` | `name`, `category`, `height`, `model`, `flammable`, `footprintX`, `footprintZ`, `metal`, `energy`, `reclaimable`, `indestructible`, `geothermal` |

A feature type's `category` is the key of that name in the feature's file, in lower case, and "" without one; `height` is the key `height` as the game keeps it, 0 to
255; `model` is true for one drawn as a model, a wreck for example, and false for one drawn as a picture; `flammable` is the key `flamable`.
A **tree** is a type whose `category` is `trees`.

`canHover`, `floater`, `amphibious`, `waterline` and `minWaterDepth` are the keys of the unit's file of those names, as
`specs/units.md` reads them. `movementClass` is the name of the type's movement class, as the game's `gamedata/moveinfo.tdf` writes it, and "" for a type without one. `modelHeight`, `modelWidth` (along x) and `modelLength` (along z) are the size in pixels of the type's
model at rest and unturned: the height is the one the game itself uses, and the other two are over the corners of the model's faces, but
for a piece's selection face and faces of fewer than 3 corners, rounded up. They are 16 times the footprint when the match has no model for the type. A
**surface ship** is a unit whose type is `mobile` and a `floater`, isn't `flying` and hasn't `canHover`, and whose `y` + `modelHeight` is above the
sea level; at or below it, it is a submarine.

**The interface.**

| Function | What it does |
| --- | --- |
| `UI.state()` | a table of the state record: `pointerX`, `pointerY`, `left`, `right`, `shift`, `ctrl`, `alt`, `screenW`, `screenH`, `viewX`, `viewY`, `viewW`, `viewH`, `scrollX`, `scrollZ`, `mode`, `buildType`, `hover` and `hoverFeature` (`nil` for none), `x`, `y`, `z` (the ground point in world pixels, `nil` when not valid), `siteX`, `siteZ`, `siteValid`, `scale`, `zoom`, `screenX`, `screenY` (section 4.14), `covered`, `rightClick`, `dialog`, `typing`, `minimap` and `box` (each a list x, y, width, height; `box` `nil` when none is dragged) |
| `UI.selection()` | the selected unit numbers, a list |
| `UI.select(list)` | queues action 1; an empty list clears the selection |
| `UI.camera(x, z)` | queues action 2; *z* is in the flat picture of the ground, z − floor(y / 2) of a point |
| `UI.mode(mode[, type])` | queues action 3 |
| `UI.scale(s)` | queues action 6: the UI scale, a number above 0 |
| `UI.zoom(z[, x, y])` | queues action 7: the zoom, a number above 0, and the place that stays where it is |
| `UI.cover(on[, x, y, w, h])` | whether this mod covers the battle view (section 4.6), and the rectangle of the screen that it shows the whole map in |
| `UI.pointAt(x, y, z[, unit])`, `UI.pointAt()` | queues action 4, in world pixels, or 5 |
| `UI.toScreen(x, y, z)` | the screen position of a point: x − scrollX + the battle rect's x, and z − floor(y / 2) − scrollZ + its y |

*mode* is 1 default, 2 move, 3 attack, 4 special attack, 5 unload, 6 load, 7 guard, 8 repair, 9 patrol, 11 teleport,
12 reclaim, 13 capture, 14 build.

**Orders.** *units* is a list of unit numbers, or `nil` for the selection. Each function sends the command the interface sends
for the same act, through the same function of the host with the same checks: a single match applies it, a match between
people submits it to lockstep, and a record holds it as any other. A unit the player can't select (the column `selectable`) is
left out. Each returns `true`, or `false` when nothing was sent, as for a place or cell outside the map, or a target that is
neither in `View.units` nor in `View.contacts`.

A mod can give a unit no order that the game's own interface would not. In each function but `Order.give` with mode 1, a unit
to which the interface could not give the order were it selected alone is left out, by `ClientOrders`. In mode 1 the orders
module itself decides what each unit does, as for a click.

| Function | Command |
| --- | --- |
| `Order.give(units, mode, x, y, z, target, queue)` | the group order of *mode* (not 11 or 14) at a place, on *target* (a unit number or `nil`), after the units' orders when *queue* is true, else in their place. The place's height is that of the ground, or the sea's where that is higher: *y* is not used |
| `Order.stop(units)` | the stop order |
| `Order.build(units, type, cx, cz, queue)` | the build order of *type* with its north-west cell there, to those of the units that have it on their build pages. `false` when the site isn't valid by `ClientTest` |
| `Order.produce(unit, type, count)` | adds *count* of *type* to a factory's queue, or takes them out when it is negative. `false` when the factory's build pages don't have the type |
| `Site.test(type, sites)` | *sites* is a flat list cx1, cz1, cx2, cz2, ... of at most 256 sites; the result is a list of booleans and a list of heights, by `ClientTest` |

An order to units more than 512 slots apart takes a command for each set of 512 slots with one of them (`specs/engine-play.md`, 4.14);
when there is no room for all of them, none is sent.

A mod can send at most 512 commands in a frame; past that the functions give `false`. So they do when lockstep takes no more of
the player's commands. At most 1024 actions of all mods together can wait in the queue, with at most 65536 numbers in them: one more is an error.

### 4.6 Drawing, and covering the view

**The draw points.** "draw" callbacks run on the battle layer: after the units, effects, fog and the presentation's own site
preview, and before the score panel, the messages and every panel; the clip is the battle rect. "drawscreen" callbacks run on
the screen layer: after everything but the cursor, with the whole screen as the clip. In each, the mods are called in the
running order, so a later one draws over an earlier one; but while a mod covers the view, its "draw" callback comes before the
others', so that what they draw shows on its picture whichever loads first. Before each callback the target is the screen and the clip is
the layer's; after the last, the presentation's own target and clip are as they were. A draw function called outside a
draw callback is an error.

Two layers lie under these, both with the battle rect as the clip. "drawground" callbacks run on the ground layer: right after the
terrain (`specs/presentation-battle.md`, 4.A.2, stage 1), under the features, units and effects. "drawworld" callbacks run on
the world layer: after stage 16 and before the fog, which covers what they draw where the player has no sight. Neither runs while the view is
covered.

**"selection"** callbacks run for each selected unit whose box the battle view is about to draw (`specs/presentation-battle.md`, 4.A.5),
where the box is drawn: under that unit and over what is behind it. The clip is the battle rect, and the draw functions
work as in a draw callback. A callback gets a table: `unit`, its number; `corners`, a list of x and y in turn of the box's four
corners on the screen; `x` and `y`, their mean, and `radius`, the distance from there to the furthest, all rounded. A callback that returns `true` stands for
the box, whose own lines are then not drawn; every mod's callback is called all the same. A player who turned the game's selection boxes off has no such calls.

Coordinates are pixels of the layer's target, view coordinates but for "drawscreen" (section 4.14), from −1000000 to 1000000, colours are palette indices 0 to 255, and x1, y1 are the first pixel
outside. A radius is at most 32767, a dot's size 1024, and a text 1024 bytes.

| Function | What it draws |
| --- | --- |
| `Draw.fill(x0, y0, x1, y1, color)`, `Draw.rect(x0, y0, x1, y1, color)` | a filled rectangle; its outline |
| `Draw.line(x0, y0, x1, y1, color)` | a line |
| `Draw.circle(x, y, radius, color[, dashes])` | a circle, dashed when *dashes* is given |
| `Draw.text(x, y, text, color[, font])` | text with no background; *font* is "small" (the default) or "normal". As the game's own, text that isn't wholly inside the clip isn't drawn |
| `Draw.clip(x0, y0, x1, y1)`, `Draw.clip()` | sets the clip, inside the layer's; the layer's own again |
| `Draw.dots(xs, ys, colors, size)` | a filled square of *size* pixels, centred, for each entry of the lists |
| `Draw.image(image, x, y)`, `Draw.images(image, xs, ys)` | an image with its top left corner there; the same image at many places |
| `Draw.site(type, cx, cz, color)` | the outline of the type's footprint at that cell, on the pixels of the game's own placement box: at the height `ClientTest` gives the site, which is the lowest ground under the building, or the water's for one that floats; while the view is covered, its place in the covering mod's map rectangle, or nothing when that mod gave none |
| `Draw.color(player)` | not a drawing: the palette index of a player's colour |
| `Draw.nano(colors)` | not a drawing, and it can be called at any time: the nano particles' colours from the next frame on, a list of at most 7. A particle of colour 161 + *i* (`specs/presentation-battle.md`, 4.D.4.5) takes entry *i* of them, counted from 0 and round again. The list given last wins; an empty list, or `nil`, gives up the mod's own, and so does the mod's being dropped or started anew (section 4.10), and then the last of the other mods' lists is used |
| `Draw.rgb(color)` | not a drawing: the red, green and blue of a palette index, three numbers from 0 to 1. It can be called at any time |

**Images.** Each function gives a handle, or `nil` when the file isn't there or isn't what it should be. They can be called
at any time. `Image.free(image)` gives one up. A mod holds at most 256 images and 16777216 pixels; past that the
functions give `nil`.

| Function | Image |
| --- | --- |
| `Image.pcx(path[, transparent])` | a PCX file of the player's namespace. A row has the header's bytes per line when that is more than the width and the file has them all, and what is past the width is dropped. The game itself reads rows of the width (`specs/presentation-frontend.md`) |
| `Image.gaf(path, entry, frame)` | a frame, from 0, of a GAF file's entry |
| `Image.pixels(w, h, bytes[, transparent])` | *w* × *h* palette indices, row by row |
| `Image.recolor(image, from, to)` | a copy with one palette index changed to another; pixels changed to the transparent index become transparent |
| `Image.map(w, h[, fog])` | the map's ground scaled to *w* × *h*: each pixel is the palette colour nearest the mean of the ground it covers. With *fog* true, a pixel whose place is unexplored is 0, and one explored but not in sight is its colour through the palette's gray table. A pixel that covers 4 pixels of the ground or more along both axes takes the mean from squares of 2, 4 or 8 pixels, the largest of which it covers two. The picture is of the flat ground art, so a point is at z − floor(y / 2) in it |
| `Image.refresh(image)` | makes the fog of a map image anew from the current sight |

`Image.size(image)` gives an image's width and height.

**Covering.** The battle view is covered while any running mod's last `UI.cover` was true. While it is:

- the presentation draws nothing of the battle in the battle rect: no ground, unit, effect, fog, order line, site preview
  or box. The battle rect is filled with colour 0, and the battle layer is drawn on it. The panels, the minimap, the
  messages and the sounds are as ever;
- the pointer over the battle rect has no unit, feature or ground under it, and starts no selection box: a left press is
  a click at once. A Ctrl right press starts no scrolling. The pointer at the screen's edges, the panels' too, doesn't scroll the camera. The arrow keys still scroll;
- with a **pointed place**, the presentation takes that place and unit as what is under the pointer, wherever in the
  battle rect the pointer is: the cursor's picture, a click that gives an order, and a build site all follow it. The
  covering mod sets it as the pointer moves. A press uses the place that was pointed when `Input` took its event, with
  the actions that `Input` queued applied, however much later the presentation handles it, and also when the view is no longer covered then. The feature
  under the pointer is the one at that place. The state record's ground point, its valid flag, the hover unit and the site cell follow it
  too; with none, the ground point isn't valid. It ends with action 5 or with the covering;
- a press in the battle rect that no callback consumes and that has no pointed place does nothing.

### 4.7 The three interface hooks

A callback of these gets a table and returns nothing for "no change". The mods are called in the running order, each given
what the one before it left. They don't run for an order that a script gives.

| Callback | Called | The table | It returns |
| --- | --- | --- | --- |
| "site" | in mode 14, whenever the presentation works out the site under the pointer: for each preview it draws and for the click that places it | `type`, `cx`, `cz`, `shift`, `ctrl`, `alt`, `covered` | *cx*, *cz* |
| "point" | in every other mode, when a click or a right press is about to give an order, and when the cursor's picture is worked out | `mode`, `x`, `y`, `z` (world pixels), `hover`, `hoverFeature` (its cx and cz, a list), each `nil` for none, and the same four | *x*, *z*; the height becomes the ground's there |
| "count" | when a click on a build button is about to add to a factory's queue, or take from it | `type`, `count` (negative to take), `shift`, `ctrl`, `alt` | the count, from −1000 to 1000; 0 sends nothing and makes no sound. It isn't called for a button that names no unit type |

- The preview and the click use the same replaced site, and its test is made after the replacement.
- An answer that is not of integers, or a cell or place outside the map, counts as no change and as an error of the mod.
- A replaced point keeps the unit under the pointer: an order on a unit stays on that unit.

### 4.8 Limits, errors and dropped mods

- **Instructions** are counted as `specs/lua.md`, section 4.4, counts them. A script's load may take 10000 firings, a
  callback 1000 (about 1,000,000 instructions), and all of a mod's callbacks of one frame together 6000. The firing that
  reaches a limit raises `instruction limit reached`.
- **Fuel** is 1100000000 for a load and 110000000 for a callback.
- **Costs outside the instructions** have caps for a mod in a frame: 16384 sites tested by `Site.test`, `Order.build` and `Draw.site` (which
  tests a site once a match), 262144 units asked about by the order functions, 262144 things drawn, a dot or a repeated image being one each, and
  67108864 pixels of images made or refreshed. A call that would pass one is an error and does nothing. `Image.pcx` and `Image.gaf`
  count their pixels before they decode the picture, by its header: a PCX file's row as the longer of its width and its bytes per line, and a
  GAF frame with those of its parts, or their runs where they are more. `Client.file`, `Image.pcx` and `Image.gaf` count the file's bytes and 65536 more, whether or not they
  find it, to 67108864, the file that reaches it included. `Image.gaf` counts a path once a frame, however many of its frames are asked for,
  and doesn't read a file with more places of frames and parts than a quarter of its bytes or 1048576, or more runs or more rows than four
  times what it counts, or more than 134217728 runs, as one whose pieces lie over each other can have. `Draw.color` counts as `Image.gaf` when it reads a colour.
  A load counts as a frame of its own.
- **Effects.** A frame holds at most 1024 lights, 64 rings, 4096 wakes, 2048 puffs, 8192 marks, 64 flares, 4096 shards, 1024 cases, 32 lifts, 1024 topples, 256 hazes, 2048 trails, 64 gusts and 128 builds, those of all the mods together. What a script
  asks for past that is left out, without an error and without a word to the script: a mod alone can have all of a number, and the first things of its calls are the ones kept. When the mods
  together ask for more of a kind than a frame holds, each mod that asks for some has an equal share of the number, rounded down; what a mod doesn't need of its share is divided in the same way among those that
  ask for more, and what the rounding leaves goes to those that ask for the most. So no mod can use up another's.
- **An error** in a callback ends that callback. What it drew, sent, queued and asked of the effects pass before stays; its answer is "no change", and an
  event it was given is not consumed. The message goes on the error stream as `Client.log` writes a line, at most once for
  each different message.
- **A "selection" callback that fails** isn't called again in that frame, so a frame counts at most one error of it however
  many units are selected. The boxes of the units left are the game's own, unless another mod stands for them.
- **A dropped mod** is called no more for the rest of the match, unless the player sets it anew in the mod menu (section 4.10): its covering ends, its images are freed, and one line on
  the error stream names it with the reason. A mod is dropped by a trap, by a failed load, or by its 20th error in the
  match. The match, the other mods and the other players are not touched: nothing a mod does ends a match.
- **Time.** On the machine the mods are measured on, a megamap over 1000 units and 1000 other rows keeps all its callbacks
  of one frame within 4 ms. It is a goal for the runtime and the mods, not a limit that is enforced.

### 4.9 What a script can see

A script reads what the player's view holds and no more: `View` is made from that view, which leaves out what the player
doesn't see. Where the view holds more, for the presentation to put under the fog, a script gets less: `View.explosions` leaves out
those out of sight, and `View.projectiles` a start out of sight. `View.hits` and `View.deaths` are worked out from the view's rows and name no unit that it didn't show. `View.features` leaves out unexplored cells, and `View.contacts` gives no type. The ground, its metal and
the definitions are the map's and the game's data, which every player has. Of what the view holds of another player's unit, a script gets only what the
interface shows (section 4.5) and what its picture does (`flying`, `built`), but for its type, which the view gives as it is: a decoy commander's is its own. As `specs/mods.md`, section 4.16, says, this is
no sandbox against a player who changes btm itself.

### 4.10 Settings and the mod menu

A running mod's settings are those of its manifest (`specs/mods.md`, section 4.7). A client setting's value is the player's:
the one set in the mod menu, else the one from `--client-setting`, else the default.

**The mod menu** is a panel in the middle of the battle rect, in which the player changes its script mods during a match. The
host has it, not the presentation, in every match that can have running mods (section 4.1), one between people included. It
doesn't pause the match.

- **Opening.** F10 without Ctrl or Alt opens and closes it, and Escape closes it, as does a click on the cross in its corner. The repeats of
  an Escape that closed it are taken too, until the key goes up. The menu is closed when a match starts. The host takes F10, and Escape while the menu is open, before any mod is offered them.
- **Rows.** For each script mod, in the running order: a row with its name and whether it is on, then a row for each of its
  settings of scope `client`, in declaration order, with its value. A mod whose scripts should run but which was dropped
  shows that instead. Its settings of scope `synced` are the match's, and aren't shown.
- **Changing.** A left click on a mod's row switches its unsynced scripts on or off: for a mod of the set, the switch of
  `specs/mods.md`, section 4.17. A click on a bool's row changes it. An int and a choice have a button on each side of the value:
  the number goes down or up by 1, by 10 with Shift, by 100 with Ctrl, and stops at `min` and `max`; a choice goes to the one before or
  after it, round from the last to the first.
- **A mod that traps** 8 times in a match isn't started again in it.
- **What a change does.** The mod's scripts end, and those that are used now start anew in the same frame, in a new state, with their
  images, covering, nano colours and count of errors gone. Nothing of a script's state is kept. The other mods run on. Several changes of a mod in one
  frame start it once.
- **Data parts** are read as the match was loaded. So a setting that is the `when` of a `data` part is shown and can't be
  changed, and a mod's switch leaves its unsynced `data` parts as they are.
- **Later matches** of the same program start with what was last set. btm writes it nowhere: the next start of the program
  has the launch arguments' values.
- **Input.** A press of any button on the panel, and the wheel over it, are the menu's; the wheel scrolls the rows when they don't
  all fit. Every other event goes on to the mods and the game as without the menu. While a dialog, a menu of the game or the
  chat line is open, the mod menu isn't drawn and takes nothing.
- **The match** is the same: no command is sent, and the menu changes no record, match text, digest or hash. A client mod that is
  switched off stays declared (`specs/mods.md`, section 4.16), and one that the player didn't load can't be added.

### 4.11 The version

`requires` in a mod's manifest may have the key `client_lua`, the major version of this API, which is 1 (`specs/mods.md`,
section 2). A mod without it is run as one that needs version 1.

The key `fx` is the major version of the effects pass and of what came with it, which is 1: `Fx` (section 4.15), `Client.save`, `Client.saved`,
`Client.sound`, the "frame2" and "draw2" callbacks, `Draw.rgb`, `Map.lava`, `View.explosions`, `View.deaths`, `View.hits`, the
columns `pitch`, `bank`, `moving`, `flying`, `speed` and `built` of `View.units`, the columns of `View.projectiles` but `weapon`, `x`, `y` and `z`, and the fields
`canHover`, `floater`, `amphibious`, `waterline`, `minWaterDepth`, `movementClass`, `modelHeight`, `modelWidth` and `modelLength` of `UnitDefs`, `kind`, `damage`, `velocity`, `shake`,
`ballistic` and `startSmoke` of `WeaponDefs`, and `category`, `height`, `model` and `flammable` of `FeatureDefs`. A mod that needs any of them gives the key, so that a btm without them refuses the mod and says
what it needs. One that can do without tests for the table or the function (`if Fx then`), and gives no key.

### 4.12 The reference mods

Five client mods live in btm's own repository, in its `mods` folder, beside those of `specs/mods.md`, section 4.18. They are
not part of the base game and run only when a player loads them, or a set lists them. They are written from the
descriptions of what the TADR features do. What they do is observable, so it is stated here, with the default settings.

**Megamap** (`mods/megamap/`): the whole map in place of the battle view.

- **Opening.** Tab opens and closes it, and the mod consumes Tab. In a match between people Tab opens the game's own
  share menu without the mod; with it, Shift+Tab, which the mod leaves alone, does. The wheel turned towards the
  player opens it and turned away closes it, with the camera then at the pointer's place. Escape closes it in the default order
  mode; in another it is left to the game and to other mods.
- **The picture** is the map with fog, as large as fits the battle rect with its proportions kept, centred. On it: indestructible
  features, as dots of their size but no larger than a building without an icon; units and contacts; projectiles as 2 × 2 dots; and the camera's rectangle.
- **Icons.** A unit in sight has its type's icon, and a contact the icon for contacts, each in its owner's colour. A mod that
  ships `iconcfg.ini` in its data gives the icons: its [Icon] section, a list `category = file.pcx` whose first match wins;
  or, with none or with UseDefaultIcon=true, the files with the fixed names (COMMANDER, AIRCRAFTCOMBAT, AIRCONS, CONS,
  MOBILECOMBAT, FACTORY, BUILDING, NONE, UNKNOWN and NUKEICON). The file is `Icon/iconcfg.ini`, else `iconcfg.ini`, with the PCX files in its folder. A
  contact has the icon NONE, in a list the one of the category `nothing`; a type that no other icon fits has UNKNOWN, in a list
  `unknow`. A commander has `<side>.pcx` first, when there is one. An icon whose file is missing is a dot.
  The [Option] section gives the colours that are replaced: FillColor (0) by the owner's, TransparentColor (9) by nothing, SelectedColor (89) and HoverColor (84). The mod ships no icons, so
  without them units are dots: 3 pixels, 5 for a building, with a white outline when selected; in a battle rect at least 832 pixels
  high, 5 and 9. A contact's dot has the size of a unit's.
- **Rings.** Radar, sonar and jammer rings of the selected units; with Shift, the weapon ranges of the own or allied unit
  under the pointer, and the order lines of the selected units.
- **Orders.** A click with an order mode or a build type set does what it does in the battle view, at the place under the
  pointer. In the default mode a left click on an own unit selects it, a drag selects the own units in the box, and any
  other click gives the default order, by the button the interface uses for it. A double click on an own unit selects all of its
  type on the map; on ground it closes the megamap with the camera there.
  The default order never takes a feature: on ground it is a move, over a tree or a wreck too, for the selected units that can
  move, and nothing for the others. An order mode, such as reclaim, takes the feature at the exact place under the pointer.

| Setting | Type | Default |
| --- | --- | --- |
| `key` | choice: tab, backquote, m | tab |
| `wheel` | bool | true |
| `fog` | bool | true |
| `rings` | bool | true |

**Hook** (`mods/hook/`): lines, rows and rings of buildings.

- With a build type set and X held, a left press in the battle rect starts a figure and the release places it, wherever the
  pointer is then. The mod consumes that press, X while a build type is set, and Page Up and Page Down while a build
  type is set and X is held or a figure is in progress. A press of X it consumed stays consumed, its repeats included, until X goes
  up. X can be let go during the figure. Without a build type set, all of them do what they do in the game.
- A right press or Escape during a figure ends it with nothing placed and the build type still set; the mod consumes it. A
  figure also ends when the build type changes or goes, nothing is selected any more, or a dialog, a menu or the chat line opens.
- **A line** runs from the press to the pointer, and not past it, along the longer axis, each building beside the last with the
  spacing between them. With Ctrl, **rows** fill the rectangle between the two, along the longer axis and every other row back. It
  starts at the site the preview shows at the press, so at the one the snap mod gives; the other sites don't snap.
- **A ring** goes round the building whose footprint is under the press, when there is one: sites side by side along the four sides
  of a rectangle around it at the spacing's distance, and at its corners. Where the building type's size doesn't divide a
  side's length, the cells left over are gaps between that side's sites. No two sites of a figure overlap.
- Page Up and Page Down make the spacing larger and smaller, from 0 to 16 cells; it starts at 0 and is kept for the match.
- The figure's sites are previewed as outlines, in the placement box's colour for a valid site or for one that isn't, and the
  placement box is on the last of them. A text beside the pointer tells the spacing while X is held,
  and in a figure the number of valid sites too.
- The release gives a build order for each valid site, in order from the press (a ring's go round from the site nearest to it), at most 200, among the figure's first
  2048 sites on the map: the first in place of the builders' orders, or after them with Shift, and the
  rest after it. The build type stays set while Shift is held, and when no site is valid.

| Setting | Type | Default |
| --- | --- | --- |
| `key` | choice: x, c, v | x |
| `spacing` | int, 0 to 16 | 0 |

**Snap** (`mods/snap/`): build sites that go to the metal, and reclaim orders that go to the wreck.

- For a type with `extractsMetal` above 0, the site moves to the one with the most metal under the footprint among the
  valid sites within the radius of the pointer's site: at most that many cells away along each axis. Of equals it takes the
  nearest in a straight line, then the most northern, then the most western. With no metal in any, it doesn't move.
- In the reclaim mode with no unit or feature under the pointer, the point moves to the middle of the nearest
  reclaimable feature within the wreck radius: at most 16 pixels for each cell of it between the point and the feature's footprint, along each
  axis. Both are taken where they are seen, at z − floor(y / 2), so a wreck under water is found under the pointer although the
  pointer's place is on the surface. Of equals it takes the most northern, then the most western.
- With Alt held, and while the battle view is covered, nothing moves.

| Setting | Type | Default |
| --- | --- | --- |
| `metal_radius` | int, 0 to 10 | 3 |
| `wreck_radius` | int, 0 to 10 | 1 |

**Hotkeys** (`mods/hotkeys/`): selection keys. Each consumes its key, so the game's own act of that key doesn't happen.

| Key | What it does | What the game does without the mod |
| --- | --- | --- |
| Ctrl+S | selects the own mobile armed units on the screen, no aircraft | selects every own unit on the screen |
| Ctrl+B | selects the next idle mobile builder, by unit number after the last one, and centres the camera on it | selects the units of category CTRL_B |
| Ctrl+F | the same for idle factories | selects the units of category CTRL_F |
| double left click on an own unit | selects the own units of its type on the screen; with Shift, adds them. Two presses within 400 ms and 4 pixels | two clicks |
| W, B or Y held while a selection box is let go | only armed units, only builders or only factories of the box are selected. The keys are consumed only while a box is dragged, and not with Ctrl or Alt | the box selects all; the keys do what they do |
| Ctrl on a build button | the click adds or takes 100, whatever the step without Ctrl | the click counts as without Ctrl |

A unit is **armed** when its categories have CTRL_W, a **builder** when they have CTRL_B, and a **factory** when they have
CTRL_F. When no type of the game has the word, it is a type with a weapon, a mobile builder, or a builder that isn't
mobile. **On the screen** is a unit whose position is in the battle rect. **Idle** is a finished unit with no order but
a standing one: `Standby`, `Standby_Mine`, `VTOL_Standby`, `VTOL_LandIfCan`, or a factory's `QMove` and `QPatrol`
(`specs/orders.md`). A key held down acts once. A short click with W, B or Y held is the game's own click. Each key has a
bool setting, on by default: `select_armed`, `idle_builder`, `idle_factory`, `double_click`, `drag_filter` and `hundred`.

**Scale** (`mods/scale/`): larger panels on a dense screen, and a view that zooms.

- At the start of a match, and after a change of its settings, the UI scale is `panel_size` and the zoom `view_size`, so the mod menu changes both
  during the match.
- With `wheel_zoom` on, the wheel over the battle rect multiplies the zoom by 1.15 for each step away from the player and divides it by that for each step
  towards the player, and the place under the pointer stays. The middle button over it gives the zoom of the setting again. Neither while the view is covered.
- Ctrl with plus or minus, those of the number pad too, sets the UI scale to the next or the last multiple of 0.25, from 1. The game doesn't get
  the key.

| Setting | Type | Default |
| --- | --- | --- |
| `panel_size` | choice: 100%, 125%, 150%, 175%, 200%, 250%, 300%, 400% | 150% |
| `view_size` | choice: 50%, 60%, 75%, 100%, 125%, 150%, 175%, 200%, 250%, 300%, 400% | 100% |
| `wheel_zoom` | bool | false |
| `keys` | bool | true |

### 4.13 Known gaps

- **Moving a queued order** by dragging it, which TADR has, needs a command that the match doesn't have.
- Keys can't be set freely: a setting is a bool, an integer or a choice.
- A script keeps only one short text from one match to the next (`Client.save`).
- The option that turns the game's sounds off doesn't reach `Client.sound`, only the volume of the effects does: a mod with sounds has a setting of its own.
- A mod's unsynced data parts can't be switched on or off during a match, and what the mod menu sets isn't kept when the
  program ends.
- Damage flashes on the megamap: the view tells of recent damage, and this version gives it no column.
- The menus have no client Lua.

### 4.14 The scales

A script can set two scales, apart from each other: the **UI scale**, of the panels, the menus and the text, and the **zoom**, of the
battle view. Both are 1 when a match starts, belong to the player's own display, and change no record, command or hash. The last
action of a kind wins, whichever mod queued it. When the mod that gave a scale last is switched off, dropped or started anew (section 4.10),
that scale is 1 again, until another action gives it.

With *W* × *H* the match's own size (`specs/presentation-interface.md`, section 4.11), *s* the UI scale and *z* the zoom:

- **The screen** is *W* / *s* by *H* / *s* pixels, rounded. The host shows it in the place of a screen of *W* × *H*, so everything on it is *s* times
  as large. The panels are laid out as in a match of that size.
- **The view** is the battle rect in pixels of the match's own size, divided by *z*: one world pixel takes *z* of those pixels each
  way, whatever *s* is. So a change of the UI scale alone leaves the units as large as they are.
- **The limits.** *s* is brought between 0.25 and the largest that leaves the screen 640 by 480, *z* between 0.25 and 4. The screen is
  at most 3840 by 2160, and the view at most what a match of 3840 by 2160 shows, 3712 by 2096. `UI.state()` gives the scales in effect.

**When they take effect.** At once, with the frame's other actions, before `Covers`. While a dialog, a menu of the game or the chat line is open
both wait until it is closed. At a change of the zoom the world pixel at its place stays there, and at a change of the UI scale alone the one
at the middle of the view, each inside the camera's limits. At a change of the screen's size the pointer, and the events that are not
handled yet, keep their place in proportion, and the panels are all drawn anew.

**View coordinates.** While a scale is not 1, the battle is drawn on a surface of its own, on which the battle rect begins at (128, 32) as on the
screen and has the view's size. The positions a script gets and gives are those of that surface: in the state record and `UI.state()`, in
input events, in `UI.toScreen`, `UI.cover` and "selection", and in the draw functions on the ground, world and battle layers. A place of the
screen outside its battle rect has its own coordinates there, but one below the rect is as far below the view's. So a mod
that knows nothing of the scales works at any of them. The screen's own coordinates are those of "drawscreen", of `screenW`, `screenH` and
`minimap`, and of `screenX` and `screenY`. With both scales 1 the two are the same.

A place (x, y) of the screen's battle rect, *w* × *h* pixels, is over the view's pixel floor((2(x − 128) + 1) × *vw* / 2*w*) + 128, and
likewise for y, with *vw* the view's width.

**What is shown.** The screen's battle rect has, in each pixel, the view's pixel that it is over. A host with a window shows a screen that isn't of the match's size filled to the window, which it doesn't make larger for it, and shows the view
there at the window's own resolution instead (`specs/host-window.md`, section 4.4). The score panel, the messages, the
banners, the game's menus and the mod menu are drawn on the screen, at the UI scale.

**After the match** the screen keeps its size until something sets another, and the next match starts with both scales 1.

### 4.15 The effects pass

The **effects pass** is a pass of the host's window over the frame, which adds light and moves pixels of the battle after its items are drawn.
A script asks for it with `Fx`, in a "draw" or "draw2" callback only: anywhere else, "drawscreen" included, a function of `Fx` is an error. What is asked
for holds for that frame alone. While a scale of section 4.14 is not 1 the frame has no effects, and what is asked for is dropped without an error. This section states what the scripts give the pass; what it paints is display only, and the match, the
records and the hashes know nothing of it.

Positions are pixels of the frame, as those of section 4.6, but may lie between pixels. Every argument is a finite number, else the call is an error; a
number past the end of its range counts as that end. A position is from -16384 to 16384.

| Function | What it asks for | Ranges |
| --- | --- | --- |
| `Fx.light(x, y, radius, r, g, b, h)` | a soft round light, added to the picture: full in the middle and nothing at *radius*. *h* is its height, on the scale of a unit's `y`; without it, that of the ground, or of the sea where it is higher, that shows at *x*, *y* | *radius* to 4096; *r*, *g*, *b* 0 to 16, where 1 is full; *h* -1024 to 4096 |
| `Fx.ring(x, y, radius, width, strength)` | a shockwave: the picture is bent outwards by up to *strength* pixels, in a ring of *width* at *radius* | *radius* to 4096, *width* to 1024, *strength* to 64 |
| `Fx.wake(ax, ay, bx, by, halfA, halfB, heightA, heightB, foamA, foamB)` | a piece of a wake between two cross-sections, at *a* and at *b*: each a middle, half its width in pixels, the height of the water and the foam on it. With a height at either end it is a boat's whole V: two arms near its edges, with the foam on them, and faint waves between; with none it is churned water, foam alone, that breaks into patches where there is less of it. Pieces of which each begins where the one before it ends are one ribbon, bent round its corners; where ribbons cross the heights add up, and of the foam the most counts. Only on water | half widths to 512; heights and foam 0 to 1 |
| `Fx.puff(x, y, h, radius, alpha, r, g, b, seed)` | a soft puff of smoke at height *h*, over the world and under the fog of war, the later over the earlier. *alpha* is how much it hides in the middle, and *seed* picks its shape | *h* -1024 to 4096; *radius* to 1024; *alpha* 0 to 1; *r*, *g*, *b* 0 to 16; *seed* -1000000 to 1000000 |
| `Fx.mark(kind, ax, ay, bx, by, half, phase, alpha)` | a mark pressed into the ground, never on water: a run of a track from *a* to *b* for the *kind* "tread" or "wheel", one print for "foot", its heel at *a* and its toe at *b*, a blast crater for "crater", a burn for "scorch" or an oil stain for "oil", these three with the middle at *a* and *half* the radius; their *bx*, *by* and *phase* are not looked at and may be `nil`. *half* is half its width, *phase* the length of the track before *a*, *alpha* how strong it is | *half* to 256; *phase* -1000000 to 1000000; *alpha* 0 to 1 |
| `Fx.flare(x, y, size, strength, r, g, b)` | a camera's lens flare on something bright: a star and a streak at the place, and ghosts on the line through the battle rect's middle | *size* to 1024; *strength*, *r*, *g*, *b* 0 to 16 |
| `Fx.shard(x, y, h, size, ax, ay, az, r, g, b, heat)` | a flying piece of wreckage: a solid plate *size* long at height *h*, turned by the angles in radians about the map's x, y and z axes. *heat* makes it glow | *h* -1024 to 4096; *size* to 256; angles -1000000 to 1000000; *r*, *g*, *b* 0 to 16; *heat* 0 to 1 |
| `Fx.case(x, y, h, length, angle, r, g, b, thick, alpha)` | a cartridge case in the air or on the ground: a flat picture that always faces the player, of a round one of polished metal seen from its side, with a rim about its base at one end and an open mouth at the other, and a neck when it is slim. Its middle is at *x*, *y*; *angle* is where its mouth points on the screen, in radians (0 to the right, clockwise). *thick* is its thickness as a part of its *length*; it is never drawn thinner than can be seen. *alpha* is how much it hides: what lies on the ground or the water under it (marks, shadows, the colour of deep water) shows only as far as they do. It casts no shadow | *h* -1024 to 4096; *length* to 256; *angle* -1000000 to 1000000; *r*, *g*, *b* 0 to 16; *thick* 0.05 to 1; *alpha* 0 to 1 |
| `Fx.lift(unit, up)` | the unit of that number is drawn *up* pixels of height above where it is, with what it carries and its shadow | *up* 0 to 4096 |
| `Fx.topple(cx, cz, angle, heading, burnt)` | the feature whose north-west cell is *cx*, *cz* is drawn falling over about its foot, with its shadow: *angle* radians from upright, towards *heading* on the screen (0 to the right, clockwise). *burnt* makes it darker | *angle* 0 to pi; *heading* -1000000 to 1000000; *burnt* 0 to 1 |
| `Fx.shadows(strength, softness, lights)` | shadows cast from the shapes of the models and the ground, in place of the game's flat ones; with *lights* true, the strongest lights cast them too | *strength* 0 to 1; *softness* 0 to 64 |
| `Fx.crisp(on)` | with *on* true, the sharpest picture: structures are drawn as with the anti-alias option off, whatever the option says, and the picture that `Fx.shake` moves and the frame scaled to the window take the nearest pixel, without blending | a boolean, false when nothing asks |
| `Fx.glow(strength, radius)` | bright pixels of the things that give light (below) spread by *strength* over about *radius* pixels | *strength* to 4, *radius* to 64 |
| `Fx.water(fields)` | how the water looks: a table with any of `caustics` (strength, default 0), `scale` (the size in pixels of a caustic cell, default 64), `surf` (the strength of the waves that roll in to the coasts, default 0) `reach` (how far out in pixels they start, default 96) and `shallows` (how much of the coasts is painted as clear shallows over wet ground, from the colours of the map's own picture, default 0; water whose picture isn't blue, as that of lava, acid or oil, keeps its look; under the gray fog of war the coasts are painted in gray, from what is explored). The caustics are weaker the deeper the water is and the farther out, where a slow swell takes their place. Another field is an error | `caustics` 0 to 3; `surf` and `shallows` 0 to 1; `scale` 4 to 1024; `reach` to 1024 |
| `Fx.haze(x, y, h, radius, strength)` | hot air at height *h*: the picture of the world behind it shimmers by up to *strength* pixels, full in the middle and nothing at *radius* | *h* -1024 to 4096; *radius* to 1024; *strength* to 32 |
| `Fx.trail(ax, ay, bx, by, halfA, halfB, hA, hB, alphaA, alphaB, r, g, b)` | a piece of a ribbon of vapour in the air from *a* to *b*, with half its width, its height and how much it hides at each end | half widths to 256; *hA*, *hB* -1024 to 4096; *alphaA*, *alphaB* 0 to 1; *r*, *g*, *b* 0 to 16 |
| `Fx.wind(strength, heading)` | the wind, towards *heading* on the screen (0 to the right, clockwise): plants sway, and waves of light run over green ground | *strength* to 4; *heading* -1000000 to 1000000 |
| `Fx.gust(x, y, radius, width, strength)` | a blast's push: plants and grass bend away from *x*, *y*, most at *radius* and in a band of *width* about it | *radius* to 4096; *width* to 1024; *strength* to 4 |
| `Fx.build(unit, strength, r, g, b)` | the unit of that number, while it is under construction, shown as a hologram of that colour above the part that is built | *strength* to 4; *r*, *g*, *b* 0 to 16 |
| `Fx.grade(fields)` | the colours of the battle's whole picture: a table with any of `hue` (turned by so many radians, default 0), `saturation` and `contrast` (default 1, for none) and `flash` (a list of red, green, blue and alpha that is laid over it, default none). Another field is an error, and so is a `flash` that is not four finite numbers | `hue` -1000000 to 1000000; `saturation` and `contrast` 0 to 4; `flash` colours 0 to 4, its alpha 0 to 1 |
| `Fx.shake(x, y, angle)` | the picture of the battle is turned by *angle* radians, clockwise on the screen, about the battle rect's middle, then moved by *x*, *y* pixels, and enlarged by just enough to leave no bare edge | *x*, *y* -96 to 96; *angle* -0.2 to 0.2 |

- **Lifts and topples** change the picture alone: the unit and the feature stay in the match as and where they are, for orders, clicks and shots too. Each unit and
  each feature has one: the last call holds. One that the frame draws nothing of (it isn't in the player's view, or isn't on the screen) is left out, without an error and
  without a word to the script. The selection box and the bars of a lifted unit are not moved.
- **Wreckage** and cartridge cases, which are drawn over the wreckage, are hidden by the models that are higher where it is seen, and by the game's pictures of explosions, flames and shells (as told below), and of features that blow up (a `sprite` or `sprite_blend`
  of a feature's file with the entry that a feature's `seqnamedie` names and no feature's `seqname`), wherever they cover it, whatever its height:
  a piece inside or behind an explosion comes out of it as it flies clear. The light of explosions on the ground (`@ExplosionFrame`, `specs/presentation-battle.md`, section 4.D.6.4)
  hides it too, by its strength: the rows of `Light` that the frame's lights have at a pixel are added up, and of the piece's pixels there none is left out up to a
  sum of 24, all are from 60, and in between a share that grows evenly. The wreckage that the game itself draws stays as it draws it.
- **Many in one call.** `Fx.lights`, `Fx.wakes`, `Fx.puffs`, `Fx.marks`, `Fx.shards`, `Fx.cases`, `Fx.topples`, `Fx.hazes` and `Fx.trails` take the arguments of `Fx.light`, `Fx.wake`, `Fx.puff`, `Fx.mark`, `Fx.shard`, `Fx.case`, `Fx.topple`, `Fx.haze` and `Fx.trail`, and
  after the last of them (*h* of a light counts, as `nil` when it is left out) an optional *n*. Each argument but the *kind* of `Fx.marks`, which is one for the call, is a list with
  a number for each thing, or one number for all of them. The first (*x*, *ax*) is always a list. The things are the first *n* entries of the lists; without
  *n*, as many as the first list has. A list shorter than that is an error, and longer ones are not. A call adds all its things but those past the frame's number (section 4.8), or none when it is an error.
- **Plants** are the features in the view that a script doesn't topple in the frame and whose category (section 4.5) has the word `trees` or `foliage`. The host works out how far the
  top of each is moved to the side, at most 48 pixels, from the wind, with a time of its own for each plant, and from the gusts; the foot and the shadow stay. Only the picture moves.
- **Builds** are of the units that the view shows under construction, and how far one is built is the view's, never the script's word. For each unit the last call holds. One
  that another carries, as a unit in a factory is, counts as any other. Another unit, and one that the frame doesn't draw, is left out without an error and without a word to the script.
- The calls of `Fx.grade` in a frame come one on the other, over all mods too: hues add up, saturations and contrasts multiply, each held to 4 at the most, and a flash is laid over
  those before it.
- Lights, rings, wakes, puffs, marks, flares, shards, cases, hazes, trails and gusts add up over all calls of all mods, in the order they were made. Of `Fx.glow`, of `Fx.water`, of `Fx.shadows`, of `Fx.wind` and of `Fx.crisp`, the last call of the frame holds, whichever
  mod made it; fields it leaves out have their defaults, not those of an earlier call.
- The calls of `Fx.shake` add up, over all mods too, and after each the sum is held to the ranges of the table. It moves all that shows inside the
  battle rect but what the "drawscreen" callbacks draw, which comes last and stays where it is drawn: a mod's panel is drawn there. The
  pointer that scripts and the game get is the place in the picture as it was before the shake, so it is right for the battle, and for a
  panel in the battle rect only while nothing shakes. A mod with such a panel asks for no shake while it is open, and while
  the mod menu (section 4.10) is shown the picture isn't moved at all.
- The pass's time, for the water, the wind and all else that moves by itself, is the match's tick over 30, in seconds, so it stands still while the match is paused.
- The pass gets the world as one part and what lies over it as another. The **world** is the frame's items before those of the
  "drawworld" callbacks (section 4.6), what "drawground" and "selection" callbacks draw among them. What "drawworld" callbacks draw, the fog of war, the
  drag box, the site preview, everything else the scripts draw, the panels and the messages come after it.
  The effects are dimmed under the gray fog of war, also in a frame with "drawworld" drawings, and don't show under the black.
- In a frame in which no call of `Fx` succeeded, one without a battle, and one whose view is covered, there is no pass: the window shows the frame's
  items as it does without this section. What a script asks for while the view is covered is dropped, and is no error.

**What gives light** is told from the world's items, by these rules, for those on the screen that lie inside the battle rect:

| Thing | The item |
| --- | --- |
| a projectile drawn as a model | each `projectile` |
| a shell | a `sprite` of `anims/fx.gaf` with the entry `cannonshell`, `plasmasm`, `plasmamd` or `ultrashell` |
| flames, thrust, teleport sparks | a `sprite_blend` of `anims/fx.gaf` with the entry `flamestream` |
| nano particles | a `fill` of at most 2 by 2 pixels in one of the seven colours that `client.Nano` gave for the frame |
| a beam | a `line` with the ends that `specs/presentation-battle.md`, section 4.D.5, gives a projectile of kind 0 in the view, and the line of its second colour |
| lightning | a `line` at most 24 pixels long along each axis, with both ends within 9 pixels of the straight line between the ends of a projectile of kind 7 |
| an explosion | a `sprite` at the screen position of an explosion in sight that is no splash of water, with its frame's number |

Smoke, shadows, wakes, units, features (burning ones too), and what the scripts draw after the world give none. The rules go by the item, so a line or a
picture of something else that is the same in all of this counts as well.

## 5. Exactness

Nothing here has to be bit for bit the same on two machines, since nothing here enters the match but as commands. The
following are fixed, so that a mod behaves alike everywhere:

- World pixels from 16.16 are the arithmetic shift right by 16. `UI.toScreen` rounds down.
- A site's place in `Order.build` is, for a footprint *fx* by *fz*, x = (*fx* + 2*cx*) × 524288 and
  z = (*fz* + 2*cz*) × 524288 in 16.16, and its height is the one `ClientTest` gives.
- Integer arguments are Lua integers or floats of integral value; another number is an error. Those of `Fx` are any finite numbers.
- Rows are in the order of the view's own; `View.contacts` keeps the order of the contacts.

## 6. Quirks

- **Q1.** An event consumed in the frame that covers or uncovers the view is offered before the change is seen: the change
  comes with the frame's step 3.
- **Q2.** `UI.state()` and `UI.selection()` give what the presentation last told: after `UI.select` in the same frame's step 1
  or 2 they still give the old selection.

## 7. Examples

No recording of the kit has a client mod. These follow from the rules above.

1. **A consumed key.** Two mods run, and the first consumes the key X. The frame's events are key down 88, character
   120, move. The first mod is offered the key down and the move, the second only the move; `Input` returns 1, and the
   presentation gets only the move. The later key up is offered to both and reaches the presentation.
2. **A site.** A type of footprint 3 × 3 at cell (10, 20): x is 23 × 524288 = 12058624, which is world pixel 184, and z is
   43 × 524288 = 22544384, world pixel 344.
3. **A chain.** The pointer's site is (10, 20). The first mod's "site" callback returns 12, 20; the second is given
   (12, 20) and returns nothing. `BuildSite` returns 1 with (12, 20), and the preview and the click both use it.
4. **A screen position.** With scroll (1000, 500), a point at (1200, 40, 700) is at x = 1200 − 1000 + 128 = 328 and
   y = 700 − 20 − 500 + 32 = 212.
5. **The same match.** A match recorded with the four mods holds only commands. Replayed with none of them, it gives the
   same sync hashes.

No recording covers any part of this spec; btm's own tests do.

## 8. Kit version

Kit `interfaces-v239` with `reference-traces-v116`, for the kit's names this spec uses: the module ABI and the view. The `client`
group, version 1, and the client Lua API, version 1, are btm's own and are not in the kit.
