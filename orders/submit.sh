#!/bin/sh
# usage: submit.sh N  -- builds, submits request N and waits for the verdict
set -e
cd "$(dirname "$0")"
./build.sh >/dev/null 2>&1
wasm-tools validate module.wasm
n=$1
mkdir -p /srv/outbox/req$n
cp module.wasm /srv/outbox/req$n/module.wasm
printf 'orders' > /srv/outbox/req$n/subsystem
touch /srv/outbox/req$n/ready
i=0
while [ ! -f /srv/inbox/req$n.json ] && [ $i -lt 120 ]; do sleep 5; i=$((i+1)); done
python3 -I - <<PY
import json
d=json.load(open('/srv/inbox/req$n.json'))
print(d.get('verdict'))
for k,v in d.get('recordings',{}).items(): print(k, v)
for k in d:
    if k not in ('recordings','kit','module','rules'): print(k, d[k]) if k not in ('format','gate') else None
PY
