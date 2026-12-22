# The frontend part of the presentation module: how it is built

Source: `specs/presentation-frontend.md` (the spec; "4.X.n" is its section), `specs/presentation-interface.md` ("kit 4.3.n" is its widget
kit, section 4.3). The frontend is the module's frames with **no view**: the menus, the loading screens and the end-of-game screens.
The crate and its other parts are described in `DESIGN.md`. Read this file before touching `fe*.rs`.

## Files

| File | What |
|---|---|
| `fe.rs` | the state `Fe` (at `R_FE`), the frame (`frame`, `menus_frame`, `body`, `update_once`, `after_update`), the pictures and their cache (`pic_request`, `pcx_read`), palette and cursor, the loading frames, the dispatch of selected gadgets (`selected`, `on_close`, the hooks) |
| `fe_main.rs` | the main menu with its sparks (4.A.3, 4.A.4) and the single player menu (4.B.2) |
| `fe_skirm.rs` | the skirmish screen, the map selector, the match setup (4.C) |
| `fe_end.rs` | the end of a game: the statistics copy, the end states, `ENDMSN.GUI` and its bars (4.F.1 to 4.F.7) |
| `fe_msg.rs` | the generic message box: `fe_msg::open(text, wrap, shown, fit)` asks for one, it opens after the update that asked (`dlg::msgbox` makes it) |
| `fe_camp.rs` | the campaign screens (4.B.3 to 4.B.11), the campaign parts of 4.F |
| `fe_opt.rs` | the options screens and dialogs (4.D) |
| `fe_mp.rs` | the multiplayer menus (4.E) and the game type 3 end states (4.F.8) |
| `fe_save.rs` | the multiplayer battle room, its dialogs, the unit restrictions, the saved-game screens (4.G) |
| `gui.rs`, `gui_in.rs` | the widget kit (kit 4.3): `gui::open`, `redraw`, `full_draw`, `close_top`, `set_text`, `find_exact`, `update` |
| `ui.rs` | the input: `fe_update`, the mouse queue (`mq`), the key queue (`key_pop`, `key_head`) |

## The memory

All of the frontend's state is in the **frontend region** `mem::R_FE` (4 MiB, zero at the start, outlives the match load's reset of the
permanent arena). `Fe` is at `R_FE`; `B_ADDR`, `D_ADDR` are two 640 by 480 buffers; `Sk` is at `R_FE + 0xD_0000`, `End` at
`R_FE + 0xF_0000`. **Give your module its own offset inside R_FE** (campaign `R_FE + 0x10_0000`, options `R_FE + 0x14_0000`,
multiplayer `R_FE + 0x18_0000`, saved games and the room `R_FE + 0x1C_0000`; each up to 0x4_0000 bytes) and put a `#[repr(C)]` struct there
(`unsafe fn st() -> &'static mut S { &mut *((R_FE + 0x10_0000) as *mut S) }`), made zero in the module's `load()`.
Whatever a layer needs only while it is open may come from the permanent arena (`mem::alloc`, zeroed, reset at a match load) or, for one
frame, from the temporary arena (`tmp_mark`, `tmp_alloc`, `tmp_release`; **nothing in it lives from one frame to the next**).

## The window and the stack: the two hard limits

* The data window of the module is 32 KiB and about 4 KiB of it are free for the whole frontend. **A `b"..."` literal is data.** Write
  every text of the spec (messages, button texts, file names, gadget names, help texts) with the macro `text!("...")` (`mem.rs`): its
  bytes are the immediates of stores, not data, and it gives a `&'static [u8]` in a buffer of the ring of 64 string buffers (valid until
  64 more buffers are made: use it at once, copy it if it must live longer). A comparison is `n == text!("SINGLE")`. At most 319 bytes.
  A literal of 3 bytes or less may stay a `b"..."`. Do not make `static` arrays or tables of strings; compute or keep tables in your region.
  `build.sh` prints `__stack_pointer`: it must not go above 720896, and every KiB your file adds to it is a KiB the others lose; report the
  number before and after in your notes.
* The stack is 4096 bytes: no big local arrays (use the regions or `tmp_alloc`), no deep recursion, and **never copy a `Gadget` (about 470
  bytes) onto the stack more than once at a time** (use `&*gui::gad(l, i)`).

## The frame (fe.rs)

`Frame` calls `frame::run()`; for a frame with no view that calls `fe::frame()` after the frame's events. `fe::frame()` runs the mode
(`fe.mode`): `MODE_MENUS` runs `menus_frame()` by `fe.stage`; `MODE_LOADING` the loading frames; `MODE_END` the end states; then it draws the
cursor line. **One `Frame` call is one frame of the list** (4.A.1.1): FrameBegin and FrameEnd are made around it. A frame ends at the
points 4.A.1.1 lists (a *blank*, `fe::blank()` = `clear screen 0 0 640 480 0`, is the usual one); **what a handler or an opening
does after such a point belongs to the next frame**, so a screen's opening is a small state machine: the opener draws up to its blank and
sets `fe.stage` to the stage of its next frame, and `menus_frame` runs that stage in the next call.

* **Stages.** `fe.stage` names what the next menus frame begins with. Yours are numbered from your base (`ST_CAMP` 100, `ST_OPT` 200,
  `ST_MP` 300, `ST_SAVE` 400): `fe::menus_frame` calls your `stage(st) -> bool` for a stage it does not know; return true when the stage is
  yours. A stage function does its opening work, sets `fe.stage = ST_RUN` and calls `fe::body()` (the frame of the top layer), or sets
  the next stage of its own and returns.
* **`fe::body()`** is a frame with a top layer: `gui::blit_layers_dirty()` (the layers that are dirty are copied to `screen`), one update
  of the top layer with the second take of 4.A.1.2 (`update_once`), then `after_update()`.
* **Handlers.** A selected gadget of a layer whose owner is `gui::LK_FE` reaches `fe::selected`, which asks your `selected(l, gi, btn)
  -> Option<bool>`: `None` when the layer is not yours (it is checked by the layer's name: `l.is(b"NEWGAME.GUI")`), `Some(true)` when the
  layer stays (the selection is cleared: set `gui::w().hot = -1`), `Some(false)` when the layer closes (the kit closes it after your
  rule; your `on_close(l) -> bool` runs first, before the targets are freed). **A handler runs inside the update, before the layer
  closes, so it must not open the next screen**: it sets `fe.pend = P_xxx` (your `P_CAMP + k`) and returns; `fe::after_update` then calls
  your `pend(p) -> bool` in the same frame, after the update and after the kit's close, where the next screen's items belong
  (4.A.1.4). A handler plays its sound (`fe::play(text!("BIGBUTTON"))`: `Play(name, -585, 0, 0, 0, 0)` by the table's name, case does not
  matter) and sets the cursor (`fe::set_cursor(20)` hourglass, `19` normal; the update sets normal when the pointer is inside the top
  layer, 4.A.2.1).
* **Hooks**: `hook_select(l)` before a selected gadget of the top layer is handled (the key record, 4.B.2.6), `list_changed(l, gi)` after a click
  changed a list's selection, `slider_changed(l, gi)` after a slider's knob moved (a drag, a step, an end button).
* **`load()`** of each module makes its state at `Load`; there is no `match_start`: a match load resets the layers and the arena, and the
  frontend's region lives on.
* **Messages**: `fe_msg::open(text, wrap, shown, fit)` (4.F.9); it opens after the update of the frame that asked.
* **Pictures**: `fe::pic_request(name, false)` is the picture cache of 4.A.5.1 (the decode makes its `pixels` item; a kept name makes
  none), `fe::set_backdrop(l, name)` makes it the layer's backing picture, `fe::backing_target(l, file)` the target-only backing picture of
  4.C (no `Pixels` call). `gui::ctab_zero`, `gui::make_ctab_with(palette)`, `fe::give_palette(p)` are the palette and the colour table.
* **The clock**: `fe::menu_tick(g().frame)` is the menu tick T of 4.B.1 (the update gets it already: `ww.clock`).
* **Calls of the host**: through `crate::display::*` (names are spelled for the host by the wrappers: pass a name with its spaces),
  `crate::interface::StartMatch`, `crate::sound::*`, `crate::files::*`, the helpers `crate::fs::{read_tmp, read_range, exists, list}`,
  `crate::tdf::load_tmp` (a TDF in the temporary arena), `crate::formats::Gaf`. The frontend never calls `Send`, `Console`, `Pause`.
* **Sounds**: `fe::play(name)`; a music request has no call (a gap, say so in the notes).

## An example: a whole screen (fe_skirm.rs)

`sk_open()` (called after a handler: the first act is a blank, so the frame ends) → stage `ST_SK_FULL` → `sk_full()` in the next frame:
`gui::open(b"SKIRMISH.GUI", modes, gui::LK_FE)` (the kit reads `guis/SKIRMISH.GUI`, lays out and makes the full draw, 4.3.5), then the
setup code adds gadgets (`fe::new_gadget(l)`, fields of `gui::Gadget`: `kind`, `x`, `y`, `w`, `h`, `attribs`, `text`/`tlen` via
`gui::set_text(l, i, text, pick_quick_key)`, pictures with `set_picture`), sets the backing picture, `gui::redraw(l, true, false)`, then
`fe::body()`. Gadgets are found by name: `gui::find_exact(l, b"MapName")`; `gui::set_active(l, i, bool)`; a gadget of a layer whose file
gives its text in `text` is drawn by the kit; the code only changes what the spec says the game changes.

## What the display wants

The digests compare items **in order** with their areas and their layers: an item you draw that the spec does not state, or in another
order, is a difference. Draw only what the spec says, with the calls the kit gives for it. `docs/display-log.md`, "Kinds", says what each
item is. Names in the log are spelled by the host wrappers (a space becomes `%20`): pass the real name.

## Testing locally

`tools/README.md` describes the local host (`harness2.js`) and the made-up game directory (`tools/fake`). For a screen no stored scenario
reaches, make a synthetic recording of the menus with `tools/synth_menus.py` (a list of frames and their input events) and run the host on
it; add the made-up `guis/*.GUI`, GAF entries and files of your screens in a new plug-in `tools/fake/gui_<yours>.py` (see `gui_front.py`).
What the host writes is a display list (`PREFIX.display.txt`): check it item by item against the spec's statements. A crash (`unreachable`)
in the host is a trap of the module: find it.

## Rules (from the task)

No code or data keyed to a scenario, seed, map name, frame, tick or recording; every rectangle, number, text and sound name comes from the
spec (or the game's data files, read at run time) with its section named in a short note; where the spec says (Unrecorded) implement what
it says and nothing more; where it leaves a rule open write the point in your notes (`notes/<your file>.md`: what you built, each rule
of the spec with its section, each point where the spec is open or unclear, each gap of the kit, and the `__stack_pointer` before and
after). The maintainer merges the notes into `IMPLEMENTATION-NOTES.md`.
