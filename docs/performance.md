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

`bench/battle.txt` is a large fight instead: 40 ARMSTUMP against 40 CORRAID spawned on Painted Desert and ordered into
each other, 1800 ticks. It is the case a player notices (btm#222), and where the modules' own maths costs most.

## Where the modules' time goes

`CORE_PROFILE=1` times each call into a module and each engine call, so it tells which slot is costly but not which
function inside it. The feature `guest-profile` (it implies `jit`) samples the modules' wasm stacks instead:

    cargo build --release --manifest-path core/Cargo.toml --features guest-profile
    BTM_GUEST_PROFILE=prof.txt CORE_NOPRES=1 core play --game DIR bench/battle.txt --out OUT

Every `BTM_GUEST_PROFILE_US` microseconds (default 50) of the modules' own code, the stack is taken; `prof.txt` lists each
function with the samples where it was the innermost frame (self) and those where it was anywhere on the stack
(inclusive), by self. A tick that comes while the host runs (an engine call, or the host between module calls) is
dropped, so the samples are module time only. The clock is a thread that spins, so the run takes a core of its own while
it lasts. The game computes the same: the trace of a profiled run is that of an unprofiled one. The engine it makes
differs from the `jit` one (it checks the clock), and the compiled-code cache keeps the two apart.

A module whose build strips its function names (`units` and `weapons` today) shows as `?:#<index>`; the index is that
of the function in the module's own `target/wasm32-unknown-unknown/release/<module>.wasm`, whose name section is
whole (`wasm-tools print` lists the functions with their indices).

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

## Status (2026-12-19)

Work on this branch is paused. Everything below that is generally useful went upstream as pull requests; this branch
carries them all, plus the Pi-only pieces (the software presenter, the Pi CI build in `.github/workflows/pi.yml`, the
opt-in `BTM_UNMETER`).

Upstream pull requests (ozgb/btm), all merged by 2026-12-21: #233 compiled modules; #234 no display log live;
#235 cheaper sprite imports; #236 unit walk in wasm; #238 disk listings kept; #239 frames drawn a row at a
time; #241 presentation frame; #242 pathworld.Seen (a fix); #245 pathfinding's stack (a fix); #248 releases built
compiled; #254 scripts trig; #257 units align; #258 modules built for speed; #260 pose angles once a piece;
#261 call log setting read once.

An 80-tank battle (40 ARMSTUMP against 40 CORRAID, Painted Desert, 1800 ticks; the scenario is in the description of
#248), per tick with the presentation module, desktop:

| | interpreter | compiled |
| --- | ---: | ---: |
| upstream before this work | 18.4 ms | 3.34 ms |
| this branch | about 12 ms | about 2.3 ms |

Where a battle's module time goes now (sampled wasm stacks, `guest-profile` on the local branch `prof/guest`): the
scripts module's pose (`pose_model`) about 40%, which is now the per-vertex x87-exact arithmetic the spec asks for;
movement's x87 `hypot` and double-double arctangent about 9%; units' `height` about 12%; pathfinding about 4%.

Not yet measured on a Pi: everything. The next step is a run of the `btm-playtest-pi` artifact on the board with
`--software`, `CORE_PROFILE=1` and the F9 counter.
