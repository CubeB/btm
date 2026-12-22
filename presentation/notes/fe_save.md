# fe_save.rs: the multiplayer battle room, its dialogs, the unit restrictions and the saved-game screens (frontend spec 4.G)

`__stack_pointer`: 716784 before, 717008 after (+224 bytes of the data window: the panic locations and the file name of the module's bounds checks; every text, name and
file name is `text!`). The build's deepest stack path stays 3296 of 3584 (the functions that open a layer are `#[inline(never)]`).
All of it is **(Unrecorded)**: nothing was compared with a recording (the 275 frames of `frontend-skirmish` still hold their stored counts). It was run on the local host with made-up data
(`tools/fake/gui_save.py`) and a temporary test hook (keys on the main menu that filled the lobby and opened each screen; removed again).

## What is built

| Part | Functions | Spec |
|---|---|---|
| state | `S` at `R_FE + 0x1C_0000` (zero at `load`): the lobby model (`LSlot` x 10, L's `Game` record `gm`, the host's `gh`), the room, the current map, the selector, the restrictions' rows (`Row`, up to 700, sorted), the file list | 4.G.2.1 |
| public | `open_room` (fe_mp), `open_load`, `open_save` (fe_main, fe_end, the F2 menu), `open_control`, `open_allies` (the tab menu), `allies_open`, `mp_selector`, and for the side that would fill the lobby: `model`, `host_game`, `set_local_name`, `chat_push` | 4.G.2 to 4.G.8 |
| maps | `maps_build` (the list and its sort), `map_load`, `map_checksum`, `chk_range`, `map_tier`, `crc_match`, `map_picture`, `map_texts`, `map_rule` | 4.G.2.6, 4.G.3.1, 4.G.3.2, 4.C.6 |
| selector, viewer | `open_selector`, `sel_check` (the list's change rule), `sel_selected`, `selector_closed`, `open_viewer` | 4.G.3 |
| question, control, allies | `open_reject`, `open_control`, `open_allies`, `player_list` (the rows), `ally_stages`, `team_icons`, `mutual_alliances`, `control_selected`, `allies_selected` | 4.G.4, 4.G.5, 4.G.2.7 |
| the room | `open_room` (the 17 steps), `build_slots` (the slot gadgets), `refresh` (R1 to R8: `r1_chat`, `r2_options`, `r3_map`, `row_unused`, `row_used`), `room_tail` (the frame's steps 1 to 6), `room_dirty`, `compact`, `start_anim`, `draw_versions`, `room_selected` (`slot_click`, `named_click`, `click_*`), `start_click`, `start_check`, `start_frame_room` | 4.G.2.2 to 4.G.2.10 |
| restrictions | `rows_build` (`units\*.fbi`), `open_restrictions`, `set_twelve`, `slider_rule`, `restrict_draw` (`draw_desc`, `draw_pics`), `load_portrait`, `restrict_tail`, `restrict_selected` | 4.G.6 |
| limit lists | `files_list` (the listing with the write time, newest first), `open_limit_list`, `limit_selected`, `apply_list_file` | 4.G.7 |
| saved games | `open_game_screen`, `game_selected` | 4.G.8 |
| hooks | `load`, `selected`, `on_close`, `stage` (`ST_SAVE` = the room's frame: the frontend's body, then 4.G.2.5's steps and the restrictions' clock), `hook_select`, `list_changed`, `slider_changed`, `pend` (`P_SAVE + 1` leave, `+ 2` start) | |

## Answers to the gaps (the spec's G-Gaps, 4.G)

* **G1** (no lobby): the lobby model is the module's own state, made at `load`: the local slot 0 alone (type 1, active, colour 0, `hasCd` 1, no name, memory 0), nothing else. `model()` and
  `host_game()` give it to a side that would fill it. L's record `gm` and the host's record `gh` are two records (the host's slot is L when no slot has the host flag or L has it, `hg()`).
  `synced` (the unit sync's all-synced) is 0 and never set by the module: `START` stays inactive and `SYNCHING` shows (4.G.2.2 step 10, 4.G.2.9); with no network the room cannot start a match.
* **G2**: nothing of `maxUnits`, the cheat codes, `watching`, `closed`, the limits and the allowed set, or the remote slots goes to `PresentationMatch` (4.G.2.10's record has none).
* **G3**: the allies and control dialogs, the room's teams, sides, colours and the reject answer change the screen's own state only: where the spec says "(network: out of scope)" with no
  own-state change written (the removal of computer players in R5, `CHOICE1`'s rejection, the removal of watchers at the start and in the control dialog's `OK`), nothing is done.
* **G4**: no write, no delete, no directory, no saved-game bank: `Save List` does not write (`GAMES`, `LOAD`, `GAMENAME` close the layer), `Delete` lists again, the saved-game lists are empty (a load
  opens `There are no saved games to choose from` and closes its layer; a save shows an empty list with `DELETE` inactive), `.OVR` files are never read. The definition index is the place in the listing of
  `units\*.fbi` plus 1 (an entry that holds no `UNITINFO` makes a row with an empty text).
* **G5**: the header checksum is read as 0 (the engine's section checksum of the `GlobalHeader` is not in the file as a key: the module cannot compute it), so the map checksum is the TNT's: the exclusive
  or of the checksums of its first 0x40 bytes, its plot data (`width x height x 4` bytes at the header's offset 0x10) and its feature data (`features` at 0x1C, `x 0x84` bytes at 0x20); 0 when the TNT is missing
  or its first field is not 0x2000. The file is read with `ReadAt` in 4 KiB pieces.
* **G6**: no display modes (the click on `RES<i>` plays `MULTI` and changes nothing), no load of a game from the menus, no save of one.
* **G7**: a slot's `ty` is the lobby's number; `kind` tells a remote human from a remote computer player.
* **G9**: the room's start clock and the restrictions' portrait clock read the menu tick of 4.B.1 (`fe::menu_tick`).

## Reading choices where the spec is open or says two things

1. **The clickable hot spots** (4.G.1 and the tables' `clickable`, 4.G.3.2, 4.G.4.2, 4.G.5.2). The tables mark `SELMAP.GUI`'s `MAPPIC` and the control and allies dialogs' `LOGO<k>` as clickable; 4.G.3.2
   (and 4.C.5) say `MAPPIC` of the selector is not (0x400), 4.G.4.2 and 4.G.5.2 say the logos are not. The prose wins: those three are not clickable; the viewer's `MAPPIC` and the room's `LOGO<i>` are. The kit reads
   clickable from `attribs` bit 0 (not the file's `hotornot`), so the module sets or clears it (needs, point 5).
2. **`SELMAP.GUI` is two screens' layer**: see needs, point 1 (the three-line change in `fe.rs` and `fe_skirm.rs`).
3. **Opening a layer in a handler and closing the handler's own layer** (4.G.4.2 `LIVEPLYR<n>`: "the reject question opens ... the control dialog's layer closes"): the kit closes the *top* layer, so the control
   dialog is closed first (`gui::close_top`) and the question opened second, the handler returning "stays". (A pending action would not do: a layer over a battle never reaches `fe::after_update`.) The
   other dialogs are opened inside their handlers; the layer below stays. A layer that must close and leave a box (a load with no saved games, a list dialog with no list) closes at once and asks for the box
   (`fe_msg::open`, opened after the update, 4.F.9).
4. **The room's frame is a stage** (`ST_SAVE`): `fe::body()` (the copy of the layers, one update, the handler's pending action), then 4.G.2.5's steps 1 to 6 and the restrictions' clock, whichever layer is on
   top (the room's rows are refreshed under the selector too: "each frame of the room"); the versions' strings (step 5) and the light row of `PLAYER0` (step 3) only when `LOUNGE2.GUI` is the top layer, the
   start animation (4.G.2.9) too. `open_room` does the whole opening in the frame of the call (the multiplayer menus call it from a stage) and sets the stage; it makes no blank (the spec gives none).
   Every refresh marks the screen dirty again (4.G.2.7: the team icons "mark the screen dirty") so the room refreshes, and redraws, every frame; the start animation runs every frame for the host.
5. **Two records of the game's fields** (4.G.2.1): L's record `gm` is written by the controls (host only) and by the sliders' rules (4.G.2.2 step 12); the display (R2, the map checks, the sliders of a non-host in
   4.G.2.5 step 4c, the start's metal and energy, `PLAYER<i>`'s `closed` and `commander`, `SIDE<i>`'s `watching`) reads the host's. `MAXUNITS`'s rule reads the host's `maxUnits` for the text and the record when the host is another slot
   (4.G.2.2 step 12, "read instead"), when it is above 20. A slot's name is empty until `set_local_name` or the model says one; the computer player a click creates (4.G.2.8 `PLAYER<i>` (d)) has no name, side 0, team 5, the
   ready flag of L, kind 2.
6. **The colour request** (`LOGO<i>`): L's colour becomes the clicked slot's colour + 1, 0 after 9 (the lobby's colour allocation is the network's: nothing skips a used colour).
7. **The saved settings of 4.G.2.2 step 5 and 4.G.2.10 are the skirmish's stored settings** (4.C.4: `commanderDeath`, `mapping`, `lineOfSight`, `losType`, `fixed start locations`, `difficulty`; `fe_skirm::sk().st`): read when the
   host opens the room, written at a successful `START` (`commander` 0 to 2 is written as it is: `fe_skirm` toggles the entry with `^ 1`, so a 2 makes it 3 there) with `difficulty` 2 (also `fe().difficulty`). The display size and the
   maximum of units (200) have no stored place: the module keeps them in `S` (`disp_w`, `disp_h`, `saved_max_units`).
8. **Texts and quick keys.** The translation lookup is the identity (4.C). Every text a module sets goes through `gui::set_text` with the key choice (4.3.11), as the skirmish rows do: the slot names are buttons that
   take a quick key (and underline it) as `Player<i>` does; `READY<L>` has `r` and the names pick another letter. A text input that is made current while longer than its maximum is emptied (E-Q1, `focus_input`): the
   selected row's name in `GAMENAME` (maximum 20). A name of a player is cut to 30, of a unit to 31 (the row's text holds up to 79).
9. **The restrictions' lists.** The kit lists keep 31 characters a row and have no picture rows: `DESCLIST` and `PICLIST` are *inactive in the kit* (it follows their first row with the slider and sizes the bar) and the
   module draws them (`restrict_draw`) after the kit's redraw of the layer, in any frame in which the layer was drawn on: first the copy of the list's rectangle from the backing picture, then the rows (the text rows as
   the kit draws them, wrapped at `\r`, a row whose flag byte is exactly 1 faded -19 to -22; the picture rows as one `quad` each, then the fade -20 or the four lines in C[12]), so drawing it again gives the same pixels. The
   items of the two lists are therefore after the other gadgets' in a frame (4.G.6.4 puts them in index order: 2 and 7). The portraits are `Picture`s named `@unitpics\<unitname>.PCX:<w>x<h>:<hash>` (the spec does not name them).
10. **A slider's value round trip** (4.G.6.3, 4.G.6.4): a limit of 50 is read back as 51 (knob 29 of 57 reads trunc(29 / 57 x 101)), 100 as `No Limit` (knob 57 reads 101): `Reset` (100) therefore ends as `No Limit` for every
    unit but the `wacky` ones (0), and a list file's limits shift the same way. The spec's formulas, kept.
11. **The map of the room** (4.G.2.2 step 13): the first map of the unsorted list with a multiplayer schema that loads (a candidate with a start position). "The game ends with the message" is a message box (320 wide) and,
    when it is closed, `Frame` returns 1. A map that is already the current one is not read again (the checksum is cached, as `ComputeMapChecksum` says). With no map the tier is 16.
12. **4.G.2.5 step 5**: the version strings are drawn for the slots of type neither 0 nor 4, active or not, as written. **Step 4a** keeps L's number whatever record moves (the spec's "does not change the number L").
13. **4.G.2.4 R7** `RES<n>`: "otherwise active" sets it active for a computer player of this machine too (the build made it inactive). `MEM<n>`'s red fill follows the memory number whatever the text.
14. **Escape in `GAMENAME`**: the kit empties the input and selects it, as for Enter; the handler sees the same gadget and closes the layer (`OPTIONS`), as the table says for `GAMENAME`.
15. **The reject question** has no Enter or Escape gadget (the table says none): Enter does nothing, `CHOICE1` and `CHOICE2` close it; `CHOICE1` rejects nothing (network).
16. **A double click** on a row of the selector (`attribs` 0x200, 4.G.3.1) has no event in the kit (`gui_in.rs` knows presses and releases only): the Enter key and `Select Map` choose the map.
17. **The dim**: every layer of the chapter is opened with the modes of the table in 4.G.1 (dim, centred, no background); the room's `LOUNGE2.GUI` with none.

## Tests (local host)

Synthetic menu recordings with a temporary test key on the main menu: the room alone, the room with a filled lobby (host and not host), every option button and slot control (the sounds and the stages follow the
tables), the message box `Can't add another player when game is closed.`, the start (the `PresentationMatch` of the room: type 3, ten slots, sides, teams, colours -1 for none, metal and energy of the host) and the loading
frames, the selector (the old map first and selected, a row loaded, `Select Map`, `Cancel`) with the three-line change of needs point 1 applied, the viewer, the reject question and the control dialog, the allies dialog,
the restrictions (twelve sliders, `No Limit`, the portraits one per two ticks, the cross of a `wacky` row after `Reset`, the load list dialog), the save and load list dialogs, the saved-game screens (a load opens the box, a
save takes a typed name and closes with `SMLBUTTON`), the missing map (the box, then `Frame` returns 1). The load screen from the single player menu's `Load Game` was run as the real caller does. No trap.
