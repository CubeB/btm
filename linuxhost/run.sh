#!/bin/sh
# Builds what is missing and runs the Linux host.
#   linuxhost/run.sh [GAMEDIR] [options of btm-linux]
# GAMEDIR is a Total Annihilation 3.1 install; it may also come from the environment as BTM_GAME.
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")
# keep build output off a Windows mount (slow) when the checkout is on one
case "$root" in /mnt/*) : "${CARGO_TARGET_DIR:=$HOME/target/btm}"; export CARGO_TARGET_DIR ;; esac
T=${CARGO_TARGET_DIR:-$here/target}
game=${BTM_GAME:-}
case "${1:-}" in ""|--*) ;; *) game=$1; shift ;; esac
[ -n "$game" ] || { echo "usage: linuxhost/run.sh GAMEDIR [options]   (or set BTM_GAME)" >&2; exit 2; }
if [ ! -f "$root/presentation/module.wasm" ] || [ -n "$(find "$root/presentation/src" -newer "$root/presentation/module.wasm" -print -quit)" ]; then
  (CARGO_TARGET_DIR="$T/presentation" sh "$here/build-module.sh") >&2
fi
(cd "$here" && cargo build --release -q) >&2
exec "$T/release/btm-linux" --game "$game" --module "$root/presentation/module.wasm" "$@"
