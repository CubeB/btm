# fe_opt.rs: the options screens and dialogs (frontend spec 4.D, with 5.D, 6.D, 7.D and interface spec 4.8)

`__stack_pointer`: **716784 before, 716816 after** (+32 bytes) with the four dialog openers not yet called (the linker drops them); with the
`dlg.rs` changes of `needs_fe_opt.md` applied it is 716800 (+16). `worst stack depth` 3296 before, 3280 after. Nothing in the file is a
`b"..."` of more than 3 bytes; every text is `text!`. Two things made the data grow while the file was written and are avoided on purpose: (1) a
`match` that returns a different `text!` in each arm is turned into a table of 8-byte constants in the data window (`one_text!` makes one
non-inlined function for each such text); (2) every checked slice or index (`x[..n]`, `copy_from_slice`, `/ d`) leaves a 16-byte `Location`
record in the window (`sl`, `cp`, raw pointers in `word_wrap`).

## What is built

| Part | Functions | Spec |
|---|---|---|
| option values, backup, restores | `load`, `take_backup`, `undo_*`, `restore_*`, `cancel_values` | 4.D.2, 4.D.6 |
| the panel and its frames | `open_panel` (handler side), `pend` (the blank), `stage` (`ST_OPEN` 200 steps 2 to 7, `ST_ACT` 201 the effect), `panel_selected`, `act_effect`, `open_page`, `on_close` | 4.D.3, 4.D.4 |
| the pages | `set_controls`, `sound_gadgets`, `music_gadgets`, `screen_size_controls`, `run_rules`, `slider_changed`, `speed/sound/music/visual_selected`, `page_undo_restore` | 4.D.4, 4.D.5, 4.D.6 |
| the help dialog | `open_help`, `help_put`, `help_selected` | 4.D.7 |
| the settings dialog | `open_settings`, `settings_labels`, `sett_selected` | 4.D.9 |
| the restart dialog | `open_restart`, `restart_name`, `restart_selected`, `word_wrap` | 4.D.10, 4.F.10 |
| the briefing dialog | `open_briefing`, `brief_text`, `brief_page`, `add_line`, `add_blink`, `mark_spans`, `brief_selected` | 4.D.8, 4.B.7 |
| the match record | `record`, `keep_record` | State of 4.D |

* The panel's layers and the dialogs' are `gui::LK_FE` layers named `STARTOPT.GUI`, `SPEEDS.GUI`, `SOUNDS.GUI`, `MUSIC.GUI`, `VISUALS.GUI`,
  `HELP.GUI`, `BRIEFING.GUI`, `GAMEOPTIONS.GUI`, `RESTART.GUI`; they reach this file through `fe::selected` / `fe::on_close` /
  `fe::slider_changed`, in the frontend and in a match alike (the four dialogs have no stage or pending action: their handlers act at once).
* `open_panel()` sets `fe.pend = P_OPT`; `pend` makes the blank (step 1: the last item of the release's frame) and `fe.stage = ST_OPEN`; the next frame
  makes steps 2 to 7 (`FLIPSURFACE` and its `pixels`, `BKUPSURFACE`, `STARTOPT.GUI` full draw, its backing picture and redraw, the backup, `MUSIC`
  grayed) and runs `fe::body()`.
* A selection of one of the panel's eight buttons (`SOUND MUSIC SPEEDS VISUALS PREV CANCEL RESTORE UNDO`, on the panel or on a page) presses it
  (`gui::set_status`), redraws the whole layer with its backing picture, copies the layers (`gui::blit_layers_dirty`), keeps the name in
  `S.act` and sets `fe.stage = ST_ACT` (D-Q7). The next frame plays the sound, makes the effect, runs `fe::body()`.
* A page opens as `dlg.rs` opens the in-game one: a new `STARTOPT.GUI` layer (no-background mode), `gui::lose_targets`, the page file merged,
  the panel's button pressed, labels `attribs |= 8`, keyboard mode, the controls set, the backing picture, a redraw, each slider's rule, then the
  cleanup of `BKUPSURFACE`/`FLIPSURFACE` (once). A page close is `gui::close_top`; `PREV`/`CANCEL` close the page and then the panel; `SPEEDS`
  and the others close the page and open the new one; `UNDO`/`RESTORE` change the values, close the page and open it again.
* Option values of other parts are read and written in place: `a::st()` (`text_lines`, `text_scroll`, `speed_held`), `ui::u().itype`,
  `crate::OPT_*` (the sound options), `dlg::d()` (scroll speed, shading, anti-alias, the acknowledgement and build flags, music volume, CD
  music, play order, locked track, gamma), `pic::shadows_on/tshadows_on`, `b::feature_shadows/dither` (live values; "vehicle shadows" is
  the battle spec's "shadows" option). The state of this file keeps the selected track, the 100 categories (101 places, D-Q4), the display
  size and the backup. The play order is written to `dlg::d().play_order` and `fe().play_order`. `a::st().speed_held` is made 10 at `load`
  (the game speed option's first value; the first frame with a view overwrites it as before).
* The match record: `fe_skirm::sk().rec` when its first word (the game type) is not 0, else the copy `keep_record(rec)` made; fields read:
  game type +0, campaign +4, map +8, difficulty +12, start positions +32, local +40, the local slot's metal +16 and energy +20 of the slot at
  +44 + 24 slot. A match with no record: `PresentationLoad.difficulty` (`g().difficulty`), fixed positions, 1000 and 1000, and `PresentationLoad.map` for `Map:`.

## What was tested (host `tools/harness2.js`, synthetic menus recordings, `tools/fake/gui_opt.py`)

Frontend panel (from the single player menu's `Options`): opening frames, the quick keys of every page (speed page `PREV` takes `K`, sound page
`CANCEL` takes `a`, visual page `PREV` takes `K`, as 4.D.3 says), default knobs 42 44 44 30 / 38 / 54, `Speed(10)` at the speed page's opening, a drag
of `GAME` to the end (`Speed(20)`), the stage buttons, `UNDO` and `RESTORE` with and without a page, Cancel (`RestoreSpeed(10)`, values back, reopened
pages show them), `PREV`, Escape, the sound page (`MODE` 1 to 2 to 0 to 1: `OPTIONS`; `StopAll` and no sound; `Loop BGM` then `OPTIONS`; `TEST`: `PlayFile`),
the grayed gadgets with mode 0, the visual page (`BSHADOWS`, `ANTI`, `SHADING`, `VIDSLDR` and `VIDVAL`), the music page (forced open by a temporary
change that was removed), a second opening of the panel. The three stored menus scenarios (`frontend-skirmish`, `ui-dialogs`,
`frontend-endgame`) give a byte-identical display list with and without this file.
The four dialogs were tested in a match through a temporary change of `dlg.rs` (removed): `ui-dialogs` with the inputs of frames after 30
replaced by clicks on `HELP` (three pages, `OK`), `MISSION` (settings, gameType 2), `EXIT`, `RESTART`, `Difficulty`, `CANCEL`; the briefing was
tested with a temporary synthetic record (removed). Not testable here: the dialogs with a record made by the campaign, `gameType` 3.

## Rules where the spec was open, unclear or silent (the reading taken)

1. **`pixels` item for the panel's backing pictures.** 4.D.3 step 4 says the picture is "found through the files service" and the steps list no
   `pixels` item for it; read as the skirmish screen's picture (4.C "The backing picture", C-Q1): `fe::backing_target` (target `bitmaps\<name>`, no
   `Pixels`). The same for every page's and dialog's picture (`optinterface4x`, `optsound4x`, `optmusic4x`, `optvisual4x`, `dhelp`, `igmbrief`,
   `gamesettings`, `drestart`).
2. **The first copy of the layers after the opening.** 4.D.3 says the menu below "is not drawn again until it is the top layer again". The release of
   `Options` draws a button on `SINGLE.GUI`, which makes it dirty by the kit's rule, so the first copy of the layers (after the opening's items) holds
   `blit screen 0 0 640 480 SINGLE.GUI 0 0` before the panel's: kept (the panel then covers it).
3. **The panel's frame cut applies to its eight buttons only.** D-Q7 says "every selection of a gadget of the panel": a page's own gadgets (sliders,
   stage buttons, `TEST`) are handled in the frame of their selection (their redraw is the changed flag's).
4. **`MUSIC` grayed in a reopened page.** A page opens a new `STARTOPT.GUI` layer, read again from the file: `MUSIC` is grayed in it before the page is
   merged (so the page's full draw shows it grayed). The first opening grays it at the end of the opening (step 7), as the steps say.
5. **`UNDO`/`RESTORE` sound order.** The sound page's `OPTIONS` is after the reopening (4.D.5, explicit); the speed, music and visual pages' is before
   (the interface spec 4.8.3's order, which the frontend chapter does not contradict).
6. **The music page's `TRACKTYPE` and transport buttons** play `OPTIONS` and change nothing (4.D.5 lists no effect for them); `TRACKTYPE` shows the
   category of track 0.
7. **Slider rules at the opening** run in the order of the page's table (`GAME`, `SCREEN`, `TXTSCROL`, `MAXLINES`); only `GAME` has an effect that shows.
8. **The counters** (`MAXLINESTEXT`, `TEXTSCROLLTEXT`) are written (`None` / decimal, `<n> secs`) when a file has such a gadget; none does (D-Q3).
   `GAMETEXT` is listed in the speed page's labels "(no text)" and D-Q3 says no file has it: nothing is written to it (no text is given).
9. **The `GAME` slider in watch mode** (stale player table, Unrecorded) is not looked at: before a match it always asks `Speed`.
10. **Help dialog**: the labels get `colorf` 15 and `laid` 1 (no layout), the page is put at the opening and at every `Page`, each time with the
    changed flag; the value `|` alone gives the left text `" "`; a value with no `|` is all keys. Texts are not translated (English).
11. **Settings dialog**: `Starting Locations`, `Cheat Codes`, `Watching`, `Starting Metal`, `Starting Energy` for `gameType` 3 have no source (the interface
    gives none): the record's start positions and metal and energy (unmultiplied) are shown, `Disallowed` for the two permissions. `Difficulty:` is shown
    for every `gameType` but 3. `Max Units` is `PlayerView.maxUnits`.
12. **Restart dialog**: "pressed state included" is read as the helper of 4.B.11 (the stage, and the status of a gadget named `Easy`/`Medium`/`Hard` when
    the layer has one; `RESTART.GUI` has none). The cursor mode 19 is set with `ui_mouse::set_mode(19)` (and `fe::set_cursor(19)`); the battle's own
    cursor rule runs afterwards in the same frame and can change it. The wrap that finds no space or `-` in a line leaves the line as it is (the spec
    says the module traps; a trap is a bug).
13. **Briefing dialog**: the text is found through the record's campaign (+4) and map (+8): `camps/<campaign>.tdf`, the `MISSION<n>` whose `missionname` is the map,
    its `missionfile` with `.OTA`, `GlobalHeader` key `brief`, `camps/briefs/<brief>.TXT` (cut at 16000 bytes). No record, no text. The text rules are
    4.B.7 (wrap 4.F.10 at the width of `TextRegion` in `armfont`/`corefont` by `fe().side`; spans; pages of floor(148 / (height + 2)) lines). The line labels use
    the rule's numbers as written (x 53, width 582, y from `TextRegion`.y): they are the screen's (`TextRegion` is at x 48 there) and put the text 29
    pixels right of the dialog's `TextRegion` (x 24). The existence of a page is "the (p n)-th line feed exists". A line feed inside a span replaces the byte
    before it by `&` whatever that byte is (the spec says it is the `\r`). `&` followed by a non-letter outside a span is an ordinary byte. The blink words
    are made (15 at most) and freed at the close; the dialog's frames draw none (4.B.8.1 draws them in the screen's frame, which the dialog has not).
14. **The interface spec's 4.8 in a match** is `dlg.rs`'s. This file does not change it; the only calls it needs from there are in `needs_fe_opt.md`.

## Gaps of the kit and of the interface (see also `needs_fe_opt.md`)

* The kit's label draws in the small GAF font only: the briefing's line labels (font number side + 1, palette colour s x 4) and `MOREBAR`'s colour are not drawn in
  their FNT font and colour (`gui::draw_label` ignores `fontnum`; the spec's 4.A.5.4 and 4.B.7.2 give `text` items for them). The same gap is the campaign
  chapter's (4.B.6, 4.B.8).
* No call plays or controls music, starts a stream, restarts a match or leaves one: the music page only sets options, the spoken briefing is not started, `RESTART`
  and the exit to the menu make no call (4.D.8, 4.D.10: Unrecorded).
* Reading and writing the player's settings is not available: nothing is persisted (4.D.2).
