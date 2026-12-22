# Changes that fe_camp.rs needs in shared files (none was made)

1. **`fe_end.rs`, `state5`, the arm `_` (frame d), the reopened screen** (4.F.7, "Coming back to the screen from the frontend", spec 4.F.7 last paragraph).
   After `open_screen(); e.state = 7; e.sub = 0;` add: `if crate::fe_camp::take_reopened() { gui::blit_layers_dirty(); state7(); }` (the frame goes on with the
   copy of the layers `blit screen 0 0 640 480 ENDMSN.GUI 0 0` and the first run of end state 7, its first update included, and ends where that run ends).
   `fe_camp::take_reopened()` is true once after the screen was opened again from the briefing's PREVIOUS. Without it the screen is complete but its frame d ends
   after the redraw.

2. **`gui_in.rs::update`, `fe::hook_before_select`** (4.3.13 step 7: "the first gadget that is selected ends the pass; when a keyboard command selected a gadget the pass
   ends after gadget 1"). The briefing's two hot spots draw each frame unless a gadget before them was selected. The hook is called with no knowledge of the selection;
   `fe_camp` takes it from its own `selected` handler (after the update) and guesses a keyboard selection of `SHUTUP` from the mouse event's kind. Pass `selected: Option<usize>`
   and `forced: bool` to `hook_before_select` (and so to the modules' `hook_select`), or keep them in `gui::W` (`ww.selected` is used for other purposes).

3. **`gui.rs::draw_label`** (4.3.9 "Label", FNT fonts "(Unrecorded)"; frontend 4.B.6.3, 4.B.7.2). A label whose `fontnum` selects a font gadget (kind 7) should draw `text` items
   (`<font file name lower case> <colour> 254 254 x y <text>`, the colour being the label's `colorf` as a palette index drawn directly, not through C), in the order of the
   redraw (before the selection box). `fe_camp` draws them itself after the redraw (so its items come after the selection box) and leaves the kit's text of those labels empty;
   when the kit does it, delete `brief_texts` and give the line labels their text. The kit would also need the `filename` of the font gadgets (`read_gadget` keeps only `text`).

4. **`gui_in.rs::keyboard` (Up and Down on a list)**: call `crate::fe::hook_list_changed(l, i)` when the selection changes, as `list_act` does for a click (4.B.5.5: "when its selected
   row changes by a click or by the Up and Down keys, its change rule runs"). `fe_camp::camp_check` does the same comparison in every update and works without it.

5. **`gui.rs` list rows** (`row_text`: 32 bytes each): the campaign and mission names are strings of any length in the spec (4.B.4); a longer name is cut at 31 bytes. A bigger
   stride (64) in `row_text`, `draw_list` and the owners that fill rows (`fe_skirm`, `fe_camp`, ...) would remove the cut.

6. **`fe_skirm.rs::start_frame`** (4.F.13: "a skirmish start ... resets" the campaign mission status): it should set `fe_end::en().status` to 25 times `b'U'` and a 0. (Not this
   chapter's file; the new game screen's start does it for a campaign.)

7. **`fe_end.rs`, `update_end`/`update_plain`** run no `after_update`, so a handler of an end-state layer cannot use `fe.pend` (a pending action is never run in end states 7 and 8).
   `fe_camp::end_start` sets `fe.mode` and `fe.stage` directly for that reason. No change needed unless another chapter wants `pend` from the end screen
   (`LoadGame`, `SaveGame` of 4.F.7 are `fe_save`'s).
