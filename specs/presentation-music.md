# presentation-music

This is the music part of the `presentation` module: which music category it tells the host, which track it asks for and
when, the draws from the view stream those picks make, and the narration file it asks the host to stream for a campaign
briefing and for the glamour screen. It is one of the specs that fill in the one `presentation` module by section
(`kit:docs/presentation-interface.md`, section 1): the battle view is `specs/presentation-battle.md` ("the battle spec"),
the in-game interface `specs/presentation-interface.md` ("the interface spec"), the frontend `specs/presentation-frontend.md`
("the frontend spec") and the sounds `specs/presentation-sound.md` ("the sound spec"). A reference such as "the frontend
spec's 4.B.6.2" means that section of that file, named by number; "section 4.3" alone means this spec's.

"(Unrecorded)" marks a rule that no stored scenario reaches: no gate judges it, and it is stated so that the module behaves
as 3.1c does all the same. "(Decision)" marks a value or a rule this spec chooses where the kit gives the module no way to do
what 3.1c does; section 2, "Kit gaps", lists them.

## 1. Role

3.1c decides four things about its music and the module decides them the same way (`kit:docs/presentation-interface.md`,
section 4, "`music`"): the music's **category** (4 in the menus and after a match, 0 when a match has loaded, 1 or 0 as the
battle's activity rises and falls), the **next track** and which one, and the **narration** to stream. The module keeps a
music player of its own (section 3), tells the host each change of category with `SetCategory`, asks for each track with
`PlayTrack`, stops, pauses and resumes it with `StopMusic`, `PauseMusic` and `ResumeMusic`, sets its volume with
`SetMusicVolume` (since 1.19), and asks for each narration file with `StartNarration`. It is told of the host's ends of its fades by `PRESENTATION_INPUT_TRACK_END`, and, since 1.20, of the console's music commands by three more input events (section 4.12). What the host then plays (the track's sound, the fades, the
gaps between tracks, the narration's delay and its sound) is the host's, on the wall clock, and is not judged by the gate
(`kit:docs/presentation-gate.md`, "The known gaps of the view", the `sound` table and the paragraph after it): the core hands
the requests over and delivers the host's ends and the console's music commands (`specs/engine-play.md`, 4.12), and the host's music player plays them
(`specs/host-display.md`, section 4.8, "Music"). The requests
are judged in the `sound` scope like the module's sounds (`kit:docs/presentation-gate.md`, "The four scopes"): the sound
log's `music_category`, `music_track`, `narration`, `music_stop`, `music_pause`, `music_resume` and `music_volume` lines
(`kit:docs/sound-log.md`, "Kinds"), in each frame's count and
order, and the draws in the UI log's `view` records.

## 2. Interface

### Slots (`kit:interfaces/presentation.h`, version 1.20)

| Slot | When the core calls it | This part |
| --- | --- | --- |
| `Load` | once, before the first frame of a session | sets the music player of section 3 and calls `TrackCount` once (section 4.2) |
| `Frame` | once for each frame the run draws | the requests of section 4, at the places of section 4.1 |
| `Shutdown` | once, after the last frame | the stop of a leave with the desktop intent (section 4.6); nothing else |

### The manifest entry

The kit's entry (`kit:wasm/modules.json`, the entry named `presentation`) is the module's entry; the interface spec's
section 2, "The manifest entry", states it at version 1.17, and versions 1.18 and 1.19 change it in two places only
(`kit:docs/module-abi.md`, section 17, the table of groups; version 1.20 adds three input kinds and no call, so the entry is the same):

- `majors` adds `music` 1: `presentation` 1, `display` 1, `sound` 1, `interface` 1, `commands` 1, `music` 1, `files` 3,
  `view` 3.
- `imports` adds the group `music`, all nine calls of `MusicCalls`, each a function, by these names and kinds:
  `TrackCount` `[] -> int`, `Playing` `[] -> int`, `SetCategory` `[int, int] -> void`, `PlayTrack` `[int] -> void`,
  `StartNarration` `[linear] -> void`, and since 1.19 `StopMusic`, `PauseMusic` and `ResumeMusic` `[] -> void` and
  `SetMusicVolume` `[int] -> void`. That makes six groups and 84 calls (41 `display`, 8 `sound`, 12 `interface`,
  1 `commands`, 9 `music`, 13 `files`), and nothing else besides `env.memory` and `env.__indirect_function_table`; the host
  refuses any other import before the module's code runs (`kit:docs/presentation-interface.md`, section 4).

Everything else of the entry (`name`, `interface`, `exports` and their kinds, `data`, `data_base`, `table_base`, `blocked`,
the memory regions, the fuel and the NaNs rule) is as the interface spec's section 2 states it.

This part makes all nine `music` calls. It makes no other call of its own: the draws of section 5 are counted into the
`View` record that the battle spec makes (its 4.E.15) and the frontend spec counts for a match the menus start (its 4.A.6.4),
and the `StopStream` requests that end a narration are the frontend spec's (its 4.B.6.4 and 4.F.6). What each call does
at the host is `kit:interfaces/presentation.h`, `MusicCalls`, and `kit:docs/presentation-interface.md`, section 4,
"`music`":

| Call | What this part passes or reads |
| --- | --- |
| `TrackCount()` | read once, at `Load` (section 4.2) |
| `Playing()` | read where section 4 says; 1 while a track the module asked for plays. The gate's host answers 0 |
| `SetCategory(category, fade)` | a change of the player's category, 0 to 4, made only when it differs from the player's last (section 4.3); `fade` 0 or 1 as section 4.3 says |
| `PlayTrack(track)` | a track of the player, counted from 1 (section 4.5) |
| `StartNarration(name)` | the path of a narration file of the game's data, a NUL-terminated string of the module's memory (section 4.10) |
| `StopMusic()` | a stop that the module asks for: where sections 4.6 and 4.7 say (section 4.5) |
| `PauseMusic()`, `ResumeMusic()` | the in-match options menu's opening and close, while the player's switch is on and the play state is not stopped (sections 4.5 and 4.6; `kit:docs/sound-log.md`, "Kinds", the `music_pause` row, and `kit:docs/presentation-interface.md`, section 4, "The player's switch") |
| `SetMusicVolume(volume)` | the options' music volume, 0 to 64, at the session's start and where the options apply their volumes (section 4.7) |

### The input this part reads

- `PresentationLoad.map`: empty for a session that starts at the menus, set for one that starts in a match (the frontend
  spec's 4.A).
- Each frame's `matchEvent` (`PRESENTATION_MATCH_LOADED`, `PRESENTATION_MATCH_ENDED`), its `view` (`PlayerView.controller`
  and that player's `ViewPlayer.unitCount`, `kit:docs/view.md`), its sim events of kind `SIM_EVENT_CD_ACTIVITY`
  (`kit:docs/sim-events.md`), its input events of kind `PRESENTATION_INPUT_TRACK_END` (`kit:interfaces/presentation.h`;
  the host's: a stored recording holds the gate host's end of each fade, `kit:docs/presentation-recordings.md`, the frame record's inputs, kind 12) and, since 1.20, of kinds `PRESENTATION_INPUT_MUSIC_MODE`, `_MUSIC_PLAY` and `_MUSIC_STOP` (13, 14 and 15; section 4.12).
- The frame number f, counted from 1, and each frame's `frameTime`, for the music clock of section 4.8.
- The facts the other parts own: the frontend's options and its music page (the frontend spec's 4.D.2, 4.D.5, 4.D.6), the
  campaign's loaded mission and its `narration` and `glamoursound` keys (the frontend spec's 4.B.4.3), and the moments the
  other parts name in section 4.6.

### Events

None. A presentation module records no sim event.

### Kit gaps

The kit leaves two things about the music unjudged or unsaid (gaps 1 and 2). The module does what section 4 says, and the decisions are listed again in the pull request that
adds this spec. Since presentation 1.19 the kit holds three things this list once gave as gaps: the calls that stop, pause
and resume the music and the one that sets its volume (`kit:interfaces/presentation.h`, `MusicCalls`; sections 4.5 to 4.7),
and what a module does where 3.1c asks for play all's track after the last (`kit:docs/presentation-interface.md`, section 4, "`music`", "Play all's track after the last"; section 4.5).
Since `interfaces-v244` it holds two more: the name the sound log takes from a narration's path (`kit:docs/sound-log.md`, "Format", the `name` row; section
4.10), and where the module's fade ends before its input, with what the host does when a new fade is asked for while its
earlier fade or gap runs (`kit:docs/presentation-interface.md`, section 4, "When a fade ends"; `kit:interfaces/presentation.h`, `SetCategory`; section 4.3).
Since `interfaces-v245` it holds one more: what a live host passes in `frameTime` at the session's first `Frame` call and
after it, with the parts of a unit carried into a later frame, and the two frames at which the module scrolls by 0 while
its music clock counts their frame time (`kit:docs/presentation-interface.md`, section 2, the `frameTime` row; `kit:docs/presentation-interface.md`, section 4, "`interface`"; section 4.8).
Since `interfaces-v246` it holds one more: what a refusal of a host call does, a music call's included (`kit:docs/presentation-interface.md`, section 4, "What a refused call does"; sections 4.3 to 4.10 never make one).
Since `interfaces-v247` (presentation 1.20, `reference-traces-v119`) it holds three more: the console's music commands as the input events `PRESENTATION_INPUT_MUSIC_MODE`, `_MUSIC_PLAY` and `_MUSIC_STOP` (`kit:interfaces/presentation.h`; `kit:docs/presentation-interface.md`, section 4, "The console's music commands"; section 4.12), the `fade` of each `music_category` request in the sound log's `volume` field (`kit:docs/sound-log.md`, "Kinds"; section 4.3), and the gate host's end of each fade, in the recordings, 38 frames after a fade and 159 after a fade to category 0 (`kit:docs/presentation-gate.md`, "The music's fades"; section 4.9). The console's music commands, which the first gap of this list once was, are gone with them.
Since `interfaces-v248` (the same traces) it holds the player's switch as the condition of the console's `CDPlay`, the pause and the resume, with the cases where the options' CD music setting and the switch differ and the host's two resyncs of the switch, at the window's focus and at a disc's arrival (`kit:docs/presentation-interface.md`, section 4, "The player's switch" and "The console's music commands"; `kit:docs/sound-log.md`, "Kinds", the `music_pause` row; sections 4.5, 4.6 and 4.12).
Since `interfaces-v249` it holds the rule of the battle's mood (`kit:docs/presentation-interface.md`, section 4, "`music`", "The battle's mood"; section 4.8): the music clock, the frames that can sample, the sampling step, the meter, the sample count across matches, the thresholds and the last mood. This list once gave the clock of a live session and the matches the mood is sampled in as its gaps 3 and 4.

1. **What no stored output judges.** No log, digest or record holds a `TrackCount` or `Playing` call (`kit:docs/sound-log.md`,
   "Kinds"; `TrackCount` and `Playing` leave no line, section 4). So the reads of `TrackCount` (section 4.2) and `Playing`
   (sections 4.4, 4.5 and 4.9) are judged only through what the module decides from them, the picks and the requests that
   follow (`kit:docs/presentation-gate.md`, "The music's fades"): a module that skipped a read, or read more often than 3.1c,
   would pass the gate. The stored runs also hold no end that finds no fade in progress, no `Playing()` answer of 1, no
   `TrackCount` other than 16 or 0 (the native host's 18 included), no play order 1 to 3 at a pick, no second match in one
   session, no `SHUTUP` or glamour narration, no frame with a `frameTime` above 0, no music page `UNDO` in a session that starts in a match with N above 0, and none that shows a track above 1 (the two stored runs with a music page `UNDO` are `ui-options-music-page`, in a match, N 0, and `frontend-menu-settings`, at the menus, N 16, whose page shows track 1 after it; section 4.7), no console music command with a value outside the module's range (`kit:docs/scenario-format.md`, the console table's "Music" row: a scenario gives values the module takes), and no `music_pause` or `music_resume` line, as no stored session opens the
   in-match options menu while the play state is playing or paused (sections 4.5, 4.11 and 7). The host's play itself, the
   fades and the gaps between tracks are judged by ear, by a music play-test that is not part of the kit (`kit:docs/presentation-gate.md`, "The known
   gaps of the view", the `sound` table's paragraph). The module does what section 4
   says.
2. **The directory of the narration and the glamour sound.** The directory of a narration or glamour sound file is never observable: the
   sound log holds only the file name, with the `.WAV` the module builds (`narration arm01.WAV`), so no stored output shows the directory. The kit
   holds the directory of neither: in every stored mission-load record the narration slot and the glamour sound slot are empty (the only path under `camps\briefs` is the brief's text file), and the one recorded glamour screen has no `glamoursound`. The module builds
   the briefing's path for both (section 4.10; Unrecorded).

## 3. State

The module keeps all of this in its own memory. No field of the state block is read or written. Nothing here is hashed by
a trace row.

**The music player**, set at `Load`:

| Field | Values | At `Load` |
| --- | --- | --- |
| N, the number of tracks | 0 and up | section 4.2: the answer of `TrackCount()` (0 in a session that starts in a match); never changed after |
| the current track | 0 to N + 1 | 1 when N is above 0, else 0 |
| the play state | stopped, playing, paused | stopped |
| the category | 0 to 4 | 0 |
| the player's order (how a pick chooses) | 1 play all, 2 random, 3 repeat, 4 custom | 4 |
| the player's switch (whether plays are asked for) | off, on | on |
| the locked track | 0 and up | 1 |
| the category table | one entry for each track 0 to N, and for track 1 when N is 0, whatever N is (Decision: the kit sets no upper bound on `TrackCount`, so the table grows with N and has no cap); each 0 to 4 (0 Building, 1 Battle, 2 Victory, 3 Defeat, 4 Unused) | track 0: 1, Battle; every other track: 0, Building (`kit:docs/presentation-interface.md`, section 4, "`music`"; `kit:docs/scenario-format.md`, section 3.5). Track 0 is never played. No track above N is picked. The music page shows one track above N, track 1 when N is 0: the locked track starts at 1 whatever N is, and the page shows it with the play order 3 until its next frame's comparison returns to the current track (`ui-options-music-page`, frame 53: track 1 at Building with N 0; the frontend spec's 4.D.5). Nothing writes the entry of a track above N: the page writes the selected track's entry only with the play order 4 (its opening, `TRACKTYPE` and `TRACKMODE`; the frontend spec's 4.D.5), when the selected track is 0 to N, and `UNDO` writes tracks 1 to N only (section 4.7) |
| a fade in progress | no, yes | no |

The category table, the locked track and the selected track are the ones the frontend spec's music page shows and changes
(its 4.D.2 and 4.D.5); this spec and that page share them. The player's order and the player's switch are what the picks and plays follow, and the frontend options "play order" and "CD music" (the frontend spec's 4.D.2) are what the page shows: both start equal to the options, and
section 4.7 says which controls set both and which set only the options. The current track and N are the "current
track" and "number of tracks" the music page reads.

**The mood sampler** (section 4.8):

| Field | Values | At `Load` | At each match's load |
| --- | --- | --- | --- |
| the meter's 30 amounts (section 4.8) | 30 whole numbers, signed 32-bit | all 0 | all 0 |
| the meter's current amount | 0 to 29 | 0 | 0 |
| the last sample's reading of the music clock | unsigned 32-bit | 0 | kept |
| the sample count | signed 32-bit | 0 | kept |
| the last mood | neither 0 nor 1 (-1), 0 or 1 | -1 | kept |

## 4. Behaviour

Within one `Frame` call only the order of the calls is observable, and of the `music` calls only `SetCategory`, `PlayTrack`,
`StartNarration`, `StopMusic`, `PauseMusic`, `ResumeMusic` and `SetMusicVolume` are logged (`TrackCount` and `Playing` are answered by the host and leave no line). Each logged call is
one sound log line, stamped by the host: the call carries no tick, so the host stamps it with the frame's tick, and a stored
line may carry the tick before the frame's (example 3), which the gate accepts (`kit:docs/presentation-gate.md`, "Known gaps of
the recording", "Sound stamps"). The stamps therefore order nothing within a frame; the order of a frame's lines is section
4.1's, taken from the stored frames it cites. A sentence that says "where 3.1c ..." or "as 3.1c does" in this section is a comparison for the maintainer, Unrecorded unless its passage says that a stored output judges it (the order of a frame's requests of 4.1, the stops and the volume calls of 4.6 and 4.7), and it asks nothing of the module that the rule beside it does not.

### 4.1 The order within a frame

The requests of this part sit in a frame as follows, which is 3.1c's order. Each named place is recorded unless it says
otherwise.

1. **First in the frame**: in frame 1, the session's `SetMusicVolume`, before any other request (section 4.6); then the
   requests of the match's load (section 4.6, row "The match loads") and of the match's end by
   play (row "The match ends by play"), each in the frame after the one whose `matchEvent` reports it (the match's end in the multiplayer rules' game type: Unrecorded, section 4.8), in that order when a
   frame has both (Unrecorded: no stored frame has two). Stored frames: `frontend-skirmish` frame 277 holds
   `music_category 0`, `music_track 9`, `music_track 16` and nothing else; `view-victory` frame 34 holds `music_stop`,
   `music_category 4`, then `MessageArrived`; `endgame-army` frame 34 holds `music_stop`, `music_category 4`, then the
   removal's sounds.
2. **An end with no fade in progress**: the frame's `PRESENTATION_INPUT_TRACK_END` inputs when no fade is in progress when the frame's
   first requests (step 1) have been made (section 4.9), before the controls and the sampler, and so before the console's music commands of step 3, though the kit puts an end last among a frame's inputs (Unrecorded as to the place: no stored end makes a request, and no stored frame holds both an end and a console command).
3. **The controls of the open screen**, at the place of the control that causes them, in the order the other parts give:
   the exit question's `Yes` (the leave), the briefing's `SHUTUP` (its narration), the in-match options menu's opening and close (the pause and the
   resume), the music page's controls, the options' sliders, `UNDO` and `RESTORE` and the panel's `CANCEL` (sections 4.6,
   4.7 and 4.10), and the console's music commands (section 4.12), each at its place among the frame's inputs (the stored frames of
   the commands hold nothing else of this part: Unrecorded as to the place).
4. **The mood sampler** (section 4.8), after the controls: so the frame of the `LeaveMatch` call, which only the exit question's `Yes` with the main-menu intent makes, takes no sample (section 4.8).
5. **The frame's sim events**, of which the activity events that reach the module add to the activity (section 4.8), with their own requests (the sound spec's 4.1):
   `long-great-divide-2p` frame 29874 holds `music_category 1`, then `cannon1` of the frame's events;
   `long-greenhaven-8p` frame 50040 holds `music_category 1`, then `lasrhit1`.
6. **The speech step** (the sound spec's 4.1).
7. **An end with a fade in progress**: the frame's `PRESENTATION_INPUT_TRACK_END` inputs when a fade is in progress when the frame's
   first requests (step 1) have been made (section 4.9), after the speech step (Unrecorded as to the place: no stored end makes a request).
8. **Last, the screen's own requests**, made by the screen's logic and not by a control, at the places the other parts give:
   the main menu's opening (after its `Loop` of "BGM"), the briefing's narration and the glamour sound (sections 4.6 and
   4.10). No other request of this part shares a frame with them in a stored run: they come in menu frames, where no match
   samples and no stored frame there holds a request of an end.
The state that decides between steps 2 and 7 is the fade in progress as step 1 left it (step 1's change of category sets or
clears it as section 4.3 says), and not what it was before the frame; the controls, the sampler and the events of the frame come after the choice and do not move it (Decision: the kit does not say, and no stored frame has both a first request that changes the fade and an end). Every end of a frame is taken at the same one of steps 2 and 7, one after the other in the order the frame lists them, each
by section 4.9 with the state the one before it left. The kit sends one input for a track's end and a fade's
(`kit:interfaces/presentation.h`, `PRESENTATION_INPUT_TRACK_END`), so the place follows the module's own state. 3.1c takes a
track that ends during a fade at step 2, where the module takes it at step 7 (Unrecorded: no stored end makes a request). Where the core lists the inputs among
the frame's raw input events (after them, `specs/engine-play.md`, 4.12) does not move these places.

### 4.2 The number of tracks

The module calls `TrackCount()` once, at `Load`, and N is its answer, kept for the whole session: the answer is the number of
tracks the module may pick from, numbered 1 to N from the host's first audio track, and it does not change during a run
(`kit:interfaces/presentation.h`, `MusicCalls`, and `kit:docs/presentation-interface.md`, section 4, "`music`"). The gate's
host answers 16 in a session that starts at the menus (`PresentationLoad.map` empty), the number of tracks the stored music
page and picks show (the frontend spec's 4.D.2; section 7, example 1). A session that starts in a match has no tracks: the
host answers 0 for the whole of it, its matches started later from the menus included, and the gate's host answers 0 there
(the same places; the stored music page of `ui-options-music-page` shows `NO DISC`, the frontend spec's 4.D.5, and no stored
session that starts in a match asks for a track or draws for a pick). Such a session therefore asks for no track for its
whole length.

With N 0 the player asks for no track and draws nothing (section 4.4); it still tells the host its category (section 4.3).

### 4.3 A change of category

A change to category c, with o the player's category before it:

1. When c equals o: nothing (no call, no change). When c is outside 0 to 4 (a category from a console line, section 4.12):
   nothing either (the kit: the module drops it).
2. Otherwise the module decides `fade` and what follows by this table, where "faded" means that the player's order is 4 or
   c is 2 or 3:

   | Case | `fade` | After the call |
   | --- | --- | --- |
   | not faded | 0 | nothing more: the host changes nothing it plays (see "The two pick-at-once cases" below) |
   | faded, o is 4 | 0 | a fade in progress := no; the pick (section 4.4) at once |
   | faded, o is not 4, a fade in progress | 0 | a fade in progress := no; the pick at once (the module's earlier fade has not ended) |
   | faded, o is not 4, no fade in progress | 1 | a fade in progress := yes; the pick comes with the fade's end (section 4.9) |

   The module calls `SetCategory(c, fade)`, sets the player's category to c, and then does what the row says. The two rows
   with `fade` 0 and a pick at once are the kit's two cases where 3.1c starts no fade (`kit:docs/presentation-interface.md`,
   section 4, "`music`"; `kit:interfaces/presentation.h`, `SetCategory`). A fade in progress lasts from the call with `fade` 1
   to the `PRESENTATION_INPUT_TRACK_END` that ends it, the gap after a fade to category 0 included: the kit treats the fade
   and its gap as one span, so a change anywhere in it is one made during the fade (the same section, "When a fade ends"). It ends earlier,
   with no input, at a change that takes one of the two rows with `fade` 0 and a pick at once, and at a stop (section 4.5:
   a `StopMusic`, or a pick in which 3.1c stops its track: section 4.4, step 2, and step 5 when it finds no track of the
   category, the only such picks with the orders 1 to 4), which end the module's fade as the kit says (`kit:docs/presentation-interface.md`, section 4, "When a fade ends"). A `StopMusic` ends the
   host's fade or gap too, and no input follows it (`kit:interfaces/presentation.h`, `StopMusic`). A change with `fade` 0
   does not end the host's fade, so the host's fade or gap may run on; a later change then asks for a new fade (`fade` 1)
   while it runs, and the host drops the earlier one and sends only the new fade's end (the same section;
   `specs/host-display.md`, 4.8, the `SetCategory(category, 1)` row). Every host sends the end of each fade it is asked for,
   the gate's host on its frame clock (`kit:docs/presentation-gate.md`, "The music's fades"), and the module ends its fade
   at that input (section 4.9).

   **The two pick-at-once cases.** The kit gives them as the exceptions to its rule for when `fade` is 1: where 3.1c would fade
   but the old category is 4 or the module's earlier fade is in progress, `fade` is 0 and the module picks the next track at
   once, and in every other case `fade` is 0 and the host changes nothing it plays (`kit:interfaces/presentation.h`, `SetCategory`;
   `kit:docs/presentation-interface.md`, section 4, "`music`"). So a change to category 0 or 1 with the order 1, 2 or 3 is "not
   faded" whatever the old category or the fade, and it makes no pick of its own. Unrecorded: every stored change has the
   order 4. A load picks by its own rule (section 4.6).

   **What the stored changes take.** The module follows the kit's rule for `fade` (the same section): `fade` 1 when
   the player's order is 4 or the new category is 2 or 3, except that `fade` is 0 and the pick comes at once when the old
   category is 4 or the module's earlier fade has not ended; in every other case `fade` is 0 and nothing more is done (the
   table above, and `kit:docs/presentation-interface.md`, section 4, "`music`"). So a change of the battle's mood, and a change to 4 from 0 or from 1 (a
   match that ends in the busy mood), give `fade` 1 with the player's order 4 when no fade is in progress (with the order 1, 2 or 3 they give `fade` 0 and nothing more).
   The sound log holds each request's `fade` in the `volume` field of its `music_category` line (`kit:docs/sound-log.md`, "Kinds"), and
   the recordings hold the gate host's end of each fade: at the frame 38 frames after the frame of the call, and 159 frames
   after one to category 0, as the last input of that frame (`kit:docs/presentation-gate.md`, "The music's fades"). The
   rule above reproduces all 35 stored `music_category` lines of the 15 logs that hold them, 27 with `fade` 1 and 8 with `fade` 0
   (scripted over the v249 export; the data is the same in v248). Each of the 11 stored mood changes finds its earlier fade ended, since the end came 38 or 159
   frames after it and the next change is more than 2000 frames later, so each takes the last row with `fade` 1: for example
   `long-great-divide-2p` changes at 29874 (1), 35104 (0), 37609 (1), 41867 (0), 44560 (1) and 50384 (0), each with `fade` 1, and its ends come at
   frames 29912, 35263, 37647, 42026, 44598 and 50543. The menus' changes: the main menu's opening changes the category from 0 to 4 with `fade` 1 (frame 3), its end comes
   at frame 41, and the match's load, from 4 to 0, gives `fade` 0 and the pick at once. A match's end in the menus' session (`frontend-endgame` frame 306,
   `frontend-endmission` frame 193) changes the category from 0 to 4 with `fade` 1, and its end comes 38 frames later.

   Two differences from 3.1c follow from the kit's one input for a fade and its gap; the same kit section states both,
   and they are Unrecorded, as no stored run changes the category in a fade's gap or ends the module's fade early while
   the host's fade runs on. A host fade that runs on after a change with `fade` 0 ended the module's fade still sends its
   end, which the module takes as a track's end (section 4.9), where 3.1c, having ended its fade, makes no pick for it.
   And a change in the gap after a fade to category 0 gives `fade` 1 in 3.1c, which starts a new fade there, where the
   module's one span gives `fade` 0 and the pick at once.

`frontend-skirmish`: the main menu's opening changes the category from 0 to 4 (frame 3: `SetCategory(4, 1)`, the order being
4 and o 0; a fade in progress from then on, until the host's end at frame 41), and the match's load from 4 to 0 (frame
277: `SetCategory(0, 0)` and the pick at once, o being 4).

### 4.4 The pick

The pick chooses the next track. In order:

1. N is 0: nothing.
2. The category is 4: a stop (section 4.5), and nothing more.
3. The play state is paused: nothing.
4. The category is 0 or 1 and the player's order is 1, 2 or 3:

   | Order | What happens |
   | --- | --- |
   | 1, play all | `Playing()`; when it answers 1, nothing more. Otherwise the track after the current one is played (section 4.5), track 1 when the current track is below 1; the current track is then that track, or 1 when that track is above N (quirk Q1: after track N the pick asks for no track, and the pick after it asks for track 2) |
   | 2, random | `Playing()`; when it answers 1, nothing more. Otherwise one draw d from the view stream (section 5), and track (d mod N) + 1 is played |
   | 3, repeat | `Playing()`; when it answers 0, or the current track differs from the locked track: the locked track becomes 1 when it is 0, and the locked track is played |

5. Otherwise (the player's order is 4, or the category is 2 or 3): one draw d from the view stream, whatever `Playing()`
   answers, and r := d & 15, an r of 0 taken as 1. When `Playing()` answers 1 and the category table holds the player's
   category for the current track, nothing more. Otherwise, with k the number of tracks 1 to N whose entry in the category
   table is the player's category: when k is 0, a stop (section 4.5); else (**the walk**) the track played is the ((r − 1) mod k + 1)-th track that has the category,
   counting from the track after the current one up to N, then from 1 up to the current track itself, which counts last. So with r 1 the walk plays the first
   track after the current one that has the category.

Between picks the current track is 1 to N whenever N is above 0: a stop sets it to 1, and play all's track N + 1 is the
current track only within the pick that plays it, which sets it back to 1 before it ends (step 4; quirk Q1; `kit:docs/presentation-interface.md`, section 4, "`music`", "Play all's track after the last"). So no walk and
no lookup of the category table starts from track N + 1.

In every case that reaches step 4 or 5, the play state is playing at the end of the pick: the exits with "nothing more"
included, and after a stop included (quirk Q2). Only the pick of step 2 leaves the player stopped; steps 1 and 3 leave its
play state as it was. This is the kit's list of what each pick leaves the player doing, for the orders 1 to 4 (`kit:docs/presentation-interface.md`, section 4, "`music`", "Stops, pauses and the volume"). The player's order is 1 to 4 for the whole session: it starts at 4, and only `TRACKMODE`, `UNDO`
and the panel's `CANCEL` set it, each to 1 to 4 (section 4.7). The kit's other cases, the order off (0), whose pick in
category 0 or 1 asks for nothing and leaves the player stopped, and an order of 5 or more, whose pick in category 0 or 1
asks for nothing and leaves it playing, come only from 3.1c's saved settings, which the interface does not carry (the same
paragraph); a module that never keeps saved settings of its own meets neither, and this spec does not cover them, nor does any stored run.

The player's switch changes nothing of the pick but its play requests. With the switch off the pick runs as above: the draw
is made, so the number of draws does not depend on the switch (the frontend spec's 4.A.6.4); play all's current track goes
up, and comes back to 1 after N; repeat's locked track 0 becomes 1; a stop is a stop; and the play state is playing at the
end. Only "track k is played" does nothing (section 4.5, its first row): no call, and the current track is not set to k.

The branch that keeps a playing track depends on the host: the gate's host always answers `Playing()` 0, and the native
host stops a faded track, so after a fade it answers 0 there too (`specs/host-display.md`, 4.8, "The fade"); a host that
lets a faded track play on would answer 1. Hosts may differ here, and only the gate's answers are judged.

### 4.5 Playing a track, a stop, a pause, a selection

**Playing track k:**

| Case | What happens |
| --- | --- |
| the player's switch is off | nothing: no call, and neither the play state nor the current track changes (a pick that plays track k still makes its own changes, and ends with the play state playing, section 4.4) |
| k is 0 | the play state := playing; the pick (section 4.4) |
| k is above N (play all's track N + 1, quirk Q1) | the play state := playing; the current track := k; no call, where 3.1c asks for the track (`kit:docs/presentation-interface.md`, section 4, "`music`", "Play all's track after the last") |
| `Playing()` answers 1 and k is the current track | the play state := playing; nothing more |
| otherwise | the play state := playing; `PlayTrack(k)`; the current track := k |

The gate's host answers `Playing()` 0, so a track 1 to N played with the switch on is always asked for (`kit:docs/sound-log.md`: a request for
the track that already plays is not logged). Two plays of the same track in a row are therefore two `PlayTrack` calls and two
`music_track` lines: the module decides by the row above whether to call, and the core writes a line for every call
(`specs/engine-play.md`, 4.10), so neither drops a repeat (Unrecorded: no stored log has the same track twice in a row). With a host whose `Playing()` answers 1 and k the current track, the row "`Playing()` answers 1 and k is the current track" makes no call, so no line is written, which is the kit's rule that a request for the track that already plays is not logged.

**A stop:** the current track := 1 when N is above 0, else 0; the play state := stopped; a fade in progress := no. Where
sections 4.6 and 4.7 say that a stop is asked for (a match's end, a leave, the music page's close in the menus, `CDSTOP`,
`NOTRAK` turned off), the module first calls `StopMusic()`, whatever N, the player's switch and the play state are
(`ui-options-music-page` asks for it with N 0, section 7, example 6); the stops inside a pick (section 4.4, steps 2 and
5) make no call (`kit:docs/presentation-interface.md`, section 4, "`music`", "Stops, pauses and the volume": the stops 3.1c's player makes inside a pick are not requests, since the sound log records none, and the one in category 4 follows the host's fade).

**A pause and a resume** (the in-match options menu, section 4.6): when the player's switch is off, or the play state is
stopped, nothing; otherwise a pause calls `PauseMusic()` and sets the play state to paused, and a resume calls
`ResumeMusic()` and sets it to playing (`kit:docs/presentation-interface.md`, section 4, "`music`", "Stops, pauses and the volume"). (Unrecorded: every stored opening of the in-match options menu finds the
play state stopped, section 7, example 6.)

**A selection of track k** (the music page's disc buttons, section 4.7) gives back the selected track: when N is 0 it gives 0
and changes nothing; otherwise k := k mod N when k is above N; when the play state is playing, track k is played and the
current track is given back; otherwise the current track := k and k is given back. When the play state is playing and the player's switch is off, the play of track k does nothing (the first row of the table above), so the current track given back is the one that stood before, which need not be k (Unrecorded: no stored run selects with N above 0).

**Setting the locked track to k:** the locked track := k when k is not above N; otherwise nothing.

### 4.6 What changes the category and what picks

| Occasion | Requests and changes, in order | Where |
| --- | --- | --- |
| **The session starts** | `SetMusicVolume` with the options' music volume, 32 at the start of every run (the frontend spec's 4.D.2; `kit:docs/presentation-interface.md`, section 4, "`music`", "Stops, pauses and the volume": 32 in a run with no saved settings, and the module keeps none) | first of all, in frame 1, before any other request: every one of the 171 stored logs starts with `0 music_volume 32`, and frame 1 of every recording counts it |
| **The main menu opens** (every opening) | after the opening's `Loop` of "BGM" (the sound spec's 4.8, "When the menus start"; the frontend spec's 4.A.3.1): a change of category to 4 | in the frame of the `Loop`: frame 3 of a session that starts at the menus holds `loop BGM`, then `music_category 4` (`frontend-skirmish`, `frontend-endgame`, `frontend-cc-mission`, `frontend-endmission`, `frontend-menu-settings`, `frontend-still-mouse`); a later opening finds the category 4 already and asks nothing (`frontend-endgame` frame 424, `frontend-endmission` frame 397, `ui-exit-to-menu` frame 41: `loop BGM` only) |
| **The match loads** | a change of category to 0; then `Playing()`, and when it answers 0, the pick | first in the frame after the frame whose `matchEvent` is `PRESENTATION_MATCH_LOADED` (frame 277 of `frontend-skirmish`, where frame 276 has the event; frame 164 of `frontend-endmission`, frame 262 of `frontend-cc-mission`, frame 835 of `frontend-menu-settings`, whose frame 834 has the event). In a session that starts in a match the category is 0 already and N is 0: nothing |
| **The match ends by play** | a stop with `StopMusic`; then a change of category to 4 | first in the frame after the frame whose `matchEvent` is `PRESENTATION_MATCH_ENDED` (Unrecorded in the multiplayer rules' game type, whose removal can come in a later frame, section 4.8): `frontend-endgame` frame 306 (`music_stop`, `music_category 4`, then `MessageArrived`), `frontend-endmission` frame 193, `view-victory`, `view-defeat` and `endgame-army` frame 34. A session without `after_end` exits at the end of the tick that ends the match, before any frame says `PRESENTATION_MATCH_ENDED`, and its end-of-game screen is never reached (`kit:docs/scenario-format.md`, section 2, "The end"), so the module sees no end and makes no request there. Stored (scripted over the 171): 20 runs without `after_end`, none started from a saved game or at the menus, have a trace shorter than their `ticks`, and 18 of them hold no `music_stop` or `music_category` line (the 18: `allied-victory`, `commander-death`, `console-ilose`, `console-iwin`, `mission-build-unit`, `mission-capture`, `mission-defeat`, `mission-defeat-all-units`, `mission-defeat-of-type`, `mission-defeat-passes-x`, `mission-kill-mobile`, `mission-kill-of-type`, `mission-passes-x`, `mission-passes-z`, `mission-radius`, `mission-timer`, `mission-victory` and `ui-watch-prompt`, which ends at the watch prompt's leave choice, tick 382; the other two, `ui-dialogs` and `ui-exit-to-menu`, end through the exit question's `Yes`, row below); the 13 non-empty `tail` rows hold 20 requests, every one a `play` and none a music request. The five runs with `after_end` that end by play are the ones listed in this row. Unrecorded: a match end with its end-of-game screen in a run that has no `after_end` (the request, which only a run with `after_end` shows) |
| **The exit question's `Yes`**, either intent (the interface spec's 4.8.4) | right after its `EXIT` sound: a change of category to 4; then a stop with `StopMusic`, in the same frame with the main-menu intent; with the desktop intent `Frame` returns 1 in that frame (the interface spec's 4.8.4) and the module makes the stop at `Shutdown`, after the last frame, where 3.1c makes it after its own last frame (Decision: the kit lists a quit among the ends that stop the music, `kit:docs/presentation-interface.md`, section 4, "`music`", "Stops, pauses and the volume", and a request in that frame would be counted there). The sound log's order is then `music_stop`, followed by the removal's `MessageArrived`, `xplomed2` and `MessageArrived`, the four lines of the stored tail of `ui-dialogs` (`kit:docs/presentation-gate.md`, "Known gaps of the recording"): a core calls `Shutdown` before it writes the removal's sounds (`specs/engine-play.md`, 4.1, step 6, and 4.10), and the gate leaves the four out of its comparison, so the order is the reference's and no check judges it | in the frame of the click: `ui-exit-to-menu` frame 38 (`EXIT`, `music_category 4`, `music_stop`, `xplomed2`, `MessageArrived`, `MessageArrived`), `ui-dialogs` frame 124 (`EXIT`, `music_category 4`; its `music_stop` is the first request after its last frame, which the gate does not compare: `kit:docs/presentation-gate.md`, "Known gaps of the recording") |
| **The restart dialog's restart** (the interface spec's 4.8.4) | nothing (Decision: the kit lists a restart among the ends that stop the music, `kit:docs/presentation-interface.md`, section 4, "`music`", "Stops, pauses and the volume", and this row departs from the kit's text, the one place where the module's stops differ from that list, because the interface has no call that restarts a match): the module never restarts a match, since the interface has no call that restarts one (the interface spec's 4.8.4: `RESTART` plays `OPTIONS` and closes the dialog, and the match goes on), so it makes no request, no `StopMusic` included, and the sampler goes on sampling the running match (section 4.8) | Unrecorded: no stored run clicks `RESTART` (the interface spec's 4.8.4). `ui-restart-dialog` opens the dialog and closes it with `CANCEL`, and its sound log holds no music line besides the session's `music_volume 32` of frame 1 |
| **The end-of-game screens close to the menus** (the frontend spec's 4.F) | a change of category to 4 (the category is 4 already after a match, so nothing is asked) | |
| **The mood sampler** (section 4.8) | a change of category to its new mood | after the frame's controls, before its sim events (section 4.1, step 4) |
| **The in-match options menu opens, and closes** (the interface spec's 4.8.2, `ARMOPT.GUI`) | a pause at the opening; a resume at its close (section 4.5: `PauseMusic` and `ResumeMusic` while the player's switch is on and the play state is not stopped) | at the menu's opening and close: `ui-options-music-page` frames 7 and 97 (section 7, example 6), where with N 0 both do nothing; with a track playing, Unrecorded |
| **A mood change while the in-match options menu is open** | the change of category of section 4.3 as at any other time (its `music_category` line, and `fade` by the table there); a pick it brings at once, or with its fade's end, does nothing while the play state is paused (section 4.4, step 3), and the resume picks nothing of its own | at the sampler's place (section 4.1, step 4). Stored frames sample while the menu is open, with no mood change (scripted over the 164 recordings that start in a match: a stretch is a maximal run of frames of steps 0 after frame 3 (frames 1 to 3 have steps 0 and no sample) and before the match's end, which holds the in-match options menu and the other dialogs that stop the game; there are 36 stretches in 23 runs, and, counting each stretch from the frame before it to the frame after it, 13 of them hold no sample (for example `screen-options-1024` frames 9 to 31 and `ui-options-music-page` frames 165 to 179) and the other 23, in 15 runs, hold at least one (`ui-options-music-page` frames 100 to 126 hold the sample of frame 127, the frame after them); none of the 23 has a mood change; `ui-options-music-page` has the menu open from frame 7 to 97 and samples at frames 33, 64 and 95). Unrecorded: a mood change made while the menu is open |
| **A saved game loaded from inside a match** | nothing: the in-match options menu's `LOADGAME` opens the load screen (the interface spec's 4.8.2, in the matches where that spec offers it; the frontend spec's 4.G.8), but the interface has no save or load slot (`kit:docs/presentation-interface.md`, section 2), so the module never sees such a load and asks for nothing, no `StopMusic` included | (Unrecorded) |
| **The frontend's options panel and its music page** | section 4.7 | |
| **A track's end, or a fade's** | section 4.9 | |

The match's end and the leave make the same two changes in opposite orders, and the order decides whether a fade is in
progress afterwards (section 4.3): after a match's end the change to 4 comes after the stop, so with the player's order 4 it
starts a fade, and the host's `PRESENTATION_INPUT_TRACK_END` then brings a pick, which in category 4 is a stop (section 4.9);
after a leave the stop comes last: it clears the fade in progress, and its `StopMusic` ends the host's fade, so no
input follows (`kit:interfaces/presentation.h`, `StopMusic`).

`StartMatch` itself changes nothing of the music: the category stays 4 until the load.

### 4.7 The options panel and the music page

The frontend spec's 4.D.5 and 4.D.6 own the page, its gadgets, its sounds and what it shows. They name two copies of an
option: the option the page shows and what the picks and plays follow (section 3). These are the music part's effects of each control.
As in 3.1c, they come in the frame of the control, right after the
control's own sound and before its redraw: the pick of `UNDO` and `RESTORE` comes before the page is closed and opened
again, and the selection of `CDNEXT`, `CDPREV` and `CDSTOP` and the order change of `TRACKMODE` come before the page's
track display is drawn again; a `music_track` line of a control therefore follows the control's sound in the sound log.
A button of the panel that leaves the page (`PREV`, `CANCEL`, or the button of another page) closes the page first: the
close's effect (the last two rows) comes before that button's sound and its own effects, so the panel's `CANCEL` makes the
close's pick or stop, then plays `PREVIOUS`, then makes its own effects (in a match in the one frame,
`ui-options-music-page` frame 158; in the menus the close is in the frame of `CANCEL`'s release and the sound and the
effects in the next, `frontend-menu-settings` frames 257 and 258, the frontend spec's 4.D.3). (Unrecorded with a track: in the menus every pick
is a stop and asks for nothing, and the stored matches that click the page, `ui-options-music-page`,
`screen-options-1024` and `screen-options-1600`, have N 0, so no control there asks for a track: section 7, example 6.)
The backup that `UNDO` and the panel's `CANCEL` read is the options panel's, taken when the panel opened (the frontend
spec's 4.D.2, "The backup", and 4.D.3, the panel's opening, step 6), not one of the page's own.

| Control | Effects on the player |
| --- | --- |
| the page's track display | each time the page writes its track number and category (its opening, its update when it takes the current track as the selected track, and the controls below that redraw them; the frontend spec's 4.D.5, "The selected track and what the page shows"), with the option "play order" 3: the locked track is set (section 4.5) to the selected track |
| `NOTRAK` | the player's switch := the option "CD music"; when it is now off, a stop with `StopMusic`. Turning it on asks for nothing |
| `TRACKMODE` | the player's order := the option "play order" (its stage plus 1) |
| `TRACKTYPE` | the category table's entry for the selected track (the frontend spec's 4.D.5); no request |
| `CDPLAY` | the selected track is played (section 4.5; with the selected track 0, the pick) |
| `CDNEXT` | the selected track goes up by 1, becoming 1 when it is above N; then it becomes the result of a selection of it (section 4.5) |
| `CDPREV` | the selected track goes down by 1, becoming N when it is below 1; then it becomes the result of a selection of it |
| `CDSTOP` | a stop with `StopMusic`; then the selected track becomes the result of a selection of track 1 |
| music page `UNDO` | in this order: the category table from the panel's backup, shifted one place (the frontend spec's D-Q4): tracks 1 to N only are written, track i taking the backup's entry for track i − 1, so from the backup's track 0 upward, and nothing at all is written when N is 0 (Decision: an entry above N is never read, since no pick names a track above N and the page shows none but track 1 with N 0, whose entry no stored run shows after an `UNDO`, so which of them `UNDO` writes is not observable); the player's order := the backup's play order; when the option "CD music" differs from the backup's, the pick; the option "CD music" := the backup's; the locked track := the backup's (set as section 4.5 says); last, `SetMusicVolume` with the music volume, which `UNDO` set to the backup's (the frontend spec's 4.D.6). With a restored play order 3, the pick compares against the locked track as it was before the restore. The player's switch is not changed, though the option "CD music" is (quirk Q3) |
| music page `RESTORE` | the music volume := 32 (the frontend spec's 4.D.6); when the option "CD music" is off it becomes on and the pick follows; then `SetMusicVolume(32)`. The player's order and the player's switch are not changed (quirk Q3) |
| panel `CANCEL` | as music page `UNDO`, for the music options, with three `SetMusicVolume` calls: the first before it restores any option, with the music volume as it stands; the second where `UNDO` makes its one; the third last, after the visual options are restored (the frontend spec's 4.D.6), with the same volume |
| the page's close, in the menus | a stop with `StopMusic` (quirk Q4) |
| the page's close, in a match | the pick |

Every close of the page has the effect of the last two rows: a button of the panel that leaves it, and the close and
reopening of `UNDO` and `RESTORE` (after their own effects), so `UNDO` and `RESTORE` in a match can make two picks.

In a session that starts in a match N is 0, so none of these asks for a track or draws (their `StopMusic` and
`SetMusicVolume` calls are made all the same): `ui-options-music-page` clicks
every control of the page there, and `screen-options-1024` and `screen-options-1600` open the page and leave it for the
visual page (section 7, example 6). In the menus the category is 4, so every pick there is a stop and draws nothing. No
stored scenario clicks `NOTRAK`, `CDPLAY`, `CDNEXT`, `CDPREV` or `CDSTOP` with N above 0 (Unrecorded). `frontend-menu-settings` clicks `TRACKTYPE` (track 1 becomes 1, Battle), `TRACKMODE`, `UNDO`, `RESTORE` and
the panel's `CANCEL` (the frontend spec's example D.3), which leave the player's order 4 and track 1 at category 1 for its
match (section 7, example 1).

**The music volume** (since 1.19). The module calls `SetMusicVolume` with the options' music volume (0 to 64, the
frontend spec's 4.D.2), at the session's start (section 4.6) and each time the options apply their volumes, as 3.1c does (`kit:docs/presentation-interface.md`, section 4, "`music`", "Stops, pauses and the volume"); a
call that repeats the volume is still made. The occasions, in the menus and in a match alike (the frontend spec's 4.D.5 and
4.D.6 give the controls and their values):

| Occasion | Calls |
| --- | --- |
| the change rule of the slider `GAMMA` (brightness), `FXVOL` (effects volume) or `MUSICVOL` (music volume), each time it runs: a move of its knob, and the run of each slider's change rule at the sound page's opening, which is `FXVOL`'s | one, after the rule sets its option |
| sound page `UNDO` and `RESTORE` | one with the values they set, then one more when the page opens again (its `FXVOL` rule): two |
| music page `UNDO` and `RESTORE` | one, as the table above places it |
| visual page `UNDO` and `RESTORE` | one; the visual page's opening runs no change rule |
| panel `CANCEL` | three, as the table above places them |

The speed page and the visual page's opening make none. A page button's calls come before the `OPTIONS` that the reopened
page plays (the frontend spec's 4.D.6).

**What the stored logs show.** Every stored `music_volume` and `music_stop` line is one of these calls or a stop of section
4.6, and the rules ask for no other: the 171 stored sound logs hold 215 `music_volume` lines, each 32 but five lines of 5 in
`ui-options-music-page`, and 16 `music_stop` lines in 10 logs, and each line is counted in the frame of the recording's
`scopes.txt` named here:

- every log: frame 1, the session's start, `music_volume 32` (171 lines; section 4.6);
- `ui-options-music-page` (in a match, so the page's closes make no call): frame 19, `NOTRAK` off (`music_stop`); 39, the
  `MUSICVOL` bar (5); 76, `CDSTOP` (`music_stop`); 80, `UNDO` (32, the backup's); 88, the bar (5); 111, `NOTRAK` off
  (`music_stop`); 115, `UNDO` (5, the backup the second visit's panel took); 119, `RESTORE` (32); 149, the bar (5); 154,
  `NOTRAK` off (`music_stop`); 158, `CANCEL` (5, then 32 and 32; section 7, example 6);
- `ui-options-sound-pages`: the sound page's openings, frames 15, 89, 119 and 178 (one each); the `FXVOL` bar, frames 48, 65
  and 132 (one each); `UNDO`, frames 57 and 98, and `RESTORE`, frame 102 (two each); `CANCEL`, frame 137 (three);
- `ui-options-visual-restore`: `UNDO`, frames 60 and 119, and `RESTORE`, frames 68 and 165 (one each); `CANCEL`, frame 127
  (three); `view-picture-again` and `view-shadow-again`: the visual page's `UNDO`, frame 42; `ui-score-panel`: `CANCEL`,
  frame 294 (three); `screen-options-1024` and `screen-options-1600`: the sound page's opening, frame 15;
- `frontend-menu-settings` (in the menus): frame 199, `UNDO` (32, then the close's `music_stop`); 215, `RESTORE` (32, then
  `music_stop`); 257, the release of `CANCEL`, which closes the page (`music_stop`); 258, `CANCEL`'s `PREVIOUS`, then 32
  three times;
- the match's end and the leave: `endgame-army`, `view-victory` and `view-defeat` frame 34, `frontend-endgame` frame 306,
  `frontend-endmission` frame 193 and `ui-exit-to-menu` frame 38 (`music_stop`, section 4.6), and `ui-dialogs`, whose
  `music_stop` comes after its last frame (section 4.6);
- `frontend-console-music`: frame 475, `cdstop` (`music_stop`), and frame 825, `musicmode 2` and `cdstop` (`music_category 2`, then `music_stop`; section 4.12, example 7).

### 4.8 The busy and calm moods

The kit states the rule that turns the category to 1 (busy) or 0 (calm), as 3.1c does (`kit:docs/presentation-interface.md`, section 4, "`music`",
"The battle's mood"; the pointers to it are the `frameTime` row of its section 2, its section 4, "`interface`" and "`music`", `kit:interfaces/presentation.h`,
`PresentationFrameInput`, `frameTime`, `kit:docs/presentation-gate.md`, "The known gaps of the view", the rows `bits_2a44` and `flags_38d75`, and
`kit:docs/scenario-format.md`, "The music's mood"). This section states it in this spec's words, with where the module takes each part in a frame.
Five values last the whole session: the music clock's reading at the last sample (0 at the session's start), the sample count (0), the last
mood (neither 0 nor 1 at the session's start), the meter's 30 amounts and which of them is the current one. Only the meter is reset, at each match's load;
the other three keep their values across matches (section 3).

**The music clock** counts thirtieths of a second in unsigned 32 bits. At frame f (counted from 1, with or without a view), while every frame of the session up to f has had `frameTime` 0,
it reads T(f) = floor(33 × (f − 1) × 30 / 1000), the frame clock of the interface's three timers (the frontend spec's 4.B.1; `kit:docs/display-log.md`, the paragraph on the three timers of the interface): 0 at frame 1, 31 at
frame 33, 990 at frame 1001. Every test-mode frame has `frameTime` 0 (`kit:interfaces/presentation.h`, `PresentationFrameInput`), so that is its reading in every frame of a test-mode run.
From the session's first frame with `frameTime` above 0, each frame reads the clock's reading at the frame before (0 for the session's first frame) plus its own `frameTime`, so a live session's clock
moves with the host's clock as the `frameTime` row gives it, at any frame rate, the frame time of each match's first battle frame and of the frame after a screenshot included, which the scroll
does not take (`kit:docs/presentation-interface.md`, section 4, "`interface`"; `specs/presentation-battle.md`, 4.E.6, "Edge and arrow scrolling"). The module cannot tell a test-mode frame from a live frame of 0 clock units (thirtieths of a second), which is why the frame clock
gives way at the first frame with time. 3.1c reads its raw clock in thirtieths of a second, which counts the loads and the screenshots; only how far a clock has moved since the last sample matters (below), and in a live session both clocks have passed 30 before its first match can sample, so the two sample at the same moments; a test-mode run's 3.1c reads the frame clock. Unrecorded: the live clock (no stored frame has a `frameTime` above 0; the kit says so too).

**The frames that sample.** A frame can sample from the frame after the one in which a match is started to the last frame before the match's units are removed (`kit:docs/presentation-interface.md`,
section 2, "The match's end"), and no other frame can. A match the module starts is started in the frame of its accepted `StartMatch` call (`frontend-skirmish`: frame 273, `specs/engine-play.md`, section 7), so the first
frame that can sample is the next one, the first frame drawn after the load, whose view is null (frame 274), and the frames between it and the match's first view can sample too (in `frontend-skirmish` frame 274 is the first frame that can sample and frame 275 is the frame before the first view in 276).
A session that begins in a match can sample from its first frame. The last frame that can sample is the frame before the one that holds the removal's events (the first frame after the `PRESENTATION_MATCH_ENDED` frame whose `steps` is 0 and whose
`view` is null, which in game types 1 and 2 is the next frame): in game types 1 and 2 the last frame that can sample is the frame with `PRESENTATION_MATCH_ENDED` itself, and in the multiplayer rules' game type (`kit:docs/sim-events.md`, Terms) it can be a later one (Unrecorded: no stored run has that game type with `after_end`, so the frames of its end are not judged). After a leave no frame can sample, the frame
of the `LeaveMatch` call included: the frame of the exit question's `Yes` with the main-menu intent, which is the frame of the `LeaveMatch` call, takes no sample, since the leave comes before the sampler (section 4.1, step 4; Unrecorded: the two stored leave frames, `ui-exit-to-menu` frame 38 and `ui-dialogs` frame 124, fall between samples). With the desktop intent no `LeaveMatch` is made (section 4.6, row "The exit question's `Yes`") and the kit says nothing of that frame's sample: Unrecorded, no stored run has the desktop intent, and the frame is sampled as the sampler's place in the frame order says. A leave by the window's close request
(`PRESENTATION_INPUT_CLOSE`) ends the sampling only through the exit question's `Yes`: the request opens the question with the desktop intent and changes nothing of the music or the sampling, and `No` closes it with the match and its sampling going on (the interface spec's 4.8.4;
Unrecorded: no test-mode run delivers a close request). The module never restarts a match (section 4.6, row "The restart dialog's restart"), so after a click on the restart dialog's `RESTART` the match goes on and is sampled as in any other frame. 3.1c samples while a match has been started (from its menus, or by its restart or its load of a saved game, which start the next match in the pass that ends the last, so its sampling goes on through them)
and is not loading, by two flags the view does not carry (`kit:docs/presentation-gate.md`, "The known gaps of the view", the rows `bits_2a44` and `flags_38d75`: the module samples from the frame after a match's start to the last frame before its units are removed instead; a match's load runs between two of the module's frames, so no frame falls inside it). The module applies this to a skirmish, a campaign mission and a multiplayer match alike (this spec's inference: the kit's rule names no kind of match). The stored runs show it in skirmish matches that a scenario starts (the mood changes below); a campaign mission that a scenario starts asks for no mood (`mission-radius`, below).
Unrecorded: the frames between a menu start and the match's first view (in `frontend-skirmish` frame 274 takes the session's first sample, the clock having passed 30 in the menus, with the category still 4, so it counts and changes no mood (scripted over the seven recordings that start at the menus: the frames before the load's category change take one sample each, with the count 1, far below the 10 that either rule needs and the 60 that category 1 needs); frames 275 and 276, the first view, fall inside the 30 clock units after it, and the load changes the category in frame 277; scripted over the seven recordings that start at the menus, the samples a match the menus start takes run from 1 to 23 (23 in `frontend-console-music`, 10 in `frontend-skirmish`), none has a mood change, and each of the 13 samples of `frontend-console-music` above count 10, frames 587 to 963, finds total 0, recent 0 and one unit, so no category changes its result: a sample above count 10 can change the mood only in category 0 with total above 50 or recent above 30 (and the controller's unit count, in the view of the frame before, above 30), or in category 1 with the sample count above 60 (and total below 10, recent 0)), a campaign mission started from the menus (`frontend-cc-mission` and `frontend-endmission` hold one, with 4 and 2 samples, the sample count never above 10, so no stored run judges its mood), a multiplayer match started from the menus and a second match in one session. Four stored recordings start from a saved game (`load-camera`, `load-input`, `load-midgame` and `load-targets`) and sample like a session that begins in a match, with no mood change (scripted: 1, 1, 28 and 9 samples, the first at frame 33 in each; `load-midgame`'s 18 samples above count 10, frames 346 to 878, find total 0, recent 0 and a unit count of 4 for the controller); whether a saved game's load sets the mood sampler's five values is Unrecorded, since none of the four changes the mood and so none shows a last mood carried over.

**When it samples.** A frame that can sample takes a sample when the music clock reads more than the last sample's reading plus 30, both in unsigned 32 bits, and the sample makes the clock's reading the last sample's. The last sample's reading is 0 at the session's start, and
only a sample changes it, not a match's load or end. So a test-mode run that begins in a match takes its first sample at frame 33 (T(33) = 31 is the first reading above 0 + 30) and the next ones 31 or 32 frames apart, and the first match a session's menus start
samples at its first frame that can, since the clock has passed 30 in the menus. In the frame the sample is taken after the frame's controls and before its sim events (section 4.1, step 4), so a frame's events count toward the next sample.

**The meter.** Each `SIM_EVENT_CD_ACTIVITY` of a frame's events adds its argument 0 (1 for a hit, 5 for a kill: `kit:docs/sim-events.md`) to the meter's current amount, in every frame, whether it samples or not; a frame's events reach the module only when either of the event's players is the controller (`kit:docs/view.md`, "Messages"), so the events that count are those that involve the controller. A frame's events count after the frame's sample, toward the next one. Each match's load sets the 30 amounts to 0 and makes the first the current one, before the first frame drawn after the load, so
the load's own events, which come with that frame, count from 0 (for a session that begins in a match the load is before its first frame). The events of the frame whose `matchEvent` is `PRESENTATION_MATCH_ENDED` count toward the next sample: in game types 1 and 2 that frame is the last that can sample, so no sample of the match follows them and the next match starts from 0, and in the multiplayer rules' game type the frames after it that can sample take their samples with those events counted (Unrecorded: no stored run has that game type with `after_end`).

**A sample.**
1. The sample count := sample count + 1.
2. When the sample count is above 10: total := the sum of all 30 amounts, the current one included; recent := the sum of the five amounts that were current before the current one, the activity of the five intervals between the sixth-last sample and the last (the current amount counts in
   total, not in recent). m := the last mood, then:
   - when the module's category is 0, (total is above 50 or recent is above 30), and the `ViewPlayer.unitCount` of the player `PlayerView.controller` names in the view of the frame before (0 when that frame has no view) is above 30: m := 1;
   - otherwise, when the category is 1, total is below 10, recent is 0 and the sample count is above 60: m := 0.
   The category these read is the module's current one, whatever set it (a match's load, a console line or an earlier sample), so at 2, 3 or 4 no sample changes it. When m differs from the last mood: a change of category to m (section 4.3), the sample count := 0, the last mood := m.
3. In every sample, whatever the count, the next of the 30 amounts in order (the first again after the 30th) becomes the current one and is set to 0.
4. The last sample's reading := the clock's reading.

A match's load sets the category to 0 (section 4.6) but leaves the last mood as it was (quirk Q5): the mood is neither 0 nor 1 at the session's start, and after a match whose last mood was 1 no later match of the session turns busy unless a console line sets category 1 and a sample turns it calm
(Unrecorded: no stored session has a second match, so nothing judges the carry-over; the kit says so too).

The 171 stored recordings hold 11 mood changes, all in matches that begin in their scenario, and the rule gives exactly those and none in the other 168 (a sampler written from the kit's paragraph alone, over the 171 recordings, gives the 11 below). `long-great-divide-2p` changes the mood six times (`music_category` 1, 0, 1, 0, 1,
0 in frames 29874, 35104, 37609, 41867, 44560 and 50384), `long-greenhaven-8p` four times (frames 33538, 40489, 50040 and
52921) and `skirmish4-long` once (frame 21514, section 7, example 3); every other stored session asks for no mood. Five of
them cross the totals in the calm mood (total above 50 or recent above 30: four cross both, `edges-targeting-lead` only the total) and ask for nothing because the controller's unit count, in the view of the frame before, is 30 or fewer: `ai-react`,
`ai-squads`, `edges-targeting-lead`, `mission-radius` and `orders-guard-attacked` (`orders-guard-attacked` frame 346:
total 124, recent 77, 5 units), so the unit-count rule is shown by a recording. With N 0 a
mood change in a session that starts in a match asks for no track: only the `music_category` line is logged.

### 4.9 A track's end

A `PRESENTATION_INPUT_TRACK_END` (its `a` is not read):

| Case | What happens |
| --- | --- |
| a fade in progress | a fade in progress := no; the pick (the end of the fade and of the gap after a fade to category 0, which the host waits out before it sends the one input for both: `kit:interfaces/presentation.h`, `SetCategory` and `PRESENTATION_INPUT_TRACK_END`) |
| no fade in progress, the play state playing, and `Playing()` answers 0 | the pick (the kit's rule for an end that ends no fade, `kit:docs/presentation-interface.md`, section 4, "`music`", "Stops, pauses and the volume") |
| otherwise | nothing |

While the play state is paused, an end with a fade in progress takes the first row: the fade ends, and the pick does nothing (section 4.4, step 3), unless the category is 4, where the pick is a stop whatever the play state (step 2); an end with no fade in progress takes the last row, as the second needs the play state playing, so nothing happens.

**What the stored recordings hold.** The 171 recordings hold 21 of these inputs, all with `a` 0 and `b` 0: the gate host's end of a fade
(`kit:docs/presentation-recordings.md`, the frame record's inputs, kind 12; `kit:docs/presentation-gate.md`, "The music's fades"), at the
frame 38 frames after the frame of the `SetCategory` with `fade` 1 and 159 frames after one to category 0, the last input of
its frame, and dropped when a stop follows the fade in the same frame or later. All 21 find a fade in progress (the first
row). In a session with tracks every fade is to category 4 but one, so the pick is a stop and asks for nothing: frame 41 of each
session the menus start (`frontend-skirmish`, `frontend-endgame`, `frontend-endmission`, `frontend-cc-mission`,
`frontend-menu-settings`, `frontend-still-mouse` and `frontend-console-music`), frames 344 of `frontend-endgame` and 231 of
`frontend-endmission` (the match's end), and frame 613 of `frontend-console-music` (the console's change to 4 at frame 575); the
fade to category 2 at frame 825 of `frontend-console-music` is ended by the stop of its frame, and no end follows. The
other 11 ends are in the three sessions with no tracks (N 0) that change the mood (`long-great-divide-2p`, `long-greenhaven-8p` and
`skirmish4-long`), 38 frames after each change to category 1 and 159 after each to category 0, and the pick does nothing. No stored end finds no fade in progress, and no stored end makes a request,
so the two other rows, and the place of an end among a frame's requests, are Unrecorded. Where the input sits
among a frame's inputs is the kit's (last), and in which frame an end the host reports comes is the core's choice (Decision,
`specs/engine-play.md`, 4.12). The module takes the ends of a frame at one place, step 2 of section 4.1 when no fade is in
progress when step 1 has been made and step 7 when one is, one after the other in the order the frame lists them, each by
the table above with the state the one before it left: so of two ends in a frame with a fade in progress, the first ends
the fade and picks, and the second finds no fade and picks again only by the second row.

A track that ends during a fade brings two inputs on a host that reports both (the native host does, `specs/host-display.md`,
4.8, "The fade"): the track's end, which finds the fade in progress (the first row: the fade ends and the pick is made), and
later the fade's own end (at once when the pick's `PlayTrack` ended the fade at the host), which finds no fade in progress (the
second or third row). The kit's one input and the module's single fade state give the rule of the table. It differs from 3.1c's own picks in three ways (Unrecorded): 3.1c picks at a track's end only when its play state is playing
and `Playing()` answers 0, so a track that ends while the play state is stopped brings no pick there, where the first row picks;
its fade goes on after the pick at the track's end unless that pick was a stop; and its pick at the fade's end is made
whatever the play state and whatever `Playing()` answers before it outside category 4 (only a pause stops it there, section 4.4, step 3; in category 4 the pick is a stop, step 2).

### 4.10 The narration

`StartNarration(name)` asks the host to stream a narration file after its own short delay; the module asks nothing else for
it, and the frontend spec's `StopStream` requests (the briefing's `Start`, `PrevMenu` and `SHUTUP` to stage 0, its 4.B.6.4;
the glamour screen's key, its 4.F.6) also end the narration (`kit:docs/presentation-interface.md`, section 4, "`music`"). The
host logs only the file name without its directory (`kit:docs/sound-log.md`, "Kinds"), whole and in the case the path gives
it: the 32-character limit of the field `name` is a sound table's names', and a file from disk is logged by its file name,
extension included (the same page, "Format"; recorded: `narration Exp1ccn01.WAV`, example 2). The line is written at the
request, whether or not a file of that name opens later; its name is the text after the path's last `\` or `/` (`kit:docs/sound-log.md`, "Format", the `name` row).

**The name.** For the briefing, the mission's narration file of the frontend spec's 4.B.4.3 (the key `narration` of its
`GlobalHeader`); for the glamour screen, its glamour sound file (the key `glamoursound`). Both paths are built the same
way: `camps\briefs\`, then the key's value, with its extension replaced by `.WAV`. The value is the key's value as the files service's TDF reading gives it (`kit:docs/files-gate.md`, "The TDF reading": the looked-up value of a key found without regard to case; the reading's own trimming and treatment of a quoted value, which the gate fixes only through its stored files, `specs/files.md`), and the module adds no trimming or unquoting of its own. Languages are not specified: the stored data and the kit are English, and the
frontend spec states only the English forms, with no language directory and no key prefix (its 4.B.4, "Languages", and
U-B6, Unrecorded); the module builds those. The separator is `\`,
the one the files layer reads between directory names (`kit:docs/module-abi.md`, section 17, "What a search reads"). The directory is never observable in a stored output, and the log shows only the file name with its `.WAV` (section 2, kit gap 2). A key
that is empty or missing gives no file, and then nothing is asked. The glamour sound's path is built as the briefing's
(Unrecorded: the one recorded glamour screen's mission has no `glamoursound`).

The value's edge cases, none of them in a stored mission (Unrecorded), are these:

- **The extension.** What follows the last `.` of the whole path is replaced by `WAV`, whatever comes after that `.`, a
  `\` or `/` included; `/` is not a separator for this cut. So `a.b.c` gives `camps\briefs\a.b.WAV`, `arm01.` gives
  `camps\briefs\arm01.WAV`, `a.b\c` and `a.b/c` give `camps\briefs\a.WAV`, and a value with no `.` gets `.WAV` added
  (`arm01` gives `camps\briefs\arm01.WAV`). A value of only `.` gives `camps\briefs\.WAV`, which the module asks for
  (the line `narration .WAV`); an empty value is a key with no file (above).
- **A separator inside the value** that the cut leaves is passed on as the file gives it. A `\` names a directory below
  `camps\briefs\`. A `/` is an ordinary character of the name in an archive, where only `\` separates directory names
  (`kit:docs/module-abi.md`, section 17, "What a search reads"), so in an archive the path names a file of `camps\briefs\`
  whose name holds the `/`; on the disk what a `/` names is the host's listing and open. The module's request is the same
  either way: the path with the `/` as it stands. The sound log's name is then what follows the path's last `\` or `/` (`kit:docs/sound-log.md`, "Format", the `name` row).
- **A key whose file does not exist.** The module asks for the path all the same, and the line is logged; the host then
  streams nothing (`specs/host-display.md`, 4.8, "The narration").
- **A path the host refuses.** The host refuses a `StartNarration` path longer than 255 bytes, or with a byte outside 0x20
  to 0x7e (section 5); the 255 bytes count the whole path the module builds, `camps\briefs\` included, without its NUL.
  The 255 bytes are the kit's limit. For such a path the module makes no `StartNarration` call and the narration does not
  play (Decision); for any other path it asks with the whole path. A key's value is taken as at most 255 characters (Decision: no spec or kit text states the size of a localised key's value, and 255 is the limit that `specs/mission.md`, "File names", gives a path), and the path adds the 13 characters of `camps\briefs\` and, in place of the extension, the 4 of `.WAV`: a value whose part before its last `.` (the whole value with no `.`) has 239 characters or more builds a path over 255 bytes (256 bytes from 239 such characters). A value with no `.` builds one from 239 characters, so one of 239 to 255 characters does; a value with a `.` builds one only by the part before its last `.`, however long the value (a 250-character value whose only `.` is its sixth character builds 22 bytes). For such a path the module asks for nothing and the narration is silently dropped (Decision: the kit's limit, labelled above; no stored mission has such a value). A byte outside 0x20 to 0x7e in the built path gets the same: no request (a byte after the last `.` is cut with the extension and does not count). (Unrecorded: no stored mission has such a path.)

`frontend-endmission`'s first mission has `narration=arm01`, so the path is
`camps\briefs\arm01.WAV` and the line `narration arm01.WAV`; `frontend-cc-mission`'s has `narration=Exp1ccn01`, the line
`narration Exp1ccn01.WAV`.

**When.**

| Occasion | Request | Recorded |
| --- | --- | --- |
| the campaign briefing opens (the frontend spec's 4.B.6.2, step 7, in the opener's second frame), whether or not the mission has briefing text (the frontend spec's 4.B.7.1: with no text only the text's steps are left out; Unrecorded for a mission without briefing text, as every stored briefing has text) | `StartNarration` of the mission's narration file | `frontend-cc-mission` frame 208, `frontend-endmission` frame 98 (the briefing from the new game screen) and frame 326 (the briefing the end mission screen's `Start` opens, after a match), each the frame's only sound |
| `SHUTUP` is clicked and its stage is now 1 (the frontend spec's 4.B.6.4) | `StartNarration` of the mission's narration file, after `OPTIONS` and before `SMALLBUTTON` | Unrecorded |
| the glamour screen's first done frame (the frontend spec's 4.F.6, end state 6, step 1, where the glamour sound starts) | `StartNarration` of the mission's glamour sound file | Unrecorded: the one recorded glamour screen's mission has no `glamoursound` (`frontend-endmission`, frames 227 to 257, the glamour screen, ask nothing: its only narration line in those frames is the `stop_stream` of frame 257, example 2) |

The briefing dialog that the in-match options menu's `MISSION` opens in a campaign match (the interface spec's 4.8.2) asks
for no narration. That holds for every request of the table while a match is loaded, from the frame whose `matchEvent` is
`PRESENTATION_MATCH_LOADED` to the match's end or a leave; the frontend's briefings and the glamour screen are never in that
span.

### 4.11 What no stored data decides

The rules of this section run as stated where no stored scenario reaches them: a second match in one session (the kept
sampler fields, section 4.8, the current track after a stop), the music page's disc buttons and `NOTRAK` with N above 0 (the stored
matches click them with N 0, section 7, example 6), the play orders 1 to 3 at a pick, a pick with the category table changed in a session that starts in a match (N is 0 there), a `SHUTUP` click, a glamour
sound, the in-match briefing, the pause and resume with a track playing, a category change
during a fade in a session that starts at the menus, an end that finds no fade in progress or that ends a track, a console music command with a value outside the module's range or in a session that starts in a match, a live session's
`frameTime` and so its clock, the sampling of the frames between a menu start and the match's first view, the last frames that can sample in the multiplayer rules' game type, and a campaign mission or a multiplayer match started from the menus, and what a saved game's load sets of the mood sampler's five values (section 4.8).

### 4.12 The console's music commands

Since presentation 1.20 a console line `musicmode <n>`, `cdplay <n>` or `cdstop` reaches the module as an input event in the
frame that follows the tick the line ran at, as the other host events are (`kit:docs/presentation-recordings.md`, the input kinds 13 to 15; `kit:docs/commands.md`, section 4, and `kit:docs/scenario-format.md` say "the frame of the line", and `kit:docs/presentation-interface.md`, section 2, "the frame that follows the tick" for all seven host events, the three music commands included): the first frame drawn after the tick, whose own `tick` is the line's (`console 100 +cdplay 5` of `frontend-console-music` is in frame 375, tick 100, `steps` 1). `frontend-console-music`, the only recording with a music command, has `steps` 1 in all 698 frames after its match's load, so no stored run separates that frame from a later frame of the same tick (a frame with `steps` 0) or a tick that several frames follow (Unrecorded): `PRESENTATION_INPUT_MUSIC_MODE` (13), `PRESENTATION_INPUT_MUSIC_PLAY` (14) and
`PRESENTATION_INPUT_MUSIC_STOP` (15) (`kit:interfaces/presentation.h`; `kit:docs/commands.md`, section 4). `a` is the
line's value as `atoi` reads the word after the command, 0 when there is none, unchecked, and 0 for `cdstop`; `b` is 0. The
module's part is the kit's (`kit:docs/presentation-interface.md`, section 4, "The console's music commands"):

| Input | What the module does |
| --- | --- |
| `PRESENTATION_INPUT_MUSIC_MODE`, `a` | the change of category to `a` (section 4.3): nothing when `a` equals the player's category, and nothing, with no request, when `a` is outside 0 to 4 |
| `PRESENTATION_INPUT_MUSIC_PLAY`, `a` | with the player's switch off (section 4.5): nothing, for every `a`, 0 included: no change of the play state, no pick, no draw. With it on: when `a` is 0, the play state := playing and the pick (section 4.4); when `a` is 1 to N (`TrackCount`), the play state := playing and the track `a` is played (section 4.5: `PlayTrack(a)` and the current track := `a`, except that with `Playing()` 1 and `a` the current track nothing is asked); any other value, no request and no change |
| `PRESENTATION_INPUT_MUSIC_STOP` | `StopMusic()`, whatever the player's switch (and the option), and a stop (section 4.5) |

So a session with no tracks asks for no track at a `cdplay`: with N 0 every `a` from 1 up is out of range, and `a` 0 picks nothing
(section 4.4, step 1). The condition of the `PRESENTATION_INPUT_MUSIC_PLAY` row is the player's switch, as section 4.5 gives it for every play.
The kit gives the same condition: while the player's switch is on, with the switch off the module does nothing for every value, 0 included (no request, no
change to the player's state and no pick, so no draw), and the condition is the switch and not the options' CD music setting, which differs from it after
the cases of "The player's switch" (`kit:docs/presentation-interface.md`, section 4, "The console's music commands" and "The player's switch"; `kit:docs/sound-log.md`,
"Kinds", the `music_pause` row, names the switch for the pause too). Those cases are quirk Q3's: the music page's `UNDO` and `RESTORE` and the panel's `CANCEL` change
the option and leave the switch as it was (a session that turns the option off on the music page and then presses `UNDO` has the option on and the switch off). The switch takes
the option's value at the session's start and each time the music page's CD music option is turned (`NOTRAK`); 3.1c also sets it from the option each time it reopens its
music device, as the window regains the focus and when a disc arrives in the drive, both the host's, and no input tells the module of either (the same section, "The player's switch", and
"The window's focus and the music device are the host's"; Unrecorded: no test-mode run changes the focus or the device). Unrecorded too: no stored scenario gives the command with the switch off
(the kit says so as well), and `frontend-console-music` has both on. A command's value is in range in every stored scenario (`kit:docs/scenario-format.md`, the console table's
"Music" row), so the drop of any other value is Unrecorded. The commands are taken in the order the frame lists its inputs, before the frame's
own draws of the view stream: the draw of a pick they make is the first of the frame (example 7).

## 5. Exactness

- **The view stream.** Each draw of section 4.4 is one draw of the view stream of the battle spec's 4.D.2: `state := (state ×
  214013 + 2531011) mod 2^32`, the value `(state >> 16) & 0x7fff`, 0 to 32767. It counts into the next `View` record like
  every draw (the battle spec's 4.D.2.1 and 4.E.15). A pick with the player's order 4, or the category 2 or 3, draws once;
  with order 2 it draws once when `Playing()` answers 0 and not at all otherwise; with orders 1 and 3 it never draws; a pick
  that stops at step 1, 2 or 3 of section 4.4 never draws. This part draws at a pick only: in the stored sessions the
  menus start, its draws are the two picks of the load (example 1) and, in `frontend-console-music`, the two picks of the
  console's `musicmode 0` and `cdplay 0` (example 7), as no stored end picks (each is a stop in category 4 or finds N 0), and no stored session has a mood change
  in such a match or a pick in category 0 to 3 from the music page, and the `View` records' later draws are the other
  parts' (the battle spec's 4.D.2).
- **The walk.** r is `d & 15`, 0 to 15; r 0 and r 1 both play the first track with the category.
- **Random order.** `d mod N` with d 0 to 32767 and N above 0, then + 1.
- **The music clock and the sample's test.** The frame clock is computed in unsigned 32-bit integers, `33 × (f − 1) × 30` and then divided
  by 1000 rounding down, and the live clock is summed in unsigned 32 bits; the test, the clock reading more than the last sample's reading plus 30, is an unsigned comparison, the sum computed in
  unsigned 32 bits. The amounts, total and recent are signed 32-bit sums; the comparisons with 50, 30, 10, 0, 60 and
  10 are signed and strict as written. `ViewPlayer.unitCount` is unsigned 16-bit, compared as "above 30".
- **The narration name.** At most 255 bytes, each from 0x20 to 0x7e (`kit:docs/presentation-interface.md`, section 4,
  "`music`"), NUL-terminated; a path that breaks either asks for nothing (section 4.10).

## 6. Quirks

- **Q1. Play all plays the track after the last.** With the player's order 1 after track N, the next pick asks for no track
  (the host has none to play, section 4.2) and the music falls silent; the pick after that asks for track 2. The mechanism is that the pick plays track
  N + 1, which 3.1c asks for (when the switch is on and nothing plays), and the current track then becomes 1. Track N + 1 is outside the host's tracks (section 4.2), so the module makes no `PlayTrack` call for it
  (section 4.5; `kit:docs/presentation-interface.md`, section 4, "`music`", "Play all's track after the last") and otherwise changes its player as 3.1c does. So after track N the music is silent,
  with no end to pick again on, until the next pick (the next match's load or the music page's controls, the same kit
  text), as in 3.1c.
  (Unrecorded.)
- **Q2. A pick that finds no track leaves the music silent but still answering ends.** When no track has the player's
  category (with the stored category table, every track 1 to N Building, the busy mood finds none), the pick asks for
  nothing and the music falls silent; yet the next `PRESENTATION_INPUT_TRACK_END` with nothing playing picks again
  (section 4.9), as it would after a track, and the in-match options menu's pause and resume act, and make their calls, as if a
  track played (section 4.5). The current track is 1 after such a pick (a stop sets it), so the next walk starts at track 2 and counts track 1 last (section 4.4, step 5).
- **Q3. Some controls change what the page shows and not what the picks follow.** The music page's `UNDO`, `RESTORE` and the
  panel's `CANCEL` set the option "CD music" and leave the player's switch as it was (`UNDO` and `CANCEL` put back its saved value, `RESTORE` turns it on: `kit:docs/presentation-interface.md`, section 4, "The player's switch"), and `RESTORE` sets the option "play
  order" to 4 and leaves the player's order as it was. The page then shows the option, and the picks and plays follow the
  player's switch and order until `NOTRAK` or `TRACKMODE` sets them to the option.
- **Q4. The frontend music page's close stops the music.** Closing the page in the menus is a stop; in a match it is a pick.
- **Q5. The last mood is kept across matches.** A match's load sets the category to 0 but leaves the last mood as it was (section 4.8), so after a match whose last mood was 1, no later match of the session turns busy, since the new mood 1 is then the last mood, unless a console line sets category 1 and a sample turns it calm: a later match starts calm (category 0), a busy sample's new mood 1 equals the last mood and asks for nothing, and a calm sample needs category 1 to change. (Unrecorded: no stored session has a second match.)

## 7. Examples

**Example 1: the picks of a match the menus start.** Each of these sessions starts at the menus, so N is 16, the current
track is 1 at the load, the player's order is 4 and the table holds 0 (Building) for tracks 1 to 16. At the load (section
4.6) the change from 4 to 0 picks at once (draw 1) and `Playing()` answers 0, so a second pick follows (draw 2). The draws are
the view stream's next two after the count of tick 1, so they are draws number c + 1 and c + 2 for `1 view c`, and the UI log
reads `2 view c + 2`:

| Session (`view_seed`) | `1 view` | draw 1, r | walk from track 1 | draw 2, r | walk from the first track | `music_track` lines |
| --- | --- | --- | --- | --- | --- | --- |
| `frontend-skirmish` (3122) | 943 | 2312, 8 | the 8th track after 1: 9 | 11735, 7 | the 7th after 9: 16 | 9, 16 |
| `frontend-still-mouse` (3122) | 943 | 2312, 8 | 9 | 11735, 7 | 16 | 9, 16 |
| `frontend-cc-mission` (3850) | 978 | 19543, 7 | 8 | 30624, 0 | the 1st after 8: 9 | 8, 9 |
| `frontend-endmission` (3602) | 909 | 19753, 9 | 10 | 9279, 15 | the 15th after 10: 11 to 16, then 1 to 9: 9 | 10, 9 |
| `frontend-endgame` (3498) | 863 | 11514, 10 | 11 | 8722, 2 | the 2nd after 11: 13 | 11, 13 |
| `frontend-menu-settings` (3601) | 887 | 23405, 13 | 14 | 24202, 10 | the 10th after 14 with track 1 at Battle: 15, 16, then 2 to 9: 9 | 14, 9 |

In `frontend-endmission` the second walk passes track 1, which is Building there, as the 7th; in `frontend-menu-settings`
the music page left track 1 at Battle (section 4.7), so the walk skips it and the 10th Building track is 9, not 8. Each
session's frame after the load's frame holds `music_category 0` and the two `music_track` lines, all stamped tick 1.

**Example 2: the narration lines.** `frontend-cc-mission` (the Core side's `Core Contingency` campaign, its first mission,
`narration=Exp1ccn01`): frame 207 holds `BIGBUTTON` of the click that opens the briefing, frame 208 `narration Exp1ccn01.WAV`,
frame 257 `BIGBUTTON` and `stop_stream` (the briefing's `Start`), frame 259 the load's `stop_all`. `frontend-endmission`: frame
98 `narration arm01.WAV`, frame 159 `BIGBUTTON` and `stop_stream`; after the match, frame 257 `stop_stream` (tick 30, the glamour screen's key: the frontend spec's 4.F.6; it asks for no narration, section 4.10's table), frame 326 `narration arm02.WAV` (the next
mission's briefing, `narration=arm02`), frame 344 `stop_stream`, then `PREVIOUS`.

**Example 3: a mood change** (`skirmish4-long`, frame 21514, tick 21511, controller 0, the player's category 0, the last mood
neither 0 nor 1). The clock reads T(21514) = floor(33 × 21513 × 30 / 1000) = 21297, above the last sample's reading 21266 (frame 21482) + 30, so the frame
samples; it is the 687th sample since the count was last cleared, so it decides. The meter's amounts, the current one first and the earlier ones after it, are
`10 9 9 10 5 0 0 1 0 1 0 1 1 0 1 1 0 0 0 0 0 0 0 0 1 1 1 1 1 1`: total = 55 (above 50), recent = the next five = 9 + 9 + 10 + 5 + 0 = 33 (above 30), and the controller's `unitCount` in the view of frame 21513 (the frame before) is 43 (above 30), so m = 1, which
differs from the last mood: `SetCategory(1, 1)` (the order 4, o 0, no fade in progress), the sample count 0, the last mood 1. The line
`21510 music_category 1` is the frame's only sound (stored stamp 21510, the tick before the frame's, which the gate accepts, section 4). Then the next amount becomes the current one, set to 0 (this one's 10 is the first of the earlier ones), and the last sample's reading is 21297. The current amount, 10, is the sum of the events of the frames from
frame 21482, after its sample, to frame 21513: ten `SIM_EVENT_CD_ACTIVITY` of a hit (argument 0 is 1) with player 0 and player 3, two of them in
frame 21491.

**Example 4: the end of a match.** `view-victory`: frame 33 has `matchEvent` `PRESENTATION_MATCH_ENDED` and asks for
`MessageArrived`; frame 34 asks for `music_stop`, `music_category 4` and then `MessageArrived`, all stamped 30. `endgame-army` frame 34
holds seven lines: `music_stop`, `music_category 4`, then five sounds, `xplomed2` four times and
`MessageArrived`.

**Example 5: a leave.** `ui-exit-to-menu` frame 38: `EXIT` of the exit question's `Yes`, `music_category 4`,
`music_stop`, then `xplomed2`, `MessageArrived` and `MessageArrived` (the interface spec's 4.8.4 and the frontend spec's 4.F.1).

**Example 6: the music page in a match** (`ui-options-music-page`, a session that starts in a match: N 0, the current track
0, the play state stopped, the category 0, the player's order 4, the switch on, the locked track 1, the selected track 0;
each frame named is the one that holds the control's sound). Of this part's lines only `music_volume` and `music_stop` are logged, and nothing
draws, as the stored sound log has it; the walk shows why each control asks for nothing. The presentation gate judges the run
(`kit:docs/presentation-gate.md`, "The four scopes"): its `sound` scope holds those lines and no other music line, its `View` counts no draw of
this part, and the page's track and category are in the display list, as the frontend spec's 4.D.5 gives them.

- Visit 1 (tick 4). The in-match options menu opens in frame 7: a pause, nothing (stopped). The panel opens in frame 11
  and takes its backup (the play order 4, CD music on, the locked track 1). Frame 14, `MUSIC`: the page opens.
  Frame 19, `NOTRAK` off: the switch off and a stop, with `StopMusic` (`music_stop`). The clicks on the grayed `TRACKMODE`,
  `CDPREV` and `CDPLAY` (between frames 19 and 35) do nothing. Frame 35, `NOTRAK` on: the switch on, nothing asked. The slider
  (frame 39) sets the option to 5 and calls `SetMusicVolume(5)` (section 4.7). Frames 44, 48, 52 and 56, `TRACKMODE`: the player's order 1, 2, 3,
  then 4. At frame 52 the selected track becomes the locked track, 1, which the page shows in frame 53, and the setting of
  the locked track to 1 does nothing (1 is above N); frame 53's comparison makes the selected track 0, and the setting
  of the locked track to 0 takes it. Frame 60, `TRACKTYPE`: track 0's entry becomes 2. Frames 64 and 68, `CDNEXT` and
  `CDPREV`: the selection gives 0. Frame 72, `CDPLAY` with the selected track 0: the play state playing, then the pick,
  which does nothing (N 0, section 4.4, step 1). Frame 76, `CDSTOP`: a stop with `StopMusic` (stopped), and the selection of 1 gives 0.
  Frame 80, `UNDO`: no entry is written (N 0), the player's order 4, CD music equal to the backup's so no pick, the
  locked track 1 is refused, and `SetMusicVolume(32)`, the backup's; then the page's close: the pick, nothing. Frame 84,
  `TRACKMODE`: the player's order 1. Frame 88, the slider: `SetMusicVolume(5)`.
  Frame 93, `PREV`: the page's close, nothing. Frame 97: the in-match options menu closes: a resume, nothing (stopped).
- Visit 2 (tick 7). Frame 99: a pause, nothing. Frame 103: the backup (the play order 1, CD music on, the locked track 0).
  Frame 106, `MUSIC`. Frame 111, `NOTRAK` off: the switch off, a stop with `StopMusic`. Frame 115, `UNDO`: the player's
  order 1; CD music (off) differs from the backup's (on), so the pick, nothing; CD music on; the locked track 0;
  `SetMusicVolume(5)`, the backup's; then the page's close: the pick, nothing. The switch stays off (quirk Q3). Frame 119, `RESTORE`: the music volume 32; CD music is on, so no pick (the option "play order" becomes 4, the player's order stays 1); `SetMusicVolume(32)`; the close: nothing.
  Frame 123, `PREV`: nothing. Frame 127: a resume, nothing (the switch off).
- Visit 3 (tick 10). Frame 129: a pause, nothing. Frame 133: the backup (the play order 4, CD music on, the locked track 0). Frames 141 and 145, `TRACKMODE`: the player's order 1, then 2.
  Frame 149, the slider: `SetMusicVolume(5)`. Frame 154, `NOTRAK` off: the switch off, a stop with `StopMusic`. Frame 158,
  `CANCEL`: the page's close (the pick, nothing), then `PREVIOUS`, then the panel's restore: `SetMusicVolume(5)`, the
  player's order 4, CD music (off) differs from the backup's (on), so the pick, nothing; CD music on; the locked track 0;
  `SetMusicVolume(32)`, the backup's; and last `SetMusicVolume(32)`. Frame 162: a resume, nothing.
- Visit 4 (tick 13). Frame 164: a pause, nothing. Frame 171, `MUSIC`: the page shows the values of the third visit's
  opening. Frame 176, `PREV`: nothing. Frame 180: a resume, nothing.

The run ends with the switch off and the option "CD music" on (quirk Q3), which no stored output shows. `screen-options-1024`
and `screen-options-1600` open the music page (frame 19) and leave it for the visual page (frame 23): the close's pick,
nothing; and the pause and resume of the in-match options menu (frames 8 and 32), nothing; their one call besides the
session's start is `SetMusicVolume(32)` at the sound page's opening in frame 15 (section 4.7).

**Example 7: the console's music commands** (`frontend-console-music`, `view_seed` 3889: the skirmish the menus start, as
`frontend-skirmish`, then seven console lines, in six frames (frame 825 holds two); N 16, the order 4, the category table Building for tracks 1 to 16, the player's switch and the option "CD music" on).
Its `1 view` is 967, so the load's two picks are the draws 968 and 969 (r 1 and 11: the log's `music_track 2`, then `13`, the current
track 13). The inputs are in the frame the line gives them (above), and each pick's draw is the first of its frame:

| Frame (tick) | Input | The module does | The log |
| --- | --- | --- | --- |
| 375 (100) | `PRESENTATION_INPUT_MUSIC_PLAY` 5 | the play state := playing; `Playing()` 0, so `PlayTrack(5)`; the current track := 5 | `100 music_track 5` |
| 475 (200) | `PRESENTATION_INPUT_MUSIC_STOP` | `StopMusic()`; a stop: the current track := 1, the play state := stopped | `200 music_stop` |
| 575 (300) | `PRESENTATION_INPUT_MUSIC_MODE` 4 | the order 4, o 0, no fade in progress: `SetCategory(4, 1)`; a fade in progress := yes | `300 music_category 4`, `fade` 1 |
| 613 (338) | `PRESENTATION_INPUT_TRACK_END` | 38 frames after frame 575: a fade in progress, so the first row: := no, and the pick, a stop in category 4 (no call) | none |
| 725 (450) | `PRESENTATION_INPUT_MUSIC_MODE` 0 | o 4: `SetCategory(0, 0)` and the pick at once: the draw number 10180, d 21063, r 7, `Playing()` 0, k 16: the 7th track after the current 1 is 8 | `450 music_category 0`, `fade` 0, then `450 music_track 8` |
| 825 (550) | `MUSIC_MODE` 2, then `MUSIC_STOP` | c 2 is faded, o 0, no fade in progress: `SetCategory(2, 1)`; then `StopMusic()` and a stop, which ends the fade, so no end follows | `550 music_category 2`, `fade` 1, then `550 music_stop` |
| 875 (600) | `PRESENTATION_INPUT_MUSIC_PLAY` 0 | the play state := playing; the pick in category 2: the draw number 12251 (d 4034, r 2), k 0 tracks of category 2, so a stop | none; `600 view 12251`, one draw more than at tick 484 |

**Not covered by any recording:** section 4.11's list; a `TrackCount` answer other than 16 in a session that starts at the
menus; a host whose `Playing` answers 1; every `TrackCount` and `Playing`
call, which no stored output holds (section 2, kit gap 1); a `music_pause` or `music_resume` line; the narration names' edge
cases of section 4.10.

## 8. Kit version

Kit `interfaces-v249` and `reference-traces-v119`. The presentation interface is `kit:interfaces/presentation.h`, version
1.20. Every statement of this spec is checked against that pair: the 15 sound logs of `kit:reference/sounds/` with
`music_category`, `music_track` or `narration` lines (their 35 `music_category` lines hold `fade` in the `volume` field), the 171 sound logs with their `music_volume` lines and the 10 with
`music_stop` lines, and the `scopes.txt` of their recordings in `kit:reference/presentation/` (the frames and counts of
sections 4 and 7), and the 171 recordings for the mood sampler (the 11 mood changes of section 4.8,
and none in the other 168), and for the 21 ends of fades (section 4.9).
