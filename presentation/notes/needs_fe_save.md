# What `fe_save.rs` needs of the shared files

Nothing of these is made in this worktree (only `src/fe_save.rs`, `tools/fake/gui_save.py` and these notes are changed). Each point says what to change, where,
why and which section of the spec asks for it. The module works without them, as the last lines of each point say.

1. **`fe.rs` `selected` and `on_close`, and `fe_skirm.rs` `list_changed` (frontend spec 4.G.3.1, 4.C.5): `SELMAP.GUI` is two screens' layer.**
   The multiplayer selector is the same layer file as the skirmish selector, so `fe::selected` hands its gadgets to `fe_skirm::sel_selected` (which plays
   `SMALLBUTTON`, writes the skirmish options' map name and returns) and `fe::on_close` to `fe_skirm::sel_close`. `fe_save` has the multiplayer rules written
   (`selected` and `on_close` answer for `SELMAP.GUI` while `fe_save::mp_selector()` is true: sound `MULTI`, the record's map and checksum, the ready flags,
   the old map put back by `PREVMENU`). Make the three tests skip the skirmish code then:

   ```rust
   // fe.rs, selected():      } else if l.is(b"SELMAP.GUI") && !crate::fe_save::mp_selector() {
   // fe.rs, on_close():      } else if l.is(b"SELMAP.GUI") && !crate::fe_save::mp_selector() {
   // fe_skirm.rs, list_changed():  if !l.is(b"SELMAP.GUI") || crate::fe_save::mp_selector() { return; }
   ```
   (`fe::selected`'s last `else if` chain then reaches `fe_save::selected`, and `fe::on_close`'s `else` reaches `fe_save::on_close`.) Without it a click on the
   multiplayer selector's `Select Map` or a row closes it by the skirmish rules (sound `SMALLBUTTON`, `sk().op.map` written), and `fe_save` finds the layer gone
   in the room's next frame and takes it for `Cancel` (the old map is loaded again): the choice is lost, nothing breaks. The map's picture is made twice by a
   click on a row (once by `fe_skirm::list_changed`).

2. **`fe_save.rs` `left_game` (4.G.2.8 `PREVMENU`, 4.G.2.5 step 2; 4.E.1 "From the battle room, leaving a game goes back..."): the call of the multiplayer menus.**
   `fe_mp.rs` of the main tree has `pub unsafe fn leave_room()` ("call it where the room is left, with the room's layers closed"). In this worktree
   `fe_mp.rs` is the stub, so `left_game` (called by `pend(P_LEAVE)` after the kit closed the room's layer) opens the main menu again. When the trees are
   merged, make its body `crate::fe_mp::leave_room();`.

3. **`dlg.rs` `tab_button` (interface spec 4.8.5) and `opt_button` (4.8.2).**
   ```rust
   // tab_button: the arm  b"ALLIES" | b"CONTROL" => { play(b"BigButton"); true }  becomes
   b"ALLIES" => { play(b"BigButton"); crate::fe_save::open_allies(); true }
   b"CONTROL" => { play(b"BigButton"); crate::fe_save::open_control(); true }
   // opt_button: the arm  b"LOADGAME" | b"SAVEGAME" => { play(b"OPTIONS"); true }  becomes
   b"LOADGAME" => { play(b"OPTIONS"); crate::fe_save::open_load(); true }
   b"SAVEGAME" => { play(b"OPTIONS"); crate::fe_save::open_save(); true }
   ```
   Why: the four dialogs are `fe_save.rs`'s and nothing else opens them. They open over the layer that stays (the tab menu, the options menu), with the dim mode, as the
   share dialog does. `fe_save::allies_open()` is the interface's "allies dialog open" flag of 4.G.5.1 (cleared when the layer closes); `side.rs`'s test of "a
   dialog is open" (`options_flag || tab_open || ...`) may read it, but the tab menu stays open under the dialog, so `tab_open` already holds.

4. **A message box asked by a layer opened over a battle (4.G.7.2, 4.G.8, 4.F.9).** `fe_save::open_load` closes the layer it just opened and asks for `There are no saved
   games to choose from` through `fe_msg::open`; `fe_msg::flush` runs only in `fe::after_update`, which a frame with a view never reaches. Call `crate::fe_msg::flush()`
   at the end of the interface's input pass of a frame with a view (not inside `ui::selected`: the box makes a whole update of its own, 4.F.9 step 7). In the frontend nothing is needed.

5. **`gui.rs` / `gui_in.rs` (kit 4.3.1, 4.3.9, 4.3.8).**
   * *Hot spots of a file are never clickable*: `hot_act` tests `attribs & 1`, `read_gadget` does not read the `hotornot` key (4.3.1: bit 0 = clickable). `fe_save` sets bit 0 of
     the hot spots that the spec calls clickable (the slot logos, the viewer's picture) and clears it where the spec says not clickable (the logos of the control and allies
     dialogs). If the kit reads `hotornot`, the code stays right.
   * *A list's rows are 32 bytes* (`row_text`: 31 characters): the unit restrictions' rows (`<name>\r<side> <metal>M  <energy>E`, up to about 55 characters) and the room's chat
     lines (up to 127) do not fit. `fe_save` draws the two restrictions lists itself (see the notes) and keeps the chat rows at 31 characters. A row stride that the list gadget
     gives (or a second text pointer) would let the kit draw them and the module drop its own drawing.
   * *`slider_moved` does not move a list's selection with its first row* (4.G.3.1 step 4 says the kit's rule is "a list's selection follows its first row when the slider
     moves"); `fe_save`'s `slider_changed` makes it for the selector's `SLIDER`.

6. **`tools/fake`**: `guis/MSGBOX.GUI` is written by `gui_front.py` of the main tree only; `gui_save.py` writes it when no other plug-in did (the spec's panel 372 by 272 at (116, 82),
   `OK` at (264, 208), 80 by 42), as `gui_mp.py` does. `gui_save.py` also adds the two sound names `MULTI` and `ALLY` to `gamedata/allsound.tdf` when the table has not got them.
