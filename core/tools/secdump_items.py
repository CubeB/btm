#!/usr/bin/env python3
"""secdump_items.py DUMP TICK: per-item standalone hashes (move classes, pass maps, motions, unit definitions) of a dump's tick row,
in the form of the core's diagnostic (run.rs): 5 hex digits of each hash, the hash restarting after each item."""
import sys, re, json
sys.path.insert(0, '/data/tools')
import tracerehash as T
dump, tick = sys.argv[1], int(sys.argv[2])
text = T.read_text(dump)
schema = T.Schema(json.load(open('/data/data/trace_schema.json')))
blocks = T.parse_blocks(text, 10)
BASIS = 0xcbf29ce484222325
for key, lines in blocks:
    if key != (tick, 'tick'):
        continue
    w = T.Walker(schema, lines)
    h = w.hash
    out = []
    def mark(n):
        out.append((n, '%05x' % (h.h >> 44)))
        h.h = BASIS
    # run the sections before in order, ignoring their hashes
    w.phase_row(tick)
    w.live = w.records(r"unitsState\.units\[(\d+)\]\.head")
    w.scripted = set(w.records(r"scriptsState\.units\[(\d+)\]\.scale"))
    h.h = BASIS
    names = ['game', 'cells', 'visibility', 'explored', 'spatial']
    for n in names:
        getattr(w, n)()
    w.pathfinder()
    h.h = BASIS
    # move classes
    h.h8(18)
    classes = []
    for c in range(32):
        classes.append(w.table("MoveClass", f"moveClasses[{c}]"))
    h.end()
    mark('mc18')
    h.h8(19)
    for c, values in enumerate(classes):
        if w.peek() is None or not w.peek().startswith(f"moveClasses[{c}].passMap["):
            continue
        width, height = int(values[0x10], 16), int(values[0x14], 16)
        full, tail = height // 16, height & 15
        h.h32(c)
        h.run(w.pass_map_words(c, 0, full * width))
        if tail:
            h.run(w.pass_map_words(c, full * width, width))
        mark('pm%d' % c)
    h.end()
    mark('move_classes')
    w.orders(); h.h = BASIS
    # motions
    h.h8(21)
    for i in w.live:
        h.h32(i)
        present = w.present("UnitMotion", f"units[{i}].motion")
        h.h8(int(present))
        if present:
            w.table("UnitMotion", f"units[{i}].motion")
        mark('mo%d' % i)
    h.end()
    mark('motions')
    for n in ('order_effects', 'scripts', 'los_radar_index', 'factory_index', 'unit_resources'):
        getattr(w, n)()
    h.h = BASIS
    h.h8(29)
    h.h32(int(w.take("defs.count"), 16))
    first = re.escape(T.field_name(schema.fields("UnitDefData")[0]))
    while (i := w.next_index(rf"defs\[(\d+)\]\.{first}")) is not None:
        prefix = f"defs[{i}]"
        w.table("UnitDefData", prefix)
        w.counted_run(f"{prefix}.yardmap")
        w.counted_run(f"{prefix}.ids")
        for m in range(4):
            present = w.peek() == f"{prefix}.categories[{m}]"
            h.h8(int(present))
            if present:
                h.run(w.hex_run(f"{prefix}.categories[{m}]"))
        mark('df%d' % i)
    for n, v in out:
        print(n, v)
