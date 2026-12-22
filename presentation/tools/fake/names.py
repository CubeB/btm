"""names: the `Name` key of the unit definitions the stored lists show in their message logs (4.A.7: `<UnitDef name>: <text>`).

The glyphs of the logs spell `Commander: five`, `Solar Collector: five` and `L.L.T.: four`; the other types' names (not
in any stored log) are the game's own English names, as far as remembered, and are not checked.
"""

NAMES = {'armcom': 'Commander', 'corcom': 'Commander', 'armsolar': 'Solar Collector', 'armllt': 'L.L.T.',
         'armck': 'Construction KBot', 'armca': 'Construction Aircraft', 'armbull': 'Bulldog', 'armflash': 'Flash', 'armpw': 'Peewee', 'corak': 'A.K.', 'armlab': 'Kbot Lab', 'corfmd': 'Fortification Missile Defense'}


def finish(ctx):
    for u in ctx.units.values():
        n = NAMES.get(u.name.lower())
        if n:
            u.fbi['Name'] = n
