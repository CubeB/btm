"""build_all.py GAMEDIR [--only a,b] [--skip a,b] [--list] -- writes the fake game directory.

Runs every plug-in fake/<name>.py (found by glob; `base` first, the others in alphabetical order): all `build(ctx)`, then
all `finish(ctx)`, then the framework writes what the registries hold (units, extra models, weapons, GAF files, maps).
Needs fake/learned.json and fake/picsizes.json; makes them (learn_game.py, learn_sizes.py) when they are missing.
Run with python3 -I.
"""
import sys, os, json, importlib.util, subprocess, shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import common  # noqa: E402
from common import esc  # noqa: E402

FRAMEWORK = {'common', 'build_all', '__init__'}


def plugins(only=None, skip=()):
    names = sorted(p.stem for p in HERE.glob('*.py') if p.stem not in FRAMEWORK and not p.stem.startswith('_'))
    names.sort(key=lambda n: (n != 'base', n))
    if only:
        names = [n for n in names if n in only]
    return [n for n in names if n not in skip]


def load(name):
    spec = importlib.util.spec_from_file_location('fake_' + name, HERE / (name + '.py'))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def ensure_learned():
    tools = HERE.parent
    if not (HERE / 'picsizes.json').exists() or not (HERE / 'fonts.json').exists():
        subprocess.check_call([sys.executable, '-I', str(tools / 'learn_sizes.py')])
    if not (HERE / 'learned.json').exists():
        subprocess.check_call([sys.executable, '-I', str(tools / 'learn_game.py')])
    if not (HERE / 'gray.json').exists():
        subprocess.check_call([sys.executable, '-I', str(tools / 'learn_gray.py')], stdout=subprocess.DEVNULL)
    if not (HERE / 'boxes.json').exists():
        subprocess.check_call([sys.executable, '-I', str(tools / 'learn_boxes.py')], stdout=subprocess.DEVNULL)
    if not (HERE / 'features.json').exists():
        subprocess.check_call([sys.executable, '-I', str(tools / 'learn_features.py')], stdout=subprocess.DEVNULL, env={**os.environ, 'STEP': '1'})


def walk_order(u):
    """The 3DO walk order that the COB's swaps (4.C.3a) turn into `u.pieces`. The pieces after the COB's own are not named by
    the script: the first of them is the 3DO's root piece (the spec: `ground`, entry 14 of armcom), so it leads the walk."""
    p, n = list(u.pieces), u.cobn
    if n and len(p) > n:
        return [p[n]] + p[:n] + p[n + 1:]
    return p


# the categories the interface's Ctrl keys read (CTRL_<letter>) and the commanders' word
CATEGORY = {'armcom': 'ARM KBOT COMMANDER CTRL_C', 'corcom': 'CORE KBOT COMMANDER CTRL_C', 'armpeep': 'ARM VTOL CTRL_V'}


def flush(ctx):
    ctx.plugin = 'framework'
    # units
    names = [(i, ctx.units[i].name.lower()) for i in sorted(ctx.units)]
    for (i, a), (j, b) in zip(names, names[1:]):
        if not a < b:
            raise RuntimeError(f'unit names must sort by unitDefIndex: {i} {a!r} is not before {j} {b!r}')
    for i, u in sorted(ctx.units.items()):
        fb = [('Version', '3.0'), ('Copyright', 'Copyright 1997 Humongous Entertainment. All rights reserved.'),
              ('UnitName', u.name), ('Name', u.name.title()), ('ObjectName', u.objectname), ('Category', CATEGORY.get(u.name.lower(), 'ARM KBOT')),
              ('SoundCategory', f'CAT{i}'), ('FootprintX', u.footprint[0]), ('FootprintZ', u.footprint[1]), ('ZBuffer', 1)]
        fb = [(k, v) for k, v in fb if k not in u.fbi] + list(u.fbi.items())
        ctx.write(f'units/{u.name.lower()}.fbi', ctx.tdf([('UNITINFO', fb)]), overwrite=True)
        if u.pieces:
            key = f'objects3d/{u.objectname}.3do'.lower()
            if key not in ctx.written:
                ctx.write(f'objects3d/{u.objectname}.3do', common.chain_model(walk_order(u), u.box, u.height, u.pieces[u.cobn:], u.extent))
            if u.cobn:
                ctx.write(f'scripts/{u.name.lower()}.cob', common.cob([('Create', 0), ('Activate', 1), ('Deactivate', 2)], u.pieces[:u.cobn], 0, [], [0, 0, 0]),
                          overwrite=True)
    for name, (pieces, box, height) in ctx.models.items():
        ctx.write(f'objects3d/{name}.3do', common.chain_model(pieces, box, height), overwrite=True)
    # weapons
    if ctx.weapons:
        secs = []
        for wid, keys in sorted(ctx.weapons.items()):
            kv = [('ID', wid)] + [(k, v) for k, v in keys.items() if not k.startswith('_')]
            secs.append((keys.get('_name', f'WEAPON{wid}'), kv))
        ctx.write('weapons/fake.tdf', ctx.tdf(secs), overwrite=True)
    # GAF files
    for file, entries in ctx.gafs.items():
        ctx.write(file, common.gaf([(n, s.loop, s.frames) for n, s in entries.items()]), overwrite=True)
    # maps
    for name, m in ctx.maps.items():
        ctx.write(f'maps/{name}.tnt', common.tnt(m.width, m.height, m.heights, m.feature_names, m.feature_cells, m.minimap, m.sea), overwrite=True)
        ctx.write(f'maps/{name}.ota', m.ota, overwrite=True)


def build(root, only=None, skip=()):
    ensure_learned()
    learned = json.load(open(HERE / 'learned.json'))
    picsizes = json.load(open(HERE / 'picsizes.json'))
    ctx = common.Ctx(root, learned, picsizes)
    mods = [(n, load(n)) for n in plugins(only, skip)]
    for n, m in mods:
        if hasattr(m, 'build'):
            ctx.plugin = n
            m.build(ctx)
    for n, m in mods:
        if hasattr(m, 'finish'):
            ctx.plugin = n
            m.finish(ctx)
    flush(ctx)
    return ctx


def main():
    a = sys.argv[1:]
    if not a or a[0].startswith('-'):
        if '--list' in a:
            print(' '.join(plugins()))
            return
        print(__doc__)
        sys.exit(2)
    root = a[0]
    only = a[a.index('--only') + 1].split(',') if '--only' in a else None
    skip = a[a.index('--skip') + 1].split(',') if '--skip' in a else ()
    if os.path.exists(root):
        if os.listdir(root) and not os.path.exists(os.path.join(root, '.fakegame')):
            sys.exit(f'{root} exists and is not a fake game directory (no .fakegame marker): not replacing it')
        shutil.rmtree(root)
    ctx = build(root, only, skip)
    open(os.path.join(root, '.fakegame'), 'w').write('written by presentation/tools/fake/build_all.py\n')
    print(f'{root}: {len(ctx.written)} files from {", ".join(plugins(only, skip))}')


if __name__ == '__main__':
    main()
