# btm-playtest

Plays the engine core, its WASM modules and the presentation module in a window, by hand.

    sh playtest/build-modules.sh                       # core/modules/*.wasm; needs wasm-tools, and KIT= a checkout with tools/wasm_fuel.py
    cd playtest && cargo build --release
    target/release/btm-playtest --game ~/.ta

The modules are built into the binary: build them again before the crate when one changes.

`--headless --script FILE --shots DIR --frames N` plays a script with no window, one tick a frame, and writes the frames
it names as PNGs. A script's lines are `<frame> mouse move X Y`, `<frame> mouse left down X Y`, `<frame> key down K`,
`<frame> char C` and `<frame> shot`.
