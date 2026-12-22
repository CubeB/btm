#!/bin/sh
# usage: submit.sh N   (builds, submits as reqN, waits for the verdict)
set -e
cd "$(dirname "$0")/.."
./build.sh >/dev/null 2>&1
d=/srv/outbox/req$1
rm -rf $d; mkdir $d
cp module.wasm $d/module.wasm; printf units > $d/subsystem; touch $d/ready
timeout 900 sh -c "until [ -f /srv/inbox/req$1.json ]; do sleep 3; done"
python3 -c "
import json,sys
j=json.load(open('/srv/inbox/req$1.json'))
print(j.get('verdict'),j.get('message',''))
for k,v in j.get('recordings',{}).items():
    if v.get('status')!='equal': print(k,v)
"
