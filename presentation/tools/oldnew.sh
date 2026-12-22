#!/bin/sh
# oldnew.sh OLD.wasm NEW.wasm SCENARIO...: runs both modules on each scenario with the local host and compares their outputs (display, sound, ui, commands)
HERE=$(cd "$(dirname "$0")" && pwd)
OLD=$1; NEW=$2; shift 2
BINS=${BINS:-/tmp/work/bins2}; GAME=${GAME:-/tmp/work/game}; OUT=/tmp/work/cmp
mkdir -p $OUT $BINS
for S in "$@"; do
  [ -f "$BINS/$S.bin" ] || python3 -I $HERE/export2.py $S $BINS/$S.bin >/dev/null 2>&1
  node $HERE/harness2.js $OLD $BINS/$S.bin $GAME --out $OUT/old.$S --quiet >/dev/null 2>&1
  node $HERE/harness2.js $NEW $BINS/$S.bin $GAME --out $OUT/new.$S --quiet >/dev/null 2>&1
  r=same
  for k in display sound ui cmd; do cmp -s $OUT/old.$S.$k.txt $OUT/new.$S.$k.txt || r="$r DIFF:$k"; done
  echo "$S $r"
done
