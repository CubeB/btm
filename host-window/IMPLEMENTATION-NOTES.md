# host-window implementation notes

## What was built

`host-window/` is the windowed Linux host of `specs/host-window.md` (sections 4.1 Starting and 4.2 Pacing are stubs in the
spec and nothing is built for them). It is a library (`host_window`) and the smoke program (`smoke`).

| File | What it holds |
| --- | --- |
| `src/slots.rs` | the slots of `interfaces/host.h` the window host provides, as `#[no_mangle] extern "C"` functions with the header's names and signatures: window, events, key state, cursor, display, frame, palette, the `host_sound_*` missing driver, the mixer lines, the music device, the settings, messages, time |
| `src/winsys.rs` | the window (`winit` 0.30): opening it at the largest whole multiple of 640 by 480 that fits the monitor, the pump of the window system's messages into events, the redraw, the pointer confinement, `SIGINT`/`SIGTERM` as the close request, and the hooks of the check |
| `src/gpu.rs` | the path of a frame to the screen on the adapter (`wgpu` 31): the index texture and the palette table, the conversion pass into the frame texture, the scaling pass into a target (the window's surface, or an off-screen texture for the check), the cursor layer |
| `src/display.rs` | the display slots as plain state: the frames, the palette, what was last shown (no window needed) |
| `src/input.rs`, `src/keys.rs` | the event queue (1024 deep, the four kinds never dropped), the held keys and buttons, `buttons`, the SYS rule, the key state, the virtual-key table, the character table, the pointer mapping of section 4.5 |
| `src/mixer.rs`, `src/sound.rs` | the mixer (a function of the requests and the clock to stereo `i16`, no device needed) and the three layouts of a sound file |
| `src/music.rs` | the music device: tracks `music/0.mp3`..`music/98.mp3` through the files layer, the length of a track from its MPEG frame headers, decoding with `symphonia` |
| `src/player.rs` | the music player of `host-display.md` 4.8, "Music": the module's requests on the music device, the fades and the gap, the narration's delay, the pauses and the ends. It finds the end of a play from `host_music_playing`, not from `MEDIA_NOTIFY`: a notice still in the queue could be taken for the end of the play that replaced it |
| `src/audio.rs` | the audio output: the system's default device through `cpal`, or a clock that runs the mixer and drops its output when there is none or when the device fails |
| `src/requests.rs` | what the presentation asks of the host besides frames: the game directory, the sound table, `sound_request` (the fields of a sound-log line), the stream request, the map's size for `dmax` |
| `src/cursor.rs`, `src/listplayer.rs` | the `cursor` line (a frame of the GAF entry drawn as a `sprite` would, its pixels as a layer over the picture shown) and a display list played through the host's own slots |
| `src/bin/smoke.rs`, `smoke.sh` | the windowed smoke check |
| `tests/` | `slots.rs` (the slots with no window, the display slots, the mixer lines), `music.rs` (silent MPEG frames made in the test: lengths, plays, the end notice, stop, pause, with no audio device), `sounds.rs` (requests, counts, `stop_all`, the stream) |

The rasteriser is the gate host's: `host/` now has a library (`btm_raster`, `host/src/lib.rs`) that holds the modules it had
(`formats`, `items`, `model`, `raster`, `tables`, `util`, `vfs`) and a new `run` module with the display-list replay that was in
`main.rs` (`make_renderer`, `advance`, `frame_file`, the `Run` state, and `next_frame`, which stops at every `cursor` line instead
of the first one of a tick). `host/src/main.rs` is the same program calling that library. The gate host's behaviour was checked
as unchanged: all 26 `raster-made` vectors give the answers of the kit with the old executable and with the new one
(`host/tools/cmpmade.py EXE KIT MADE`), and the gate gives the same verdict for both (below).

The interface by which the engine hands the host a display list, the sound requests and the stream request is left open by the
spec (`host-display.md` 2.1); `ListPlayer`, `requests::sound_request` and `requests::stream_request` take them as the spec states
them and are what the engine's live mode (#1703) would call.

## The crates and why

| Crate | Version | Why |
| --- | --- | --- |
| `winit` | 0.30.13 | the window and the input (the spec names 0.30) |
| `wgpu` | 31.0.1 | the conversion and scaling passes (the spec names it); the newest, builds on 1.99.1 |
| `cpal` | 0.18.2 | the audio output (the spec names it); built with the system's ALSA library |
| `symphonia` (feature `mp3` only) | 0.5.5 | the MPEG audio layer III decoder of the music; pure Rust, seeks |
| `pollster` | 0.4.0 | `block_on` for the adapter and device requests |
| `libc` | 0.2.191 | `SIGINT`/`SIGTERM`, the login name |
| `font8x8` | 0.3.1 | the host's own font for `host_frame_text` |
| `lzma-rs` | 0.3.0 | the smoke program reads the kit's `.xz` frames (no `xz` tool is needed) |

Rust is 1.99.1 here, the version of the clean-room VM, of the other crates and of the CI workflows. `Cargo.toml` has `rust-version = "1.99"` and
`resolver = "3"`, so that a new resolution takes, for each crate, the newest version that builds on 1.99. `Cargo.lock` was resolved under
the old 1.87 pin and is unchanged: `wgpu`, `winit` and `cpal` are the newest of their lines; transitive crates held back by that pin are
`ordered-float` 5.4.0 (5.5.1 needs 1.90), `encoding_rs` 0.8.35 (0.8.44 needs 1.88), and the direct `pollster` 0.4 and
`symphonia` 0.5 were chosen for API age, not forced. `Cargo.lock` is committed and pinned (the smoke script builds `--locked`).
`.cargo/config.toml` of the crate turns `crt-static` off: on musl, `winit` and `wgpu` load the X libraries and the Vulkan
loader at run time (`dlopen`), which a static musl executable cannot do. The gate host stays static (its own `host/.cargo/config.toml`).

### The gate builds do not depend on `winit`, `wgpu` or `cpal`

`cargo tree` in each (run in this machine, after the library change):

- `/work/host` (the gate host, now with its library): `core v0.1.0 (/work/host)` and nothing under it. `Cargo.lock` has no other package.
- `/work/wind_meteors`: `wind_meteors v0.1.0 (/work/wind_meteors)` and nothing under it.
- `/work/core`: `engine-core v0.1.0` with `serde_json`, `wasm-encoder`, `wasmi` and their dependencies (`itoa`, `memchr`, `serde_core`,
  `zmij`, `leb128fmt`, `wasmparser`, `bitflags`, `hashbrown`, `foldhash`, `spin`, `string-interner`, `wasmi_core`, `wasmi_ir`,
  `wasmi_collections`); `cargo tree | grep -c -E "winit|wgpu|cpal"` gives 0, and so do the three `Cargo.lock` files.
- `/work/host-window` is the only tree with `winit`, `wgpu` and `cpal`; it depends on the gate host's library by path (`btm_raster`), not the other way.

## How to run the smoke check

By hand, in a machine with `xvfb-run`, `xdotool`, `python3`, mesa's software Vulkan driver (lavapipe) and the alsa library:

    BTM_KIT=/data /work/host-window/smoke.sh

`smoke.sh` builds the `smoke` program (`cargo build --release --locked`), makes the game directory with
`python3 -I $BTM_KIT/tools/rastermade.py build`, and runs

    xvfb-run -a -s "-screen 0 2000x1500x24 -fbdir DIR" target/release/smoke --kit $BTM_KIT --made MADE --fbdir DIR --out OUT

`smoke` takes `--kit` (default `/data`), `--made`, `--fbdir` (the directory `Xvfb -fbdir` writes `Xvfb_screen0` in),
`--out` (the events it saw, one line each, in `events-C.txt` and `events-C2.txt`), `--retail DIR` (a retail game directory:
part A also draws the stored lists of `ui-debug-keys`, `ui-scroll-groups` and `load-input`; not run in this machine, which has
none), `--main-thread` (the check runs on a thread of its own by default, so that the window is opened and pumped off the
main thread; this flag runs it on the main one) and `--parts` (default `A,B,B2,C,C2,D,E,F,G`; `cursor` and `window` are two extra parts of my own, below). It writes
`smoke X: pass` or `smoke X: fail <first difference>` and exits 0 when every part passed. The window opens through
`host_window_open` and the display, frame and palette slots, as the game does.

Output of the last run in this machine (Xvfb, llvmpipe through Vulkan, no sound device):

    smoke: adapter llvmpipe (LLVM 20.1.8, 256 bits) (Vulkan)
    smoke A: pass
    smoke B: pass
    smoke B2: pass
    smoke C: pass
    smoke C2: pass
    smoke D: pass
    smoke E: pass
    smoke F: pass
    smoke G: pass

It ran several times in this machine with the same result, once with four busy loops on the four cores. The CI workflow is not in the branch (the broker's token cannot push files under `.github/`); its text is in the section
"CI workflow for the human to add" below.

What each part does here:

- **A.** The five made lists (`wrap-polygon`, `dither-wide`, `polygon-side-turns-back`, `shard-flat`, `model-noz-unit`) are played
  frame by frame through `ListPlayer` (rasteriser, then `host_frame_lock`, copy, `host_frame_unlock`, `host_palette_create`,
  `host_frame_present`); the frame texture read back (4 bytes a pixel, no cursor, not scaled) must equal the stored
  `reference/rastermade/frames/<name>/20.bin.xz` converted through its palette, and the rasteriser's own frame-dump of the list;
  `host_frame_read` must give the frame presented.
- **B.** A frame holding every index through a palette of 256 different entries (fourth byte not 255) is converted, and the
  texture must be the entries' bytes with alpha 255; the scaling pass into an off-screen target at the factors 1 and 3 must
  give blocks equal to the texture's pixel.
- **B2.** The window is moved to the origin and sized 1500 by 1000 with `xdotool`, `wrap-polygon` is presented, and the
  framebuffer file of Xvfb (XWD, masks read from its header) must show the frame at the factor 2 and offset (110, 20), every
  pixel exactly, and a border of one colour.
- **C.** The `input` lines of the three scenarios are sent with `xdotool` (mouse positions at `(110 + 2x + 1, 20 + 2y + 1)`); the
  host's events are compared in the three groups of the spec, in order. A scripted move to the place the pointer is at makes no
  event on the X server, so a move that repeats the previous position of the script is not expected (the scripts have none; their
  buttons at the previous position are expected with no new move).
- **C2.** The four sizes with the pointer positions of the table, and `Escape`, `space`, `Return`, `bracketleft`, `F10` and `é`
  at the first size.
- `cursor` (extra): a list whose `cursor` line names a GAF entry; the frame texture has no cursor in it, and the screen shows the
  frame with one frame of the entry over it, in blocks of the factor.
- `window` (extra, last: it closes the window): a second open returns the same window; the pointer cannot leave the window;
  `host_cursor_set` moves the pointer to the pixel's centre with no `MOUSE_MOVE`; a waiting `host_pump_events(1)` ends when another
  thread posts an event; `host_post_quit` makes one pump return 0; `SIGTERM` queues `CLOSE`; a palette change shows within 150 ms with
  no new frame; twenty `host_pump_events(1)` with an event queued take under 60 ms (no wait); `host_window_close` queues `DESTROY`
  and `host_window_has_focus` is 0 after it; the slots work with no window; a new window opens.

Mutations tried to see that the parts judge something: red and blue swapped in the conversion fails A, B and B2; the frame
offset moved by one pixel fails B2 and C2; the SYS rule off fails C and C2.

## Behaviour that the spec leaves to the host, and what was chosen

- The log is kept in memory (`log_lines()`), and appended to the file named by `BTM_HOST_LOG` when that is set.
- The gate host's executable is static; the window host is a dynamic musl program (see above).
- The pump waits in slices of 5 ms of the window system, so a post from another thread or the audio thread is seen within 5 ms.
- The audio device is opened when the audio is first used (a request, a mixer line or the music), not at start. With no device
  (this machine) the audio thread writes one line to the log and runs the mixer from a clock at 44100 Hz.
- A `HOST_EVENT_MOUSE_MOVE` that follows a move at the tail of the queue replaces it (the spec lets the host drop it).
- A sound that is started while a table entry has all four voices playing restarts the one that has played furthest; a new voice
  of an entry is made at the highest free index, as the informative text of `host-display.md` says.

- A cursor entry's frames are shown for the durations of its frame table, in thirtieths of a second, and not for the 33 ms each that
  section 4.4 gives as one choice.
- **Not as the spec says:** the play-test shows the cursor at the pointer's position when the window is drawn
  (`present_at` with `CursorAt::Pointer`), between the game's frames too, and not at the `x y` of the `cursor` line (`host-display.md`,
  section 4.4, "cursor"). At the line's position it trails the pointer by the time the game takes to make a frame. Where the game puts
  the cursor somewhere else than the pointer it was last told (a mouse-scroll), the line's position is used. A display list
  (`ListPlayer`) is always shown with the line's position.
- The surface holds one frame ahead of the screen and not two, for the same delay.
- A frame shown at a scale that is not whole (a match size other than 640 by 480 in a window or screen of another shape) is
  drawn sharp-bilinear, not nearest-neighbour: each frame pixel is a block of the whole part of the scale and only the edges
  between blocks are blended (`sharp_bilinear` in `gpu.rs`). At a whole factor the scaling pass is nearest-neighbour as before,
  byte for byte. Section 4.4 covers only 640 by 480 at a whole factor; nearest-neighbour at other scales gave uneven pixels (btm#182).
- **Not as the spec says, when a program asks for it:** `keys::set_fill(true)` shows a 640 by 480 frame as large as fits the
  window, like a frame of another size, instead of at the whole factor of section 4.4 with a border, and so filtered as above when
  that is not whole. The default is off (the spec's rule, which the smoke check uses); the play-test turns it on unless it is given
  `--whole-steps` (btm#180).

## A review of the first version (by the code-review skill, before the first hand-over)

Fixed: a lost adapter during a redraw no longer deadlocks the exit (`close_silently` uses `try_lock`); a present no longer holds the
display's lock while the window draws and presents (the display's state is copied out as a `Snapshot`); a redraw uploads the frame,
the palette and the cursor only when the display's serial changed (an expose or a resize runs the scaling pass alone); the mixer's
audio callback allocates nothing; a cursor entry's frames are counted once; a music play prepared before the device was closed or
opened again is not started (`commit` checks an epoch).

Not changed, with the reason:

- *Counted starts are duplicated when a finished voice is restarted.* This is what `host-display.md` states (section Audio, "The count of
  sounds": a start that restarts a voice that is still counted for an earlier start counts twice; Q6.1, Q6.2).
- *No key code for a letter or a digit key on a layout whose base character is not ASCII.* Section 4.6 says so: a layout that has the
  letters or the digits of the game's keys on no key gives no key event for them, and "this is intended".
- *The next track's decoder is opened in the audio callback at a track boundary.* The open (the probe and the first packet) takes a few
  milliseconds; a gap at a track change is within what section 2.5 leaves free. The device keeps the mixer locked while it does it.
- *`ListPlayer::play_next` splits the list's text each frame.* It is the glue of the check and of a replay of a stored list, not the
  live path; the cost is a scan of the text per frame.
- *`host_pump_events(1)` on a thread that did not open the window* pumps no messages, but with a window open it waits for a queued
  event, a quit or a close (see the fourth review, finding 3).

## CI workflow for the human to add

The branch is source only. Copy this file as it is to `.github/workflows/host-window.yml` of the repository:

```yaml
name: host-window

on:
  push:
  pull_request:

permissions:
  contents: read

jobs:
  smoke:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4
        with:
          persist-credentials: false
      - uses: dtolnay/rust-toolchain@683b588c487a69d01f6c6ddf40f036ff682cc2c8 # master, 2026-11-04
        with:
          toolchain: "1.99.1"
      - uses: actions/cache@0057852bfaa89a56745cba8c7296529d2fc39830 # v4
        with:
          path: |
            ~/.cargo/registry
            ~/.cargo/git
            host-window/target
          key: host-window-${{ hashFiles('host-window/Cargo.lock', 'host/Cargo.lock') }}
      - name: Install the X server, xdotool, the software Vulkan driver and the alsa headers
        run: |
          sudo apt-get update
          sudo apt-get install -y --no-install-recommends \
            xvfb xdotool mesa-vulkan-drivers libvulkan1 libasound2-dev \
            libxkbcommon-x11-0 libxcursor1 libxi6 python3
      - name: Check that the kit is there
        env:
          BTM_KIT: ${{ vars.BTM_KIT || github.workspace }}
        run: test -f "$BTM_KIT/tools/rastermade.py" && test -d "$BTM_KIT/reference/core/raster-made"
      - name: Unit tests
        working-directory: host-window
        run: cargo test --locked
      - name: Windowed smoke check
        env:
          BTM_KIT: ${{ vars.BTM_KIT || github.workspace }}
        run: host-window/smoke.sh
```

The command it runs for the check, from the repository root, is `host-window/smoke.sh` (it builds with `cargo build --release
--locked`, makes the game directory with `python3 -I $BTM_KIT/tools/rastermade.py build`, and runs the smoke program under
`xvfb-run`); before it, in `host-window`, `cargo test --locked`. Rust is 1.99.1.

`cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings` also pass on 1.99.1 (run in the clean-room VM). The crate was laid out by `cargo fmt` and the lints were fixed as they name: type aliases for the two complex types, `mem::take`, `as_chunks`, slices for `vec!`, a match guard, `position`, the unit tests moved to the end of `audio.rs`, and `#![allow(clippy::missing_safety_doc)]` in `lib.rs` for the C slots whose contract is `interfaces/host.h` (as `orders` does). No behaviour changed.

The packages it installs (apt, `--no-install-recommends`): `xvfb xdotool mesa-vulkan-drivers libvulkan1 libasound2-dev
libxkbcommon-x11-0 libxcursor1 libxi6 python3`.

The kit location is the line `BTM_KIT: ${{ vars.BTM_KIT || github.workspace }}` (in the kit check step and in the smoke step).
`BTM_KIT` must point to a directory that holds the data kit: `tools/rastermade.py`, `reference/core/raster-made/`,
`reference/rastermade/frames/`, `reference/scenarios/`, `reference/displaylists/` and `reference/frames/`. The repository
checkout has none of them, so the kit has to be put on the runner (a checkout or download step before these two, which I
cannot write because I do not know where the kit is kept in CI) and the path set as the repository variable `BTM_KIT` (Settings,
Secrets and variables, Actions, Variables); if the kit is committed at the repository root, no variable is needed. The kit
check step fails at once, with the missing file in its message, when the path is wrong.

How it was checked in this machine (no GitHub runner here; the YAML was not parsed by a YAML library, none is installed; the
commands of the steps were run as written, with `BTM_KIT=/data`, from `/work`, the repository root):

    $ test -f "$BTM_KIT/tools/rastermade.py" && test -d "$BTM_KIT/reference/core/raster-made" && echo kit-ok
    kit-ok
    $ host-window/smoke.sh | grep '^smoke'
    smoke: adapter llvmpipe (LLVM 20.1.8, 256 bits) (Vulkan)
    smoke A: pass
    smoke B: pass
    smoke B2: pass
    smoke C: pass
    smoke C2: pass

`cargo test --locked` in `host-window` passes (29 unit tests and the integration tests).

## Verdicts, in order

1. req1 (commit `fe3f17b`, the gate host with its rasteriser in a library): `raster-made` equal (26 vectors); `raster` differs: 52 of
   54 vectors equal and `view-anti-alias-off` and `view-shading-off` differ at tick 28; every other group `failed` (no output
   file), as expected, and not judged.
2. req2 (the executable as it was before the library change, same module): the same answer, the same two vectors at the same pixel.
   So the library change moved nothing, and the two differences are older than this branch. They come from a contradiction between
   the spec and the kit (the `a` and `l` letters of the lists), recorded in `SPEC-QUESTIONS.md` Q1. The gate host was not changed
   to answer them: the spec says the host draws with both options on.
3. req3 (the gate host at the last commit, the same executable as req1, sha256 `c4257203...`): the same answer as req1 and req2.
4. No request in this session: the gate host (`/work/host`) and what it builds from were not changed, so nothing was resubmitted.

## Changes of the third session

The spec branch was merged (answers to Q3 to Q7). The only code change is in `src/bin/smoke.rs`: part A with `--retail` takes
the expected frames of the three retail lists from the kit's stored frames `reference/frames/<scenario>/<tick>.bin` (Q7). This
part was **not run here**: the machine has no retail game directory (the stored frames were only checked to be frame files of
308240 bytes, the size `split_frame_file` expects). The host already showed a write to the frame on the screen at the next pump
or present (Q4), pumped while `xdotool` ran (Q5), and provided the time slots, `host_log` and `host_exit` (Q3). The branch was
rewritten so that no commit holds anything under `.github/`.

## Where the spec or the kit was unclear

`SPEC-QUESTIONS.md` has them: Q1 (the lists carry `a` and `l`; the spec says they do not; the gate judges the two vectors), Q2 (where the
kit is in CI; settled: the workflow reads it from `BTM_KIT`, the variable, and the kit has to be put on the runner), Q3 (which slots are "the rest of the host's"), Q4 (the 100 ms of a write to the frame on the screen), Q5 (`xdotool type`
and the keymap race), Q6 (the monitor before the window exists), Q7 (part A with a retail directory could not be run), Q8 (the Alt Gr).

## The second review (`/srv/inbox/review.md`): each finding

All in commit `18bc236` ("Fix: Settle the second code review") unless said. After it: `cargo test --locked` passes (new unit tests
named below) and the smoke check prints `smoke A: pass`, `smoke B: pass`, `smoke B2: pass`, `smoke C: pass`, `smoke C2: pass`, exit 0
(also with `--main-thread`, and the extra parts `cursor,window` pass). The check now runs off the main thread by default.
The gate host (`/work/host`) is not changed, so the raster gate is not submitted again.

1. Fixed. `Input::window_closed` (called by `close`) clears the focus, the held keys and the buttons with no event; unit test
   `a_closed_window_forgets_the_focus_and_the_held_keys`; the `window` part checks `host_window_has_focus` is 0 after a close.
2. Fixed. `C::Lost` makes the surface again from the window and the instance (`Screen` keeps the window) and shows again. Only a
   failure of the device ends the program (finding 6). Not reproducible here (lavapipe does not lose a surface): by reading only.
3. Fixed. `decode_sound` returns `None` for a rate of 0 (DIGI header or `fmt ` chunk), so it is an unreadable file like any other;
   unit test `a_rate_of_zero_is_not_a_sound`.
4. Fixed. `pass_frames`: a pass renders at most a quarter of a second of frames, and the rest of a stall is dropped; unit test
   `a_long_stall_is_not_rendered_whole`.
5. Fixed. The event loop is built with `with_any_thread(true)` for X11 and Wayland. The smoke check now runs wholly on a spawned
   thread, which is the path that finding says it never took (the check printed `EventLoop can't be recreated` when I first opened
   a second loop from another thread: winit makes one loop a process, so the loop stays with the thread that first opened a
   window, and that thread is the one that pumps, as 4.3 "Threads" says).
6. Fixed. `Gpu` sets `on_uncaptured_error` and a device-lost callback that record the failure (`gpu::fail`); `winsys::show` takes it
   after each show and ends the program through `die` (log, standard error, status 1). A validation error of the surface acquire
   is not taken as a loss. The failure path is not exercised by the check (no way to make lavapipe fail): by reading only.
7. Fixed. The first pass waits only when no event is queued and no quit is pending; the `window` part times twenty such pumps.
8. Fixed. `redraw` locks the window first and takes the snapshot under it (the window lock then the display lock; no code takes them
   the other way round: `shown` in `slots.rs` drops the display before it redraws).
9. Fixed. `smoke.sh` builds with `cd "$here"`; I ran it from `/work` and from `/work/host-window`. The CI command is unchanged.
10. Partly answered. Nothing in the host's slots calls the request functions because the spec leaves that interface open
    (host-display 2.1, host-window 2.1): the slots of `host.h` have no sound request, so the library function is the interface that the
    presentation module is given. The 255-entry cap of Q6.9 is fixed in `set_sound_table` (test in `tests/sounds.rs`).
11. Fixed. `mode_set` and `close` zero `shown` and its palette; unit test `a_new_display_shows_zeros_and_a_huge_palette_count_is_cheap`.
12. Fixed. The suppression key is `keys::clamp_to_frame(x, y)`; unit test `a_warp_outside_the_frame_is_matched_at_the_edge`.
13. Fixed. The handler stores into a plain static `AtomicBool` (`CLOSE_SIGNAL`); `pump` turns it into the `CLOSE` event.
14. Fixed. `palette_set` visits only the indices that land on 0 to 255 (same test as 11).
15. Fixed. `cursor_pixels` runs the item under `catch_unwind` and always removes the scratch target; `ListPlayer` does not make the
    cursor pixels when the display is windowed.
16. Fixed. `Shared.cv` (and `close_signal`), `Mixer::set_sound`, `Mixer::table_len` and `SCOPE_GAME` are removed.
17. Fixed. The two `*.bin` lines of `.gitignore` are removed (`git status` shows no stray file without them).

## The third review (`/srv/inbox/review.md`): each finding

All in commit `553b9fe` ("Fix: Settle the third code review"). After it: `cargo test --locked` passes (38 unit tests and the
integration tests) and `BTM_KIT=/data host-window/smoke.sh` prints `smoke A: pass`, `smoke B: pass`, `smoke B2: pass`,
`smoke C: pass`, `smoke C2: pass`, exit 0. The gate host (`/work/host`) and what it builds from are not changed (`git diff` of
the commit touches only `host-window/`), so the raster gate is not submitted again. `smoke.sh` and the CI text are unchanged.

1. Fixed. `host_palette_set` forms a slice only over the entries that land on 0 to 255 (`first`..`end`, from the pointer moved
   by `first`). Test `the_palette_is_sent_again_after_a_close_and_a_huge_palette_set_reads_only_what_it_takes` calls the slot
   with `(250, i32::MAX)` over an 8-entry buffer.
2. Fixed. `gpu::scoped_failure` runs the acquire with the failure slot taken and puts back what was recorded before; only the
   acquire's own failure is dropped in the Outdated/Timeout/Validation arm. Unit test
   `an_earlier_failure_survives_a_scope_and_the_scopes_own_is_returned`. The retry loop itself is still not driven by a real
   lost device here (lavapipe does not lose one).
3. Fixed. `state.rs` uses `args_os` with a lossy conversion.
4. Fixed in part, answered in part. The next track is opened ahead by a thread (`music-ahead`, `audio.rs`) with the mixer
   released (`Device::wants_ahead`, `put_ahead`); the mixer takes it at the boundary and opens in the lock only when none was
   made yet. The decode of one packet (one MPEG frame, 1152 samples) stays under the mixer lock: it does no I/O, no wait on
   the device and takes well under a millisecond, so a slot waits for that and not "for the audio" (4.7). Unit test
   `a_file_that_is_not_music_is_not_a_track_and_nothing_is_wanted_ahead_without_a_play` covers the state rules only; the
   boundary itself is not run here (no MP3 files in the kit).
5. Fixed. A thread (`host-redraw`, `winsys::start_housekeeper`) runs `housekeeping()` every 50 ms once a window is open, so a
   palette change or a write to the frame on the screen is shown within 100 ms with no pump. Not run under a test: the smoke
   check still pumps.
6. Fixed. `listplayer::present` asks the display for its palette (`host_palette_get`) and sends the frame's when that differs or
   there is no display; the cache is removed. Same test as 1 (close, new mode, same palette).
7. Answered with a change. The files layer of this crate is the gate host's `btm_raster::vfs` (`docs/files-gate.md`), which is
   what the spec's "files layer" is for the code of `/work`; the kit has no `host_file_*` provider for this crate to call. What
   was missing is the way in: the new slot `host_window_game_dir_set(const char*)` (in `slots.rs`, not a slot of `host.h`) mounts
   the directory, so `host_music_open` and the sound reads work in a program that links the slots.
8. Fixed. `Screen::new` and `resize` clamp the surface to the device's `max_texture_dimension_2d`.
9. Fixed. `Source::open` and `Source::refill` run the decoder under `catch_unwind`; a panic ends the file as a decode error does,
   so the play ends and `MEDIA_NOTIFY` is sent. I could not make symphonia panic (garbage input returns an error); the test
   checks that two garbage files are not tracks.
10. Fixed. `pressed` is `[bool; 256]`; `Default` calls `new()`; test `a_default_input_answers_key_state`.
11. Fixed. `pos_set` is removed.
12. Fixed. `cursor::is_single` is the one test (the line numbers of the review do not match `cursor.rs`, which has 63 lines, but
    the two copies were at the top of `count` and `cursor_pixels`).
13. Fixed. `host_display_close` and `host_display_mode_set` call `winsys::redraw()` (with no display lock held).
14. Fixed. `Cargo.toml` of the window crate has the same `[profile.dev]` and `[profile.release]` `overflow-checks = false`.

Smoke output:

    smoke: adapter llvmpipe (LLVM 20.1.8, 256 bits) (Vulkan)
    smoke A: pass
    smoke B: pass
    smoke B2: pass
    smoke C: pass
    smoke C2: pass

## The fourth review (`/srv/inbox/review.md`): each finding

All fixed in commit 01b0ac6 ("Fix: Settle the fourth code review"). `/work/host` was not changed, so the raster gate is not resubmitted.

1. Fixed. `Mixer::lookup` compares both the request and the table's names on their first 32 characters, ignoring case. Unit test
   `names_compare_on_their_first_32_characters`.
2. Fixed. The front frame is copied only by `host_pump_events` on the calling thread (`housekeeping(true)`), which is the thread that
   writes it; the 50 ms housekeeper thread no longer reads it (it still shows a changed palette). Section 4.4 asks for the writes to be
   shown "at the next `host_pump_events` or the next present, and within 100 ms while the program pumps", so reading at the pump and
   the present is all it requires. The single-writer rule is in the comment of `housekeeping`. A bare lock or unlock still marks the
   frame touched (the host cannot see writes through the pointer); that costs one re-upload at the next pump, not a wrong frame.
3. Fixed. A pump on another thread than the window's, with a window open and `wait` set, waits (5 ms steps) until an event is queued,
   a quit is posted or a close is asked, and returns 0 for a quit. With no window it still never waits. My earlier answer misread 4.3.
   Not covered by a unit test (it needs a window, which the unit tests do not open); the smoke check does not pump from a second thread.
4. Fixed. The two profile entries now apply to the shared rasteriser only (`[profile.*.package.core] overflow-checks = false`), so the
   window crate's own code has cargo's default checks. The mixer's and the music mix's sample sums use `saturating_add` and the track
   start sum `saturating_add`, so the result is the spec 4.7 saturation, with no wrap and no trap.
5. Fixed. `set_focus(false)` and `window_closed` clear `pressed`. Unit test `focus_loss_and_close_clear_the_pressed_flags`.
6. Fixed. `mode_set` clears the cursor. Unit test added to `flip_swaps_and_copy_keeps`.
7. Fixed. A count of 0 is not kept (`FrameCounts::count`), so the entry is probed again at the next cursor line. No unit test (it
   needs a GAF whose entry appears later).
8. Fixed. The cursor line scans only the rectangle the sprite can reach (its size and offsets around the origin) and reuses its two
   scratch frames; `Gpu::set_cursor` keeps its layer and uploads only the rows of the last and the new cursor. The smoke check C/C2
   parts exercise it and still pass.
9. Fixed. `Source::open` takes `required_ts - actual_ts` of the `SeekedTo` as frames to skip, so the decoder resumes at the position
   asked and `host_music_position` matches what is heard. Not run against a seek that lands early (the kit's tracks seek exactly at
   packet starts in the check).

Smoke output (`BTM_KIT=/data host-window/smoke.sh`, exit 0): `smoke A: pass`, `smoke B: pass`, `smoke B2: pass`, `smoke C: pass`,
`smoke C2: pass`. `cargo test --locked`: all pass (40 unit tests and the integration tests).


## The nine-part check (parts D, E, F and G added)

Output of `BTM_KIT=/data ./smoke.sh`, run three times in a row in this machine (exit status 0 each time, no part flaked, none needed
the repeat that D allows for a bound in milliseconds; `cargo test --locked` passes, 40 + 5 tests):

    smoke A: pass   smoke B: pass   smoke B2: pass   smoke C: pass   smoke C2: pass
    smoke D: pass   smoke E: pass   smoke F: pass   smoke G: pass

No defect of the host was found by the four new parts; the host code needed only the fixture hooks (below). The parts judge something:
with the retry of an outdated surface turned into a skip, G fails (`outdated: the frame is not shown within 1 s`); with the
housekeeper's palette redraw taken out, F fails.

**Fixtures** (section 7.1 leaves them to the crate; no slot of `interfaces/host.h` has any):
- Part D: the check writes a game directory of its own (`music/0.mp3`, `music/1.mp3`) and gives it to the host with
  `host_window::requests::set_game_dir` (the engine's call for the game directory); it puts the made directory back after D.
- Part G, the outcome of a surface: `host_window::hooks::arm_surface_outcome(Outcome::{Lost, Outdated, TimedOut, AdapterLost})`
  (`src/gpu.rs`, `src/winsys.rs`). The next attempt at the window's surface texture, which the next present makes (7.1 G: "the next such attempt, which the next present makes"; only `from_present` takes the
  armed outcome, a redraw never does), has that
  outcome instead of the window system's answer, and the attempt after succeeds. While an outcome is armed the housekeeper thread's
  redraw leaves it alone, so that the present is the one that meets it. *Lost* makes the surface again from the window; *outdated* and
  *timed out* configure it again; each draws the frame again in the same call. `AdapterLost` ends the program (status 1) with the line
  `the graphics adapter is lost: ...` in the log and on standard error.
- Part G, the child: `smoke --child lost|plain --kit K --made M` (the parent starts it as `current_exe`, under the same X server). It
  opens its window and places it as B2 does, writes `presenting`, arms `AdapterLost` (`lost` only), presents, pumps every 20 ms for 3 s.
- The frame read-back hooks are those of the earlier parts (`hooks::read_frame_texture`, `hooks::scaled_frame`); `ListPlayer::render_next`
  (a frame drawn and not presented) is new, so that G can arm between the drawing and the present.

What the parts do, where the spec leaves room:
- **D** takes every slot call under 50 ms; the spec now lists that bound among those a step repeats once, so it is one. A step (2 or 3) is
  repeated once (after `host_music_stop` and taking the events) when its only failure is a bound in milliseconds: a slot call, a notice window, a
  track and position pair, the first position or the pause. Step 1 is not repeated. The tracks come from the made files; no audio device is present.
- **E** runs `T` as a thread of the smoke program and `O` as the thread that opened the window (the `smoke` thread). The pointer moves of
  case 1 are made with `xdotool` run without pumping (a pump of `O` would be a call the case forbids); the pause is "at least 300 ms": if the two moves
  end later, the post comes when they have ended.
  `T`'s processor time is its `CLOCK_THREAD_CPUTIME_ID`.
- **F** calls `host_palette_set(0, 256, ...)` with the inverted `host_palette_get`, sleeps 250 ms with `host_sleep_ms` and reads the framebuffer once.
- **G** waits for the screen to show `shard-flat` (pumping) before each round, then arms and presents; the screen is polled with a pump of
  `host_pump_events(0)` every 20 ms for up to 1 s. Both children's standard errors are compared with digits removed.

Unclear places: see `SPEC-QUESTIONS.md`, Q5 to Q7 of its last block (all three answered: the pause of part E is at least 300 ms; the 50 ms of a
slot call of part D is a bound a step repeats once; the signals are taken from the first call of `host_window_open` or `host_pump_events`, which is
what `winsys::install_signals` does). Part A with a retail game directory is still not run here (no game directory); the kit's stored frames are
the oracle the spec names and the check still uses the rasteriser's own frame dump of the same list (Q7 of the first block).


## The answers to the review of the nine-part check (`/srv/inbox/review.md`, 13 findings)

All 13 were fixed; none was answered against. Commits: `bd5e6c0` (the check, `src/bin/smoke.rs`) and `a9427ab` (the host, the fixture
feature, `smoke.sh`, `Cargo.toml`).

1. Fixed, `bd5e6c0`. Every slot call of part D goes through `timed` now (step 1's `open`, counts, lengths, starts, `is_audio`; the reads
   after each notice and after the pause; `stop`, `close`, and the last reads). Step 1 is not repeated, so a bound there fails the part.
2. Fixed, `bd5e6c0`. A read of `host_music_playing` other than 0 or 1 fails in any round; and after each notice that the check takes
   it drains the queue once more and fails on a second `MEDIA_NOTIFY` (after the notice of step 2 and of the ranges to 400 and to the end).
3. Fixed, `bd5e6c0`. Case 4: one `host_pump_events(0)`, one drain, and that drain must hold the `CLOSE`; the events that follow are
   settled but not counted (no bound the spec does not state).
4. Fixed, `bd5e6c0`. `pump_every(3000, 20)` in the child.
5. Fixed, `bd5e6c0`. `run()` hands back the thread that reads the standard error; both are joined after both children have ended.
6. Fixed, `a9427ab`, both ways. The fixture is behind the cargo feature `fixtures` (`gpu.rs`, `winsys::hooks::arm_surface_outcome`); the
   `smoke` bin has `required-features = ["fixtures"]`, `smoke.sh` builds with `--features fixtures`, and `cargo test` builds the bin with
   it too (a dev-dependency of the crate on itself with the feature). The default build has no `ARMED`, no `arm`, no `Outcome`. The
   housekeeper no longer tests anything: only a redraw that a present asks for (`winsys::redraw_presented`, from `slots::shown`)
   may take the armed outcome, so a tick that began before the arm cannot use it up, and an arm that no present takes leaves the
   palette and front-frame refresh as they were. No slot of `interfaces/host.h` has a fixture.
7. Fixed, `a9427ab`. On `Lost` the new surface is made, the old one is dropped, and only then is the new one configured. Not shown by
   G (lavapipe never loses a surface; 7.4 leaves it to review).
8. Fixed, `a9427ab`. A `show` that still got `Again` after three tries sets `Win::again`; the housekeeper redraws while it is set
   (it is cleared by a try that ends `Done` or `Skipped`).
9. Fixed, `a9427ab`. `Device::finish` sets the position to `to_ms` when a play ends by itself.
10. Fixed, `a9427ab`. The no-device clock renders every frame it owes, in steps of 50 ms (`pass_frames`), so a stall is made up; the
    unit test of the old cap is now one of the steps adding up to the stall.
11. Fixed, `a9427ab`; **superseded** by item 3 of the second round below: every thread that pumps copies the front frame
    (`housekeeping(true)`), the housekeeper never does. The text that said "only the opener's pump" no longer holds.
12. Fixed, `bd5e6c0`. `start_wait` posts a quit and joins the waiter before it returns the error of `during`.
13. Fixed, `bd5e6c0`. The temporary directory is made only by the parent; `--child` takes `lost` or `plain` and anything else is `usage`.

Full check as run here, three times in a row, `BTM_KIT=/data /work/host-window/smoke.sh` (exit 0 each time, no flake):

    smoke A: pass   smoke B: pass   smoke B2: pass   smoke C: pass   smoke C2: pass
    smoke D: pass   smoke E: pass   smoke F: pass   smoke G: pass

`cargo test --locked`: all pass (40 unit tests and the integration tests). No temporary directory is left by the check.

Places the spec was unclear: none new. (Read as before: part D's "within 50 ms" covers every slot call of the part including step 1, which
is not repeated; case 4 of E asks for the `CLOSE` after one pump of `O`, and does not count `CLOSE` events.)

## Review of the nine-part check, second round (`/srv/inbox/review.md`, 7 findings)

The review could not build (`font8x8` is not in the offline registry of its machine); here the crate builds, and the three runs below are real.

1. Fixed (commit `Fix: Bound the retry, copy front from any pump`). `Win::again` is gone: the retry state is `winsys::AGAIN` (round and due time) outside
   `WIN`, so `housekeeping` no longer takes `WIN` on every pump. The housekeeper's retry is one try, with `try_lock` (it never waits for
   a present or a pump), at 50, 100, 200, 400 ms and then 500 ms apart, and it gives up after 8 rounds (any later change or present redraws,
   as 4.9 asks only for the frame shown again). A first show (present, resize, redraw) still tries three times.
2. Fixed (same commit). The no-device clock sleeps 1 ms between the 50 ms passes of a catch-up, so
   `host_music_*` and `host_mixer_set` get the lock; nothing owed is dropped (the unit test of the steps stays). Opening the next track in
   `render` under the lock is only the fall-back when the opener thread did not get there (it opens 20 ms ahead without the lock); left as it is.
3. Fixed (same commit). Any thread that pumps now copies the front frame (`housekeeping(true)`); the housekeeper never does. The old
   answer (one writer = the opener) did not follow from 4.3, which lets any thread pump, and 4.4 names no thread. No part of the check covers
   a writer that is not the opener; this is read, not run.
4. Fixed in part (same commit). In the default build `gpu::Screen::show` has no fixture code at all
   (`fixture::take` returns the `Outcome` itself, and the arms are under `cfg(feature = "fixtures")`); `redraw_presented` and `redraw` share
   `redraw_from`. Answered, not fixed: `Mixer::stream_playing` is called by `tests/sounds.rs` (lines 62 and 64), so it is not dead; it stays.
5. Fixed, in `smoke.rs`. `no_second_notice` looks at once and again after 300 ms. This adds no bound: the spec's "arrives once" is only observed longer.
6. Fixed, in `smoke.rs`. A read of the screen counts when it *starts* within 1 s of the present; no read starts later, and the 20 ms sleep and
   the file's reading are not charged to the host. The 1 s of the spec is not widened.
7. Fixed, in `smoke.rs`. The report says which wait ran out: the child ended before its line, wrote no line within 60 s, or wrote it and did not
   end within 10 s of it (20 s of the run without the setting). Only the 2 s after the line is the spec's bound; the 60 s, 10 s and 20 s are
   the parent's own limits so that the check cannot hang, and are not judged.

Full check as run here after these changes, three times in a row, `BTM_KIT=/data /work/host-window/smoke.sh`, exit 0 each time:

    smoke A: pass   smoke B: pass   smoke B2: pass   smoke C: pass   smoke C2: pass
    smoke D: pass   smoke E: pass   smoke F: pass   smoke G: pass

`cargo test --locked`: all pass (40 unit tests and the integration tests). Places the spec was unclear: none new.

## Review of the nine-part check, third round (`/srv/inbox/review.md`, 8 findings)

Code commit: `Fix: Unbounded retry, clear it, keep end, build` (f669af5).

1. Fixed. `RETRY_ROUNDS` is gone: the housekeeper retries for as long as the window system answers outdated or timed out, 50, 100, 200,
   400 and then 500 ms apart (`RETRY_CAP_MS`). Every step is `try_lock` (`WIN` and `AGAIN`), so no pump or present waits for a retry. The shift
   that makes the back-off is bounded so that an unbounded round count cannot overflow it. Part G is unchanged (it only uses outcomes that
   succeed on the next try, 7.1 G); the path of many rounds is read, not run.
2. Answered, not changed. Spec 4.3 lets any thread pump, so the host copies the front frame from any pumping thread (4.4: the shown
   frame is what the caller wrote, and the caller says when with a pump). The frame the caller writes through the `host_frame_lock` pointer is
   the caller's single writer: the spec gives the host no lock to take around those writes (the pointer is plain memory), so the host cannot
   serialise a write it is not told of. The contract is the caller's: write the frame and pump from one thread, or order the two. A
   torn frame then shows for at most one pump and is replaced by the next; the host's read is of memory the caller owns for that purpose. No
   check covers a writer that is not the pumping thread.
3. Answered, not changed. Spec 4.7 says the sound "runs as if the sound were heard" when no device is there: a sound that ended, a music
   that ended and their notices happen at the times they would have with a device, which is what making up the stalled time does (a
   music that would have ended during a stop has ended, and says so). Dropping what is owed would make a sound outlive its length after a
   stop. The cost named is met in two ways already: a pass is 50 ms of audio and the thread sleeps 1 ms between passes, so the slots
   that take the mixer lock get in between; and a stop of minutes is a few thousand passes of a mixer that has nothing to mix. Late
   notices come in one burst, which is what "as if heard" gives after a stop.
4. Fixed. `AGAIN` is cleared in `close`, `close_silently` and `open`, so a new window starts with a first show and round 0.
5. Fixed, in `smoke.rs`. Part F's guard compares `changed` with `now` (what `host_palette_get` returned), so the check fails if the
   change is none. Nothing else of the part changed.
6. Fixed, in `music.rs`. `finish` snaps the position to the end only when it reached it within `SHORT_DECODE_MS` (100 ms: a file may
   decode a little short); a play that ended on a failed next file or a source that ran dry keeps the position it reached. A unit test covers both.
7. Fixed. `tests/builds.rs` builds the player's library with no features and the check's program with `fixtures`, as cargo's own commands, so the
   `cfg(not(feature = "fixtures"))` branches are compiled by `cargo test`; `smoke.sh` also builds the library with no features before the check.
   The self dev-dependency stays (the tests run with the fixtures on).
8. Fixed in the notes: the armed outcome is taken by the next present only (7.1 G and the code agree); item 11 of the first round's answers is
   marked superseded by item 3 of the second.

Full check as run here, three times in a row, `BTM_KIT=/data /work/host-window/smoke.sh`, exit 0 each time:

    smoke A: pass   smoke B: pass   smoke B2: pass   smoke C: pass   smoke C2: pass
    smoke D: pass   smoke E: pass   smoke F: pass   smoke G: pass

`cargo test --locked`: all pass (41 unit tests, the two build tests and the other integration tests). Places the spec was unclear: none new.

## Frames of another size and full screen (for btm-playtest)

Outside the spec, as Rust functions of `winsys` and not slots: `resize_frame`, `set_fullscreen`, `toggle_fullscreen`, `monitor_size`.
`host_display_mode_set` still takes only 640 by 480 and gives that size back; the slots report the size the frame has. 640 by 480 is
shown at its whole factor (4.4); another size is shown as large as fits the window, in its shape.

## macOS (for btm-playtest)

Outside the spec, which describes a Linux host. Not yet run on a Mac. What differs there:

- **Not as the spec says:** only a pump shows a changed palette or written frame and retries a surface. There is no redraw thread, so 4.4's
  100 ms holds only while the game pumps: winit runs window calls on the main thread and the caller waits, so the thread could deadlock
  with a holder of `WIN`.
- **Not as the spec says:** the window must be opened and pumped on the main thread; 4.3 allows any thread.
- winit cannot confine the pointer to the window on macOS (4.5): the refusal is logged once and the pointer stays free.
