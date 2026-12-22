#!/bin/sh
# recon.sh SCENARIO FRAMES... : run the module on the made-up game with sizes from its GAF files, then compare frame digests
S=$1; shift
cd /work/presentation/tools
[ -f /tmp/work/bins2/$S.bin ] || python3 -I export2.py $S /tmp/work/bins2/$S.bin
python3 -I recon.py /tmp/work/out/$S /tmp/work/game $S 1 >/dev/null
node harness2.js ../module.wasm /tmp/work/bins2/$S.bin /tmp/work/game --out /tmp/work/out/rc --frames 1-${LAST:-200} >/dev/null 2>&1
python3 -I recon.py /tmp/work/out/rc /tmp/work/game $S 1
python3 - <<'PY'
import json
a=json.load(open('/work/presentation/tools/fake/picsizes.json')); b=json.load(open('/tmp/work/recon_sizes.json')); a.update(b)
json.dump(a,open('/tmp/work/recon_sizes_all.json','w'))
PY
node harness2.js ../module.wasm /tmp/work/bins2/$S.bin /tmp/work/game --out /tmp/work/out/rc --frames 1-${LAST:-200} --picsizes /tmp/work/recon_sizes_all.json >/dev/null 2>&1
python3 -I /tmp/work/recon_digest.py /tmp/work/out/rc $S "$@"
