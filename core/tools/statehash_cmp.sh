#!/bin/sh
# usage: statehash_cmp.sh DUMP VECTOR TICK PHASE  : section by section running hashes, python reference | rust
D=$(dirname "$0")
python3 $D/statehash_secdump.py $1 $3 $4 | grep -v '^PHASE\|^FINAL' > /tmp/py.sec
STATEHASH_TRACE=1 $D/statehash-test/target/release/statehash-test ${OUT:-/tmp/img}/$2.$3.$4.img ${OUT:-/tmp/img}/$2.$3.$4.json 2>&1 | grep '^SEC' | head -$(wc -l < /tmp/py.sec) > /tmp/rs.sec
paste -d'|' /tmp/py.sec /tmp/rs.sec | awk -F'|' '{print ($1==$2?"same ":"DIFF "), $0}'
