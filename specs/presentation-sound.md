# presentation-sound

## 1. Role

Presentation is one module (`kit:interfaces/presentation.h`): it draws the battle view, runs the in-game
interface and the frontend, and plays the sound and the music. This spec is its sound part: which
sound requests the module makes on each frame, in what order and with what volume and position, from
the frame's input alone (the sim events, the raw input, the view and the game's files). A request is
a call of the `sound` import group. What a host's mixer makes of a request is not part of the module
and is not judged.

The sound part has three sources of requests. The **sim events** of the frame's ticks ask for the
sounds of the simulation: weapons, victory cues, build counts, announcements and unit speech. The
**interface** asks for the sounds of its controls and actions. The **session** asks for the stop at
the start of a match and for the menus' sounds. A fourth piece, the speech queue, turns the unit
speech lines of the first two into at most one spoken line a frame and is the only part of the sound
that draws from the view random stream.

Music is not part of the interface at version 1.4: the module has no call that starts a track (section
4.9). Since version 1.18 the music and the narration are the music part's, `specs/presentation-music.md`. The play settings that gate every request are the module's own options (section 3).

This spec states what the sound part asks for. The rest of the module is stated by the specs of the
battle view, the in-game interface and the frontend; where a sound depends on a fact those specs own
(the camera, the units drawn on the screen, which control was used), the dependency is named and the
fact is not restated.

## 2. Interface

### Slots (`kit:interfaces/presentation.h`, version 1.4)

| Slot | When the engine calls it | What the sound part does |
| --- | --- | --- |
| `Load` | once, before the first frame of a session | takes `PresentationLoad.viewSeed` and whether `PresentationLoad.map` is empty; sets the options of section 3 to their defaults |
| `Frame` | once for each frame the run draws | makes the frame's sound requests (section 4) |
| `Shutdown` | once, after the last frame | nothing |

### The manifest entry

The kit's manifest (`kit:wasm/modules.json`, the entry named `presentation`) is the one entry of the whole
module, and the module must match it exactly (ABI 9.1; `kit:docs/module-abi.md`, section 17). In full:

- `name` and `interface`: `presentation`.
- `exports`, in this order: `Load`, `Frame`, `Shutdown`. `data`: none.
- `majors`: `presentation` 1, `display` 1, `sound` 1, `interface` 1, `commands` 1, `files` 3, `view` 2.
- `data_base` 688128, `table_base` 528. The entry is `blocked`: it has no fuel or size budget yet.
- NaNs: the module keeps the canonical-NaN rule, version 1 (ABI section 3.3, in the kit from `interfaces-v237`). Its
  build runs the kit's canonical-NaN pass, or one written from the rule, on the linked module, before or after the
  fuel pass, and last the kit pass's `--check` on the module as it ships, which must exit 0 (`specs/TEMPLATE.md`,
  section 2, "NaNs", gives the tool, its exit status and why the order does not matter). The engine's loader refuses a
  module that breaks the rule, and the module cannot count on the engine to rewrite it at load
  (`specs/engine-core.md`, section 4.9).
- Slot kinds: `Load` `[linear] -> int`, `Frame` `[linear] -> int`, `Shutdown` `[] -> void`.
- Imports, as the manifest lists them by group. The sound part uses the groups below. The other
  imports of the entry are the imports of the other parts of the module (the `display` group, the
  `commands` group, and the `interface` calls other than `View`), which this part does not use; the
  complete lists are in the manifest and are not restated.

| Import | Kinds | Used for |
| --- | --- | --- |
| `sound.Play` | `[linear, int, int, int, int, int] -> void` | a one-shot request of the sound table: name, volume, has-position, x, y, z |
| `sound.Loop` | `[linear, int, int, int, int, int] -> void` | a looping request of the sound table, the fields of `Play` |
| `sound.PlayFile` | `[linear, int] -> void` | a unit speech line, or a sound file the options screen plays: file name, volume |
| `sound.Wav` | `[linear] -> void` | not made (section 4.8) |
| `sound.WavLoop` | `[linear] -> void` | not made (section 4.8) |
| `sound.WavFile` | `[linear] -> void` | not made (section 4.8) |
| `sound.StopAll` | `[] -> void` | the stop at the start of a match, and the stops of section 4.8 |
| `sound.StopStream` | `[] -> void` | not made by the sound part (section 4.9); the module's other parts make it, as their specs say (the frontend spec, `presentation-frontend`: the campaign briefing's narration and the end-of-mission screen's glamour sound) |
| `interface.View` | `[int, int] -> void` | the tick and the count of draws of the view stream so far, made for each tick of the frame at which the count differs from the last call (`kit:docs/ui-log.md`, "The view stream"); a draw of an event belongs to the event's tick, and the speech step's draw, made at the start of the frame before its ticks run, counts into the record of the frame's first tick, or of the next tick when the frame runs none (`kit:docs/ui-log.md`: "a draw made between two steps counts into the next tick") |
| `files.OpenRead`, `files.Close`, `files.Seek`, `files.Tell`, `files.Read`, `files.Length`, `files.LengthByName`, `files.ReadAt`, `files.MatchWildcard`, `files.FindFirst`, `files.FindNext`, `files.FindClose`, `files.CountDirectoryEntries` | as the manifest | reading the sound tables of section 4.3 and the unit definitions of section 4.6 |

### Events

None. The sound part records no sim event; it reads them (`kit:docs/sim-events.md`).

### Arguments

- **`PresentationFrameInput`** (`kit:interfaces/presentation.h`): `frame`, `tick`, `steps`, `events` (each
  a `PresentationEvent`: the `tick` that raised it and a `ViewMessage`), `inputs`, `view` and
  `matchEvent`. A `ViewMessage` holds the event's `kind`, `flags` and the six `args`.
- **`PresentationLoad`**: `viewSeed`, `width` and `height` (the display, 640 by 480 unless the scenario's `screen` line says another), and `map`, the map's name, which is
  empty exactly when the session starts at the menus (`kit:docs/presentation-interface.md`, section 2;
  `kit:docs/presentation-recordings.md`, the header's map): of the 171 stored recordings of `reference-traces-v119`, seven have it empty (`frontend-cc-mission`,
  `frontend-console-music`, `frontend-endgame`, `frontend-endmission`, `frontend-menu-settings`, `frontend-skirmish` and `frontend-still-mouse`), and the
  other 164 hold the map of the match they start in. The sound part reads only `viewSeed` and `map` of it.
- The sound requests are made through the `SoundCalls` of the header. A request carries no tick: the
  host stamps it (the gate accepts the frame's tick or the tick before, `kit:docs/presentation-gate.md`, "Known gaps of the
  recording"; in the stored logs a request of a sim event is stamped with the frame's `tick` and a request of the speech step with the counter of 4.6, `tick` minus `steps`; every stored frame has `steps` 0 or 1 but those of `view-steps` and `view-steps-pieces`, which have three; a request of an input is stamped with the frame's tick or the tick before it, both occurring). A request with no position makes the call with `hasPos` 0 and `x`, `y` and `z` 0.
  In a frame of three steps the speech step's counter, `tick` minus `steps`, is three below the frame's tick. `view-steps-pieces` holds five speech lines, `36 play_file count2.WAV` in frame 16 (tick 39), then `66`, `96`, `126` and `156` (`count3.WAV` to `count6.WAV`) in frames 26, 36, 46 and 56 (ticks 69, 99, 129 and 159), each stamped with the tick of the frame before its frame. The module plays each in that frame as 4.6 says and the host stamps the call with that frame's tick, which the gate accepts as the stored stamp (`kit:docs/presentation-gate.md`, "Sound stamps"; `specs/presentation-interface.md` 4.1, "The sound column and stamp of an input"), so the module does nothing more. Every other stored sound line of the two scenarios of three steps a frame (the 99 lines of `view-steps` that are in frames, and the `stop_all` and four explosions of `view-steps-pieces`) is stamped with the frame's tick, the tick before it, or a tick after the frame before's and before the frame's own, and is accepted.

## 3. State

### Owned (the module's own memory, never in the state block)

| Item | Meaning | Value at `Load` |
| --- | --- | --- |
| the speech queue | up to 8 entries, each the unit, the line kind (1 to 23), the tick it was queued at, its priority and its text | empty |
| the speech kind cooldowns | for each line kind 0 to 23, the first tick at which a line of the kind may be queued | 0 |
| the last speech tick | the tick the last spoken line was asked for | 0 |
| the sound table | the numbered list of sounds of section 4.3, built from the game's files | the named sounds (4.3, step 1) are read at `Load`; the weapons' sounds (step 2) are appended when a match loads, and a later match leaves the entries already there |
| the view stream | the random stream of section 5 | seeded from `viewSeed` |
| the session's start | at the menus, or in a match | at the menus when `map` is empty, otherwise in a match |
| the sound options | the effects volume, the sound mode, the speech sound switch, the unit chat level and the unit chat text level | the defaults below |

The sound options and their defaults at `Load`: the effects volume 27 (0 turns every request off), the
sound mode 1 (0 turns every request off; 1 is flat sound; 2 is positional sound), the speech sound
switch on, the unit chat level 10 and the unit chat text level 5. The module has no input that
changes them but the options screens of the frontend (the frontend spec), which set the values the
sound part then reads. The stored scenarios never change them.

The queue, the cooldowns and the last speech tick are cleared when a match is loaded (section 4.8),
and the queue's entries are removed as section 4.6 says.

### Read

- `PlayerView.viewer` (the local player), `PlayerView.tick` and the unit table of `PlayerView.units`
  (`ViewUnit.owner`, `ViewUnit.unitDefIndex` and its alive state), `kit:docs/view.md`.
- The camera scroll in pixels of the map (x, then z): owned by the battle view's spec, and recorded as
  the `scroll` record of the UI log (`kit:docs/ui-log.md`). The size of the battle view, 512 by 416 pixels
  (the rectangle `128 32 640 448` of `kit:docs/presentation-gate.md`, "The four scopes"); at another screen size `W - 128` by `H - 64` (the battle spec's 4.A.10).
- Whether a unit is drawn on the screen in the frame being made: the battle view's spec owns it.
- The game's files, through the `files` imports: section 4.3 and 4.6 name them.

### Between ticks

Everything of "Owned", and nothing else.

## 4. Behaviour

Within one call, only the order of the sound calls (and the draws of section 5) is observable. The
calls of one `Frame` are made in the order of 4.1.

### 4.1 The order within a frame

In one `Frame` the requests are made in this order:

1. The step of the speech queue (4.6): the queue as the frames before left it, with the tick counter at the value
   the frame's ticks started from, `tick` minus `steps`. A line queued by an event of a frame is therefore played in
   the next frame (or a later one), never in its own. In the stored logs the `sc` count of the frame after the
   frame that holds the event carries the line's `play_file` (`combat-deaths`: the event of tick 36 is in frame 39
   and its request is counted in frame 40, stamped 36).
2. The requests of the frame's sim events, in the order of `events` (so ticks in ascending order and, within a
   tick, the order the events were raised): 4.4 and 4.5, and the queueing of 4.6. A request of a sim event is
   counted in the frame that holds the event (every stored `SIM_EVENT_SOUND_AT` is).
3. The requests of the frame's input events, each in the frame 4.7 says. A frame's column can hold both an input's request and a
   sim event's. A request that 4.7 counts a frame after its input comes after the speech step's line (step 1) and before the frame's
   sim events' requests (step 2): `ui-big-selection-b` frame 39 (tick 36) holds `35 play_file count2.WAV`, the speech step's line,
   then `35 play SelectMultipleUnits`, the box release of tick 35 (the two have one stamp, so this order is recorded); `view-overlays` frame 84 (tick 81) holds `80 play OKTOBUILD`, then
   `81 play lasrfir1`, `81 play lasrhit1` and `81 play armsml2`, and frame 90 (tick 87) `86 play OKTOBUILD`, then `87 play lasrhit1` and
   `87 play armsml2` (the gate compares the log's lines in order, and the log holds `OKTOBUILD` before the sim events' lines). The request of a game key's code (the interface spec's step 4: `CREATESQUAD`, `SELECTSQUAD`, `SMALLBUTTON`,
   `NEXTBUILDMENU`) is made in its frame after the frame's sim events: `ui-big-selection-b` frame 176 (tick 173) holds `173 play xplolrg3`,
   then `173 play SELECTSQUAD`. In each of the 80 stored columns that hold a `play_file` line and another line, the `play_file` line is first.
   The order of a gadget's request that 4.7 counts a frame after its input against the speech step's line is Unrecorded. A panel's slide sound (the rows "Panel" and
   "Options" of 4.7) is asked in the frame's own draw, after the frame's sim events: `view-overlays` frame 474 (tick 466) holds
   `466 play armsml2`, then `466 play PANEL` twice, and frame 483 (tick 475) `475 play armsml2`, then `475 play OPTIONS`. Whether
   an input's request that 4.7 counts in its own frame comes before or after a sim event's is unrecorded.

A sound's stamp is the host's (see section 2). The order of the sounds within a frame is what the sound
scope judges (`kit:docs/presentation-gate.md`, "The four scopes"). A match load (4.8) makes its stop in the frame 4.8
says.

### 4.2 The gates of a request from the sound table

A request for an entry of the sound table (4.3) is made only when all of these hold: the entry's index
is not 65535; the effects volume is not 0; the sound mode is not 0. Otherwise nothing is requested.
Every request below that this section governs is made with the volume of its own subsection.

A request from the sound table is `Play` for a one-shot sound and `Loop` for a looping one. Its name
argument is the entry's logical name when it has one, and otherwise its file name (4.3), cut to 32
characters.

### 4.3 The sound table

The logged name of a table entry is its logical name exactly as the data file spells it (`ADDBUILD`, `TREEBURN`, `OPTIONS`), or its file name as the weapon's field spells it; a lookup by name is case-insensitive and does not change the case of the logged name. The module reads every game file of this section through the `files` imports (the kit holds none of them): `gamedata/allsound.tdf` (its record names and their `sound` field), `gamedata/sound.tdf` (the categories of 4.6), `weapons/*.tdf` (the fields `soundstart`, `soundhit` and `soundwater`) and each unit's definition file (its `soundcategory` field).

The sound table numbers the sounds from 0. Step 1 is done once, at `Load`; step 2 is done when a match loads, before the match's first frame, and finds the entries of an earlier
match already in the table (the lookup of step 2 returns them), so a rebuilt table is the same:

1. **The named sounds.** The records of the data file `gamedata/allsound.tdf` (a TDF file, `kit:docs/files-gate.md`), in file
   order. A record with no `sound` field is skipped. For each other record the logical name is the
   record's name cut to 32 characters, and the file name is the `sound` field cut to 32 characters. The
   record becomes an entry unless an entry with the same logical name (compared without regard to case, over
   32 characters) already exists, in which case it is skipped.
2. **The weapons' sounds.** For each file `weapons/*.tdf`, in the order the `files` listing gives
   (`FindFirst` and `FindNext` on `weapons/*.tdf`), and for each record of the file in file order: the
   record's fields `soundstart`, `soundhit` and `soundwater`, in that order. A field the record has
   gives a file name (cut to 32 characters), and the field's index is the first entry of the table
   whose file name equals it without regard to case, named or not, or else a new entry with no logical name
   and that file name. A field the record lacks gives index 65535.

A new entry is added only while the table holds fewer than 255 entries; past that, a lookup that finds
nothing gives index 0 and adds nothing. The index a weapon gives for each of its three fields is the
index the simulation records in `SIM_EVENT_SOUND_AT`.

**Looking a sound up by name** (4.4 and 4.7) is the first entry that has a logical name and whose
logical name equals the name without regard to case, over its whole length; no entry gives index 65535.

The stored scenarios, which share one set of game files, show these entries (the recorded index and the
name the sound log holds for it): 42 `bombrel`, 43 `xplomed2`, 46 `rocklit3`, 47 `xplosml2`, 48
`torpedo1`, 49 `xplodep2`, 51 `torpedo2`, 52 `xplodep3`, 53 `armsml2`, 54 `lasrhit1`, 55 `armsml3`,
57 `lasrfir1`, 58 `lasrhit2`, 59 `disigun1`, 60 `xplomas2`, 63 `xplosml3`, 65 `lashit`, 67
`xplonuk3`, 68 `lasrlit1`, 69 `Rockhvy1`, 70 `xplomed4`, 72 `misicbm1`, 73 `rockhvy2`, 75
`canlite3`, 76 `cannon1`, 77 `xplomed3`, 78 `rocklit1`, 79 `xplomed1`, 80 `xplolrg4`, 82
`xplolrg3`, 83 `xplonuk4`, 84 `Lasrmas2`, 85 `cannhvy5`, 86 `lasrfir3`, 87 `lasrfast`, 88
`lasrlit3`, 89 `cannon2`, 90 `cannon3`, 92 `cannhvy1`, 93 `splshbig`, 99 `exmine1`, 100
`xplosml4`. Entries 0 to 41 are the file's named sounds: those the stored scenarios ask for by name
are those of 4.4 and 4.7.

### 4.4 Requests of the sim events

Each event of the frame is handled by its `kind` (`kit:interfaces/sim_events.h`; the arguments, flags and
phases are in `kit:docs/sim-events.md`, and are not restated).

| Kind | What the sound part does |
| --- | --- |
| `SIM_EVENT_SOUND` | looks up (4.3) the name of number `args[0]` in the table "Sound names" of `kit:docs/sim-events.md` (0 is "Victory Condition"); an `args[0]` past the table's two entries does nothing. A found entry is asked for by `Play` with volume -585 and no position under the gates of 4.2. `args[1]`, the play flag, is 0 in every use and has no effect on the requests. |
| `SIM_EVENT_SOUND_AT` | `args[0]` is a sound table index (4.3); `args[1]` to `args[3]` is the position; `args[4]` is the set of players who hear it. See 4.5. |
| `SIM_EVENT_SOUND_AT_NAME` | `args[0]` is a number of the "Sound names" table (1 is "treeburn"); the sound is looked up by name (4.3), and the rest is as `SIM_EVENT_SOUND_AT`. A number past the table's entries does nothing. |
| `SIM_EVENT_BUILD_QUEUE_SOUND` | when `args[0]` is `PlayerView.viewer`: looks up the name "addbuild" when `args[1]` is above 0, and "subbuild" otherwise, and asks for it by `Play` with volume -585 and no position under the gates of 4.2. Another player's event does nothing. |
| `SIM_EVENT_UNIT_SPEECH` | queues a speech line: 4.6. |
| `SIM_EVENT_REMOVE_UNIT_SPEECH` | removes every entry of the unit `args[0]` from the speech queue: 4.6. |
| `SIM_EVENT_FORCES_DESTROYED` | draws once from the view stream (section 5) and puts the announcement in the message log (the in-game interface's spec); the message log's adding of a line made for a player asks for the sound named "MessageArrived" (4.7) under the gates of 4.2 |
| `SIM_EVENT_PLAYER_LEFT` | as `SIM_EVENT_FORCES_DESTROYED`, with a draw taken `& 7` (section 5), unless the local player was rejected or the id names no player slot, in which case it draws nothing and asks for nothing. |
| `SIM_EVENT_CD_ACTIVITY` | adds the amount to the activity meter that picks the music (4.9; since interface 1.18 the music part's activity, `specs/presentation-music.md`, 4.8) when either player is `PlayerView.controller`; no sound request. |
| every other kind | no sound request. |

An event of an unknown kind does nothing.

**After a leave from the exit question** the frames of the menus' state hold no event, and the module asks for the removal's sounds itself (the frontend spec's 4.F.1, "The sounds, by frame"): the one recorded leave fixes `xplomed2` and two `MessageArrived` after `EXIT`, in the frame of the click, at volume -585 with no position. Which sounds a leave asks for in another match is the module's choice and Unrecorded.

### 4.5 A sound at a position

A `SIM_EVENT_SOUND_AT` or `SIM_EVENT_SOUND_AT_NAME` that passes the gates of 4.2 is handled only when the bit
`PlayerView.viewer` of `args[4]` is set, and only when its index is not 65535 (a weapon with no
sound of that kind gives 65535, and nothing is asked for). Then:

- The position's three arguments are signed 32-bit values with 16 fractional bits; the sound part uses
  the whole part of each: `px` is the high 16 bits of `args[1]` as a signed value, `py` of `args[2]`
  and `pz` of `args[3]`.
- **With the sound mode 1 (flat sound, the default)**: let `sx` and `sz` be the camera scroll in pixels.
  The sound is off screen when `sx > px`, or `sz > pz`, or `sx + 512 < px`, or `sz + 416 < pz` (`sx + VW` and `sz + VH` for 512 and 416 at another screen size: `lasrfir1` of `screen-hover-1600`, tick 74, scroll (0, 0), is asked with -585 with the armed units the recording shows at x 560 or more, beyond the 512 of the 640 view; the shots are the Arm commander's, at (560, 240), read from the positions: the sound events name no unit)
  (`py` is not read). An off-screen sound is asked for by `Play` with volume -1585 and no position; an
  on-screen sound with volume -585 and no position.
- **With the sound mode 2 (positional sound)**: the request is `Play` with volume -585, has-position 1
  and the position `x` = `px` - `sx` - 256, `y` = 0, `z` = `sz` + 208 + (`py` >> 1) - `pz` (256 and 208 are the half view in whole cells of 16 pixels, `(VW / 16 / 2) * 16` and `(VH / 16 / 2) * 16`, so they follow the screen size: 448 and 352 at 1024 by 768 and 736 and 560 at 1600 by 1200, Unrecorded as no stored sound is positional) (the shift
  is arithmetic). No stored scenario uses sound mode 2: the position is unrecorded.

### 4.6 Unit speech

A unit speaks through a queue that keeps one line of each kind, in priority order, and plays at most
one line a frame.

**Queueing a line** for the unit `u` of kind `k` (1 to 23) and text `t`: the sim events of 4.4 queue a
line for the unit `args[0]` with kind `args[1]` and the text of number `args[2]` of the table "Speech
texts" of `kit:docs/sim-events.md` (0 is the text of the kind); an `args[2]` past that table does nothing. The
interface queues the lines of 4.7 with text 0. A line is queued only when `u` is a unit of
`PlayerView.viewer` that is alive (and, for a line the interface queues, not dying); and, for an event whose flag bit 0 is set (`kit:docs/sim-events.md`), only
when the unit is not drawn on the screen in the frame being made. Then, in this order:

1. When the tick counter is below the kind's cooldown tick (set by "Playing a line" below), nothing happens. The tick counter is the tick the event was raised at; for a line the interface queues, and in the per-frame step, the frame's `tick` minus its `steps`.
2. When the queue already holds a line of kind `k`, nothing happens.
3. When the queue holds 8 lines: its last line is played as in "Playing a line" with sound 0 and text
   1 (so it makes one draw, section 5, and may put a text line in the message log), then removed.
4. The new line is inserted before the first entry whose priority is strictly below its own, or at
   the end when there is none; it records the unit, the kind, the tick counter, the kind's priority
   and its text. The priority of each kind is in the table of section 5.

**Each frame, first** (4.1, step 1), when the queue is not empty: the first line is played and removed. It is
played with sound 1 when the frame's tick counter (`tick` minus `steps`) is at least the last speech tick plus 30, and
the last speech tick then becomes that counter; otherwise with sound 0. The text is always 1. The counter is
also the "tick counter" of a line played at that step (its cooldown tick, the stamp of its request).

**Unit identity.** The unit of a speech event (`args[0]`) is the `ViewUnit.id` of an entry of `PlayerView.units`; a unit with no entry (dead or not seen) is not alive for this spec. "Drawn on the screen" means the unit is among the units the battle view drew in the latest frame (the battle view's spec owns that set).

**Playing a line** (the entry, a sound switch, a text switch): let the unit's definition be
`ViewUnit.unitDefIndex`'s, and the kind be `k`.

- One value is drawn from the view stream (section 5) whatever happens next; call it `r`.
- The unit's sound category is the record of `gamedata/sound.tdf` (a TDF file, in file order) whose name
  equals the `soundcategory` field of the unit's definition file without regard to case; when none does,
  the field's value read as a decimal number (the record at that position; a position past the records is unrecorded); when the unit's definition has no such field, record 0. In that record, line kind
  `k` has the files `<name>`, `<name>1`, `<name>2`, ... (read in turn until one is missing; `<name>` is
  the kind's slot name in the table of section 5), each with its text field `<name>text`, `<name>1text`, ...
  (empty when missing); call their count `n`.
- The index is `i = (r * n) / 32768` (64-bit product, integer division; 0 when `n` is 0).
- **The sound.** When the sound switch is 1, and the entry's priority is above 10 minus the unit chat
  level, and `n` is above 0 (a kind with no files makes no request and sets no cooldown), and the speech sound switch is on: file `i`'s name with the extension `.WAV`
  is asked for with `PlayFile`, with volume -585, when also the effects volume is not 0 and the sound
  mode is not 0. Whether or not that last test allowed the request, the kind's cooldown tick becomes
  the tick counter plus 30 times the kind's cooldown of section 5. (A console option, when on, replaces
  the name by "sing" on 7 of every 8 seconds of the tick counter and "honk" on the 8th, the second being
  `tick / 30` and the 8th the one whose `(tick / 30) & 7` is 0; unrecorded.)
- **The text.** When the text switch is 1 and the entry's priority is above 10 minus the unit chat text level: the
  line's own text if it has one, else text `i` of the category's files; when the text is not empty
  and the unit is alive, the message log gets the line "`<unit definition name>: <text>`" (the
  in-game interface's spec owns the log; it asks for no sound).

**Removing a unit's lines** removes every queue entry whose unit is that unit; the queue closes up.

### 4.7 Requests of the interface

The interface asks for these sounds when the named control or action is used. Each is a request of the
sound table by name (4.3), `Play` with volume -585 and no position, under the gates of 4.2, unless the
row says it queues a speech line (4.6). The controls are those of the in-game interface's spec; the name
column is the logical name of the table as a lookup is made (case does not matter). A row marked
"recorded" names a scenario of the stored set that shows it.

| Action | Name | Recorded |
| --- | --- | --- |
| A click selects a unit, a toggle click selects a unit that was not selected, or a rectangle leaves exactly one unit selected (counting units already selected under a toggle) | queues speech kind 1 for that unit; a toggle that deselects asks for nothing | `ui-click-select`, `ui-drag-select` |
| A rectangle selects 2 or more units | "SelectMultipleUnits" | `ui-drag-select`, `ui-groups` |
| Create-squad key (a control group made) | "CreateSquad" | `ui-groups`, `ui-scroll-groups` |
| Recall a squad by its key, or save or restore a camera place | "SelectSquad" | `ui-groups`, `ui-scroll-groups` |
| Open the chat entry (the talk key, Enter), a key code that no control took | "SmallButton" | `display-chat-dither` (Enter at tick 10, `11 play SMALLBUTTON`), `ui-share-chat` (tick 50, `51`), `view-overlays` (ticks 22, 31 and 45, `23`, `32` and `46`) |
| A left button-down in order mode 14 (a build site) on a site that is valid, asked at the button-down and not at the release | "oktobuild" | `ui-build-place` (32, 35, 61), `ui-view-place` (130), `view-overlays` (80, 86) |
| A left button-down in order mode 14 on a site that is refused (`specs/presentation-interface.md` 4.4.7 says which sites are), asked at the button-down | "notoktobuild" | `ui-build-place` (81), `ui-view-place` (71, 81, 110) |
| The order buttons MOVE, STOP, ATTACK, BLAST, DEFEND, PATROL and LOAD (the first of the names MOVE, STOP, ATTACK, BLAST, DEFEND, REPAIR, PATROL, RECLAIM, CAPTURE, UNLOAD, LOAD that the button's name contains wins, so UNLOAD is not LOAD) | "immediateorders" | `ui-left-click-orders`, `ui-keys` |
| The order buttons REPAIR, RECLAIM, CAPTURE and UNLOAD, and the on-off and cloak buttons | "specialorders" | none |
| The standing move-order button and the standing fire-order button | "setmoveorders", "setfireorders" | none |
| The ORDERS button and the BUILD button of a builder's panel | "ordersbutton", "buildbutton" | none |
| A click on a unit type of a factory's build menu, for a factory of the viewer's (the same sound can also come from `SIM_EVENT_BUILD_QUEUE_SOUND`) | "addbuild" (the count goes up) or "subbuild" (it goes down) | `ui-build-menu` (`addbuild` 22, 32, 42; `subbuild` 51, 62), `ui-scroll-groups` (22), `ui-download-pages` (32, 42: the download buttons of a factory's page, `specs/presentation-interface.md` 4.4.5) |
| A click on a building type of a builder's build menu (it opens the build site, `specs/presentation-interface.md` 4.4.4) | "addbuild" | `ui-build-place` (22, 52, 72), `ui-view-place` (32), `view-overlays` (58) |
| A build menu's page changes, or the next-page control is used (the keys `.` and `,` and the controls NEXT and PREV of the build menu), also with no focus unit | "nextbuildmenu" | `ui-score-panel` (ticks 201, 211, 221, 232, 242, 251 and 261: seven lines, `specs/presentation-interface.md` 4.4.6) and `ui-download-pages` (tick 21), not `ui-build-menu` |
| The score panel or the status panel starts to slide, in either direction (a frame that moves it from its fully shown or fully hidden position) | "Panel" | `ui-score-panel` (126, 181), `ui-held-timers` (6), `view-speed` (15 twice, 70 twice), `view-overlays` (466 twice, 478) |
| The score panel or the status panel reaches its fully shown or fully hidden position | "Options" | `ui-score-panel` (143, 198), `ui-held-timers` (23), `view-speed` (24, 32, 79), `view-overlays` (475) |
| The share dialog's MAPINFO, SHARUNIT and OK controls | "Options" | `ui-share-chat` (37, 42, 47), `ui-held-timers` (268) |
| The share dialog's CANCEL control | "Previous" | `screen-chat-1024` (52); `ui-share-chat` has no `PREVIOUS` |
| The options menu's (F2) PREFS, EXIT, OK (`Resume`), LOADGAME, SAVEGAME, HELP and MISSION controls; the options panel's SPEEDS, VISUALS, SOUND, MUSIC, PREV and OK controls; every control of the exit menu and of the restart dialog (`specs/presentation-interface.md` 4.8.2 to 4.8.4); a control of a page of the options panel as that spec says | "Options" | `ui-dialogs` (tick 21: six lines with `PANEL`; tick 61: the exit menu's), `ui-message-keys`, `ui-score-panel` (271), `view-shadow-again`, `view-picture-again`, `view-shadows-off`, `view-shading-off`, `view-anti-alias-off` |
| The options menu's PREFS control opens the options panel, which also asks | "Panel" | `ui-dialogs` (21), `ui-message-keys`, `ui-score-panel` (271) and the `view-*` scenarios above, on the frame of the PREFS release, after its "Options" |
| The options panel's CANCEL control | "Previous" | `ui-score-panel` (271: `271 play PREVIOUS`) |
| The exit question's controls (`CHOICE1`, `CHOICE2`, any other) | "Exit" | `ui-dialogs` (two lines at tick 61, the `No` and the `Yes`) |
| The tab menu's OPTIONS, SHARE, CONTROL and ALLIES controls; the continue-watching dialog's button | "BigButton" | `display-tab-menu` |
| The control dialog's WATCHING and OK controls, and the allies dialog's player toggles, VICTORY and OK controls | "Options" | none |
| Opening or closing the tab menu; the chat dialog's player toggles, send-to and send-type controls | "SmallButton" | `display-tab-menu`, `display-chat-dither` |
| The unit information dialog's `DONE` control (the release that selects it) | "smlbutton" (logged as `SMLBUTTON`) | `ui-unit-info` (`37 play SMLBUTTON`, `83 play SMLBUTTON`: counted in the frame after the release) |
| A chat or network message arrives from a player | "MessageArrived" | none (`ui-share-chat` types a line at ticks 53 to 58, with its Enter at 58, and its log has no `MessageArrived`; the `MessageArrived` lines of the stored logs are those of the events of 4.4, for example `console-iwin` tick 30, and some whose cause this spec does not state: `ui-score-panel` tick 150, `ui-dialogs` tick 61 twice) |

A message the message log takes with a last-player value other than "console line" (an announcement
or a chat line from another player) asks for "MessageArrived"; a line from a console command or the
game's own text asks for nothing. The message log takes no line while its length setting is 0 or the line's text is empty.

**Scripted build-queue orders.** Every `qbuild` order of a scenario (`kit:docs/scenario-format.md`) asks for "addbuild"
(a count above 0) or "subbuild" when it is applied, whoever owns the unit, as a click on a build menu does, and no
sim event or input of the module announces it. The stored scenarios that have such orders show one "ADDBUILD" line for
each `qbuild` line: `ai-antinuke-intercept` 2, `ai-antinuke-pair` 6, `orders-weapon-build` 1, `ui-antinuke-range` 1,
`sensors-los-off` 5, `orders-air` 4, `orders-factory` 1 and `units-transport` 1. A queue order of the viewer's factory
appears in the view; the others cannot be told from silence. They are gaps of
the stored recordings that a module cannot reproduce from its frame input.

**The frame of an input's request.** In the stored recordings the frame that carries the request depends on the
control and the kind of input that completes the action:

- a release of the left button on a control of the frontend's menus and the options dialogs is
  counted in the frame that holds the release (`frontend-skirmish`; `ui-dialogs` frames 33, 41, 49, 53 and from 96); the
  frame is the one whose pass before step 1 handles it, in a run of frames with `steps` 0, and in a frame that ends such a run
  the stamp is the frame's tick minus `steps` (`specs/presentation-interface.md` 4.1, "The sound column and stamp of an input");
- the requests of a build site, `oktobuild` and `notoktobuild`, are asked at the left button-down of order mode 14, and the release
  asks nothing: the stamp is the button-down's tick and the request is counted in the frame after the one that holds the button-down
  (`ui-build-place`: the button-downs of ticks 32, 35, 61 and 81 are in frames 35, 38, 64 and 84, and their requests are counted in
  frames 36, 39, 65 and 85, stamped 32, 35, 61 and 81, where the releases of ticks 33, 36, 62 and 82 are in the same frames 36, 39, 65 and 85;
  `ui-view-place`: the button-down of tick 81 (frame 84) is released at tick 85 (frame 88), and `81 play NOTOKTOBUILD` is counted in frame 85, as are the others, in frames 75, 114 and 134, after their button-downs of ticks 71, 110 and 130);
- some controls count in other frames: a build-menu control of `ui-build-place` (frames 26 and 56) and the
  build-menu clicks of `ui-build-menu` (frames 26, 36 and 46 after left releases, 55 and 66 after right releases) are
  counted a frame after their release, and `ui-dialogs` has one request counted at the press (frame 36) and one a frame after a
  right release (frame 64);
- a key code that no control took (a game key: a control group or camera place key, the talk key, a build menu's page key) is handled in the frame after the one that lists its key
  down or character, and its request is counted there and stamped with the tick of the frame that lists it plus 1: `ui-groups`, `1` down in frame 24 (tick 21), `22 play CREATESQUAD` in frame 25;
  `ui-score-panel`, `.` in frame 203 (tick 200), `201 play NEXTBUILDMENU` in frame 204. The release of such a key is a tick later in every stored run, which is why counting it
  in the frame that holds the release gives the same frame (`ui-groups`, `ui-scroll-groups`);
- a typed character (`PRESENTATION_INPUT_CHAR`: the command letters, the tab menu's keys) is counted in the frame
  after the one that holds the character (`ui-keys`, `ui-left-click-orders`, `display-tab-menu`, `ui-share-chat`). A quick key of an
  order button asks its sound in step 6 of the frame that lists its character and is stamped with that character's tick (`ui-keys`, `a` in frame 23, tick 20: `20 play IMMEDIATEORDERS` in frame 24),
  where a game key's sound, taken in the frame after, is stamped a tick later;
- a left-button release in the battle view that selects two or more units is counted in the frame after the one that
  holds the release (`ui-drag-select`, `ui-groups`: `SelectMultipleUnits`);
- a left-button click release in the battle view that selects one unit: the selection is handled in the frame after the release, and its speech line (kind 1) is counted in the frame after that, two frames after the release (`ui-click-select`: release in frame 36, line counted in frame 38, stamp 34); the spoken answer to an order (a right-button release, an order button or a key) is not asked by the interface: the simulation raises a `SIM_EVENT_UNIT_SPEECH` when the command applies (4.4, 4.6), and the line plays through the speech queue (`ui-right-click`: the release of tick 62 is in frame 65, and `62 play_file kcarmmov.WAV` is counted in frame 66);
- a left-button release that completes a click in the share dialog is counted in the frame after the release
  (`ui-share-chat`).

This spec states only the frame of each request; which control the input hits is the interface spec's.

### 4.8 The start of a match, and the other stops

- **When a match loads**: one `StopAll`, made in frame 2 of a session that starts in a match (section 3: its
  `map` is not empty; frame 2 in each of the 164 stored recordings of `reference-traces-v119` that have a map, with tick 0, or with the loaded
  save's tick in `load-camera` and `load-input` (100), `load-midgame` (900) and `load-targets` (150)), and, for a match the menus start with `StartMatch`, in the frame after the
  match is started (`frontend-skirmish`: the last click, a release, is in frame 273, `StopAll` is counted in frame 274,
  `matchEvent` 1 is in frame 276; `frontend-endgame`: `StopAll` in frame 274 too). A session that starts at the menus makes no `StopAll` in frame 2. At that stop the
  speech queue, the cooldowns and the last speech tick are cleared, and step 2 of 4.3 is done. This is the only such
  stop but one, the options screen's at the sound mode 0 (below). In the 171 stored sound logs of `reference-traces-v119`
  the first line is the music part's `0 music_volume 32` (`specs/presentation-music.md`, 4.7), and each log holds one
  `stop_all`, the match load's, but `ui-options-sound-pages`, which holds a second at the sound page's `MODE` click of
  tick 5 (the frontend spec's 4.D.5). The match load's `stop_all` is the log's second line in each of the 164 sessions
  that start in a match, stamped 0 except in the four loaded saved games, where it carries the loaded tick
  (`load-camera` and `load-input` 100, `load-midgame` 900, `load-targets` 150); in the seven that start at the menus
  (`frontend-cc-mission`, `frontend-console-music`, `frontend-endgame`, `frontend-endmission`, `frontend-menu-settings`, `frontend-skirmish` and
  `frontend-still-mouse`) it comes after the menus' requests, stamped 0.
- **When the menus start**: in a session that starts at the menus, one `Loop` of "BGM" at -585 with no position, made
  in frame 3 under the gates of 4.2 (`frontend-skirmish`: the first line of its log after the music part's `music_volume 32` of frame 1, counted in frame 3; since interface 1.18 the music
  part's `music_category 4` follows it in the same frame, `specs/presentation-music.md`, 4.6). A session that
  starts in a match makes none. The load record's `map` is what tells the two kinds of session apart: frames 1 to 3
  of both carry no view, no input, steps 0 and `matchEvent` 0, and differ only in that frame 2 of a session that starts
  in a match carries the match load's events, with tick 0, and their radar snapshots (all 164 stored recordings of `reference-traces-v119` that have a map; tick 0 in every
  frame 1 to 3, except that frames 2 and 3 of `load-camera`, `load-input`, `load-midgame` and `load-targets` carry the loaded tick).
- **Playing a video** asks for `StopAll` (unrecorded).
- **The options screen** (the frontend spec owns its controls) asks for `StopAll` when the sound mode is set to 0, for
  `Loop` of "BGM" when it is set to 1 outside a network game, and, from its test button, for `PlayFile` of the file
  `explode.wav` at -585 (a sound file played from the game's `sounds` directory). The `StopAll` is recorded
  (`ui-options-sound-pages`, tick 5: the frontend spec's 4.D.5); the other two are not.
- **The menus' sounds** (the frontend, the campaign and multiplayer screens, the end-of-game screen, the saved-game
  screens, the options screen): each control asks for a sound of the table by name when it is used, at volume
  -585 with no position, under the gates of 4.2; which control asks for which name is the frontend spec's.
  `frontend-skirmish` records `Loop` "BGM" when the menus start (above) and `BIGBUTTON`, `SKIRMISH` and `SMALLBUTTON` on the
  releases of its clicks (section 7, example 8).
- The three requests of the plain system sound path (`Wav`, `WavLoop`, `WavFile`) are made only
  when the session runs with that path, which the module has no input to choose; the module never makes
  them.

### 4.9 Music

Since interface 1.18 the music is `specs/presentation-music.md`: the category, the tracks, the moods and the activity that
`SIM_EVENT_CD_ACTIVITY` adds to (its 4.8), and the narration. At version 1.4 the module had no music call, and the outline
of the music rules that this section held then is withdrawn: where it differs from that spec, that spec holds.

### 4.10 What this spec leaves to the other parts, and what no stored data decides

- **The announcement lines of `+iwin` and `+ilose`.** `console-iwin` and `console-ilose` hold a "MessageArrived" at
  tick 30. Their cause is unrecorded (the stored event logs hold only digests): a last-tick event no frame carries (the
  tail, below); 4.4 states the request of a `SIM_EVENT_FORCES_DESTROYED`.
- **The tail.** Twelve stored scenarios have a `tail` row with sounds: `ai-react` (2), `conditions-dark-side` (1), `console-ilose`
  (2), `console-iwin` (1), `edges-targeting-lead` (1), `load-targets` (1), `mission-defeat-passes-x` (1),
  `orders-guard-attacked` (3), `save-targets` (1), `ten-lava-run` (1), `view-mars-burn` (2) and `view-steps` (3). They are the requests of the events of the
  run's last tick or ticks, which no frame carries: the last frame of `conditions-dark-side` is tick 3199 and its
  sound is stamped 3200. The gate compares the tail (`kit:docs/presentation-gate.md`, "The four
  scopes"), and the frame input has nothing from which a module asks for them; no stored data says how a module
  is told. The sound part asks for nothing after its last frame. (`ui-dialogs` has four more lines at tick 61 that the tail row does not count: the music part's `music_stop`, which the module makes at `Shutdown` (`specs/presentation-music.md`, 4.6), then three sounds; the gate leaves them out.)
- **The unit definition of an index.** `ViewUnit.unitDefIndex` names a definition of the game's `units/*.fbi` files:
  index 0 is a placeholder named "None", and the definitions the game keeps are numbered from 1 in ascending order
  of their `UnitName` field, compared after lower-casing both names. Which definitions are kept (a check of the
  file's `Version` field against the game's version, of its origin, and of its copyright line), the game's
  version, and the order of two equal names are unrecorded: no stored datum decides them.
- **The TDF files.** Every TDF file of this spec is read as `kit:docs/files-gate.md`, "The TDF reading", says: sections
  in file order, fields kept sorted by name without regard to case, a lookup by name without regard to case. A sound file named by `sound.tdf` or
  `allsound.tdf` gets the extension `.WAV` (an extension the name already has is replaced; whether any stored
  name has one is unrecorded), and the stored logs show `kbarmmov.WAV`. A category's list of a kind is its `<name>` field when it has one, then `<name>1`, `<name>2`, ...
  up to the first missing number, and the numbered run is read even when `<name>` is absent.
- **The shared view stream.** The stream is one for the whole module. A module of the sound part alone has a stream
  state that differs from the reference's whenever another part drew first, so the file a speech line picks from a
  category of more than one file of a kind, and the `interface.View` counts, are right only together with the
  other parts' draws, in the order the code reaches them (event order within the frame, section 4.1). No stored
  scenario shows a category with two files of a kind, so the pick is unobserved.
- **The camera and the units drawn.** The camera scroll and the set of units the battle view drew belong to the
  battle view's spec. The stored `scroll` records say where the camera is (the first one at tick 1, for example:
  `mission-build-unit` 3648 352, `mission-defeat-passes-x` 4144 3552, `mission-passes-z` 1616 608 and
  `mission-radius` 1632 384, in mission scenarios; no stored datum says how the camera's place at the start of a mission is chosen). A unit's screen position
  is `(x - sx + 128, z - sz - y / 2 + 32)` (`kit:docs/ui-log.md`); whether a unit on the edge of the view counts as drawn
  is unrecorded.
- **A return to the menus.** `frontend-endgame` goes back to the menus after a match, and its menus make another `Loop` of "BGM" at -585 with no position when they open again:
  the release on Main Menu is in frame 421 (`BIGBUTTON`, stamped 30) and the `Loop` is counted in frame 424 (stamped 30), the frame that draws the main menu anew, after the
  end-of-game screen's sounds (`ENDGAMESTATBAR` six times, `ENDGAMESCORE`), which the frontend spec owns. Whether the menus loop again when they open after any other
  way back (a quit from a battle's exit menu, for one) is unrecorded; 4.8 also states the one at the start of a session.
- **The interface's controls.** Where each control is, and which input hits it, belong to the specs of the in-game
  interface and the frontend; this spec states only the sound a control asks for and the frame of the request
  (4.7). A module of the sound part alone has to take the controls from the recordings: `ui-dialogs` (its dialogs and
  panels, with "Panel", "Options" and "Exit": the rows of 4.7 for the options menu, the options panel and the exit menu) is not reproducible from this spec's rows without the
  dialogs' layout.

## 5. Exactness

**The view stream.** The state is a 32-bit unsigned value, set to `viewSeed` at `Load`. A draw is: the
state becomes `state * 214013 + 2531011` (32-bit wrap-around), and the draw is `(state >> 16) & 0x7fff`.
The stream is shared with the rest of the module, and the draws are counted from the start of the
run: `interface.View` reports the count (`kit:docs/ui-log.md`, "The view stream"). The sound part's draws:

- one draw each time a speech line is played (4.6), including a line played with sound 0 and one
  played to make room, and including a line whose unit's category has no files;
- one draw for `SIM_EVENT_FORCES_DESTROYED`, used as `draw % 3`, and one for `SIM_EVENT_PLAYER_LEFT`, used as `draw & 7`.

No other request of the sound part draws. (The music's track pick may draw from the view stream; that is outside this part and unrecorded.)

**Speech kinds.** The priority, the cooldown (in seconds: 4.6 multiplies it by 30 ticks) and the slot
name of each kind:

| Kind | Slot name | Priority | Cooldown |
| --- | --- | --- | --- |
| 1 | select | 10 | 0 |
| 2 | underattack | 9 | 20 |
| 3 | activate | 4 | 2 |
| 4 | deactivate | 4 | 2 |
| 5 | ok | 5 | 1 |
| 6 | arrived | 3 | 4 |
| 7 | cant | 8 | 1 |
| 8 | unitcomplete | 3 | 3 |
| 9 | build | 4 | 2 |
| 10 | repair | 3 | 1 |
| 11 | working | 2 | 1 |
| 12 | load | 7 | 1 |
| 13 | unload | 7 | 1 |
| 14 | cloak | 7 | 1 |
| 15 | uncloak | 7 | 1 |
| 16 | capture | 4 | 1 |
| 17 | count5 | 10 | 0 |
| 18 | count4 | 10 | 0 |
| 19 | count3 | 10 | 0 |
| 20 | count2 | 10 | 0 |
| 21 | count1 | 10 | 0 |
| 22 | count0 | 10 | 0 |
| 23 | canceldestruct | 10 | 0 |

The text of each kind is the one `kit:docs/sim-events.md`, "Speech line kinds", gives.

**Integer arithmetic.** The product of 4.6 is 64-bit; `px`, `py` and `pz` are signed 16-bit values
taken from the high half of a 32-bit argument; the comparisons of 4.5 are signed; `>> 1` of `py` is
arithmetic. Tick comparisons of the queue are unsigned.

**Volumes.** 585 and 1585 are hundredths of a decibel of attenuation, written negative: the usual
level is -585 and the level of a sound off the screen is -1585.

## 6. Quirks

- **Q1.** The cooldown of a speech kind starts when a line of the kind passes the speech gates of 4.6,
  even when the effects volume or the sound mode then stops the request.
- **Q2.** A line's draw is taken whenever the line is played, with or without its sound, and whatever
  its category holds.
- **Q3.** An off-screen sound ignores the height of the sound's position, and its comparisons use the
  whole parts of the position as signed 16-bit values.
- **Q4.** A sound table lookup by file name finds a named entry too: a weapon whose sound file is a
  named sound's file shares that entry and is logged under its logical name.
- **Q5.** A line of kind `k` with an equal priority to a queued one goes after it.
- **Q6.** A sound at a position asks for nothing when its table index is 65535, and a sim event
  records the index unconditionally, so every weapon with no sound of a kind makes such an event.

## 7. Examples

Each is recomputed from this spec's definitions against the stored recording `kit:reference/presentation/<scenario>` and the sound log `kit:reference/sounds/<scenario>.txt`.

1. **Off screen, `orders-guard-attacked`, tick 598.** A `SIM_EVENT_SOUND_AT` (`args` 54, 220651768, 1231586,
   92004546, 3) for the viewer (the set 3 holds the viewer's bit when the viewer is player 0 or 1): `px` =
   220651768 >> 16 = 3366 and `pz` = 92004546 >> 16 = 1403. The camera scroll at that tick is (304, 32) (the
   last `scroll` record at or before it in `kit:reference/ui/orders-guard-attacked.txt`): `sx + 512` = 816 < 3366, so
   the sound is off screen. Index 54 is `lasrhit1`: the log has `598 play lasrhit1 -1585 - - -`.
2. **On screen, `combat-deaths`, tick 964.** A `SIM_EVENT_SOUND_AT` (`args` 79, 46137344, 65536, 19922944, 1):
   `px` = 704, `py` = 1 and `pz` = 304. The scroll at tick 964 is (304, 32); 304 <= 704, 32 <= 304,
   304 + 512 = 816 >= 704 and 32 + 416 = 448 >= 304, so it is on screen. Index 79 is `xplomed1`: the
   log's last line is `964 play xplomed1 -585 - - -`.
3. **Speech with a file, `combat-deaths`, tick 36.** A `SIM_EVENT_UNIT_SPEECH` (unit 1, kind 9, text 30) for
   a unit of the viewer queues kind 9 (priority 4, cooldown 2). The event is in frame 39; the step at the
   start of frame 40 (tick counter 36, which is at least 0 + 30) plays it with sound 1: one draw, and `PlayFile` at -585: the log has `36 play_file nanlath1.WAV
   -585 - - -`. The cooldown tick of kind 9 becomes 36 + 2 * 30 = 96; the next kind 9 line, at tick 433,
   is past it and plays: `433 play_file nanlath1.WAV -585 - - -`.
4. **The 30-tick rule, `combat-deaths`, ticks 700 to 950.** Unit 2's `count5` to `count0` lines (kinds 17 to
   22, priority 10, cooldown 0) are queued at 700, 730, 760, 790, 820 and 850; each frame plays one, and
   each is 30 ticks after the last played line, so each plays with sound: the log's `count1.WAV` to
   `count6.WAV` lines at those ticks. Unit 3's kinds 17, 18 and 19 are queued at 800, 830 and 860, each
   less than 30 ticks after the last played line (790, 820, 850), so each is played with sound 0: a
   draw and its text, and no request. Unit 3's kinds 20, 21 and 22 at 890, 920 and 950 are 40, 30 and 30
   ticks after the last (850, 890, 920), and play: `count4.WAV`, `count5.WAV`, `count6.WAV`. A kind 8
   line at tick 933 is 13 ticks after 920: no request. The log's `play_file` lines of this scenario are
   at exactly those 11 ticks (36, 433, 700, 730, 760, 790, 820, 850, 890, 920, 950). The file of each
   line (`count1.WAV` for kind 17) is the unit's category's file, which the game's files give.
5. **A weapon with no sound, `hailstorm-los-off`, tick 84.** A `SIM_EVENT_SOUND_AT` (`args` 65535, 332771752,
   88473600, 174300536, 1) asks for nothing, though it is off screen at the scroll (4784, 1936): the stored log has no line at tick 84.
6. **A named sound, `mission-victory`.** A `SIM_EVENT_SOUND` (`args` 0, 0) at tick 210 looks up "Victory Condition" and
   asks for `Play` with that name, volume -585: the log has `210 play Victory Condition -585 - - -`.
7. **The match start.** The match load asks for one `StopAll`: `0 stop_all - - - - -` follows the music part's `0 music_volume 32` as the second line of almost every stored
   log (the loaded saved games stamp it with their tick: `load-camera` and `load-input` `100 stop_all`, `load-midgame`
   `900 stop_all`, `load-targets` `150 stop_all`; the sessions that start at the menus make it after the menus' requests; 4.8).
8. **Frontend clicks, `frontend-skirmish`.** The sound requests are made at frames 3 (`Loop` `BGM`), 23
   (`BIGBUTTON`), 73 (`SKIRMISH`), 123 (`SKIRMISH`), 193 (`SMALLBUTTON`), 223 (`SKIRMISH`), 273
   (`BIGBUTTON`) and 274 (`StopAll`): frames 23 to 273 are the frames of a left button's release
   (`mouse left up`) at the window positions (188, 402), (506, 187), (322, 388), (485, 346), (500, 276)
   and (550, 445) (the click at (190, 167), frame 173, asks for none), each with volume -585 and no position.

Not covered by any stored scenario: the positional sound mode (4.5), `Loop` of a sound other than
the menu's loop, the order buttons of 4.7 marked "none", the share dialog's Cancel, a chat or network message's `MessageArrived`, the plain sound path, the
changes of the sound options, the video stop, the kinds of unit speech other than 1, 2, 5, 9, 17 to 22
that no scenario queues, a console-driven sound, the sound table past 255 entries, `StopStream`, and
the music.

## 8. Kit version

Kit `interfaces-v148` and `reference-traces-v76`.

The music and the narration (the requests of `MusicCalls`, `kit:interfaces/presentation.h` 1.20, and the draws of its picks) are stated at `interfaces-v248` and `reference-traces-v119` in `specs/presentation-music.md`; where a passage of this spec points there, that spec's rule replaces what this one says. The pin above holds for the rest of this spec.

The NaNs rule of section 2 is stated at `interfaces-v237`, the first kit that has the canonical-NaN rule (ABI section
3.3). The pin above holds for the rest of this spec.

The kit is `interfaces-v148` with `reference-traces-v76`. The presentation interface is `kit:interfaces/presentation.h`, version 1.4. This part makes none of the calls added since (`LeaveMatch` of 1.16, `GraphicsRuntimeTooOld` of 1.17); its one reference to the leave, in 4.4's paragraph after the table of kinds, points to the frontend spec's rules, which are written for the interface at 1.17 (`interfaces-v235`).

The rows of 4.7 and the lists of 4.8 and 4.10 that name a stored scenario and a tick were checked against the sound logs of `kit:reference/sounds/` of `reference-traces-v96` (137 logs), as `specs/presentation-interface.md` section 8 ("Where the sound spec differs") says it must be read. The counts of stored recordings and the lists of loaded saved games and menu sessions in section 2 ("`PresentationLoad`") and in the bullets of 4.8 on a match's load, on the menus' start and on the one stop, and example 7, are stated at `reference-traces-v119` (171 recordings and 171 sound logs: 164 with a map, seven with it empty, four loaded saved games). This pair is not moved: the `sound` group of the manifest is the same in `interfaces-v186` (presentation 1.13, which adds nothing to the sound calls), and that entry names `view` 3 and the `display` call `PictureFromTarget`, which this spec does not use. This spec's reads of `PlayerView` (the viewer, the tick, and the unit table's owner, unit definition index and alive flag) are stated for view 2 and are not rechecked for view 3.2 here.
