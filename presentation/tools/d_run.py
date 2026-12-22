"""Runs d_harness.js on a scenario, adding the speech part's one draw to the frames where the stored `view` counts show one
(the test build has no game files, so the sound part's speech lines do not play): each run stops at the first missing draw, and
the loop ends when none is missing; then the full report.

    python3 -I d_run.py MODULE.wasm BIN [FILES.json]
"""
import os
import subprocess
import sys

extra = []
for _ in range(400):
    env = dict(os.environ, EXTRA=','.join(str(x) for x in extra), EARLY='1')
    r = subprocess.run(['node', 'd_harness.js'] + sys.argv[1:], capture_output=True, text=True, env=env)
    nxt = [int(l.split()[1]) for l in r.stdout.splitlines() if l.startswith('NEXT ')]
    if not nxt or nxt[0] in extra:
        break
    extra.append(nxt[0])
env = dict(os.environ, EXTRA=','.join(str(x) for x in extra))
r = subprocess.run(['node', 'd_harness.js'] + sys.argv[1:], capture_output=True, text=True, env=env)
print('speech draws injected at', len(extra), 'frames')
print('\n'.join(l for l in r.stdout.splitlines() if not l.startswith('NEXT ')))
print(r.stderr[-2000:])
