"""boxes: the extent of each unit type's root piece, learned from the selection boxes of the stored lists (tools/learn_boxes.py).

4.A.5 makes a unit's selection box from the root piece of its 3DO: the model's `lo` and `hi` of x and z (the file's z is the
negative of the model's). The stored boxes of armcom, armpw (+-16 pixels), armlab and corfmd give those of the types a list shows.
"""
import json
from pathlib import Path

HERE = Path(__file__).parent


def finish(ctx):
    boxes = json.load(open(HERE / 'boxes.json'))
    for u in ctx.units.values():
        b = boxes.get(u.objectname)
        if b and u.pieces:
            u.extent = (b['lo'][0], b['hi'][0], b['lo'][1], b['hi'][1])
