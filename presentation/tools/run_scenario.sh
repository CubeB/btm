#!/bin/sh
# run_scenario.sh SCENARIO [--frames A-B] [--scope battle|interface|all] [--module FILE] [--game DIR] [--sets] [--area] [--max N]
# Exports the recording (cached in $BINS, default /tmp/work/bins2), builds the fake game directory when it is missing
# ($GAME, default /tmp/work/game), runs harness2.js with presentation/module.wasm and compares with the stored logs (cmplist.py).
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
S=$1; shift
[ -n "$S" ] || { sed -n '2,5p' "$0"; exit 2; }
BINS=${BINS:-/tmp/work/bins2}
GAME=${GAME:-/tmp/work/game}
OUT=${OUT:-/tmp/work/out}
MODULE=$HERE/../module.wasm
FRAMES=; CMP=; HOPT=
while [ $# -gt 0 ]; do
  case $1 in
    --frames) FRAMES=$2; shift 2;;
    --module) MODULE=$2; shift 2;;
    --game) GAME=$2; shift 2;;
    --scope|--max) CMP="$CMP $1 $2"; shift 2;;
    --sets|--area) CMP="$CMP $1"; shift;;
    *) HOPT="$HOPT $1"; shift;;
  esac
done
[ -f "$MODULE" ] || { echo "run_scenario: no module at $MODULE (build.sh makes presentation/module.wasm; or pass --module FILE)" >&2; exit 2; }
mkdir -p "$BINS" "$OUT"
[ -f "$BINS/$S.bin" ] && [ "$BINS/$S.bin" -nt "$HERE/export2.py" ] || python3 -I "$HERE/export2.py" "$S" "$BINS/$S.bin"
[ -d "$GAME" ] || python3 -I "$HERE/fake/build_all.py" "$GAME"
F=; [ -n "$FRAMES" ] && F="--frames $FRAMES"
node "$HERE/harness2.js" "$MODULE" "$BINS/$S.bin" "$GAME" --out "$OUT/$S" $F $HOPT
LIST=/data/reference/displaylists/$S.txt.xz
if [ -f "$LIST" ]; then
  python3 -I "$HERE/cmplist.py" "$OUT/$S" "$S" $F --scopes --sound --ui $CMP || true
else
  # no stored list: counts, sounds and the UI log only
  python3 -I "$HERE/cmplist.py" "$OUT/$S" "$S" $F --scopes --sound --ui $CMP || true
fi
python3 -I "$HERE/cmpcmd.py" "$OUT/$S" "$S" || true
