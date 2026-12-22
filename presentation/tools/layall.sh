#!/bin/sh
# layall.sh SCENARIO... : run each locally and compare the non-battle items with the stored list (first 2 differing frames)
for s in "$@"; do
  echo "== $s"
  sh $(dirname $0)/run_scenario.sh $s > /tmp/work/out/$s.log 2>&1
  python3 -I $(dirname $0)/cmplayer.py $s 4-100000 2 | cut -c1-220
done
