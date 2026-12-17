# btm-playtest

Plays the engine core, its WASM modules and the presentation module in a window, by hand.

    sh playtest/build-modules.sh                       # core/modules/*.wasm; needs wasm-tools and wasm-ld; KIT=$PWD uses this repository's own fuel pass
    cd playtest && cargo build --release
    target/release/btm-playtest --game ~/.ta --size native --fullscreen

`--size WxH` (640x480 to 3840x2160, default 640x480) is the size matches are shown at, and `--size native` the monitor's; the menus are
always 640x480. The options menu's display size changes it too, for the next match. `--fullscreen` starts in full screen, and Alt+Enter
switches at any time.

The modules are built into the binary: build them again before the crate when one changes.

`--headless --script FILE --shots DIR --frames N` plays a script with no window, one tick a frame, and writes the frames
it names as PNGs. A script's lines are `<frame> mouse move X Y`, `<frame> mouse left down X Y`, `<frame> key down K`,
`<frame> char C` and `<frame> shot`.
