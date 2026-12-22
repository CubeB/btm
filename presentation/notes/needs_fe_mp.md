# What `fe_mp.rs` needs of the shared files

1. **fe_save.rs (4.G.2)**: `pub unsafe fn open_room()` (called by `fe_mp.rs` where 4.E.1 and 4.E.7 say the room opens: a connection that succeeded with Host on a serial or modem provider, a join that succeeded,
   `Next` of the new game screen), and where the room is left, `crate::fe_mp::leave_room()` (4.E.1: back to the game list stage, or to the provider stage for a modem or serial provider; call it with the room's layers closed).
   The module's own worktree needed a one-line stub `pub unsafe fn open_room() {}` to compile; it is not delivered.
2. **gui_in.rs `keyboard` (4.3.10, 4.E.1)**: Up and Down on a list change `sel` and `first_row` but call neither `fe::hook_list_changed` nor `list_to_bar`, and do not copy the row to the lists of the group. `fe_mp.rs` works around it
   in `hook_select` (`track_list`); if the kit does it (copy, `hook_list_changed`, `list_to_bar`), `track_list` can go (it would run the rule twice otherwise).
3. **gui_in.rs `move_to` and `input_act` (E-Q1)**: a text input that becomes current longer than its `maxchars` is emptied by 4.E.1 (E-Q1); the kit does not. `fe_mp.rs` does it in `hook_select` (`eq1_check`) for the keyboard's navigation.
4. **gui.rs `size_bar` (4.3.8 and 4.E.1)**: the bar of a list is active for `rows > floor((h - 2) / step)`; 4.E.1 says `rows > floor(h / step)`, and `size_bar` leaves the bar alone for 0 rows. `fe_mp.rs` overrides the activity after `bar_from_list`.
5. **fe_skirm.rs (4.E.3 step 5)**: the provider screen refreshes the multiplayer map list (no display). `make_list` is private; nothing of fe_mp reads the list, so nothing is called. If chapter 4.C wants the refresh to
   forget its cache (`list_ok = 0`), it needs a public entry.
6. **tools/fake**: `guis/MSGBOX.GUI` is written by no stored plug-in; `gui_mp.py` writes it when no other plug-in did (the spec's panel 372 by 272 at (116, 82), `OK` at (264, 208), 80 by 42).
