"""fillers: a script for the unit types that no stored list shows, so that a unit of one is drawn.

The module draws a unit only when `scripts/<unitname>.cob` exists (4.C.2). The recordings without a stored list have units of
types the lists never name (their unit definition index is known, their name and model are not): each is a filler type here, with
a model of one piece and a script that names it, which makes the module draw one `model` item for each such unit, as the game
does; the item's piece list and the unit's selection box are not those of the real type (no stored list holds them).
"""


def finish(ctx):
    for u in ctx.units.values():
        if u.objectname == 'filler' and not u.pieces:
            u.pieces = ['base']
            u.cobn = 1
