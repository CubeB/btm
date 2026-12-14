# Spec questions of the interface part (third session)

The earlier questions of the presentation module (the sound part, the battle view, the interface part's J-Q1 to J-Q7) are in
`presentation/SPEC-QUESTIONS.md`; this file adds a new section and keeps them as they are.

## K-Q1. Eight scenarios differ in `ordered` at the first draw of a layer whose `.GUI` file the kit does not give; every local check says equal

**What the gate says.** req4, req5, req6 (`all`) and req7 (`tier`) give the same first differences in `interface`, all `ordered` (the count of the
scope equal): `ui-dialogs` frame 108 (tick 61), `ui-held-timers` 179 (176), `ui-share-chat` 19 (16), and `view-anti-alias-off`,
`view-picture-again`, `view-shading-off`, `view-shadow-again`, `view-shadows-off` frame 31 (21). Each is the frame that opens a layer for the first
time in that scenario from a file whose fields no list shows: `YESORNO.GUI` (the exit question, 4.8.4), `SHARE.GUI` (4.8.6) and the merged
`VISUALRT.GUI` (4.8.3). Every other frame of these scenarios up to the first difference is equal, `ui-message-keys` and `ui-score-panel` (which open the
options panel and the speed page) are `equal`.

**What the local check says.** `presentation/tools` replays a recording through a host of my own with made-up game files (`tools/fake`, written from the
spec's statements and the stored lists) and compares with the stored lists. For the eight frames the module's items equal the stored items one by one,
areas included where the local host knows the picture sizes (`tools/cmpiface.py`, `tools/cmplist.py --area`, `tools/cmplayer.py`), the cursor lines equal, and
the counts of the spec's draws agree (247 interface items in frame 108, 464 in frame 31 of the view scenarios, 446 in frame 19 of `ui-share-chat`).
The strongest check is `tools/hbcheck2.py`: it builds what the gate builds, the `io` digest of the interface scope (the frame line, the interface
items in the order drawn, the cursor line, `HB` as `docs/display-log.md` gives it), with the stored areas put where the local host has none, and compares it
with the `io` column of the stored `scopes.txt`. For `ui-dialogs` it is equal in 120 of 121 frames from 4 to 124, frame 108 included; the one that is not,
frame 33, differs only in the `pixels FLIPSURFACE` line, whose hash the local host does not compute (the gate has it equal). Function and block coverage of the
module (`tools/covinstr.py`) shows that frame 108 runs one function that no earlier frame of the scenario ran, `open_question`, and nothing else new but the
exit menu's `EXITGAME` branch.

So with the data I can build, the module's output is the stored output, and the gate's answer differs; the difference is in something the module reads
that I cannot see: the stock files (or the host). I cannot find it by guessing against the gate (each guess is a submission).

**What would settle it** (any of these):

1. The gadget tables of the stock `guis/YESORNO.GUI`, `SHARE.GUI`, `VISUALRT.GUI` and `EXITMENU.GUI` (and `ARMOPT.GUI`, `PREFS.GUI`, `SPEEDSRT.GUI`) in the form
   the frontend spec gives for the frontend's files (4.G.4.1 gives `YESORNO.GUI`: `HEADER` 112, 118, 400 x 100, `CHOICE1`/`CHOICE2` 95 x 20, `TITLE` 25, 25, 350 x 20,
   `attribs` 2): kind, name, x, y, w, h, `attribs`, `assoc`, `colorf`, `colorb`, `status`, `stages`, `quickkey`, `grayedout`, `link`, `text` of each gadget and the panel's
   `panel`, `crdefault`, `escdefault`, `defaultfocus`. The interface spec's 4.8.3, 4.8.4 and 4.8.6 give the positions and the order, not these fields, and the module
   reads them (a label's `attribs` 1 / 2 / 4 and `colorb`, a slider's `assoc`, a button's `quickkey`).
2. A statement of the first item in which the module's frame 108 (or 31, or 19) differs from the stored list, which is what the gate's `ordered` does not say.
3. A statement that a rule of the widget kit that the spec writes for the three files is not the whole rule (4.3.9, the label: the frontend spec's 7.A.4 measures the
   width of `v3.1` for a label with x -1 in the large font `hattfont12` although the label is drawn in the small one; 4.3.9 does not say which font the width of
   the x -1 rule is measured in, nor whether the x is made again at each draw or only once).

**What the module does meanwhile** (so that the answer can be checked against it): a label with x -1 is placed at floor((panel w - W) / 2) at each draw, W in the small
font; a label with `attribs` bit 1 keeps its file width (the frontend spec's selector, 4.C.7, wraps a label marked `shrinks` at its file width of 235); the other label rules are 4.3.9's.

## I-Q1. What does `Yes` on the exit question do with the main-menu intent?

Interface spec 4.8.4 (the question's gadget table): `CHOICE1` with the main-menu intent is "the battle ends and the frontend opens (frontend spec #1289;
Unrecorded)". 4.8.7 lists the main-menu intent among the unrecorded features. The frontend spec says only, in 4.A.3.1 (line 591), that "whenever the frontend returns to
the main menu (... the end of a match) the opening of 4.A.3.1 runs again", and, in the battle spec's state table, that the button queue is emptied when the main menu
opens; none of them says which `Frame` call ends the match, what closes the layers of the battle (the question, the options layer, the side panel, the targets of the
match) nor how `Frame`'s own return value or the `view` of the following frames change. No stored run takes this branch (`ui-dialogs` ends on the desktop intent).

Evidence: the kit's `presentation-interface.md` and `presentation-recordings.md` have no frame with a view followed by menu frames of the same run; `frontend-skirmish`
and `frontend-endgame` start in the menus and go the other way. So the module's `CHOICE1` with the main-menu intent plays `EXIT` and leaves the question open (the
layer stays), which is not what the spec describes; I did not guess a sequence of closes, blanks and a state reset. Question: what are the calls and the state
changes of the frame that handles this `Yes` (is it `Send PLAYERS_LEAVE_GAME` too, as the desktop intent does; does `Frame` return 0 and the next frames carry no view)?

**Answered (sixth session):** the spec's 4.8.4 now says the module's choice for the main-menu intent: `Yes` plays `EXIT`, sends nothing, the question stays and `Frame` returns 0; and for the restart dialog, `RESTART` plays `OPTIONS` and closes, never sending `PLAYERS_LEAVE_GAME`. The module does so (the restart dialog has its own handler since this session).

## I-Q2. Which file is `UNITINFOx.GUI`, and what is in the unit info dialog (key 226, F1)?

Interface spec 4.7, the row for code 226: without Shift "the layer `UNITINFOx.GUI` (section 4.3.3)" opens, for the hovered button's unit type or the hover unit's type; "its contents are not stated here". Section 4.3.3 (line 859) mentions "the lines of the unit info dialog" as labels that code adds to a layer after its layout.

Evidence: a search of the interface, battle and frontend specs and of `/data/docs`, `/data/reference` for `UNITINFO` finds the FBI section `[UNITINFO]` only. No spec gives what `x` is (a side letter, a language, a number), the file's gadgets, the labels that are added (which unit keys, in which order, at which y), the panel's size, its modes, its Enter and Escape gadgets, nor how it closes. Without them an opening would invent a file name that may not exist (`gui_exists` would fail and nothing would open) and the lines of a dialog nobody describes. The chat line's guard (code 13 is ignored while this dialog is open, spec "The chat line and `Console`") depends on the same dialog.

Question: what is the layer's file name (the value of `x`), and what does the dialog hold and do (labels, size, modes, buttons, close, sounds)? Until the spec says, the module makes nothing at F1 and the chat line has no such guard (Unrecorded in both: no stored scenario presses F1).

## I-Q3. Do the labels of a message box have the flash level 0 or 15?

Interface spec 4.3.9 (and the layout paragraph, line 859): a label that code adds to a layer is laid out by the next full draw, which makes its flash level 0 (so its glyphs are `sprite`, never `sprite_lit`). The frontend spec's 4.F.9 (step 7, and "The message box (shared)") makes the message box's labels "centred, `sprite_lit` row 15" and adds them with `colorf` 15 and then runs a full draw of the layer ("the layer is fully drawn again at the new size and position", step 7). By the interface spec's rule that full draw would lay the labels out and set them to 0.

The module follows the interface spec (the labels are laid out by step 7's full draw: `sprite`). No stored frame holds a message box, so nothing shows which is right. Question: is a message box's text drawn with `sprite` (flash 0) or `sprite_lit` row 15?

# Spec questions of the files port (second session)

## L-Q1. The crate needs Rust 1.88 and the VM has 1.87.0; there is no `rustfmt` or `clippy` here

**Evidence.** `rust-toolchain.toml` names 1.99.1, which cannot be fetched here (`rustc 1.87.0`, no `rustup`, and no `rustfmt` or `cargo-clippy`; only crates.io is reachable). With 1.87.0, `cargo check -p btm-files` stops with `E0658: use of unstable library feature slice_as_chunks` at `files/src/cob.rs:546` and twice in `files/src/three_do.rs` (`slice::as_chunks` is stable from 1.88). Nothing else of the crate or of the new code needs more than 1.87.

**What I did.** I left the three calls as they are (the instruction was to ask, not to work around), built and tested a scratch copy of the tree with only those calls replaced by `chunks_exact`, and wrote down in `IMPLEMENTATION-NOTES.md` what ran there and what did not (`cargo fmt --all --check` and `cargo clippy ... -D warnings` could not run at all).

**What would settle it.** Either confirm that the host builds with 1.99.1 (then nothing changes), or allow replacing the three `as_chunks` calls by `chunks_exact`, which gives the same values and builds on both toolchains. The host should run `cargo fmt --all --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` on the branch, since I could not.

## L-Q2. What a COB, GAF or 3DO file that cannot be read gives

**Evidence.** `docs/files-gate.md` ("Malformed COB, GAF and 3DO files") says the game reads outside the file there and no vector calls one, and "Where 3.1c stops the game with an error message" names only a chunk that cannot be unpacked and a TDF file that cannot be parsed. The loader writes the `fatal` line for a COB, GAF or 3DO that its reader refuses (a table past the end, a limit of `GafLimits`), since there is no value to write. If the reference's loader answers `null` there, the two differ on files that no vector holds. No vector is affected.

## O-Q1. Does the `orders` entry carry binding budgets although it is blocked?

**Evidence.** `/data/wasm/modules.json` entry `orders` has `"blocked": true` and also `fuel_budget` 638590 and `size_budget` 98100. `orders.md:52` and ABI 4.2 say a blocked entry has neither; `/data/README.md` says they are provisional values measured from a clean-room module. The module is 75026 bytes, inside 98100; its fuel was not measured.

**Question.** Are the budgets binding for the module, or ignored (`not_judged`)?

## F-Q1. `Feature#0.anims` of `features/mission-build-unit` is judged `Gaf#?` (load slot `LoadFeatureType`, call 3)

**Evidence.** The verdicts of req1, req3 and req4 (kit `interfaces-v213`, `reference-traces-v109`) give, for `features/mission-build-unit` only (the five other
recordings are `equal`; calls 0 to 2, `LoadFeatureFileList`, `NopAfterFeatureEnum` and `InitFeatureAnimPool`, are not reported):
`{"call": 3, "field": "Feature#0.anims", "phase": "LoadFeatureType", "status": "differs", "tick": 0, "value": "Gaf#?"}`.
- req2 was a probe: it wrote the hex of the address `LoadAlloc` returned for the GAF copy and the size `files.LengthByName` gave into `Feature#0.description`; the verdict's
  `value` was `"101b85b00000322c"`: the copy is at 0x101b85b0 (inside the load region) and the size is 12844, the size of the `f` line. So the file is read in full and
  the field holds the address of a `LoadAlloc` allocation, as the spec says (section 4, "A loaded GAF"; E12).
- req3 made the copy in a second `LoadAlloc` buffer (not the buffer `files.ReadAt` filled) and req4 stored the address 8 bytes inside the allocation: the same verdict.
- `docs/replay-format.md`, "A pointer into a table a module built", binds a recorded name to a module's address for a frame table or a damage table, and says that an
  unbound pointer into an allocated part of the load region reads `?load`, which equals any name that is not `null`. `Feature.anims` has the target `Gaf`
  (`data/replay_schema.json`: `{"name": "anims", "kind": "ptr", "target": "Gaf"}`, and the kind `Gaf` is `type char`, no fields, as `alloc` is). The reading `Gaf#?`
  looks like the `alloc#?` that `units` met for `MovementClass.name` (its SPEC-QUESTIONS Q3, answered there by a rebuilt judge).

**Question.** Does the judge at `interfaces-v213` bind a `LoadAlloc` address to the recorded name of a `ptr` field whose target is `Gaf` (`Feature.anims`)? The spec
(section 4, 2 and 7) says it does. If it does not, the module cannot make the field read equal, and no field after it in the call is visible in a verdict (nor the calls 4
to 480 of the recording: `LoadFeatureType`, `PlaceMissionFeatures`, `StampFeatureMetal`, `FindOrLoadFeatureType`, `ResolveFeatureLinks`). The module is written from the
spec for all of them and tested only against a made-up game directory (`features/tools/loadtest.js`).

**Answered (tenth session):** the kit `interfaces-v215` has a replayer that binds a module's own GAF copy: `Feature.anims` must be an address inside a `LoadAlloc`
allocation of the module, and 0 for a type whose `anims` the recording leaves null (`docs/replay-format.md`, "A pointer into a table a module built"; spec section 4
and 7 now say so). The module already stores a `LoadAlloc` address (and 0 for a `REUSE` type); resubmitted at v215.
