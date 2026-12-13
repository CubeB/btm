# btm-linux: the Linux host

A native Linux program that runs the presentation module (`presentation/`) in a window: it loads `module.wasm`
with wasmtime, gives it the five import groups (`display`, `sound`, `interface`, `commands`, `files`), draws its
display calls with the rasteriser of `host/src` (`specs/host-display.md`), shows the 640x480 frame through SDL2,
feeds the mouse and the keys back as the frame's input events, and mixes the sounds.

    linuxhost/run.sh "/path/to/Total Annihilation"            # builds what is missing, then opens the window
    linuxhost/run.sh GAMEDIR --scale 3 --mute
    linuxhost/run.sh GAMEDIR --match "The Pass" --side 0      # straight into a match
    linuxhost/run.sh GAMEDIR --headless --frames 80 --script "41:4,188,402" --script "42:5,188,402" \
        --script "43:6,188,402" --shot 80:menu.png             # no window: scripted input, PNG screenshots

`GAMEDIR` is the player's own Total Annihilation 3.1 install (`rev31.gp3`, `totala1.hpi`, ...); `BTM_GAME` may
name it instead. Nothing of the game's data is in this repository.

## What it needs

Rust with the `wasm32-unknown-unknown` target, `wasm-ld` (lld), `wasm-tools`, Python 3 and the SDL2 development
package (`libsdl2-dev`). `build-module.sh` builds `presentation/module.wasm` with the link line of
`presentation/build.sh` and meters it with `tools/meter.py`.

### From Windows, through WSL

    wsl -d Ubuntu -- bash -l /mnt/c/path/to/btm/linuxhost/play.sh [options]

`play.sh` builds from a clone it keeps inside WSL (`~/btm-play`, or `BTM_WORK`), because a Windows checkout has
CRLF shell scripts and a slow disk under `/mnt/c`. The clone follows the checkout's `HEAD`; `linuxhost/` is copied
as it is on disk. The game directory defaults to the Steam install under `/mnt/c/Program Files (x86)` (`BTM_GAME`
names another), and the window opens through WSLg.

## What works, and what does not yet

- **The frontend** (the frames with no view): the main menu, the single player menu, the skirmish setup, the map
  selector and the other screens of `specs/presentation-frontend.md`, with the game's own pictures, fonts,
  cursors and sounds.
- **A match is played against a stand-in simulation.** `StartMatch` of the skirmish menu is accepted, and `--match MAP
  [--side N]` starts in a match on a map. The view comes from a `MatchSource` (`src/matchsrc.rs`); the one there is
  `FakeSim` (`src/fakesim.rs`): the map, one commander for each active player and a move order that slides the selected
  units to the point. No economy, building, fighting or sight. `src/view.rs` writes the `PlayerView` for any source.
  The frames follow the module's sequence: loading frames with no view, then matchEvent 1 at tick 1, a tick a frame.
- The terrain and the unit models of the battle view are exercised by the stand-in; the other display calls
  (`Cargo`, `Projectile`, ...) are hosted but not exercised, since the view has no pieces, projectiles or debris.
- Music, video and saved settings are not calls of the interface yet (frontend spec, "Kit gaps").

## How it is put together

| File | What |
|---|---|
| `src/main.rs` | arguments, the wasmtime instance and its memory map (as `presentation/tools/harness2.js`), `Load` and `Frame`, the SDL window, input and audio device, the headless mode |
| `src/host.rs` | the import groups: each display call becomes a display list item and is drawn at once by `host/src` (`Renderer::item`); the files service over the game directory; the sound requests |
| `src/listing.rs` | directory listings (loose files, then the archives in mount order) with the names as the files spell them |
| `src/audio.rs` | WAV decoding, the sound table of `gamedata/allsound.tdf`, the mixer |
| `src/png.rs` | screenshots of the headless mode |

`host/src/*.rs` is compiled into this program unchanged (`#[path]` modules), so the window shows the pixels the
raster gate judges.

Host choices that no spec states: a target created with the name of a `.pcx` file is filled from that file (the
module's `backing_target`); a cursor named without a frame steps through its entry's frames; a text is dropped
unless its box is inside the clip rectangle (`specs/host-display.md`, "Width, box and area"); Backspace, Tab,
Enter and Esc also make a character event, as on Windows.
