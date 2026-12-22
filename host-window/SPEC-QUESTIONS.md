# Spec questions of the windowed host (`specs/host-window.md`)

Only Q1 blocks anything. The others are places where the spec or the kit was silent or unclear, and the reading I took.

## Q1. The `raster` group judges the `a` and `l` letters of a `model` item, and the spec says no list marks them

**Spec.** `specs/host-display.md`, section 2.2, ends with "(Known gap: the lists of the pinned kit do not mark the options
that turn off the lit structure or the anti-aliasing. A host draws with both on, as this spec states, and what 3.1c drew
with either off is not judged.)", and "The `draw` letters" lists the letters `s m t z u n h v r p` only.
`specs/host-window.md` section 2.2 says the gate host's executable and its groups stay as they were, `equal`.

**Kit.** `docs/display-log.md` of this kit (`interfaces-v192`, `reference-traces-v99`), the `draw` field of a `model` item,
says: "`l` and `a` come after `p`, and state an option on each item with `s` (a structure) at that item's frame: `l` is on it
exactly when the shading setting is off, and `a` exactly when the anti-alias setting is off. A picture made on that frame ...
is made under that state: with shading off the picture of the structure has every face in its flat colour and none lit by
the light, and with anti-alias off the picture is drawn at its own size and not at twice the size and scaled down."

The stored lists carry the letters. In `reference/displaylists/view-anti-alias-off.txt.xz` the structure items of the
frames after the options menu closes have the draw string `smtzua` (46 items); in `view-shading-off.txt.xz` they have
`smtzul` (46 items); in `view-shadows-off.txt.xz` there is neither letter. `raster/view-anti-alias-off` and
`raster/view-shading-off` are two of the 54 vectors of the `raster` group of this kit (the group had 37 in the kit the
earlier sessions of `host/IMPLEMENTATION-NOTES.md` were written against).

**What the gate says.** Request req1 (the gate host with the rasteriser moved into a library) and request req2 (the
executable as it was before this branch, sha256 `9945136c...`) give the same answer: `raster` `differs`, 52 of 54 vectors
`equal`, and the two vectors above differ at tick 28, first at a `terrain` item's pixel (422, 228) (`where`:
`{"item": 8, "kind": "terrain", "part": "pixels", "x": 422, "y": 228}`), with identical hashes for both lists (the
host draws both with both options on, so they are the same frame). `raster-made` is `equal` on all 26. So the two
differences are not caused by this branch: they are in the host as it was.

**The question.** The spec says the host draws with both options on and that the other state is not judged; the gate
judges it, and the kit says the letters are in the lists. Which is right? If the host is to draw a structure with `l`
(flat colours, no light) and `a` (at its own size, no doubling and shrinking), the spec needs the rule: how a face's flat
colour is taken with `l` (the colour word of the face, as a face with no light?), what the shrink and the shadow picture
become when the picture is not doubled (the shadow picture's size, the origin `xo yo`, the shrunk composite), and whether
the kept picture made under one state is drawn as it is under the letters of a later `k` item (the kit says it is).
I did not guess these rules: the frames of the two vectors are held out of the kit (the retail game files are not on this
machine either), so a guess could only be tried against the gate. The gate host is left as the spec describes it.

## Q2. Where does btm's CI find the kit that the smoke check reads? — ANSWERED (handled in the CI workflow, see the notes)

Section 7.1 reads `reference/core/raster-made/<name>.txt`, `reference/rastermade/frames/<name>/20.bin.xz`,
`reference/scenarios/<name>.txt` and `tools/rastermade.py` of the kit. In this machine the kit is `/data`; the repository
checkout of `main` has none of these paths. `host-window/smoke.sh` takes the kit from `BTM_KIT`, else `/data`, else the
repository root, and the workflow `.github/workflows/host-window.yml` sets `BTM_KIT` to the workspace. If the kit is in
another place in CI (an artifact, a second checkout), the workflow's `BTM_KIT` is the one line to change.

## Q3. Which slots are "the rest of the host's"? — ANSWERED (answered by the spec: the window crate provides the time slots, `host_log` and `host_exit`)

Section 2.1 says the files, threads, memory, time, event-object, ini-file and network slots "are provided as the rest of
the host provides them". The gate host provides none of them (it is a program of the `CORE raster` call only), and no other
crate of the repository has them. I provided the time slots (`host_time_ms`, `host_time_counter`, `host_wall_seconds`,
`host_sleep_ms`), `host_log` and `host_exit`, which the events and the log need, and nothing of the files, threads, mutexes,
memory, event objects, ini files and network. If the window crate is to provide the whole of `interfaces/host.h`, those
need a spec of their own.

## Q4. "What the caller wrote into the frame on the screen is shown within 100 ms of the host's clock" — ANSWERED (answered: shown at the next pump or present)

Nothing tells the host that the caller wrote to the frame on the screen after `host_frame_unlock`. I take the lock and
the unlock of that frame as the signal, and show it at the next `host_pump_events` (and at the next present). A game that
writes there and never pumps for 100 ms is not covered; the clause could say "at the next `host_pump_events`".

## Q5. `xdotool type é` and the keymap (section 7.1, C2) — ANSWERED (answered: the check runs the host, pumping, while xdotool runs)

`xdotool type` binds a spare key to `é` for a few milliseconds and restores the layout afterwards. A host that reads the
key event more than about 12 ms later finds the layout restored and the press has no text (winit reports an unidentified
key with no text, and no `CHAR` can be made). The check passes when the program pumps events while `xdotool` runs, as a
live host does (the smoke check does so), and fails with `xdotool type --delay 0`. The spec could say that the check runs
the host while `xdotool` runs.

## Q6. The monitor of the first size (section 4.3) — ANSWERED (answered: the size may be set after opening)

"The largest multiple that fits the monitor the window is on" cannot be known before the window exists. The host opens the
window at 640 by 480, asks the window system for the monitor it is on and requests the inner size; under Xvfb with a screen
of 2000 by 1500 that is 1920 by 1440 (factor 3).

## Q7. Part A with a retail game directory is not run here — ANSWERED (answered: expected frames are the stored ones; still not run here for lack of a game directory)

Section 7.1 part A reads the stored lists of `ui-debug-keys`, `ui-scroll-groups` and `load-input` "when a retail game
directory is given". This machine has none, so `--retail DIR` is written and not run. Its expected frames are the rasteriser's
own `frame-dump` of the same list and tick (the code of the gate host), not stored files: the kit holds the frames of
those scenarios (`reference/frames/`), which would be the better oracle, and the notes say how they could be used.

## Q8. The Alt Gr

Section 4.6 says a press makes no `CHAR` while an Alt key is held "unless the layout composes the text with the Alt Gr key
(the right Alt key where the layout names it so)". The host takes the right Alt key as the Alt Gr when `winit` reports its
logical key as `AltGraph`, and then lets the text through. No check reaches it (the smoke check has no such layout).

## Q5. Section 7.1, part E case 1: the pointer moves and the 300 ms pause — ANSWERED (answered: the pause is at least 300 ms)

Case 1 starts with a pause of 300 ms and moves the pointer with two `xdotool mousemove` calls 100 ms into it. A call of `xdotool` takes
tens of milliseconds to start, so the two moves can end after the 300 ms. The check
then posts as soon as they have ended, and `T` must return within 250 ms of the post. If the 300 ms is a fixed time of the post, the two
moves do not always fit; I read it as "at least 300 ms".

## Q6. Section 7.1, part D: is a slot call over 50 ms a bound that is repeated? — ANSWERED (answered: yes, it is repeated once like the others)

"every slot call it makes must return within 50 ms" is not in the list of bounds a step may repeat once ("the windows of the notices, the
pairs of a track and a position, the first position after a play, and the pause"). I treat it as a failure that is not repeated. It did not
fail in three runs here.

## Q7. Section 4.8: "from the start of the program" — ANSWERED (answered: from the first call of `host_window_open` or `host_pump_events`)

Part E says "the host takes SIGINT and SIGTERM from the start of the program". The handlers are installed at the first of
`host_window_open` and `host_pump_events` (the first slot that can be waiting on a close). A signal before either ends the process as the
system's default does. No part judges that; I took the start of the program to be the start of the host's use.
