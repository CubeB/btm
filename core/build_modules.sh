#!/bin/sh
# Builds every module of the game from its crate and copies the .wasm into core/modules/ (never committed).
# The core embeds them with include_bytes!, so run this before `cargo build --release` in core/.
set -e
cd "$(dirname "$0")/.."
mkdir -p core/modules
for m in wind_meteors economy features ai pathfinding weapons targeting los_radar orders units players map scripts movement mission presentation; do
  (cd "$m" && sh ./build.sh >/dev/null 2>&1) || { echo "build of $m failed" >&2; (cd "$m" && sh ./build.sh 2>&1 | tail -20) >&2; exit 1; }
  if [ -f "$m/module.wasm" ]; then cp "$m/module.wasm" "core/modules/$m.wasm"; else cp "$m/$m.wasm" "core/modules/$m.wasm"; fi
done
ls -l core/modules
