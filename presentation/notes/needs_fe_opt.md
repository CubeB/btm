# What fe_opt.rs needs from files it does not own

1. **`dlg.rs`, `opt_button` (the in-game options menu's `HELP` and `MISSION`), spec 4.D.7, 4.D.8, 4.D.9, interface spec 4.8.2.**
   The arm `b"LOADGAME" | b"SAVEGAME" | b"HELP" | b"MISSION"` only plays `OPTIONS` and stays. Make it:

   ```rust
   b"HELP" => {
       play(b"OPTIONS");
       crate::fe_opt::open_help();
       true
   }
   b"MISSION" => {
       play(b"OPTIONS");
       if game_type() == 1 {
           crate::fe_opt::open_briefing();
       } else {
           crate::fe_opt::open_settings();
       }
       true
   }
   b"LOADGAME" | b"SAVEGAME" => {
       play(b"OPTIONS");
       true
   }
   ```
   (the openers do not play `OPTIONS`: the button's sound is the menu's). Why: the dialogs are `fe_opt.rs`'s; without this nothing opens them.

2. **`dlg.rs`, `exit_button` (the exit menu's `RESTART`), spec 4.D.10.** Replace `open_restart();` by `crate::fe_opt::open_restart();` (after the
   `gui::close_top()` that is already there). `dlg.rs`'s own `open_restart`, `restart_button` and the `LK_RESTART` arm of `selected` are then unused (the new
   dialog has the mission name, the difficulty stage, the picture `bitmaps\drestart.PCX`, the cursor mode 19, and the same sounds: `OPTIONS` for every gadget,
   once more for `Difficulty`, `RESTART` and `CANCEL` close).

3. **`fe_mp.rs` (4.E.3, the network service selection menu's `SETTINGS`)**: the handler calls `crate::fe_opt::open_panel()` after its sound and the
   hourglass, as `fe_main::single_selected` does for `Options`, and then `gui::w().hot = -1; true`.

4. **`fe_camp.rs` (4.B.9, the campaign's `Start`)**: the settings, briefing and restart dialogs read the record of the last `StartMatch`. The skirmish's is
   read from `fe_skirm::sk().rec`; a campaign start should either write its `PresentationMatch` into `sk().rec` or call `crate::fe_opt::keep_record(rec)`
   (copies the 320 bytes; the strings the record points to must stay valid: `campaign` +4 and `map` +8). Used only while `sk().rec`'s first word is 0.
   The briefing dialog finds its text from the record's `campaign` and `map` (the mission's name in the campaign).

5. **`gui.rs`, `draw_label` (kit 4.3.9 and the frontend spec 4.A.5.4, 4.B.7.2)**: a label whose `fontnum` is not 0 is drawn in the FNT font of the n-th font gadget
   (`fonts/<filename>.FNT`) as a `text` item (`Text(font, colour, 254, 254, x, y, text)`, the colour the label's `colorf` as a palette index, not through C), not as GAF
   glyphs. The briefing dialog's line labels and `MOREBAR` (and the campaign briefing's) carry `fontnum` and `colorf` for it.
