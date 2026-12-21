#!/bin/sh
# Builds lua.wasm, the Lua runtime module (#251): Lua 5.4.9 (vendor/lua) over wasi-libc (vendor/wasi-libc), both
# git submodules, built with the module flags. Errors unwind with Binaryen's Asyncify (src/unwind.c), then the
# NaN and fuel passes run as on the other modules. Needs clang 22.1.8 with wasm-ld, llvm-ar, cmake, ninja,
# wasm-opt (Binaryen 133), wasm-tools 1.262.0 and python3.
#
# GLOBAL_BASE (required) is the module's data_base: the address of the Lua module's window in the mod region
# (specs/mods.md, section 3.4), where its static data and then its stack go. The window is the first section
# at a multiple of 65536 after the region's directory, mod table and settings, and after the handler windows,
# so it depends on the mod set. For a set with no handler module whose directory, mod table (64 bytes a mod)
# and settings (4 bytes each) end within the region's first 65536 bytes, it is the region's start plus 65536:
# 689635328 with this btm's manifest (memory_pages 6426).
# TABLE_BASE is the module's table_base, the manifest's table_size (560).
set -eu
cd "$(dirname "$0")"
here=$PWD
work=$here/work
[ -n "${GLOBAL_BASE:-}" ] || { echo "build: set GLOBAL_BASE, the module's place in the mod region (specs/mods.md)" >&2; exit 1; }
# The Lua entry's stack_size in the specs. Measured with lua/test at LUAI_MAXCCALLS (string.gsub callbacks
# 95 deep): 91 KiB of stack, 28 KiB of unwind data.
STACK_SIZE=${STACK_SIZE:-1048576}
WINDOW=3145728
TABLE_BASE=${TABLE_BASE:-560}
UNWIND_BUFFER=${UNWIND_BUFFER:-65536}
CC=${CC:-clang}
WASM_TOOLS=${WASM_TOOLS:-wasm-tools}; export WASM_TOOLS
WASM_OPT=${WASM_OPT:-wasm-opt}

"$CC" --version | grep -qE 'clang version 22\.1\.8( |$)' || { echo "build: clang 22.1.8 is required" >&2; exit 1; }
"$WASM_OPT" --version | grep -qE '^wasm-opt version 133( |$)' || { echo "build: wasm-opt (Binaryen) 133 is required" >&2; exit 1; }
"$WASM_TOOLS" --version | grep -qE '^wasm-tools 1\.262\.0( |$)' || { echo "build: wasm-tools 1.262.0 is required" >&2; exit 1; }
[ -f vendor/lua/lapi.c ] && [ -f vendor/wasi-libc/CMakeLists.txt ] || { echo "build: run git submodule update --init lua/vendor" >&2; exit 1; }

# The module flags (core/manifest.json build_flags) for every object, libc included.
flags="-mcpu=mvp -msign-ext -mbulk-memory -mmutable-globals -mno-nontrapping-fptoint"

mkdir -p "$work"
# wasi-libc's build links nothing static against the builtins; it only wants a file to copy.
[ -f "$work/empty.a" ] || llvm-ar --format=gnu qc "$work/empty.a"
if [ ! -f "$work/wasi-libc/build.ninja" ]; then
  cmake -G Ninja -S vendor/wasi-libc -B "$work/wasi-libc" -DCMAKE_C_COMPILER="$CC" -DCMAKE_AR="$(command -v llvm-ar)" \
    -DCMAKE_NM="$(command -v llvm-nm)" -DCMAKE_RANLIB="$(command -v llvm-ranlib)" -DTARGET_TRIPLE=wasm32-wasip1 \
    -DBUILD_SHARED=OFF -DSETJMP=OFF -DBINDINGS_TARGET=OFF -DUSE_WASM_COMPONENT_LD=OFF -DBUILD_TESTS=OFF \
    -DBUILTINS_LIB="$work/empty.a" -DCMAKE_C_FLAGS="$flags" >/dev/null
fi
ninja -C "$work/wasi-libc" >/dev/null
sys=$work/wasi-libc/sysroot

# Left out: lua.c, linit.c, ltests.c, onelua.c and the io, os, package and debug libraries.
lua_srcs="lapi lcode lctype ldebug ldo ldump lfunc lgc llex lmem lobject lopcodes lparser lstate lstring ltable ltm
  lundump lvm lzio lauxlib lbaselib lcorolib lmathlib lstrlib ltablib lutf8lib"
obj=$work/obj
rm -rf "$obj"
mkdir -p "$obj"
cflags="--target=wasm32-wasip1 --sysroot=$sys -O2 $flags -I$here/src/shim -include $here/src/config.h -I$here/vendor/lua"
pids=
for f in $lua_srcs; do
  # shellcheck disable=SC2086
  "$CC" $cflags -DBTM_SRC_$f -c "vendor/lua/$f.c" -o "$obj/$f.o" & pids="$pids $!"
done
for f in module api store arena unwind libc; do
  # shellcheck disable=SC2086
  "$CC" $cflags -DBTM_UNWIND_BUFFER="$UNWIND_BUFFER" ${BTM_CFLAGS:-} -Wall -Wextra -c "src/$f.c" -o "$obj/$f.o" & pids="$pids $!"
done
for p in $pids; do wait "$p"; done
"$CC" --target=wasm32-wasip1 -c src/sp.s -o "$obj/sp.o"

# The manifest's exports, in its order, then its data words.
exports="Start Load Event Allow Value Message Filter g_game g_simGlobals g_extTdf g_blockBase g_modRegion ${BTM_EXTRA_EXPORTS:-}"
ldflags="-Wl,--no-entry -Wl,--import-memory -Wl,--import-table -Wl,--table-base=$TABLE_BASE -Wl,--no-stack-first"
ldflags="$ldflags -Wl,--global-base=$GLOBAL_BASE -Wl,-z,stack-size=$STACK_SIZE -Wl,--gc-sections"
for e in $exports; do ldflags="$ldflags -Wl,--export=$e"; done
# shellcheck disable=SC2086
"$CC" --target=wasm32-wasip1 -nostdlib $ldflags "$obj"/*.o "$sys/lib/wasm32-wasip1/libc.a" -o "$work/linked.wasm"

# --asyncify runs before any inlining, in the same command, so that btm_try still exists by name. Naming an
# import that doesn't exist in asyncify-imports means no import may unwind.
"$WASM_OPT" "$work/linked.wasm" --mvp-features --enable-sign-ext --enable-bulk-memory --enable-mutable-globals \
  --asyncify --pass-arg=asyncify-removelist@btm_try --pass-arg=asyncify-imports@env.none -O3 -o "$work/async.wasm"
# Asyncify exports its own controls; the manifest's exports and data words are the module's only ones.
"$WASM_TOOLS" strip -a "$work/async.wasm" -o "$work/strip.wasm"
"$WASM_TOOLS" print "$work/strip.wasm" | grep -vE '^  \(export "asyncify_' | "$WASM_TOOLS" parse -o "$work/own.wasm"
python3 -I ../tools/wasm_nan.py "$work/own.wasm" -o "$work/nan.wasm"
python3 -I ../tools/wasm_fuel.py "$work/nan.wasm" -o lua.wasm
python3 -I ../tools/manifest.py embed manifest.json lua.wasm
python3 -I ../tools/wasm_nan.py lua.wasm --check
python3 -I ../tools/wasm_fuel.py lua.wasm --check

# The module imports the shared memory and table and the hooks group's names (specs/lua.md, section 2), never
# grows the memory and has no saturating conversions.
"$WASM_TOOLS" print lua.wasm > "$work/lua.wat"
imports=$(grep -E '^  \(import ' "$work/lua.wat" | grep -vE '\(import "env" "(memory" \(memory|__indirect_function_table" \(table) ' |
  grep -vE '\(import "hooks" "(Random|Send|Outcome|Self|FindMod|Store|StoreSize|StoreWrite)" \(func ' || true)
[ -z "$imports" ] || { echo "build: lua.wasm imports more than specs/lua.md lists:" >&2; echo "$imports" >&2; exit 1; }
! grep -qE 'memory\.grow|trunc_sat' "$work/lua.wat" || { echo "build: lua.wasm grows memory or uses trunc_sat" >&2; exit 1; }
exports=$(grep -E '^  \(export ' "$work/lua.wat" | sed -E 's/^  \(export "([^"]+)".*/\1/' | LC_ALL=C sort | tr '\n' ' ')
want="Allow Event Filter Load Message Start Value __fuel_get __fuel_set g_blockBase g_extTdf g_game g_modRegion g_simGlobals "
[ "$exports" = "$want" ] || [ -n "${BTM_EXTRA_EXPORTS:-}" ] || { echo "build: lua.wasm exports $exports" >&2; exit 1; }
# The static data and the stack fit in the window: the stack pointer starts at the stack's top.
sp=$(grep -m1 -E '^  \(global \(;0;\) \(mut i32\) i32\.const ' "$work/lua.wat" | sed -E 's/.*i32\.const (-?[0-9]+).*/\1/')
[ -n "$sp" ] && [ "$sp" -le $((GLOBAL_BASE + WINDOW)) ] || { echo "build: the data and stack end at $sp, past the window" >&2; exit 1; }
ls -l lua.wasm
