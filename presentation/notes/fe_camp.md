# fe_camp.rs: the campaign screens (frontend spec 4.B.3 to 4.B.11, and the campaign parts of 4.F.6, 4.F.7, 4.F.10, 4.F.11, 4.F.13)

`__stack_pointer`: 716784 before, 716816 after (this file added 32 bytes of the data window; the 45 bounds-check sites of the first
version cost 784, so every index is made with the `el!`/`elm!`/`sl` helpers, which cannot panic). Worst stack depth of the module
(`tools/stack_depth.py`): 3296 before, 3408 after (limit 3584): the chain `frame::run > fe::frame > pic_request` is the deep one, so every
function of this file is `#[inline(never)]` and none holds an array above 128 bytes (the big buffers are in the file's region).

## What is built

State `S` at `R_FE + 0x10_0000` (made zero in `load()`): the campaign names and the list of a side, the rows of the two lists, the loaded
campaign (mission names and files), the data of the mission loaded last (brief, narration, glamour sound, planet, wind range, gravity),
the slots (side, colour), the briefing's state (wrapped text 12 KiB, marked text 16 KiB, 12 lines, 15 blink words, the planet's
sequence, the panorama's scroll, the wind) and the glamour screen's palette fade.

| Function | Spec | What |
|---|---|---|
| `list_camps`, `build_list`, `load_campaign`, `read_missions`, `load_mission`, `read_header`, `has_schema` | 4.B.4 | the sorted names of `camps\*.TDF` (`FindFirst(.., -1, 1)`, a name that starts with `.` or an attribute word of exactly 0x10 left out, the last extension cut, a stable sort by lower case); the list for a side (`campaignside` equal to the side data's `name` or `ALL`, case-sensitive; a file with no `HEADER` skipped; an unreadable file ends the list, B-Q3); the missions (`MISSION<n>` until one is missing; `missionname`, else `Error -- Unnamed Mission`); the mission file `maps/<missionfile with .OTA>` (`brief`, `narration`, `glamoursound`, `Planet`, `minwindspeed`, `maxwindspeed`, `gravity`) |
| `open_newgame`, `ng_full`, `ng_selected`, `arm_rule`, `core_rule`, `ng_start`, `fill_campaigns`, `fill_missions`, `camp_check` | 4.B.5 | `NEWGAME.GUI`, the any-mission variant (the one `NewCamp` and `AnyMsn` reach: the blank in the frame of the click, then `ST_NG_FULL`: the deferred layer, `bitmaps/playanygame4.PCX` as backing picture, the geometry of step 3, the full draw, the side entries' offsets, the side and difficulty from the session, the two lists, `Missions` current, the whole redraw, then a menu frame). The campaign variant (4.B.5.9: `bitmaps/newcampaign4(x).PCX`, the simplified layout when `camps` holds two files or fewer, no mission list, `Campaign` with no change rule) is coded behind `S.variant` but nothing sets it (the spec says no path reaches it). |
| `brief_open`, `brief_pic`, `planet_setup`, `start_wind`, `read_fonts` | 4.B.6 | `MSNBRIEF.GUI`: frame 1 (the layer with the no-background mode, its full draw, the blank), frame 2 (the picture `mbrief<prefix>.PCX`, its palette, the colour table against `PALETTE.PAL` (B-Q5), the labels' not-clickable bit cleared, `SHUTUP` stage 1, the wind with two draws, the planet row and its GAF as the layer's panel archive, the text, the whole redraw) |
| `wrap_text`, `mark_spans`, `page_start`, `brief_text`, `show_page`, `add_line`, `add_blink`, `draw_blinks` | 4.B.7, 4.F.10 | the word wrap with the measure of the FNT file of `TextRegion` (a wrap at a hyphen loses the hyphen, F-Q3), the colour spans, the pages (`MORE...`, `BACK TO START`), one label named `TextRegion` for each line, the 15 blink words with their float clock |
| `rule_planet`, `rule_panorama`, `info_texts`, `panorama`, `fmt_tenths`, `brief_rules` | 4.B.8 | the two hot spots' rules, run after the update's redraw: the planet sequence, the wind (`mod 63` after the opening, B-Q2), the information window (`Wind Speed`, `Gravity` with `%.1f` made exactly), the blink words, the panorama with `PanMask` |
| `br_selected`, `start_campaign` | 4.B.6.4, 4.B.9, 4.B.10 | the controls of the briefing and `StartMatch` (game type 1, `campaign` the loaded name, `map` the mission's name, two slots, colours 0 and 1, team 5) |
| `mission_result`, `mission_exists`, `end_branch`, `glamour_screen`, `end_state6`, `fade_step`, `click_text`, `end_fill_missions`, `scroll_to`, `end_start`, `take_reopened` | 4.F.6, 4.F.7, 4.F.13 | the mission marks (`W`/`L`), the existence test, branch A (main menu, no movie call), branch B (the glamour screen: black palette, the picture, the palette fade by fifths, the deadline, `Click to continue.`, `StopStream`, the opening of `ENDMSN.GUI`), the mission list (marks 255/254/253 and a space before each name), `Start` and the double click (the mission is loaded, game type 1, result 0, the briefing opens with the end screen as its origin) and the way back (`ST_BACK_END`) |
| `difficulty_buttons`, `side_list`, `computer_slots`, `human_slots`, `first_open_slot`, `all_open`, `colour_taken`, `lowest_free_colour`, `group_count` | 4.B.11 | the helpers other chapters use (nobody calls them yet: `#[allow(dead_code)]`) |

Sounds (all `Play` at -585 through `fe::play`): `BIGBUTTON`, `SMLBUTTON`, `PREVIOUS`, `SIDESELECT`, `SIDESELECT2`, `OPTIONS`, `SMALLBUTTON`, `MORE`;
`StopStream` at Start, at PREVIOUS, when `SHUTUP` goes to stage 0 and when the glamour screen is left. No call starts a stream (B-G1).

## How it was tested

`tools/fake/gui_camp.py` (new plug-in: `NEWGAME.GUI`, `MSNBRIEF.GUI`, `anims/newgame.gaf`, three briefing GAFs (`greenbrief`, `lunarbrief`,
`lunar2brief`: panorama, planet, `PanMask`), the three FNT files (heights 11, 17, 14), the `mbrief` and `glamour` pictures, 11 campaign files
(a `.hidden.tdf`, a file with no `HEADER`, an empty file that sorts last), six mission files (a planet with no GAF, an unknown planet, no
brief, no usable schema, a missing file), three briefing texts; it also appends `SIDESELECT`, `SIDESELECT2`, `MORE`, `ENDGAMESTATBAR`,
`ENDGAMESCORE` to the made-up sound table). `python3 -I tools/fake/build_all.py /tmp/work/game_camp`; synthetic menu recordings
(`tools/synth_menus.py`) that click `SINGLE`, `NEW CAMPAIGN`, a side, the difficulty, a campaign row, `Start`, the briefing's `More`, `SHUTUP`,
`PREVIOUS`, `Start`: the items, the sounds and the `StartMatch` record (read with a copy of the host that prints it) are what 4.B.5 to 4.B.9 say.
The end screens were tested on `frontend-endgame` with its view's game type patched to 1 (and the end flags to a defeat), the campaign
loaded by a temporary hook in `mission_result` (removed): branch A, branch B (the fade, `Click to continue.`, the opening of `ENDMSN.GUI`),
branch C with the mission list, `Start` to the briefing and the briefing's `PREVIOUS` back to the end screen. The module's output for
`frontend-skirmish` and `frontend-endgame` is unchanged (display and sound, byte for byte, against the module before this file).

## Where the spec is open, unclear or contradicts the kit (what was done)

* **4.B.6.2 step 1 says `SHUTUP` draws as `stagebuttn2`**; the kit's rule (4.3.3: `attribs` 0x4000 takes `stagebuttn1`) gives `stagebuttn1` for the file's
  `attribs` 16385. The kit's rule governs (the kit draws it).
* **4.B.8.1 last sentence** (the rules exist only when the picture entry exists) against **4.B.8.2 step 2 last sentence** ("without a picture entry the
  changed flag is set"): `PLANET`'s rule exists only when the file and the entry exist; the other sentence never applies.
* **4.F.7 `KNOB` range** "its height - its knob size - 3 (= 76 - 10 - 3 = 63)": the kit's layout (4.3.8) shortens a vertical slider by twice the end
  buttons' height, so the live height is used (the number depends on the file's data); the next redraw of the list sizes the bar again anyway (draw_list).
* **4.F.6, the key in end state 6**: "the end mission screen opens ... and the end state becomes 7" in the same frame. `fe_end` keeps frames c and d
  as states 5 (sub 2, sub 3): the module does frame c at once (the layer, the text, the blank) and sets end state 5 with sub 3, so frame d is the next frame
  and end state 7 follows it. The frames are those of 4.F.7's table.
* **4.F.6 branch B against the list of branch C**: C's list says "a victory of the last mission with `nomovie` 1" goes to C, while B's definition takes
  every win with a glamour picture. The definitions are followed: B when the mission's `glamour` key is not empty (the file or `Arm01`) and the picture
  decodes. A: no mission `index + 1`, `nomovie` 0 (read from the mission file, absent 0).
* **The palette fade's last step** (4.F.6): a frame of end state 6 is "not done" or "done" by the state at its start; the frame that reaches the goal
  does the step, calls `Palette`, sets the deadline to T + 30 and clears "started"; the next frame is the first "done" frame.
* **Pages (4.B.7.2)**: "the line after the (p x n)-th line feed" exists when that line feed exists, even when the text ends there; "a following page exists"
  is the same test with p + 1. A text that ends with a line feed on a page boundary therefore has one empty last page.
* **The `text` items of the briefing**: the line's bytes up to the line feed are the item's string, the `\r` included (4.B.7.2: "the `\r` is kept");
  an empty line (a lone `\r`) makes an item; an empty page line makes none. The information window's two strings are cut to the limit 144 with 4.F.11's rule
  (no dots), the limit being the width of the rectangle less 80.
* **The schema of a mission** (4.B.4.3, "no usable schema section for the kind of game"): a section `Schema <k>` of the file's `GlobalHeader` whose `type`
  is `Easy`, `Medium` or `Hard` (the core's `SelectSchema`, mission spec 4), looked for in the order of the session difficulty. The difficulty is read when the
  mission is loaded.
* **The map the match reads**: `PresentationMatch.map` is the mission's name (4.B.9); the module's own `map` (`g().map`, read by `fe_end`'s score
  multipliers and by the battle's terrain) is the mission file's name without its extension, because 4.F.2 reads `killmul`/`timemul` from "the campaign's mission file".
* **The game palette at Start**: 4.B.9 does not say; as for a skirmish (4.A.6.2) `set_game_palette()` is called before the blank, so the loading frames carry it.
* **4.B.11 side list**: every character after the first is raised by 32, as written (`ARM` gives `Arm`); a name that is already lower case is not guarded.
* **`Start` of the end screen sets `en().result` to 0 and the game type to 1** (4.F.7); the mission index is the list's selected row. `fe_end` calls `end_start`
  from the first or the second update of its states 7 and 8, which do not run `after_update` (`pend`), so the briefing's opening is a stage (`ST_BR_OPEN`) set by the
  handler, not a pending action.
* **Limits of this file**: 128 campaigns, 64 missions, names of 63 bytes, 12 lines on a page, a briefing text of 12 KiB wrapped; a row of a list holds 31 bytes (the
  kit's row), so `Arm Campaign - Core Contingency ` shows without its trailing space and a longer mission name is cut.
* **Traps (chosen by the spec)**: a word wider than a briefing line (4.B.7.1) and a wind range with `max = min - 1` (4.B.6.2 step 5) execute `unreachable`.

## Gaps of the kit and of the interface (see `notes/needs_fe_camp.md` for what a shared file should change)

* **B-G1**: no call starts a stream (the narration, the glamour sound), no call plays a movie (the ending), no call sets the music category: nothing is made.
  (`lib.rs` imports `PlayFile`/`Wav*`; the spec says the module makes none.)
* **FNT labels**: the kit draws every label in the small GAF font and has no `text` item for a label with a `fontnumber`. The briefing's `MOREBAR` and page lines are
  therefore drawn by this file, in the update's hook, after the kit's redraw (so after the selection box; the spec has them before it), with the kit's text
  of those labels left empty.
* **The hot spots' per-frame rules** have no hook in the kit; this file runs them in `pend(P_NONE)`, after the update, and takes the pass's early end from what
  `selected` saw (`PrevMenu`, `Start`, a key command on `SHUTUP`).
* **A list changed by the Up and Down keys** does not call the owner's hook (only a click does): `hook_select` compares `Campaign`'s selected row with the last
  one it saw.
* **The `filename` key of a font gadget** (kind 7) is not kept by the kit: the three names are read again from the file.
