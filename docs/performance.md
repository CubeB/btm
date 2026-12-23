# Performance

What makes the game run faster, and how to measure it. Nothing here changes what the game computes: a run of either
build writes the same trace, events and display files.

## Compiled modules (`jit`)

The feature `jit`, on by default in the core, the play-test and the netplay peer, has a play session compile the modules
to machine code (wasmtime, Cranelift), as the releases do. The gate groups (`host`, `loader`, `runtime`) keep the
interpreter (wasmi). `--no-default-features` builds the interpreter for play sessions too:

    cargo build --release --manifest-path core/Cargo.toml                          # compiled
    cargo build --release --manifest-path core/Cargo.toml --no-default-features    # interpreted

`core/src/wasm.rs` names the runtime in use and holds the calls in which the two differ. The compiled code of each module is
kept in a cache directory (`core/src/wasm/cache.rs`: `BTM_CACHE`, else the user's cache directory), so only the first start
of a build compiles.

The compiled runtime has back ends for x86_64, aarch64, riscv64 and s390x only: a build for any other architecture (32-bit
ARM, i686, ...) always interprets, with or without the feature.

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
`bench/air-battle.txt` adds 16 aircraft a side to a mixed fight of 40 ground units a side; the ignored test `cost` of
`core/tests/tadr_keys.rs` measures the `nottoair` script of `mods/tadr-keys` in it.

## Where the modules' time goes

`CORE_PROFILE=1` times each call into a module and each engine call, so it tells which slot is costly but not which
function inside it. The feature `guest-profile` (it implies `jit`, and so needs one of those architectures) samples the modules' wasm stacks instead:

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
