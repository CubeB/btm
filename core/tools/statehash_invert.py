#!/usr/bin/env python3
"""Rebuilds a synthetic linear-memory image from the blocks of a test-mode dump (docs/trace-format.md section 10),
for the statehash.rs check.

usage: statehash_invert.py DUMP.txt HASHJSON_VECTOR_NAME OUTDIR [phase ...]

For each (tick, phase) block of the dump (only the listed phases when given) it writes
  OUTDIR/<name>.<tick>.<phase>.img     chunks: u32 count, then (u32 addr, u32 len, bytes)
  OUTDIR/<name>.<tick>.<phase>.json    game/sim/base/end/load addresses, the two random words, expected rows
Only the fields the hash reads are placed; everything else stays zero.
"""
import sys, json, struct, re, os, collections

SCHEMA = json.load(open('/data/data/trace_schema.json'))
HASHJ = json.load(open('/data/reference/core/hash.json'))
TABLES = SCHEMA['tables']

BASE = 0x100000
END = 0x10100000
LOAD = 0x10100000
PHASES = ['units', 'projectiles', 'explosions', 'players', 'features', 'wind', 'meteors', 'tick']

# SimGlobals offsets
S_METEORS = [('nextStrikeTime', 564, 4), ('weaponName', 572, 32), ('spawnMagnitude', 604, 4), ('spawnInterval', 608, 4),
             ('active', 612, 4), ('strikeEndTime', 616, 4), ('origin', 620, 4), ('showerDuration', 624, 4),
             ('weapon', 628, 4), ('enabled', 632, 4), ('nextHitTime', 636, 4), ('target', 640, 4),
             ('scheduleGap', 644, 4)]
S_ECON, S_FACTORY, S_LOS, S_PASS = 48140, 48180, 48184, 48188

CLASS_IDX = {4: 21, 1: 2, 2: 27, 3: 26, 5: 1}  # fx class -> class word index
UNKNOWN_FX_WORD = 0xBAD0BAD0


def fields_of(tn):
    out = []
    for f in TABLES[tn]['fields']:
        name = f['name'] or '+0x%x' % f['offset']
        out.append((name, f['offset'], f['size'], f['kind'], f.get('target')))
    return out


TF = {n: fields_of(n) for n in TABLES}


class Img:
    def __init__(s):
        s.blk = bytearray()

    def alloc(s, n, align=8):
        off = (len(s.blk) + align - 1) & ~(align - 1)
        if off == 0:
            off = 0x100
        s.blk.extend(b'\0' * (off + n - len(s.blk)))
        return BASE + off

    def w(s, a, data):
        o = a - BASE
        s.blk[o:o + len(data)] = data

    def w32(s, a, v):
        s.w(a, struct.pack('<I', v & 0xffffffff))

    def w16(s, a, v):
        s.w(a, struct.pack('<H', v & 0xffff))


def idx_of(path, prefix, suffix):
    m = re.fullmatch(re.escape(prefix) + r'(\d+)' + re.escape(suffix), path)
    return int(m.group(1)) if m else None


def build(lines, name, tick, pm_phase):
    D = collections.defaultdict(list)
    for p, v in lines:
        D[p].append(v)
    I = Img()
    I.alloc(0)
    HEAP = I.alloc(64)
    game = I.alloc(0x39200)
    sim = I.alloc(49248)
    first = lambda p: D[p][0]
    has = lambda p: p in D
    tick_no = int(first('gameTick'), 16)

    # ---------------- counts
    live = sorted(idx_of(p, 'units[', '].unitDefIndex') for p in D if idx_of(p, 'units[', '].unitDefIndex') is not None)
    maxref = collections.defaultdict(int)
    for p, vs in D.items():
        for v in vs:
            if ':' in v and not v.startswith(('hex:', 'str:')):
                nm, _, ix = v.partition(':')
                if ix.isdigit() and nm in ('unit', 'unitdef', 'projectile', 'rec', 'feature'):
                    maxref[nm] = max(maxref[nm], int(ix) + 1)
    unit_count = max([live[-1] + 1 if live else 0, maxref['unit']])
    proj_idx = sorted(idx_of(p, 'projectiles[', '].type') for p in D if idx_of(p, 'projectiles[', '].type') is not None)
    proj_count = max([proj_idx[-1] + 1 if proj_idx else 0, maxref['projectile']])
    def_count = int(first('defs.count'), 16) if has('defs.count') else maxref['unitdef']
    def_count = max(def_count, maxref['unitdef'])
    rec_count = max(int(first('spatial.count'), 16), maxref['rec'])
    ub = I.alloc(unit_count * 0x118) if unit_count else 0
    pb = I.alloc(proj_count * 0x6b) if proj_count else 0
    db = I.alloc(def_count * 0x249) if def_count else 0
    rb = I.alloc(rec_count * 10) if rec_count else 0
    ovf = I.alloc(10) if has('spatial.overflow.b') else 0
    fdefs = 0

    # ---------------- orders and effects: allocate in numbering order
    ORD = []          # K -> addr
    ORDKEY = []       # K -> (i, chain, n)
    chains = {}       # (i, chain) -> [addr]
    for i in live:
        for chain in ('list', 'list2'):
            n = 0
            lst = []
            while has('units[%d].%s[%d].unit' % (i, chain, n)):
                a = I.alloc(0x56)
                ORD.append(a)
                ORDKEY.append((i, chain, n))
                lst.append(a)
                n += 1
            chains[(i, chain)] = lst
    FX = []
    nfx = 0
    while has('orderFx[%d].class' % nfx):
        nfx += 1
    for k in range(nfx):
        FX.append(I.alloc(0x40))

    def addr_of(nm, ix):
        if nm == 'unit': return ub + ix * 0x118
        if nm == 'player': return game + 0x1b63 + ix * 0x14b
        if nm == 'unitdef': return db + ix * 0x249
        if nm == 'weapondef': return game + 0x2cf3 + ix * 0x115
        if nm == 'projectile': return pb + ix * 0x6b
        if nm == 'feature': return fdefs + ix * 0x100
        if nm == 'piece': return game + 0x1ab9f + ix * 0x34
        if nm == 'rec': return rb + ix * 10
        if nm == 'node': return HEAP
        if nm == 'moveclass': return sim + S_PASS + ix * 32
        if nm == 'order': return ORD[ix]
        if nm == 'orderfx': return FX[ix]
        if nm == 'link':
            if ix >= 0x80000000: return FX[ix & 0x7fffffff] + 0x16
            return ORD[ix] + 0x12
        raise ValueError(nm)

    def penc(v, is_ref):
        if v == 'null': return 0
        if v == 'heap': a = HEAP
        elif v == 'rec:overflow': a = ovf
        else:
            nm, _, ix = v.partition(':')
            a = addr_of(nm, int(ix))
        return (a - BASE) if is_ref else a

    def write_field(a, size, kind, target, v):
        if kind in ('pointer', 'ref'):
            I.w32(a, penc(v, kind == 'ref'))
        elif v.startswith('hex:'):
            b = bytes.fromhex(v[4:])
            assert len(b) == size, (a, size, v)
            I.w(a, b)
        else:
            I.w(a, int(v, 16).to_bytes(size, 'little'))

    def write_table(tn, prefix, a):
        for (nm, off, size, kind, target) in TF[tn]:
            p = prefix + '.' + nm
            if p in D:
                write_field(a + off, size, kind, target, D[p][0])

    # ---------------- game record
    I.w32(game + 0x38a47, tick_no)
    for f in SCHEMA['game_scalars']:
        p = 'game.' + f['name']
        write_field(game + f['offset'], f['size'], f['kind'], f.get('target'), first(p))
    for f in SCHEMA['wind']:
        p = 'wind.' + f['name']
        write_field(game + f['offset'], f['size'], f['kind'], f.get('target'), first(p))
    I.w(sim + S_ECON, int(first('game.economyPacketTick'), 16).to_bytes(4, 'little'))
    for (nm, off, size) in S_METEORS:
        v = first('meteors.' + nm)
        write_field(sim + off, size, 'ref' if nm == 'weapon' else 'scalar', None, v)

    I.w32(game + 0x1438f, def_count)
    I.w32(game + 0x1439b, (db - BASE) if db else 0)

    # players
    for i in range(11):
        P = game + 0x1b63 + i * 0x14b
        write_table('Player', 'players[%d]' % i, P)
        pe = 'players[%d].econ' % i
        if has(pe + '.energyMake'):
            e = I.alloc(52)
            write_table('UnitResources', pe, e)
            I.w32(P + 0xec, e - BASE)
        if i < 10:
            vals = D.get('players[%d].explored' % i, [])
            cnt = [v for v in vals if v.startswith('0x')]
            size = int(cnt[-1], 16) if cnt else 0
            if size:
                arr = I.alloc(size)
                bs = bytearray(size)
                for k in range(size):
                    bs[k] = bytes.fromhex(first('players[%d].explored[%d]' % (i, k))[4:])[0]
                I.w(arr, bytes(bs))
                I.w32(P + 0x7c, arr - BASE)

    # units
    for i in live:
        write_table('Unit', 'units[%d]' % i, ub + i * 0x118)
    I.w32(game + 0x14357, (ub - BASE) if ub else 0)
    I.w16(game + 0x14351, unit_count)

    # projectiles
    I.w32(game + 0x141f3, proj_count)
    I.w32(game + 0x141f7, (pb - BASE) if pb else 0)
    pset = set(proj_idx)
    for k in range(proj_count):
        if k in pset:
            write_table('Projectile', 'projectiles[%d]' % k, pb + k * 0x6b)
        else:
            I.w16(pb + k * 0x6b + 0x69, 2)

    # features
    fidx = sorted(idx_of(p, 'features[', '].list') for p in D if idx_of(p, 'features[', '].list') is not None)
    if fidx:
        pool = I.alloc(0x800 * 0x30)
        I.w32(game + 0x1420b, pool - BASE)
        anim_feats, obj_feats = set(), set()
        for i in fidx:
            is_anim = has('features[%d].anim.index' % i)
            tn = 'SpotAnim' if is_anim else 'SpotObject'
            write_table(tn, 'features[%d]' % i, pool + i * 0x30)
            ft = int(first('features[%d].feature' % i), 16)
            (anim_feats if is_anim else obj_feats).add(ft)
        nf = max(anim_feats | obj_feats) + 1
        assert not (anim_feats & obj_feats)
        fdefs = I.alloc(nf * 0x100)
        for ft in anim_feats:
            I.w16(fdefs + ft * 0x100 + 0xfe, 1)
        I.w32(game + 0x14253, nf)
        I.w32(game + 0x1426f, fdefs - BASE)
        # (the pool pointers of the scalars were written above by game_scalars: heads, spotFeatureUnit)

    # cells
    n = int(first('cells.count'), 16)
    I.w32(game + 0x14233, n)
    I.w32(game + 0x14237, 1 if n else 0)
    if has('cells[0]'):
        arr = I.alloc(n * 13)
        bs = bytearray()
        for k in range(n):
            bs += bytes.fromhex(first('cells[%d]' % k)[4:])
        I.w(arr, bytes(bs))
        I.w32(game + 0x14287, arr - BASE)
    m = int(first('visibility.count'), 16)
    if has('visibility[0]'):
        arr = I.alloc(m * 2)
        bs = bytearray()
        for k in range(m):
            bs += bytes.fromhex(first('visibility[%d]' % k)[4:])
        I.w(arr, bytes(bs))
        I.w32(game + 0x14273, arr - BASE)

    # spatial
    I.w32(game + 0x142a3, int(first('spatial.width'), 16))
    I.w32(game + 0x142a7, int(first('spatial.height'), 16))
    sc = int(first('spatial.count'), 16)
    I.w32(game + 0x142ab, rec_count)
    I.w32(game + 0x1429f, (rb - BASE) if rb else 0)
    for r in range(sc):
        write_table('Rec', 'spatial[%d]' % r, rb + r * 10)
    if ovf:
        write_table('Rec', 'spatial.overflow', ovf)
        I.w32(game + 0x142b7, ovf - BASE)

    # move classes and pass maps
    for c in range(32):
        a = sim + S_PASS + c * 32
        write_table('MoveClass', 'moveClasses[%d]' % c, a)
        k = 0
        words = []
        while has('moveClasses[%d].passMap[%d]' % (c, k)):
            words.append(bytes.fromhex(first('moveClasses[%d].passMap[%d]' % (c, k))[4:]))
            k += 1
        if words:
            arr = I.alloc(4 * len(words))
            I.w(arr, b''.join(words))
            I.w32(a + 0x18, arr - BASE)

    # orders
    for K, (i, chain, n) in enumerate(ORDKEY):
        a = ORD[K]
        pre = 'units[%d].%s[%d]' % (i, chain, n)
        write_table('Order', pre, a)
        write_table('OrderPosY', pre, a)
        lst = chains[(i, chain)]
        if n + 1 < len(lst):
            I.w32(a + 0x4a, lst[n + 1] - BASE)
        kd = 'ordersState.units[%d].%s[%d].kind' % (i, chain, n)
        if has(kd):
            I.w(a + 4, bytes([int(first(kd), 16)]))
        att = 'ordersState.units[%d].%s[%d].attached' % (i, chain, n)
        if has(att) and first(att) != 'null':
            av = first(att)
            if av == 'heap':
                # the report prints the attached effect before the maps exist: take the effect whose source is this order
                cand = [k for k in range(nfx) if first('orderFx[%d].source' % k) == 'order:%d' % K]
                assert len(cand) == 1, (K, cand)
                I.w32(a + 0x52, FX[cand[0]] - BASE)
            else:
                I.w32(a + 0x52, penc(av, True))
    for (i, chain), lst in chains.items():
        if lst:
            I.w32(ub + i * 0x118 + (0x5c if chain == 'list' else 0x60), lst[0] - BASE)

    # order effects
    for k in range(nfx):
        cls = int(first('orderFx[%d].class' % k), 16)
        if cls == 0:
            word = int(first('orderFx[%d].vtableDelta' % k), 16)
        else:
            word = 0xC0DE0000 + 16 * CLASS_IDX[cls]
        I.w32(FX[k], word)
        if cls == 4:
            write_table('PathOrderRef', 'orderFx[%d]' % k, FX[k])

    # motions
    for i in live:
        pre = 'units[%d].motion' % i
        if has(pre + '.movementClass'):
            mo = I.alloc(47)
            write_table('UnitMotion', pre, mo)
            I.w32(ub + i * 0x118, mo - BASE)
            # (the goal is not rebuilt: movementState prints its target as `heap`; every effect of these dumps
            #  is reached from an order's `attached`)

    # scripts
    SCRIPT_TABLE_AT = [LOAD + 0x1000]
    load_chunks = []
    for i in live:
        sk = 'scriptsState.units[%d].scale' % i
        us = ub + i * 0x118
        if has(sk):
            sc_a = I.alloc(1348)
            I.w32(us + 0x9a, sc_a - BASE)
            q = 0
            while has('units[%d].script.transforms[%d].translation' % (i, q)):
                q += 1
            if q:
                tbl = SCRIPT_TABLE_AT[0]
                SCRIPT_TABLE_AT[0] += 64
                load_chunks.append((tbl, struct.pack('<IIIII', 0, 0, q, 0, 0)))
                I.w32(sc_a + 8, tbl)
                I.w32(sc_a + 0x14, I.alloc(16) - BASE)
                obj = I.alloc(0x22 + q * 0x36 + 8)
                I.w32(sc_a + 0x540, obj - BASE)
                for k in range(q):
                    write_table('PieceTransform', 'units[%d].script.transforms[%d]' % (i, k), obj + 0x22 + k * 0x36)
        else:
            # script ref is null unless the Unit table said otherwise
            I.w32(us + 0x9a, 0)

    # indexes
    if has('losRadarIndex[0].player') or any(p.startswith('losRadarIndex[') for p in D):
        li = I.alloc(440)
        I.w32(sim + S_LOS, li - BASE)
        for i in range(10):
            pre = 'losRadarIndex[%d]' % i
            if not has(pre + '.player'):
                continue
            e = li + i * 44
            I.w32(e, 1)
            I.w32(e + 8, int(first(pre + '.hasSpecial'), 16))
            for vname, voff in (('visible', 12), ('known', 28)):
                cnt = int(first('%s.%s.size' % (pre, vname)), 16)
                if cnt:
                    arr = I.alloc(cnt * 4)
                    for k in range(cnt):
                        I.w32(arr + 4 * k, penc(first('%s.%s[%d]' % (pre, vname, k)), True))
                    I.w32(e + voff + 4, arr - BASE)
                    I.w32(e + voff + 8, arr + 4 * cnt - BASE)
                    I.w32(e + voff + 12, arr + 4 * cnt - BASE)
    if any(p.startswith('unitsFactories[') for p in D):
        fi = I.alloc(240)
        I.w32(sim + S_FACTORY, fi - BASE)
        for i in range(10):
            pre = 'unitsFactories[%d]' % i
            if not has(pre + '.player'):
                continue
            e = fi + i * 24
            I.w32(e, 1)
            cnt = int(first(pre + '.factories.size'), 16)
            if cnt:
                arr = I.alloc(cnt * 4)
                for k in range(cnt):
                    I.w32(arr + 4 * k, penc(first('%s.factories[%d]' % (pre, k)), True))
                I.w32(e + 8 + 4, arr - BASE)
                I.w32(e + 8 + 8, arr + 4 * cnt - BASE)
                I.w32(e + 8 + 12, arr + 4 * cnt - BASE)

    # section 29-31 (tick 1)
    if has('defs.count'):
        build_defs(I, D, game, db, penc, first, has, write_table, load_chunks)

    # class word table
    load_chunks.append((LOAD, b''.join(struct.pack('<I', 0xC0DE0000 + 16 * k) for k in range(49))))
    chunks = [(BASE, bytes(I.blk))] + load_chunks
    meta = dict(game=game, sim=sim, base=BASE, end=END, load=LOAD)
    return chunks, meta


def build_defs(I, D, game, db, penc, first, has, write_table, load_chunks):
    cnt = int(first('defs.count'), 16)
    for i in range(cnt):
        d = db + i * 0x249
        pre = 'defs[%d]' % i
        write_table('UnitDefData', pre, d)
        yard = D[pre + '.yardmap']
        ycount = int(yard[0], 16)
        ybytes = bytes.fromhex(yard[1][4:])
        assert len(ybytes) == ycount
        if ycount:
            # footprint fields (0x14a/0x14c) are table fields (written); yard_size = fx*fz must equal ycount
            a = I.alloc(ycount)
            I.w(a, ybytes)
            I.w32(d + 0x14e, a - BASE)
        ids = D[pre + '.ids']
        icount = int(ids[0], 16)
        ibytes = bytes.fromhex(ids[1][4:])
        I.w32(d + 0x152, icount)
        if icount:
            a = I.alloc(len(ibytes))
            I.w(a, ibytes)
            I.w32(d + 0x156, a - BASE)
        for m in range(4):
            p = '%s.categories[%d]' % (pre, m)
            if has(p):
                a = I.alloc(0x40)
                I.w(a, bytes.fromhex(first(p)[4:]))
                I.w32(d + (0x231 + 4 * m if m < 3 else 0x23d), a - BASE)
    # weapons
    name_at = [LOAD + 0x20000]
    for i in range(256):
        w = game + 0x2cf3 + i * 0x115
        pre = 'weapons[%d]' % i
        write_table('WeaponDefData', pre, w)
        if has(pre + '.damage.entries'):
            n = int(first(pre + '.damage.entries'), 16)
            tbl = I.alloc(17)
            I.w32(w + 0x64, tbl - BASE)
            if n:
                arr = I.alloc(8 * n)
                I.w32(tbl + 5, arr - BASE)
                I.w32(tbl + 9, arr + 8 * n - BASE)
                I.w32(tbl + 13, arr + 8 * n - BASE)
                for k in range(n):
                    nv = first('%s.damage[%d].name' % (pre, k))
                    if nv != 'null':
                        s = nv[4:].encode('latin-1') + b'\0'
                        load_chunks.append((name_at[0], s))
                        I.w32(arr + 8 * k, name_at[0])
                        name_at[0] += (len(s) + 7) & ~7
                    I.w32(arr + 8 * k + 4, int(first('%s.damage[%d].value' % (pre, k)), 16))
            else:
                # first = last = 0 (n = 0)
                pass
    # mission
    if has('mission.type'):
        ma = I.alloc(3780)
        I.w32(game + 0x391e9, ma - BASE)
        write_table('MissionData', 'mission', ma)
        if has('mission.startMetalRest'):
            write_table('MissionStartRest', 'mission', ma)
        uc = int(first('mission.units.count'), 16)
        if uc:
            ua = I.alloc(uc * 0x24)
            I.w32(ma + 0xdac, ua - BASE)
            I.w32(ma + 0xdb0, uc)
            for k in range(uc):
                pre = 'mission.units[%d]' % k
                for off, nm in ((0, 'name'), (4, 'ident'), (8, 'initialMission')):
                    v = first(pre + '.' + nm)
                    if v != 'null':
                        s = v[4:].encode('latin-1') + b'\0'
                        a = I.alloc(len(s))
                        I.w(a, s)
                        I.w32(ua + k * 0x24 + off, a - BASE)
                I.w(ua + k * 0x24 + 0xc, bytes.fromhex(first(pre)[4:]))
        rc = int(first('mission.rules.count'), 16)
        if rc:
            ra = I.alloc(rc * 12)
            I.w32(ma + 0xdb4, ra - BASE)
            I.w32(ma + 0xdb8, rc)
            I.w(ra, bytes.fromhex(first('mission.rules')[4:]))
        fc = int(first('mission.features.count'), 16)
        if fc:
            fa = I.alloc(fc * 0x88)
            I.w32(ma + 0xdbc, fa - BASE)
            I.w32(ma + 0xdc0, fc)
            for k in range(fc):
                pre = 'mission.features[%d]' % k
                s = first(pre + '.name')[4:].encode('latin-1')
                I.w(fa + k * 0x88, s[:0x80])
                if len(s) > 0x80:
                    I.w(fa + k * 0x88 + 0x80, s[0x80:])
                    # bytes past 0x80 are the pos bytes: overwritten below, the hash reads past if no zero in 0x80
                I.w(fa + k * 0x88 + 0x80, bytes.fromhex(first(pre + '.pos')[4:]))


def expected_for(name):
    for v in HASHJ['vectors']:
        if v['name'] == name:
            r = v['results'][0][1]
            if isinstance(r, dict):
                return None
            d = {}
            for t, ph, h in r:
                d[(t, ph)] = h
            return d
    return None


def main():
    dump, vec, outdir = sys.argv[1], sys.argv[2], sys.argv[3]
    only = sys.argv[4:]
    exp = expected_for(vec) or {}
    os.makedirs(outdir, exist_ok=True)
    f = open(dump, 'rb')
    f.readline()
    key = None
    buf = []

    def flush():
        if key is None:
            return
        tick, phase = key
        if only and phase not in only:
            return
        lines = buf
        pm = int(next(v for p, v in lines if p == 'rng.parkMiller'), 16)
        crt = int(next(v for p, v in lines if p == 'rng.crtHoldrand'), 16)
        chunks, meta = build(lines, vec, tick, phase)
        base = '%s/%s.%s.%s' % (outdir, vec, tick, phase)
        with open(base + '.img', 'wb') as o:
            o.write(struct.pack('<I', len(chunks)))
            for a, d in chunks:
                o.write(struct.pack('<II', a, len(d)))
                o.write(d)
        meta.update(pm=pm, crt=crt, tick=int(tick), phase=phase)
        e = {}
        if phase in PHASES:
            e[phase] = exp.get((int(tick), phase))
        if phase == 'meteors':
            e['world'] = exp.get((int(tick), 'world'))
        meta['expect'] = e
        json.dump(meta, open(base + '.json', 'w'))
        print('wrote', base, len(chunks[0][1]), file=sys.stderr)

    for raw in f:
        line = raw.rstrip(b'\n').decode('latin-1')
        if not line:
            continue
        a = line.index(' ')
        b = line.index(' ', a + 1)
        tick, phase = line[:a], line[a + 1:b]
        rest = line[b + 1:]
        c = rest.find(' ')
        path, val = (rest[:c], rest[c + 1:]) if c >= 0 else (rest, '')
        k = (tick, phase)
        if k != key:
            flush()
            key = k
            buf = []
        buf.append((path, val))
    flush()


if __name__ == '__main__':
    main()
