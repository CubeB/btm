"""gui_units: the unit definitions the side panel's pages need (interface spec 4.4.1 to 4.4.5, 4.4.7): the abilities of 4.4.3, `BMcode`
(0 is a structure), `YardMap`, the footprints of the build buttons and the unit types the build pages name.

The base plug-in's table is kept: the build pages name 17 unit types no stored list shows (`ARMROCK`, `ARMWIN`, ...); each takes the
place of a filler definition that sorts where its name does, so that every stored unit definition number stays (checked by
`_selfcheck.py`) and `ARMWIN` is 135 as the spec says (4.4, "Words used"). A build button whose name is not a unit type is grayed on
every page but the first (4.4.5, step 7): the stored buttons are not, so every name must be in the table.
"""

# the abilities of a unit type that the stored ARMGEN / build pages show (4.4.3, "The order bits"); the FBI keys are the spec's
COMBAT = {'BMcode': 1, 'canmove': 1, 'canstop': 1, 'canattack': 1, 'canguard': 1, 'canpatrol': 1, 'mobilestandorders': 1,
          'firestandorders': 1}
COMMANDER = dict(COMBAT, cancapture=1, canreclamate=1, candgun=1, cloakcost=100)
ABILITY = {
    # the commander: ui-score-panel frame 264 (alone: MOVEORD 0, FIREORD 2, CLOAK 0, ONOFF none, CAPTURE/RECLAIM/REPAIR/BLAST not grayed, LOAD
    # absent, UNLOAD grayed): move and fire orders, cloak, capture, reclaim (REPAIR is `canreclamate`, QS2), d-gun, no load, no on/off
    'armcom': COMMANDER, 'corcom': COMMANDER,
    # the Peewee: ui-click-select frame 26 (FIREORD 2, MOVEORD 1, MOVE/STOP/PATROL/ATTACK/DEFEND not grayed, the rest grayed)
    'armpw': COMBAT, 'armflash': COMBAT, 'armbull': COMBAT, 'armrock': COMBAT, 'armham': COMBAT, 'armjeth': COMBAT, 'armfast': COMBAT,
    'armbrawl': COMBAT, 'armwar': COMBAT, 'armyork': COMBAT, 'armzeus': COMBAT, 'armlatnk': COMBAT, 'corak': COMBAT, 'corstorm': COMBAT,
    'corveng': COMBAT,
    # the Kbot Lab (ui-build-menu frame 16: MOVE, STOP, PATROL not grayed, ATTACK, DEFEND, BLAST grayed; ui-scroll-groups frame 305: the
    # lab has a standing move order, so MOVEORD is mixed with the commander's) and its immobility (BMcode 0)
    'armlab': {'canmove': 1, 'canstop': 1, 'canpatrol': 1, 'mobilestandorders': 1,
               'Category': 'ARM PLANT CTRL_F LEVEL1 NOWEAPON NOTAIR NOTSUB'},
    # the L.L.T. (view-follow-structure frame 16: STOP and ATTACK not grayed, MOVE, PATROL, DEFEND grayed, FIREORD 2, MOVEORD gray)
    'armllt': {'canstop': 1, 'canattack': 1, 'firestandorders': 1},
    # the scout aircraft (view-overlays frame 201: MOVE, STOP, PATROL, DEFEND not grayed, ATTACK grayed, FIREORD gray, MOVEORD 1)
    'armpeep': {'BMcode': 1, 'canmove': 1, 'canstop': 1, 'canguard': 1, 'canpatrol': 1, 'mobilestandorders': 1},
    # the builders (ARMCA1.GUI, view-bars-builds frame 22: ATTACK, BLAST grayed, MOVE, STOP, PATROL, DEFEND not)
    'armck': {'BMcode': 1, 'canmove': 1, 'canstop': 1, 'canguard': 1, 'canpatrol': 1, 'mobilestandorders': 1, 'canreclamate': 1,
              'cancapture': 1},
    'armca': {'BMcode': 1, 'canmove': 1, 'canstop': 1, 'canguard': 1, 'canpatrol': 1, 'mobilestandorders': 1, 'canreclamate': 1},
    # the Fortification Missile Defense (CORFMD1.GUI, ui-antinuke-range frame 3612: every order button grayed): a structure, no abilities
    'corfmd': {},
}
# build costs and descriptions read off the bottom panel's hover texts of the stored lists (`Peewee  M:53 E:697`, `Infantry Kbot`, ...)
HOVER = {'armpw': ('Peewee', 53, 697, 'Infantry Kbot'), 'armsolar': ('Solar Collector', 145, 760, 'Produces Energy'),
         'armck': ('Construction KBot', 120, 2410, 'Tech Level 1'), 'armwin': ('Wind Generator', 52, 509, 'Produces Energy')}
# the unit types the build pages name that no list shows: name -> (is a structure, footprint)  # choice (footprints made up but ARMWIN's 4 by 4)
NEW = {'armrock': (0, (1, 1)), 'armham': (0, (1, 1)), 'armjeth': (0, (1, 1)), 'armwin': (1, (4, 4)), 'armestor': (1, (3, 3)),
       'armmstor': (1, (3, 3)), 'armmex': (1, (3, 3)), 'armmakr': (1, (2, 2)), 'armvp': (1, (6, 6)), 'armap': (1, (6, 6)),
       'armsy': (1, (6, 6)), 'armsonar': (1, (2, 2)), 'armtide': (1, (3, 3)), 'armuwes': (1, (3, 3)), 'armuwms': (1, (3, 3)),
       'armuwmex': (1, (3, 3)), 'armfmkr': (1, (3, 3))}
YARD = {'armsolar': 'o' * 27}     # the spec's example: 27 `o` for 25 cells (4.4.7)


def place(ctx, name, taken):
    """The definition number for a new name: the filler slot just below the nearest definition above the name that is not a filler (a
    type of the lists, a slot a view uses, or a name placed before: the names are placed from the last to the first). The fillers
    below it are named `<known name below>~NNN` and so sort below the new name; the table stays sorted by UnitName."""
    protected = {int(k) for k in ctx.learned['defs']}
    fixed = [i for i, u in ctx.units.items() if i in protected or i in taken or u.objectname != 'filler']
    above = [i for i in fixed if ctx.units[i].name.lower() > name]
    slot = (min(above) if above else max(ctx.units) + 1) - 1
    u = ctx.units.get(slot)
    below = ctx.units.get(slot - 1)
    if u is None or slot in protected or slot in taken or u.objectname != 'filler' or (below is not None and below.name.lower() >= name):
        raise RuntimeError('no filler slot for %s' % name)
    return slot


def finish(ctx):
    taken = set()
    for name, (struct, fp) in sorted(NEW.items(), reverse=True):
        i = place(ctx, name, taken)
        taken.add(i)
        u = ctx.unit(i, name.upper(), objectname='filler', pieces=['base'], cobn=1, footprint=fp, height=16 * 65536)
        if not struct:
            u.fbi['BMcode'] = 1
    for u in ctx.units.values():
        n = u.name.lower()
        u.fbi.update(ABILITY.get(n, {}))
        if n == 'armpw':
            u.fbi['Category'] = 'ARM KBOT LEVEL1 WEAPON NOTAIR NOTSUB CTRL_W'   # ui-groups: the spec's example
        if n in NEW:
            if NEW[n][0]:
                u.fbi.setdefault('YardMap', 'y' * (NEW[n][1][0] * NEW[n][1][1]))
            else:
                u.fbi.update(COMBAT)
        if n in YARD:
            u.fbi['YardMap'] = YARD[n]
        if n == 'armwin':
            u.fbi['YardMap'] = 'y' * 16
        if n in HOVER:
            nm, m, e, d = HOVER[n]
            u.fbi.update({'Name': nm, 'BuildCostMetal': m, 'BuildCostEnergy': e, 'Description': d})
    # the commanders' own FBI key for the on/off ability is absent: `onoffable` is 0 for every type here (no stored page shows ONOFF)
