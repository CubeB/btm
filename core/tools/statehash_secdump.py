#!/usr/bin/env python3
"""usage: statehash_secdump.py DUMP.txt TICK PHASE  -> prints 'SEC <section> <hash>' lines after each section, using
/data/tools/tracerehash.py (read only) on the block, to compare with STATEHASH_TRACE=1 output of the Rust runner."""
import sys
sys.path.insert(0, '/data/tools')
import tracerehash as T, json
dump, tick, phase = sys.argv[1], int(sys.argv[2]), sys.argv[3]
text = T.read_text(dump)
schema = T.Schema(json.load(open('/data/data/trace_schema.json')))
blocks = T.parse_blocks(text, 10)
names = ['units', 'projectiles', 'players', 'features', 'wind', 'meteors', 'game', 'cells', 'visibility', 'explored',
         'spatial', 'move_classes', 'orders', 'motions', 'order_effects', 'scripts', 'los_radar_index',
         'factory_index', 'unit_resources', 'unit_definitions', 'weapon_definitions', 'mission']
for key, lines in blocks:
    if key != (tick, phase):
        continue
    w = T.Walker(schema, lines)
    for n in names:
        orig = getattr(w, n)
        def mk(orig, n):
            def f(*a, **k):
                r = orig(*a, **k)
                print('SEC', n, '%016x' % w.hash.h)
                if __import__('os').environ.get('RESET'): w.hash.h = 0xcbf29ce484222325
                return r
            return f
        setattr(w, n, mk(orig, n))
    if phase == 'tick':
        w.phase_row(tick)
        print('PHASE %016x' % w.hash.h)
        w.world_row(tick, False)
    else:
        w.phase_row(tick)
        print('PHASE %016x' % w.hash.h)
        w.world_row(tick, True)
    print('FINAL %016x' % w.hash.h)
