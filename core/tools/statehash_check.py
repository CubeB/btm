#!/usr/bin/env python3
"""usage: statehash_check.py DUMP.txt VECTOR [phase ...]
Inverts the blocks of the dump into memory images (statehash_invert.py), runs tools/statehash-test on each and
compares the rows with the expected ones of /data/reference/core/hash.json. Needs the runner built:
  (cd tools/statehash-test && cargo build --release --offline)"""
import sys, os, json, subprocess, glob
here = os.path.dirname(os.path.abspath(__file__))
dump, vec = sys.argv[1], sys.argv[2]
only = sys.argv[3:]
out = os.environ.get('OUT', '/tmp/img')
subprocess.check_call([sys.executable, os.path.join(here, 'statehash_invert.py'), dump, vec, out] + only,
                      stderr=subprocess.DEVNULL)
runner = os.path.join(here, 'statehash-test/target/release/statehash-test')
names = ['units', 'projectiles', 'explosions', 'players', 'features', 'wind', 'meteors', 'world', 'tick']
bad = 0
for j in sorted(glob.glob('%s/%s.*.json' % (out, vec))):
    meta = json.load(open(j))
    if only and meta['phase'] not in only:
        continue
    img = j[:-5] + '.img'
    r = subprocess.run([runner, img, j, '20'], capture_output=True, text=True)
    row = r.stdout.split()
    if not row or row[0] == 'ERR':
        print(meta['tick'], meta['phase'], 'ERROR', r.stdout.strip(), r.stderr.strip()[-200:])
        bad += 1
        continue
    got = dict(zip(names, row))
    res = []
    for k, e in meta['expect'].items():
        if e is None:
            continue
        ok = got[k] == e
        res.append('%s %s' % (k, 'OK' if ok else 'MISMATCH got %s want %s' % (got[k], e)))
        bad += not ok
    print(meta['tick'], meta['phase'], '; '.join(res), '|', r.stderr.strip())
sys.exit(1 if bad else 0)
