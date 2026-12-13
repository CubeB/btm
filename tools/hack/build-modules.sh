#!/bin/bash
# Usage (via wsl-run.sh): build-modules.sh [name...]  -> ~/btm-play/modules/<name>.wasm
# Never touches /data: fuel pass comes from the btm-kit copy; build.sh copies are rewritten on the fly.
ALL="ai economy features los_radar map mission movement orders pathfinding players scripts targeting units weapons wind_meteors presentation"
FUEL=${FUEL:-/mnt/c/btm-kit/tools/wasm_fuel.py}
export FUEL_TOOL=$FUEL WASM_FUEL=$FUEL FUEL_PASS=$FUEL
ROOT=$HOME/btm-play
cd "$ROOT" || exit 1
mkdir -p modules
mods="$*"; [ -n "$mods" ] || mods=$ALL
rc=0
for m in $mods; do
  d=$ROOT/$m
  [ -f "$d/build.sh" ] || { echo "$m FAILED no build.sh"; rc=1; continue; }
  out=$d/module.wasm; [ "$m" = players ] && out=$d/players.wasm
  dest=$ROOT/modules/$m.wasm
  if [ -f "$dest" ] && [ -f "$out" ] && [ -z "$(find "$d" \( -name target -o -name '*.wasm' -o -name 'build.hack.sh' \) -prune -o -type f -newer "$out" -print -quit)" ]; then
    echo "$m ok $(stat -c %s "$dest") (up to date)"; continue
  fi
  sed "s#/data/tools/wasm_fuel.py#$FUEL#g" "$d/build.sh" > "$d/build.hack.sh"
  if grep -q '/data\|/work/' "$d/build.hack.sh"; then echo "$m FAILED build.sh still references /data or /work"; rc=1; rm -f "$d/build.hack.sh"; continue; fi
  log=/tmp/btm-build-$m.log
  if sh "$d/build.hack.sh" > "$log" 2>&1; then
    if [ ! -s "$out" ]; then echo "$m FAILED no output $out"; rc=1
    elif ! wasm-tools validate "$out" >> "$log" 2>&1; then echo "$m FAILED validate: $(tail -1 "$log")"; rc=1
    else cp "$out" "$dest"; echo "$m ok $(stat -c %s "$dest")"; fi
  else
    echo "$m FAILED $(grep -m1 -E '^error|error(\[|:)' "$log" || tail -1 "$log")"; rc=1
  fi
  rm -f "$d/build.hack.sh"
done
exit $rc
