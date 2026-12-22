"""Check the rasteriser against the stored frames the kit holds, with unknown data made up.

Runs the core twice per frame with different made-up content (RASTER_FAKE) for every item that needs a game
file; a pixel that is the same in both runs does not depend on the missing files, so it must equal the stored
frame. Usage: python3 -I fakecheck.py CORE LISTS_DIR [scenario ...]
"""
import json, os, subprocess, sys, tempfile

core, lists = sys.argv[1], sys.argv[2]
only = sys.argv[3:]
raster = json.load(open('/data/reference/core/raster.json'))
empty = tempfile.mkdtemp()
work = tempfile.mkdtemp()
os.makedirs(work + '/raster')
for v in raster['vectors']:
    name = v['name']
    if only and name not in only:
        continue
    os.symlink(f'{lists}/{name}.txt', f'{work}/raster/{name}.txt')
    for call in v['calls']:
        tick = int(call[2])
        stored = open(f'/data/reference/frames/{name}/{tick}.bin', 'rb').read()
        outs = []
        for seed in range(1, 9):
            open(work + '/calls', 'w').write(f'frame-dump\traster/{name}.txt\t{tick}\n')
            env = dict(os.environ, RASTER_FAKE=str(seed * 7919), RASTER_PAL=f'/data/reference/frames/{name}/{tick}.bin')
            subprocess.run([core, 'raster', '--game', empty, 'calls', 'out'], cwd=work, env=env, check=True)
            line = open(work + '/out').read().strip().split('\t')[1].strip('"')
            outs.append(bytes.fromhex(line))
        a = outs[0]
        pal_ok = a[16:1040] == stored[16:1040]
        bad = 0
        det = 0
        first = None
        for i in range(307200):
            if all(o[1040 + i] == a[1040 + i] for o in outs):
                det += 1
                if a[1040 + i] != stored[1040 + i]:
                    bad += 1
                    if first is None:
                        first = (i % 640, i // 640)
        print(f'{name} {tick}: header={a[:16]==stored[:16]} pal={pal_ok} determined={det} wrong={bad} first={first}', flush=True)
        if bad and os.environ.get('SHOW'):
            xs = [(i % 640, i // 640) for i in range(307200) if all(o[1040+i]==a[1040+i] for o in outs) and a[1040+i]!=stored[1040+i]]
            print('  bbox', min(x for x,y in xs), min(y for x,y in xs), max(x for x,y in xs), max(y for x,y in xs))
            from collections import Counter
            c = Counter((x//32*32, y//32*32) for x,y in xs)
            print('  blocks', c.most_common(12))
            x,y = xs[0]
            print('  sample', xs[:5], [(a[1040+yy*640+xx], stored[1040+yy*640+xx]) for xx,yy in xs[:5]])
