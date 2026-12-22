#!/bin/sh
# ifall.sh SCENARIO... : run each locally, print the first frames whose interface count (ic) or sound count differs
for s in "$@"; do
  echo "== $s"
  sh $(dirname $0)/run_scenario.sh $s > /tmp/work/out/$s.log 2>&1
  python3 -I $(dirname $0)/cmpscopes.py /tmp/work/out/$s $s 4
done
