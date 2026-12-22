#!/bin/sh
# Every stored recording, or the names in the file bins/list.txt when it exists (the `long-*` ones take minutes: they are left out
# unless LONG is set): the draw counts of chapter 4.D. The lines of the result: scenario, view lines, diffs; the last stored `view`
# line, stamped after the last frame, always differs.
cd "$(dirname "$0")"
if [ -f bins/list.txt ]; then LIST=$(cat bins/list.txt); else LIST=$(ls /data/reference/presentation); fi
for s in $LIST; do
  case "$s" in long-*) [ -n "$LONG" ] || continue ;; esac
  python3 -I d_export.py "$s" "bins/$s.bin" 2>/dev/null || continue
  python3 -I d_run.py bins/dtest/module.wasm "bins/$s.bin" 2>&1 | grep -E "^speech|view lines|view tick" | head -4 | sed "s|^|$s: |"
done
