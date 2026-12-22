# fe_mp.rs: the multiplayer menus (frontend spec 4.E) and the game type 3 end states (4.F.8)

`__stack_pointer`: 716784 before, 717136 after (+352 bytes of the data window; the build's deepest stack path stays 3440 of 3584).
All of it is **(Unrecorded)**: nothing here was compared with a recording. It was run on the local host with made-up data
(`tools/fake/gui_mp.py`) and a temporary test host (providers, games, modems, connection results given by hooks that were removed again).

## What is built

| Part | Functions | Spec |
|---|---|---|
| entry | `open_from_main` (sets `fe.pend = A_MAIN`; the pend blanks after the main menu's close and sets the stage `S_PROV`) | 4.E.2, 4.A.3.4 |
| provider screen | `prov_step` (flags cleared, palette and colour table, `SELPROV.GUI` opened, blank), `prov_pic` (`selconnect2`, providers, services, `SELECT` the Enter gadget, `DPLAY` rows, shadow bits, redraw, the command line's choice), `prov_selected` | 4.E.2, 4.E.3 |
| address screens | `tcp_open`, `tcp_connect`, `tcp_selected`; `serial_open`, `apply_serial`, `serial_save`, `serial_selected`; `modem_open`, `modem_names` (E-Q5), `modem_accounts_load`, `show_account`, `commit_account`, `save_numbers`, `modem_selected` | 4.E.4 to 4.E.6 |
| connection | `addr_stage`, `conn_step` (success: game list, or for Host on serial or modem the battle room; failure: both flags cleared, the error line set, provider stage) | 4.E.1, 4.E.2 |
| game list | `open_list` (blank), `list_full` (open, picture, texts, redraw), `refresh_show` / `S_REF2` / `refresh_ask` (the two showings of the box, then the host is asked), `fill_columns`, `list_finish` (steps 7 to 9), `selection_rule`, `join_or_watch`, `join_attempt`, `game_selected` | 4.E.7 |
| new game screen | `new_open` (stage `S_NEW`), `new_selected`, `create_rules`, stage `S_SCORE` | 4.E.8 |
| score reporting | `score_rule`, `report_open`, `report_ok`, `report_selected` (the screen cannot open: the count is 0) | 4.E.9 |
| message boxes | `msg`, `show_err` (the error line, width of the line in the large font + 20), `reject_text` | 4.E.10, 4.F.9 |
| lists, inputs | `set_rows`, `select_row`, `copy_group`, `follow_bar`, `set_input`, `focus_input` (E-Q1), `eq1_check`, `track_list` | 4.E.1 |
| end states | `end_state0`, `end_state1` | 4.F.8 |
| for the room | `leave_room` (4.E.1: back to the game list stage, or to the provider stage for a modem or serial provider) | 4.E.1 |
| `mod host` | the answers for gaps G1 to G9 | below |

Stages (`fe.stage`): `S_PROV` 300, `S_PROV2`, `S_CONN`, `S_LIST`, `S_REF2`, `S_REF3`, `S_NEW`, `S_SCORE`, `S_JOIN`. Pends: `A_MAIN` ... `A_REPORT`
(`P_MP` + 0 to 10). The state is at `R_FE + 0x18_0000` (`Mp`, about 25 KB, zero at `load`).

## The gaps (what `mod host` answers)

* **G1** no providers (the list is empty), no command-line provider or address (so 4.E.2 step 4 and 4.E.4 step 3's direct address never act, the code is there),
  no lobby start, no services (the `SERVICEX` copying of 4.E.3 step 7 is written and never runs), **every connection attempt fails**
  (`host::connect`), so the provider stage restarts with the error line `An error occurred trying to use this service`.
* **G2** no list of games: the refresh always fails (`host::games` returns -1). On the screen's opening that is 4.E.7 step 6: the layer closes, the box
  `Invalid TCP/IP Address` opens, the stage is the provider stage. The game list is therefore reached only if the host gave a connection.
* **G3** the settings read as absent at `Load`; every written value (`Nickname`, `Game Name`, `Password`, `TCPADDR`, `SERBAUD`, `SERPORT`, `MODEMNUMBERS`) is kept in `Mp` for the session.
* **G4** the modem names: "cannot give them" (4.E.6 step 1): the modem screen opens with no rows, keyboard mode on, redrawn. The count-0 and the E-Q5 paths are written.
* **G5** no lobby name, no lobby password, an empty host user name. **G6** the local player's password, watching flag and reject reason are in `Mp` (reject 0, never set).
* **G7** no language (the map column is never lowered or translated); the reporting count is 0, so the rule returns "none" (the cursor goes to 20 and back to what it was).
* **G8** the join attempt fails (so a join reopens the game list, 4.E.7's "when it fails"); the battle room opens through `fe_save::open_room()` where the spec says it does (a connection that succeeded
  with Host on a serial or modem provider, a join that succeeded, `Next` of the new game screen). **G9** nothing keeps a cursor mode: see E-Q12 below.

## Reading choices where the spec is open or says two things

1. **Frames.** 4.A.1.1: a blank ends a frame, the rest of what a handler does belongs to the next frame. Where the spec lists "the screen is blanked" **before** "the layer closes" (TCP
   connect, serial `Host`, modem `Host`, `New`), the handler makes the blank and calls `cap::begin()` so the kit's close (and everything the pend opens) is replayed at the start of the next frame
   (as `fe_end::end_close` does). The next screen's work is a stage of the next frame that ends, like the other screens, with `body()` (the copy of the layers and one update).
   Frames of the refresh: frame A ends after the box is opened and the layers copied (`blit_layers_dirty`); `S_REF2` is the second showing and draws nothing (no `blit` call, so it has no item); `S_REF3` asks the host,
   closes the box, builds the columns, runs 4.E.7 steps 7 to 9 and ends with `body()`. The refresh of `Update` does the same in the frames after the handler's.
2. **A stage that a handler asks for runs in the next frame** (4.A "Unrecorded"): after the address screens' closes the connection attempt is the next frame's `S_CONN`; a failed attempt restarts the provider stage in the frame after it.
   For a provider with no address screen the attempt is made at once, in the frame of `Select`.
3. **`SELECT` with no provider** (E-Q13): the chosen provider is the zero record: kind 0, "any other kind", the attempt at once, failing.
4. **Message boxes are not modal** (E-Q7 shows it): the box `Invalid TCP/IP Address` stays under the provider screen that the next frame opens. `Updating...` and `Connecting  (ESC to abort)` are opened with `fe_msg::open` and flushed with `fe_msg::flush` at once (the pend/stage frames do not run `after_update`'s flush before their next step).
5. **The error line** is shown by `hook_select` when the top layer is `SELGAME.GUI` (the first update on which it is the top layer after the line was set: "each frame in which the game list screen is idle"), and by 4.E.7 step 9.
6. **Up and Down on a list** do not run the owner's rule in the kit (`gui_in::keyboard` changes `sel` and sets `changed` only: no copy to the group, no `hook_list_changed`, no bar). `hook_select` tracks the current list's `sel` (`track_list`, rebased by `set_rows`, `select_row`, `rebase`)
   and runs `copy_group` (the selected row, at most rows - 1, to the other lists of the group, and the bar's knob) and the screen's rule. The group copy is of the selected row only, as 4.E.1 says (each list keeps its own first row).
7. **E-Q1** for the keyboard's navigation is also made in `hook_select` (`eq1_check`: the current gadget changed to a text input longer than its maximum, and no button-down in the update, so a click does not empty). A handler's "make current and focused" (`focus_input`) empties as the spec says with `eq1` (not for `NUMBER` after Enter in `NAME`).
   "`JOIN` becomes current and focused" (4.E.6): a button is made current only; a focus on a button would make the kit's `button_act` treat the next update as the release of a press.
8. **Slider activity** is the spec's (4.E.1): active when the rows do not all fit (`n > floor(H / S)`), set after `bar_from_list` (the kit's `size_bar` uses `floor((H - 2) / S)`, which differs when H is a multiple of S, and leaves the slider alone for 0 rows).
   The kit stores a row in 32 bytes (31 characters): a longer map name (127) or account name (128) shows cut. The `memory` column is not stored (no list shows it).
9. **The entry's name field**: the game name is bytes 0 to 15, the map name bytes 16 to 30 (15 characters, trailing spaces trimmed): "the next 15 characters of the 32-byte name field" read as starting at byte 16. `players` is masked to 4 bits, `metal`, `energy`, `pingLimit` to 16 bits, `mode` is bits 11 and 12 of the flags (4.E.7, "The game list rows").
10. **The score rule's "game type 3"**: the multiplayer menus' own game type, taken as 3 (the module has no other fact before a match). Join success: `blank`, then the rule in the next frame (stage `S_SCORE`), then the room. `Next`: the rule (stage `S_SCORE`) then the room. A positive count would open `REPORT.GUI` (dim and centred, `scorebg` with its palette, cursor 19) and `OK` moves on to the room stage (both openings end in the room: the game's creation is out of scope, G8). The `ReportError` picture and box are not made (unreachable, and the game data has no such picture).
11. **A service result 0 "ends the game"** is `fe.pend = P_EXIT` (the main menu's `EXIT` rule: blank, `Frame` returns 1).
12. **A layer file that is missing** (not in stock data): the provider, game list and new game screens return to the main menu / the game list; the address screens go back to the provider stage. Nothing in the spec says it.
13. **Provider step 5** ("the multiplayer map list is refreshed", chapter 4.C, no display): not made here (`fe_skirm::make_list` is private and nothing of this chapter reads the list); the effect would only be the map files' cache.
14. **End state 1** (4.F.8): frame 1 = the first update with its second take, the check of the top layer, the message log (`a_msg::draw_log`), a second plain update, the copy of the layers; frame 2 does nothing (it does not update either). The copy surface of end state 0 and its draw at (640, 480) make no call (F-Q2: no item).
15. **The TCP/IP screen's direct address** (G1, never): the connect rule runs with its blank, the layer closes, the host flag is the command line's.
16. **Kit quirk worth knowing**: after `gui::open` of a layer whose Enter gadget the file names but the file lacks (`TCP.GUI`'s `HOST`) the kit finds none (-1): Enter does nothing unless `ADDRESS` is focused (E-Q8, as the spec says).

## Not tested (no way to reach it)

The service buttons, the command line's provider, `REPORT.GUI`, the reject-reason box of step 8 and the language rule are written and compile but were not run. Everything else was run with a temporary test host:
main menu `MULTI`, the provider screen with four providers, the TCP, serial and modem screens (E-Q5 gives `Modem1`, `Mdm`, `m22`; editing an account; `Dial` with the box and the screen staying, E-Q7), the connection, the game list
(columns, selection rule, grayed buttons, Up and Down, `Update`, join with no name, E-Q3, the error line, E-Q1 by Tab, the failing refresh), the new game screen and `Next`, and end states 0 and 1 of game type 3 with a reject reason (made-up `--gametype 3` run of `endgame-army`).
Run with the stock answers (no providers, nothing connects) the visible flow is: `MULTI`, blank, provider screen with an empty list, `Select` fails, the provider screen again.
