# Performance build

The `pi-perf` branch makes the game run on small boards. Its target is a Raspberry Pi Zero 2 W (four Cortex-A53 cores at
1 GHz, 512 MB) with a 64-bit system. Nothing here changes what the game computes: a run of either build writes the same
trace, events and display files.

## Compiled modules (`jit`)

By default the core interprets the modules (wasmi). With the feature `jit` a play session compiles them to machine code
(wasmtime, Cranelift) and keeps the interpreter only for the gate groups (`host`, `loader`, `runtime`):

    cargo build --release --manifest-path core/Cargo.toml --features jit
    cd playtest && cargo build --release --features jit

`core/src/wasm.rs` names the runtime in use and holds the calls in which the two differ. The compiled code of each module is
kept in a cache directory (`core/src/wasm/cache.rs`: `BTM_CACHE`, else the user's cache directory), so only the first start
of a build compiles.

The compiled runtime has no 32-bit ARM back end: a 32-bit system keeps the interpreter.

With `BTM_UNMETER=1` the compiled path also takes the fuel meter out of each module (`core/src/wasm/unmeter.rs`): the ten
instructions of fuel rule v1 at every function entry and loop top. A play session never runs a module out of fuel (the core
gives 2^61, the presentation module 2^31 a frame), so there the meter only stops a frame that would never end. Without it,
such a frame hangs instead of ending the run with a trap. `BTM_UNMETER_LOG=1` prints what was taken out.

It is off by default. On an x86 desktop the modules' own time does not change, but the headless skirmish takes about 0.9 s
longer in all (10.3 s against 9.4 s), for a reason not yet found. It is kept to be measured on the Pi's in-order cores,
where the meter's load, subtract, store, compare and branch in every loop should cost more.

## Measuring

`bench/duel.txt` is two computer players on Painted Desert for 9000 ticks (five minutes of play):

    CORE_TIMES=1 core play --game DIR bench/duel.txt --out OUT               # with the presentation module
    CORE_NOPRES=1 CORE_TIMES=1 core play --game DIR bench/duel.txt --out OUT  # the simulation alone

`CORE_TIMES` prints the session's time without the per-call clock of `CORE_PROFILE`, which costs more than a short engine
call does. On the desktop the work was measured on, per tick, without the state hash of the trace:

| | interpreter | compiled |
| --- | ---: | ---: |
| simulation alone | 0.83 ms | 0.27 ms |
| with the presentation module | 2.17 ms | 0.87 ms |

Both builds wrote identical `trace.txt`, `events.txt`, `display.txt`, `ui.txt`, `sound.txt` and `commands.txt`.

`bench/skirmish.script` plays the same build through the menus into a skirmish on Canal Crossing, with the frames drawn
(the simulation, the presentation module and the rasteriser, on their two threads):

    btm-playtest --game DIR --headless --script bench/skirmish.script --shots OUT --frames 6005

A live session starts from the clock's seed, so two runs are not the same match; compare several runs of each build.
On the desktop, the compiled build took about 13.4 s at first and 9.4 s after the changes below. `CORE_PROFILE=1` prints
where a live session's module time went when it ends.

- A live session makes no display log (`Display::live`): the play-test draws each frame's operations and keeps no log, so the
  layers and digests of `display.txt` were made for nothing.
- A GAF picture's rectangle is kept by name once found, and the display line of an item is built in one string.

## Showing the frames without a graphics adapter

The window's path to the screen (`host-window/src/gpu.rs`) needs an adapter that `wgpu` can use, with integer textures.
The Pi Zero 2 W's stops at OpenGL ES 2.0. `host-window/src/soft.rs` converts and scales the frame on the processor
and hands the window system plain pixels. It is chosen by itself where no adapter can run the first path, or where the
only one is a software renderer; `btm-playtest --software` or `BTM_PRESENT=software` asks for it, and
`BTM_PRESENT=gpu` refuses it. A scale that is not whole is nearest-neighbour on this path, not sharp-bilinear.
