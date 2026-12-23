# btm-playtest

Plays the engine core, its WASM modules and the presentation module in a window, by hand.

    sh playtest/build-modules.sh                       # core/modules/*.wasm; needs wasm-tools 1.262.0 and wasm-ld
    cd playtest && cargo build --release
    target/release/btm-playtest --game /path/to/totala --size native --fullscreen

The build runs the modules compiled (wasmtime) rather than interpreted (wasmi), as the releases do: a large battle's ticks take
several times less time, and the game plays the same. The compiled code is kept in the user's cache directory (`BTM_CACHE`,
`core/src/wasm/cache.rs`), so only the first start of a build compiles. `--no-default-features` builds the interpreter's, and so
does every build for an architecture the compiler does not support (anything but x86_64, aarch64, riscv64 and s390x).

`--size WxH` (640x480 to 3840x2160, default 640x480) is the size matches are shown at, and `--size native` the monitor's; the menus are
always 640x480. The options menu's display size changes it too, for the next match. `--fullscreen` starts in full screen, and Alt+Enter
switches at any time.

F9 shows or hides a frame-rate counter at the top right. `FPS` is the frames the window shows a second, read every half second,
with the lowest reading of the last 5 s; the game's pacing caps it at 30. `game` and `draw` are the time a frame's work takes,
without that wait, on average and at most over the last 5 s: the game's ticks and the modules' frame, and the rasterising and
presenting. They run on threads of their own, so a frame is dropped once either passes 33 ms. A gap of over a second, the game
standing still without the focus, is left out. `--fps` starts with it shown.

Each line is green while it is fine, yellow as it nears dropping frames and red once it does or nearly does: `FPS` by its low
(yellow under 29, red under 25), `game` and `draw` by their max (yellow from 20 ms, red from 30 ms). The colours are the
palette's nearest that still read on the dark box. The game never sees F9, which it has no use for. The counter is
the play-test's own, for debugging, and is not the game's `FRATE` debug text.

The frame fills the window or the screen as far as its shape allows. Where that is not a whole step, the frame is scaled
sharp-bilinear: each pixel becomes a block of the whole step and only the blocks' edges are blended, so pixels come out even and
not blocky. `--whole-steps` shows the menus and 640x480 matches as `specs/host-window.md` 4.4 says: the largest whole step that
fits, unfiltered, with a border.

## Settings

`btm-playtest` reads the player's settings from `btm/btm-config.toml` in the user's config directory (`~/.config` on Linux,
`%APPDATA%` on Windows, `~/Library/Application Support` on macOS) when it is there, or from the file `--config FILE` (`-c`) names.
A flag overrides its setting, and `--no-fullscreen`, `--no-whole-steps`, `--no-keep-running` and `--no-fps` turn one off.
`--headless` reads only a file given with `--config`, so that a script plays the same for everyone.

    btm-playtest --default-config FILE    # write a file with the defaults (never over one that exists); - prints it
    btm-playtest --check-config [FILE]    # print each problem as FILE:LINE: PROBLEM and exit with 1, or say it is ok
    btm-playtest --config-schema          # the settings as JSON, for a program that shows them, such as btm-lobby

One file serves every version of btm. So a start only warns of an unknown setting or a bad value and goes on without it, a key
never changes its meaning, and a program that writes the file keeps the keys it doesn't know. What belongs to one match (the
map, the seats, the mods, the ports) is a flag and never a setting.

The schema is `{"schema": 1, "settings": [...]}`, each setting with its `key`, `label`, `help`, `type` and `default`. The types are
`bool`, `dir` (a full path to a directory; its `default` is null, for none), and `size`: a string `WxH` from `min` to `max`, or one of `choices`. A reader leaves out a type it doesn't know.

`game_dir` is the game's directory, as a full path; `--game` and `$TA_DIR` override it, and with none of the three, or
a directory that isn't there, the program stops. In the file, put a Windows path in single
quotes, which keep its backslashes: `game_dir = 'C:\Games\Total Annihilation'`.

The modules are built into the binary: build them again before the crate when one changes.

## Windows

The same three steps, run from Git Bash (or MSYS2), with the MSVC Rust toolchain and Python 3 installed:

    rustup toolchain install 1.100.1 --profile minimal -t wasm32-unknown-unknown
    cargo install wasm-tools --version 1.262.0 --locked
    T=~/.local/share/btm-playtest-tools/bin && mkdir -p "$T"
    cp "$(rustc +1.100.1 --print sysroot)/lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe" "$T/wasm-ld.exe"
    printf '#!/bin/sh\nexec python "$@"\n' > "$T/python3"   # only where python3 is the Microsoft Store's stub
    sh playtest/build-modules.sh
    cd playtest && cargo build --release
    target/release/btm-playtest.exe --game "C:/Program Files (x86)/Steam/steamapps/common/Total Annihilation"

Without `--game` the directory is `%TA_DIR%`, then the settings file's `game_dir`. The checkout needs LF line ends, which
`.gitattributes` sets; a clone made before it needs `git config core.autocrlf false` and a fresh checkout.

## macOS

The same three steps, with `wasm-ld` as above from the toolchain's `rust-lld`. Not yet tried on a Mac: the release workflow builds the
modules on Linux and only the crate on macOS.

`--headless --script FILE --shots DIR --frames N` plays a script with no window, one tick a frame, and writes the frames
it names as PNGs. A script's lines are `<frame> mouse move X Y`, `<frame> mouse left down X Y`, `<frame> key down K`,
`<frame> char C` and `<frame> shot`; for client scripts also `<frame> wheel N`, `<frame> mouse mdown` and `<frame> mouse mup`. K is a
letter, a digit, `shift`, `ctrl`, `alt`, `esc`, `f1` to `f12`, or a virtual-key code such as `0x9` for Tab.

The run starts at the menus. With `--scenario FILE` it starts in a match instead, which one player plays alone at a tick a frame, on the
path of a match between people. The file is a scenario (`specs/engine-play.md`, section 4), for example:

    map Painted Desert
    game_seed 7
    ticks 100000
    start_positions fixed
    player0.controller human
    player0.side ARM
    player1.controller human
    player1.side CORE
    spawn 5 0 ARMPW 1500 1100

## Checking mods

A build with `--features mods` says which mods it plays, with no game directory and no match (`specs/mods.md`, section 4.19):

    btm-playtest --mod-interfaces                                       # what a mod may ask of this build, as JSON
    btm-playtest --check-mods --mod-store DIR --mod-set A,B [--json]    # what the set resolves to, or why it is refused

Each release has the first one's output beside every archive, as `<archive>-mods.json`.

## Client mods

A build with `--features mods` runs client mods (`specs/client-lua.md`). `tools/mod_store.py` puts mod folders in a store and prints the
digest of each; with `--fix` it first corrects the digests in their `mod.json`:

    python3 -I tools/mod_store.py /tmp/store mods/megamap
    playtest/target/release/btm-playtest --game DIR --mod-store /tmp/store --client-mod DIGEST

`--headless` takes them the same way. What a script logs, and its errors, go to the error stream. The texts a mod keeps (`Client.save`)
are kept in the player's own folder when it plays in the window; `--headless` keeps none, unless `BTM_CLIENT_SAVES=DIR` names a folder.

F10 in a match opens the mod menu, where each mod with client scripts and its client settings can be switched without leaving the match. What
is set there holds until the program ends; `--client-setting DIGEST:NAME=VALUE` sets a value from the start.

## Tests on made game data

`cargo test` plays the scripts of `tests/menus.rs` with `--headless`, on a small game directory the crate `made-data` writes when the test
runs. They need neither Total Annihilation nor the kit, so CI runs them. They show that btm does what `specs/` says, not that it does as
3.1c, and a bug that needs the retail content still needs the retail game.

To add a test for a play-test bug:

1. Write its steps with `Script`: `click` a button, press a `key` or `ctrl` with a letter, `wait` some frames, and `shot` where the test needs the tick.
   The buttons' places are constants at the top of the file, taken from `made-data/src/screens.rs`.
2. Check what `play` gives back: the `matches` that were loaded, the `ticks` at the shots, and the `text` the program wrote.
3. See it fail on the commit before the fix.

`cargo run -- DIR` in `made-data` writes the same data to a folder, to play by hand with `--game DIR`. It has the way through a skirmish,
left or played to its end, and no more: the campaigns, the multiplayer screens and the options' pages have no screens yet.
