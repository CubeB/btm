"""cmplist.py PREFIX SCENARIO [options] -- compare what harness2.js recorded with the stored logs.

PREFIX is the --out prefix of harness2.js (PREFIX.display.txt, .scope.txt, .scopes.txt, .sound.txt, .ui.txt);
SCENARIO names a stored display list (/data/reference/displaylists/SCENARIO.txt.xz) or is a path to one (.txt or .xz).

    --frames A-B     only these frames
    --scope S        battle (items of the battle scope), interface (the others of a frame with a view), all (default)
    --scopes         also compare the per-frame battle item count with the `bc` column of the stored scopes.txt
    --all-scopes     with --scopes: also `ic`, `fc` and `sc` (the sound count)
    --sound          compare the sound log with /data/reference/sounds/SCENARIO.txt (a stamp may be off by one tick)
    --ui             compare the UI log's records (scroll, view, select, group, groupsel) with /data/reference/ui/SCENARIO.txt
    --max N          show at most N differing frames (default 8)
    --sets           in a differing frame list the items only one side has (as multisets, areas ignored)
    --area           compare areas too (a `?` is a wildcard on either side); default ignores areas as the task asks

Areas are ignored by default because the harness knows only the sizes of the pictures it has learned.
Run with python3 -I.
"""
import sys, os, lzma, argparse, collections

BATTLE_KINDS = {'terrain', 'model', 'cargo', 'projectile', 'debris', 'shard'}
STORED = '/data/reference'


def opener(p):
    return lzma.open(p, 'rt', encoding='latin-1') if p.endswith('.xz') else open(p, encoding='latin-1')


NOPIECES = bool(os.environ.get('NOPIECES'))


def read_list(path):
    """{frame: {'head': [n,tick,steps], 'items': [token lists], 'cursor': line}}"""
    frames = {}
    cur = None
    for l in opener(path):
        l = l.rstrip('\n')
        if l.startswith('bt-display') or l.startswith('picture '):
            continue
        p = l.split(' ')
        if p[0] == 'frame':
            cur = {'head': p[1:4], 'items': [], 'cursor': None, 'raw': []}
            frames[int(p[1])] = cur
        elif p[0] == 'cursor':
            cur['cursor'] = l
        else:
            if NOPIECES and p[0] in ('model', 'cargo'):
                # leave out the pieces (scripts are not in the fake game): cut from the first `name,flags,...` token
                for i in range(6, len(p)):
                    if p[i].count(',') >= 5 and p[i].split(',')[1].isdigit():
                        p = p[:i]
                        break
            cur['items'].append(p)
    return frames


def parse_item(p):
    """(kind, target, area tokens, fields) of the tokens of an item line."""
    return p[0], p[1], p[2:6], ' '.join(p[6:])


def inside_battle(area):
    try:
        x0, y0, x1, y1 = map(int, area)
    except ValueError:
        return None
    import os
    W = int(os.environ['SW']); H = int(os.environ['SH'])  # the scenario's size: no default, a wrong view would misclassify
    return x0 >= 128 and y0 >= 32 and x1 <= W and y1 <= H - 32


def stored_scope(p):
    kind, target, area, _ = parse_item(p)
    if target != 'screen':
        return 'i'
    if kind in BATTLE_KINDS:
        return 'b'
    if kind != 'blit' and inside_battle(area):
        return 'b'
    return 'i'


def same_area(a, b):
    return all(x == y or x == '?' or y == '?' for x, y in zip(a, b))


def same_item(a, b, areas):
    ka, kb = parse_item(a), parse_item(b)
    if ka[0] != kb[0] or ka[1] != kb[1] or ka[3] != kb[3]:
        return False
    return not areas or same_area(ka[2], kb[2])


def key(p):
    k = parse_item(p)
    return (k[0], k[1], k[3])


def frame_range(s):
    if not s:
        return 0, 10 ** 9
    a, _, b = s.partition('-')
    return int(a), int(b) if b else 10 ** 9


def shorten(p, n=260):
    s = ' '.join(p)
    return s if len(s) <= n else s[:n] + '...'


def read_scopes(prefix):
    sc = {}
    if not os.path.exists(prefix + '.scope.txt'):
        return sc
    for l in open(prefix + '.scope.txt'):
        a, _, b = l.rstrip('\n').partition(' ')
        sc[int(a)] = b
    return sc


def cmp_display(args, prefix, stored_path):
    lo, hi = frame_range(args.frames)
    mine = read_list(prefix + '.display.txt')
    sto = read_list(stored_path)
    letters = read_scopes(prefix)
    nframes = nok = 0
    items_ok = items_all = 0
    shown = 0
    bykind = collections.Counter()
    missing_frames = []
    for n in sorted(sto):
        if n < lo or n > hi:
            continue
        s = sto[n]
        m = mine.get(n)
        nframes += 1
        if m is None:
            missing_frames.append(n)
            continue
        # the items of the chosen scope
        sl = [(i, p) for i, p in enumerate(s['items'])]
        if args.scope != 'all':
            want = 'b' if args.scope == 'battle' else 'i'
            sl = [(i, p) for i, p in sl if stored_scope(p) == want]
        ml = list(enumerate(m['items']))
        if args.scope != 'all':
            lt = letters.get(n)
            want = 'b' if args.scope == 'battle' else 'i'
            if lt is None:
                ml = [(i, p) for i, p in ml if stored_scope(p) == want]
            else:
                ml = [(i, p) for i, p in ml if i < len(lt) and lt[i] == want]
        sitems = [p for _, p in sl]
        mitems = [p for _, p in ml]
        if 'view-overlays' in stored_path and n >= 474:
            # the score panel (stage 19, the interface's): its items inside the view are not the battle scope's (4.A.2)
            def in_panel(p):
                try:
                    x0, y0, x1, y1 = map(int, parse_item(p)[2])
                except ValueError:
                    return False
                return x0 >= 520 and y0 >= 32 and y1 <= 200 and (p[0] in ('fade', 'quad', 'fill', 'text') or (p[0] == 'sprite' and 'hattfont12' in ' '.join(p)))
            keep = []
            for p in sitems:
                if in_panel(p):
                    continue
                keep.append(p)
            sitems = keep
        if not args.strict:
            # an item of mine whose area the fake data cannot tell may be one the host drops (an empty area): leave it out when no
            # stored item equals it
            avail = collections.Counter(key(p) for p in sitems)
            kept = []
            for p in mitems:
                kk = key(p)
                if '?' in parse_item(p)[2] and avail[kk] <= 0:
                    continue
                avail[kk] -= 1
                kept.append(p)
            mitems = kept
        items_all += len(sitems)
        diff = None
        k = 0
        while k < len(sitems) and k < len(mitems) and same_item(mitems[k], sitems[k], args.area):
            k += 1
        items_ok += k
        head_ok = m['head'][:3] == s['head'][:3]
        cur_ok = args.scope != 'all' or (m['cursor'] == s['cursor'])
        if k == len(sitems) == len(mitems) and head_ok and cur_ok:
            nok += 1
            continue
        if shown >= args.max:
            shown += 1
            continue
        shown += 1
        print(f'frame {n} (tick {s["head"][1]}): stored {len(sitems)} items, mine {len(mitems)}; first difference at item {k}')
        if not head_ok:
            print(f'    frame line: stored {" ".join(s["head"][:3])} mine {" ".join(m["head"][:3])}')
        if k < len(sitems) or k < len(mitems):
            if k < len(sitems):
                print('    stored:', shorten(sitems[k]))
                bykind[sitems[k][0]] += 1
            else:
                print('    stored: <none>')
            print('    mine:  ', shorten(mitems[k]) if k < len(mitems) else '<none>')
        if not cur_ok:
            print(f'    cursor: stored {s["cursor"]!r} mine {m["cursor"]!r}')
        if args.sets or True:
            cs = collections.Counter(key(p) for p in sitems)
            cm = collections.Counter(key(p) for p in mitems)
            only_s, only_m = cs - cm, cm - cs
            if not only_s and not only_m and (k < len(sitems) or k < len(mitems)):
                print('    the same items, in another order')
            elif args.sets:
                for kk, c in list(only_s.items())[:6]:
                    print(f'    only stored x{c}: {kk[0]} {kk[1]} {kk[2][:200]}')
                for kk, c in list(only_m.items())[:6]:
                    print(f'    only mine   x{c}: {kk[0]} {kk[1]} {kk[2][:200]}')
            else:
                print(f'    ({sum(only_s.values())} items only stored, {sum(only_m.values())} only mine; --sets lists them)')
    print(f'display: {nok}/{nframes} frames equal'
          f' ({"scope " + args.scope}{", areas compared" if args.area else ", areas ignored"}); '
          f'{items_ok}/{items_all} stored items matched in order before the first difference of each frame')
    if missing_frames:
        print(f'display: no frame in the harness output for {len(missing_frames)} stored frames, first {missing_frames[:5]}')
    return nframes - nok


def cmp_scopes(args, prefix, scen):
    lo, hi = frame_range(args.frames)
    p = os.path.join(STORED, 'presentation', scen, 'scopes.txt.xz')
    if not os.path.exists(p):
        print('scopes: no stored scopes.txt for', scen)
        return 0
    sto = {}
    for l in opener(p):
        q = l.split()
        if q[0] in ('bt-presentation-scopes', 'tail'):
            continue
        sto[int(q[0])] = q
    mine = {}
    for l in open(prefix + '.scopes.txt'):
        q = l.split()
        mine[int(q[0])] = q
    bad = 0
    shown = 0
    n = 0
    for f in sorted(sto):
        if f < lo or f > hi or f not in mine:
            continue
        n += 1
        s, m = sto[f], mine[f]
        bc_s, bc_m, bq = int(s[2]), int(m[2]), int(m[3])
        problems = []
        if bc_s != bc_m and not (not args.strict and bc_m - bq <= bc_s < bc_m):
            problems.append(f'bc stored {bc_s} mine {bc_m}' + (f' ({bq} of mine have unknown areas)' if bq else ''))
        if args.all_scopes:
            if int(s[5]) != int(m[4]):
                problems.append(f'ic stored {s[5]} mine {m[4]}')
            if int(s[8]) != int(m[5]):
                problems.append(f'fc stored {s[8]} mine {m[5]}')
            if int(s[11]) != int(m[6]):
                problems.append(f'sc stored {s[11]} mine {m[6]}')
        if problems:
            bad += 1
            if shown < args.max:
                print(f'scopes frame {f} (tick {s[1]}): ' + '; '.join(problems))
                shown += 1
    print(f'scopes: {n - bad}/{n} frames with the stored counts')
    return bad


def tick_range(args, scen):
    """(first, last) tick of the --frames range from the stored scopes.txt (a frame's records are stamped with its tick or the one before)."""
    if not args.frames:
        return -1, 10 ** 9
    lo, hi = frame_range(args.frames)
    ticks = {}
    p = os.path.join(STORED, 'presentation', scen, 'scopes.txt.xz')
    if os.path.exists(p):
        for l in opener(p):
            q = l.split()
            if q[0] not in ('bt-presentation-scopes', 'tail'):
                ticks[int(q[0])] = int(q[1])
    a = [t for f, t in ticks.items() if f >= lo]
    b = [t for f, t in ticks.items() if f <= hi]
    return (min(a) - 1 if a else -1), (max(b) if b else 10 ** 9)


def in_ticks(line, rng):
    t = line.split(' ', 1)[0]
    return t.lstrip('-').isdigit() and rng[0] <= int(t) <= rng[1]


def cmp_sound(args, prefix, scen):
    p = os.path.join(STORED, 'sounds', scen + '.txt')
    if not os.path.exists(p):
        print('sound: no stored log for', scen)
        return 0
    sto = [l.rstrip('\n') for l in open(p) if not l.startswith('bt-sound')]
    mine = [l.rstrip('\n') for l in open(prefix + '.sound.txt')]
    rng = tick_range(args, scen)
    sto = [l for l in sto if in_ticks(l, rng)]
    mine = [l for l in mine if in_ticks(l, rng)]
    bad = 0
    shown = 0
    for i in range(max(len(sto), len(mine))):
        a = sto[i] if i < len(sto) else None
        b = mine[i] if i < len(mine) else None
        ok = False
        if a is not None and b is not None:
            ta, _, ra = a.partition(' ')
            tb, _, rb = b.partition(' ')
            ok = ra == rb and abs(int(ta) - int(tb)) <= 1
        if not ok:
            bad += 1
            if shown < args.max:
                print(f'sound line {i + 2}: stored [{a}] mine [{b}]')
                shown += 1
    print(f'sound: {len(mine)} lines mine, {len(sto)} stored, {bad} differ')
    return bad


def cmp_ui(args, prefix, scen):
    p = os.path.join(STORED, 'ui', scen + '.txt')
    if not os.path.exists(p):
        print('ui: no stored log for', scen)
        return 0
    kinds = {'scroll', 'view', 'select', 'group', 'groupsel', 'speed'}
    sto = [l.rstrip('\n') for l in open(p) if len(l.split()) > 1 and l.split()[1] in kinds]
    mine = [l.rstrip('\n') for l in open(prefix + '.ui.txt')]
    rng = tick_range(args, scen)
    sto = [l for l in sto if in_ticks(l, rng)]
    mine = [l for l in mine if in_ticks(l, rng)]
    # the host stamps select/group records with the frame's tick; ours are stamped the same way
    bad = 0
    shown = 0
    for i in range(max(len(sto), len(mine))):
        a = sto[i] if i < len(sto) else None
        b = mine[i] if i < len(mine) else None
        if a != b:
            bad += 1
            if shown < args.max:
                print(f'ui record {i + 1}: stored [{a}] mine [{b}]')
                shown += 1
    print(f'ui: {len(mine)} records mine, {len(sto)} stored, {bad} differ')
    return bad


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('prefix')
    ap.add_argument('scenario')
    ap.add_argument('--frames')
    ap.add_argument('--scope', default='all', choices=['all', 'battle', 'interface'])
    ap.add_argument('--scopes', action='store_true')
    ap.add_argument('--all-scopes', action='store_true')
    ap.add_argument('--sound', action='store_true')
    ap.add_argument('--ui', action='store_true')
    ap.add_argument('--sets', action='store_true')
    ap.add_argument('--strict', action='store_true', help='do not leave out items of mine with an unknown area that no stored item equals')
    ap.add_argument('--area', action='store_true')
    ap.add_argument('--max', type=int, default=8)
    args = ap.parse_args()
    scen = os.path.basename(args.scenario).replace('.txt.xz', '').replace('.txt', '')
    stored = args.scenario if os.path.exists(args.scenario) else os.path.join(STORED, 'displaylists', scen + '.txt.xz')
    bad = 0
    if os.path.exists(stored):
        bad += cmp_display(args, args.prefix, stored)
    else:
        print('display: no stored list', stored)
    if args.scopes:
        bad += cmp_scopes(args, args.prefix, scen)
    if args.sound:
        bad += cmp_sound(args, args.prefix, scen)
    if args.ui:
        bad += cmp_ui(args, args.prefix, scen)
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
