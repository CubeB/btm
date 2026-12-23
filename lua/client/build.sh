#!/bin/sh
# Builds lua/client/lua_client.wasm, the client Lua module (specs/client-lua.md, section 2): the same Lua 5.4.9 and
# passes as ../build.sh, with a memory and a table of its own and the import group client_lua. Needs the same tools.
set -eu
cd "$(dirname "$0")/.."
# Measured for ../build.sh.
STACK_SIZE=${STACK_SIZE:-1048576}
obj=$PWD/work/client-obj
. ./common.sh
out=client/lua_client.wasm
for f in src/arena src/unwind src/libc client/client; do
  # shellcheck disable=SC2086
  "$CC" $cflags -Wall -Wextra -c "$f.c" -o "$obj/btm_$(basename "$f").o" & pids="$pids $!"
done
for p in $pids; do wait "$p"; done
"$CC" --target=wasm32-wasip1 -c src/sp.s -o "$obj/sp.o"

ldflags="-Wl,--no-entry -Wl,--no-stack-first -Wl,-z,stack-size=$STACK_SIZE -Wl,--gc-sections"
for e in Record Start Load Event; do ldflags="$ldflags -Wl,--export=$e"; done
# shellcheck disable=SC2086
"$CC" --target=wasm32-wasip1 -nostdlib $ldflags "$obj"/*.o "$sys/lib/wasm32-wasip1/libc.a" -o "$work/client-linked.wasm"

"$WASM_OPT" "$work/client-linked.wasm" --mvp-features --enable-sign-ext --enable-bulk-memory --enable-mutable-globals \
  --asyncify --pass-arg=asyncify-removelist@btm_try --pass-arg=asyncify-imports@env.none -O3 -o "$work/client-async.wasm"
"$WASM_TOOLS" strip -a "$work/client-async.wasm" -o "$work/client-strip.wasm"
"$WASM_TOOLS" print "$work/client-strip.wasm" | grep -vE '^  \(export "asyncify_' | "$WASM_TOOLS" parse -o "$work/client-own.wasm"
python3 -I ../tools/wasm_nan.py "$work/client-own.wasm" -o "$work/client-nan.wasm"
python3 -I ../tools/wasm_fuel.py "$work/client-nan.wasm" -o "$out"
python3 -I ../tools/wasm_nan.py "$out" --check
python3 -I ../tools/wasm_fuel.py "$out" --check

"$WASM_TOOLS" print "$out" > "$work/client.wat"
imports=$(grep -E '^  \(import ' "$work/client.wat" | grep -vE '\(import "client_lua" "(Name|Call|Take|Read|Seed)" \(func ' || true)
[ -z "$imports" ] || { echo "build: lua_client.wasm has other imports:" >&2; echo "$imports" >&2; exit 1; }
! grep -qE 'memory\.grow|trunc_sat' "$work/client.wat" || { echo "build: lua_client.wasm grows memory or uses trunc_sat" >&2; exit 1; }
exports=$(grep -E '^  \(export ' "$work/client.wat" | sed -E 's/^  \(export "([^"]+)".*/\1/' | LC_ALL=C sort | tr '\n' ' ')
[ "$exports" = "Event Load Record Start __fuel_get __fuel_set memory " ] || { echo "build: lua_client.wasm exports $exports" >&2; exit 1; }
ls -l "$out"
