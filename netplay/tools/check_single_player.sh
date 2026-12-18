#!/bin/sh
# The check of docs/multiplayer-implementation.md, section 9.1: a run with no multiplayer option gives the same trace and the same event digest
# as the core it is compared with.
#
#   check_single_player.sh BASE_CORE NEW_CORE GAME_DIR OUT_DIR [scenario.txt ...]
#
# BASE_CORE is a `core` built from main, NEW_CORE one built from the branch. Without scenarios, those of netplay/scenarios are played.
set -eu
base=$1
new=$2
game=$3
out=$4
shift 4
here=$(cd "$(dirname "$0")" && pwd)
[ $# -gt 0 ] || set -- "$here"/../scenarios/*.txt
fail=0
for sc in "$@"; do
    name=$(basename "$sc" .txt)
    for pres in 1 0; do
        # the test-mode loop without the presentation module, and the one with it
        if [ "$pres" = 1 ]; then unset CORE_NOPRES; tag=pres; else CORE_NOPRES=1; export CORE_NOPRES; tag=nopres; fi
        "$base" play --game "$game" "$sc" --out "$out/base-$name-$tag" 2>/dev/null || true
        "$new" play --game "$game" "$sc" --out "$out/new-$name-$tag" 2>/dev/null || true
        for f in trace.txt events.txt; do
            if [ ! -s "$out/base-$name-$tag/$f" ]; then
                # a scenario that ends in an error writes no trace: nothing was compared
                echo "NO RUN  $name ($tag) $f: the base wrote none"
                fail=1
            elif cmp -s "$out/base-$name-$tag/$f" "$out/new-$name-$tag/$f"; then
                echo "same    $name ($tag) $f: $(grep -c ' tick ' "$out/new-$name-$tag/$f") tick lines"
            else
                echo "DIFFERS $name ($tag) $f"
                fail=1
            fi
        done
    done
done
exit $fail
