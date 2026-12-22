#!/usr/bin/env python3
"""Generate /work/core/src/play/routes_gen.rs from /data/interfaces/*.h, /data/data/routes.csv
(cross-checked against trace_schema.json, wasm/modules.json and the table in docs/schedule.md).
Usage: python3 gen_routes.py [out.rs]   (standard library only)"""
import csv, json, os, re, sys

IFACE = '/data/interfaces'
DATA = '/data'
OUT = sys.argv[1] if len(sys.argv) > 1 else '/work/core/src/play/routes_gen.rs'
MODS = ['units', 'orders', 'economy', 'players', 'weapons', 'movement', 'scripts', 'targeting',
        'ai', 'features', 'map', 'los_radar', 'pathfinding', 'wind_meteors']
BASE = {'int': (4, 4), 'unsigned': (4, 4), 'unsigned int': (4, 4), 'float': (4, 4), 'short': (2, 2),
        'unsigned short': (2, 2), 'char': (1, 1), 'unsigned char': (1, 1), 'double': (8, 8)}
REPORT = []
def report(s):
    REPORT.append(s)

# ---------------------------------------------------------------- header parsing
def parse_lines(path):
    out = []; pend = []
    for ln in open(path).read().split('\n'):
        s = ln.strip()
        if s.startswith('//'):
            pend.append(s[2:].strip()); continue
        if not s:
            continue
        out.append((re.sub(r'//.*', '', ln), ' '.join(pend)))
        pend = []
    return out

def load(name):
    out = parse_lines(os.path.join(IFACE, name + '.h'))
    structs = {}; enums = {}; typedefs = {}; defines = {}
    i = 0; n = len(out)
    while i < n:
        c, cm = out[i]
        m = re.match(r'\s*typedef\s+(unsigned int|unsigned|int)\s+(\w+);', c)
        if m:
            typedefs[m.group(2)] = m.group(1); i += 1; continue
        m = re.match(r'\s*#define\s+(\w+)\s+(\S+)', c)
        if m:
            defines[m.group(1)] = m.group(2); i += 1; continue
        m = re.match(r'\s*enum\s+(\w+)\s*\{', c)
        if m:
            nm = m.group(1); items = []; i += 1; val = 0
            while not re.match(r'\s*\}', out[i][0]):
                c2, cm2 = out[i]
                for part in c2.split(','):
                    part = part.strip()
                    if not part:
                        continue
                    mm = re.match(r'(\w+)\s*(?:=\s*(.+))?$', part)
                    if mm.group(2) is not None:
                        env = {x[0]: x[1] for x in items}
                        val = int(eval(mm.group(2), {'__builtins__': {}}, env))
                    items.append((mm.group(1), val, cm2)); val += 1
                i += 1
            enums[nm] = items; i += 1; continue
        m = re.match(r'\s*struct\s+(\w+)\s*\{', c)
        if m:
            nm = m.group(1); fields = []; i += 1; bad = False
            while not re.match(r'\s*\}', out[i][0]):
                c2 = out[i][0].strip().rstrip(';')
                if '(' in c2:
                    bad = True
                else:
                    mm = re.match(r'((?:unsigned\s+)?\w+)\s+(.+)$', c2)
                    typ = mm.group(1)
                    for d in mm.group(2).split(','):
                        am = re.match(r'(\w+)(?:\[(\w+)\])?$', d.strip())
                        cnt = am.group(2)
                        if cnt is not None:
                            cnt = int(cnt) if cnt.isdigit() else int(defines[cnt], 0)
                        fields.append((am.group(1), typ, cnt))
                i += 1
            structs[nm] = None if bad else fields
            i += 1; continue
        i += 1
    return structs, enums, typedefs, defines

H = {m: load(m) for m in MODS}
SRC = {m: open(os.path.join(IFACE, m + '.h')).read() for m in MODS}

def layout(m, sname):
    """-> (size, align, [(name, typ, count, off, elemsize, sub_layout, elem_align)])"""
    structs, enums, typedefs, _ = H[m]
    off = 0; al = 1; out = []
    for fn, typ, cnt in structs[sname]:
        sub = None
        if typ in BASE:
            sz, a = BASE[typ]
        elif typ in typedefs:
            sz, a = 4, 4
        elif typ in structs and structs[typ] is not None:
            sz, a, sub = layout(m, typ)
        elif typ in enums:
            sz, a = 4, 4
        else:
            raise SystemExit('unknown type %s in %s.%s' % (typ, m, sname))
        n = cnt or 1
        off = (off + a - 1) // a * a
        out.append((fn, typ, cnt, off, sz, sub, a))
        off += sz * n; al = max(al, a)
    return ((off + al - 1) // al * al, al, out)

def flatten(m, sname):
    """flat field table [(name, off, size, is_text)], header 'h' flattened"""
    size, _, fl = layout(m, sname)
    res = []
    def walk(prefix, base, fields, top):
        for fn, typ, cnt, off, sz, sub, a in fields:
            o = base + off
            name = fn if (top and fn == 'h') else None
            if top and fn == 'h':
                walk('', o, sub, False); continue
            full = prefix + fn
            istext = (typ == 'char' and cnt is not None)
            res.append((full, o, sz * (cnt or 1), istext))
            if cnt is not None and not istext:
                for k in range(cnt):
                    if sub is None:
                        res.append(('%s[%d]' % (full, k), o + k * sz, sz, False))
                    else:
                        walk('%s[%d].' % (full, k), o + k * sz, sub, False)
            elif sub is not None:
                walk(full + '.', o, sub, False)
    walk('', 0, fl, True)
    return size, res

# ---------------------------------------------------------------- kinds
kinds = []   # (module, name, value, struct, comment)
enum_consts = {}  # name -> value (non kind enums)
kind_names = set()
for m in MODS:
    structs, enums, typedefs, defines = H[m][:4]
    for en, items in enums.items():
        iskind = re.search(r'(Event|Effect)Kind$', en) is not None
        for nm, v, cm in items:
            if iskind:
                refs = [r for r in re.findall(r'\((\w+)\)', cm) if r in structs and structs[r] is not None]
                st = refs[0] if refs else None
                if st is None:
                    hs = [x for x in structs if x.endswith('EventHeader')]
                    if 'header alone' not in cm or not hs:
                        report('kind %s: no payload struct found in comment, using header (%s)' % (nm, cm[:80]))
                    st = hs[0]
                kinds.append((m, nm, v, st, cm))
                kind_names.add(nm)
            elif not en.endswith('Kind'):
                if nm in enum_consts and enum_consts[nm] != v:
                    report('enumerator %s defined twice with different values' % nm)
                enum_consts[nm] = v
        # PathGoalKind is *Kind but not an event kind
for m, nm, v, st, cm in kinds:
    pass
ROUTED = [k for k in kinds if not k[1].startswith('PATH_EVENT_')]   # pathfinding poll events are not routed
KIND_BY_NAME = {k[1]: k for k in kinds}
vals = {}
for k in ROUTED:
    if k[2] in vals:
        report('kind value %d used twice: %s and %s' % (k[2], vals[k[2]], k[1]))
    vals[k[2]] = k[1]
FLAT = {k[2]: flatten(k[0], k[3]) for k in ROUTED}   # value -> (size, fields)
FIELDMAP = {v: {f[0]: f for f in fl[1]} for v, fl in FLAT.items()}

# ---- checks against trace_schema.json and modules.json
ts = json.load(open(DATA + '/data/trace_schema.json'))
ntrace = 0
for sec, v in ts.items():
    if isinstance(v, dict) and 'kinds' in v:
        for kk, vv in v['kinds'].items():
            ntrace += 1
            kv = int(kk)
            if kv not in FLAT:
                report('trace_schema kind %s %s not in headers' % (kk, vv['name'])); continue
            if vals[kv] != vv['name']:
                report('trace_schema kind %d is %s, header says %s' % (kv, vv['name'], vals[kv]))
            if vv['size'] != FLAT[kv][0]:
                report('SIZE %s: trace_schema %d, header %d' % (vv['name'], vv['size'], FLAT[kv][0]))
            exp = [(f['name'], f['size']) for f in vv['fields'] if f['name'] != 'outcome']
            got = [(f[0], f[2]) for f in FLAT[kv][1] if '.' not in f[0] and '[' not in f[0]]
            # trace lists nested record fields as record.x and arrays whole
            got2 = []
            for f in FLAT[kv][1]:
                nm = f[0]
                if '[' in nm: continue
                got2.append((nm, f[2]))
            names = {x[0]: x[1] for x in got2}
            if any(names.get(n) != sz for n, sz in exp):
                report('FIELDS %s: trace_schema %s vs header %s' % (vv['name'], exp, got2))
mods_json = json.load(open(DATA + '/wasm/modules.json'))['modules']
PUB = {}
for e in mods_json:
    for k, sz in (e.get('publishes') or {}).items():
        PUB[(e['name'], int(k))] = sz
        kv = int(k)
        if kv not in FLAT:
            report('publishes %s kind %s not in headers' % (e['name'], k))
        elif FLAT[kv][0] != sz:
            report('SIZE %s publishes %s=%d, header %d' % (e['name'], k, sz, FLAT[kv][0]))

# ---------------------------------------------------------------- routes
RULES = {  # name -> (nargs, returns 'value'|'text'|'bool')
    'ai_state_bits': ('AiStateBits', 2, 'v'), 'hit_notice_bit': ('HitNoticeBit', 2, 'v'),
    'move_rate_bits': ('MoveRateBits', 1, 'v'), 'movement_script_known': ('MovementScriptKnown', 1, 'b'),
    'movement_script_name': ('MovementScriptName', 1, 't'), 'narrow16': ('Narrow16', 1, 'v'),
    'notice_bit': ('NoticeBit', 1, 'v'), 'orders_script_form': ('OrdersScriptForm', 1, 'v'),
    'share_amount': ('ShareAmount', 3, 'v'), 'share_resource': ('ShareResource', 1, 'v'),
    'stance_fields': ('StanceFields', 1, 'v'), 'unit_has_script': ('UnitHasScript', 1, 'b'),
    'unit_type_name': ('UnitTypeName', 1, 't'), 'weapons_script_form': ('WeaponsScriptForm', 1, 'v'),
    'weapons_script_name': ('WeaponsScriptName', 1, 't'),
}
MODULE_IDENT = {'engine': 'Engine', 'economy': 'Economy', 'units': 'Units', 'orders': 'Orders', 'players': 'Players',
                'features': 'Features', 'weapons': 'Weapons', 'map': 'Map', 'wind_meteors': 'WindMeteors',
                'targeting': 'Targeting', 'ai': 'Ai', 'los_radar': 'LosRadar', 'pathfinding': 'Pathfinding',
                'scripts': 'Scripts', 'movement': 'Movement'}

def rs_str(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"') + '"'

def parse_const(expr):
    """expression of numbers / enumerators joined by | -> int or None"""
    v = 0
    for t in expr.split('|'):
        t = t.strip()
        if re.fullmatch(r'-?(0x[0-9a-fA-F]+|\d+)', t):
            v |= int(t, 0)
        elif t in enum_consts:
            v |= enum_consts[t]
        elif t in KIND_BY_NAME:
            v |= KIND_BY_NAME[t][2]
        else:
            return None
    return v & 0xffffffff

def src_expr(expr, pubfields, ctx):
    expr = expr.strip()
    if expr.startswith('"'):
        assert expr.endswith('"'), expr
        return 'Src::Text(%s)' % rs_str(expr[1:-1])
    if expr.startswith('@'):
        m = re.fullmatch(r'@(\w+)\(([^)]*)\)', expr)
        rn = m.group(1); args = [a.strip() for a in m.group(2).split(',') if a.strip()]
        if rn not in RULES:
            raise SystemExit('unknown rule ' + rn)
        if len(args) != RULES[rn][1]:
            raise SystemExit('rule arity ' + expr)
        al = []
        for a in args:
            if a not in pubfields: raise SystemExit('rule arg %s not a field (%s)' % (a, ctx))
            al.append('(%d, %d)' % (pubfields[a][1], pubfields[a][2]))
        return 'Src::Rule(Rule { kind: RuleKind::%s, args: &[%s] })' % (RULES[rn][0], ', '.join(al))
    if expr in pubfields:
        f = pubfields[expr]
        return 'Src::Copy { off: %d, size: %d }' % (f[1], f[2])
    c = parse_const(expr)
    if c is None:
        raise SystemExit('cannot resolve source %r (%s)' % (expr, ctx))
    return 'Src::Const(%d)' % c

rows = list(csv.DictReader(open(DATA + '/data/routes.csv')))
route_items = []   # (publisher, kind value, rust route text)
nonasis = 0; nslot = 0; nwhen = 0
for ri, r in enumerate(rows):
    pubm = r['publisher']; kname = r['kind']; kval = int(r['value'])
    ctx = '%s/%s->%s/%s' % (pubm, kname, r['subscriber'], r['subscriber_kind'])
    if kname not in KIND_BY_NAME or KIND_BY_NAME[kname][2] != kval:
        raise SystemExit('bad kind in row ' + ctx)
    if (pubm, kval) in PUB and False: pass
    pubsize, pubflds = FLAT[kval]
    pf = FIELDMAP[kval]
    when = 'None'
    mp = r['mapping'].strip()
    if r['subscriber'] not in MODULE_IDENT: raise SystemExit('subscriber ' + ctx)
    if mp == 'as published':
        if r['subscriber_kind'] != kname or r['subscriber_value'] != r['value']:
            report('as-published row %s changes kind' % ctx)
        target = 'Target::AsPublished'
    else:
        nonasis += 1
        items = [x.strip() for x in mp.split('; ')]
        if items[0].startswith('when '):
            nwhen += 1
            e = items.pop(0)[5:].strip()
            s = src_expr(e, pf, ctx)
            assert s.startswith('Src::Rule(')
            when = 'Some(' + s[len('Src::Rule('):-1] + ')'
        pairs = []
        for it in items:
            k, _, v = it.partition('=')
            pairs.append((k.strip(), v.strip()))
        if r['subscriber_value'] == '':
            nslot += 1
            sname = r['subscriber_kind']
            sm = r['subscriber']
            mm = re.search(r'\(__stdcall\*\s*%s\)\(([^)]*)\)' % sname, SRC[sm])
            if not mm: raise SystemExit('slot not found ' + ctx)
            params = []
            for p in mm.group(1).split(','):
                p = p.strip().rsplit(' ', 1)
                params.append((p[1], p[0]))
            names = [k for k, _ in pairs]
            if names != [p[0] for p in params]:
                report('slot %s: mapping names %s differ from parameters %s' % (sname, names, [p[0] for p in params]))
            args = []
            d = dict(pairs)
            for pn, pt in params:
                if pn not in d:
                    args.append('SlotArg { src: Src::Const(0), signed: false }'); continue
                signed = pt == 'int'
                args.append('SlotArg { src: %s, signed: %s }' % (src_expr(d[pn], pf, ctx), 'true' if signed else 'false'))
            target = 'Target::Slot { name: %s, args: &[%s] }' % (rs_str(sname), ', '.join(args))
        else:
            sk = KIND_BY_NAME.get(r['subscriber_kind'])
            if not sk or str(sk[2]) != r['subscriber_value']:
                raise SystemExit('subscriber kind mismatch ' + ctx)
            ssize, sflds = FLAT[sk[2]]
            sf = FIELDMAP[sk[2]]
            ops = []
            for k, v in pairs:
                if k not in sf:
                    raise SystemExit('dst field %s not in %s (%s)' % (k, sk[1], ctx))
                f = sf[k]
                if k == 'kind':
                    report('row %s sets kind explicitly' % ctx)
                ops.append('Op { dst_off: %d, dst_size: %d, dst_text: %s, src: %s }' % (
                    f[1], f[2], 'true' if f[3] else 'false', src_expr(v, pf, ctx)))
            target = 'Target::Event { kind: %d, size: %d, ops: &[%s] }' % (sk[2], ssize, ',\n            '.join(ops))
    text = ('    Route { publisher: Module::%s, kind: %d, subscriber: Module::%s, synchronous: %s, when: %s,\n'
            '        target: %s },\n') % (MODULE_IDENT[pubm], kval, MODULE_IDENT[r['subscriber']],
                                         'true' if r['delivery'] == 'synchronous' else 'false', when, target)
    route_items.append((pubm, kval, text))

# cross-check with the markdown table of schedule.md
md = open(DATA + '/docs/schedule.md').read()
mdrows = []
for ln in md.split('\n'):
    m = re.match(r'^\| (\w+) \| `(\w+)` \| (\w+) \| (queued|synchronous) \| `?(\w+)`? \| (.*) \|$', ln)
    if m:
        mp = m.group(6).strip().replace('\\|', '|')
        if mp.startswith('`') and mp.endswith('`'): mp = mp[1:-1]
        mdrows.append((m.group(1), m.group(2), m.group(3), m.group(4), m.group(5), mp))
csvrows = [(r['publisher'], r['kind'], r['subscriber'], r['delivery'], r['subscriber_kind'], r['mapping'].strip()) for r in rows]
if mdrows != csvrows:
    report('schedule.md route table (%d rows) differs from routes.csv (%d rows)' % (len(mdrows), len(csvrows)))
    for a, b in zip(mdrows, csvrows):
        if a != b: report('  first diff: %s vs %s' % (a, b)); break

# group by (publisher, kind) keeping first appearance order of groups, table order inside
groups = {}
for pubm, kval, text in route_items:
    groups.setdefault((pubm, kval), []).append(text)

# ---------------------------------------------------------------- emit
o = []
w = o.append
w('// @generated by tools/gen_routes.py from /data/interfaces/*.h and /data/data/routes.csv -- do not edit.\n')
w('#![allow(dead_code, clippy::all)]\n')
w('use super::routes::{Module, Op, Route, RuleKind, Rule, SlotArg, Src, Target};\n')
w('/// Kinds of every event and effect enum of the interface headers.')
w('pub mod kind {')
for m, nm, v, st, cm in sorted(kinds, key=lambda k: (k[2], k[1])):
    w('    pub const %s: u32 = %d;' % (nm, v))
w('}\n')
w('/// The other enumerators of the interface headers (forms, bits, fields), by their header names.')
w('pub mod consts {')
for nm, v in sorted(enum_consts.items(), key=lambda kv: (kv[1], kv[0])):
    w('    pub const %s: i64 = %d;' % (nm, v))
w('}\n')
w('/// Header name of a routed kind (pathfinding poll events PATH_EVENT_* excluded).')
w('pub fn kind_name(kind: u32) -> Option<&\'static str> {\n    match kind {')
for m, nm, v, st, cm in sorted(ROUTED, key=lambda k: k[2]):
    w('        %d => Some("%s"),' % (v, nm))
w('        _ => None,\n    }\n}\n')
w('/// Size in bytes of the payload struct of a kind, as the header lays it out in 32-bit wasm.')
w('pub fn payload_size(kind: u32) -> Option<usize> {\n    match kind {')
for m, nm, v, st, cm in sorted(ROUTED, key=lambda k: k[2]):
    w('        %d => Some(%d),' % (v, FLAT[v][0]))
w('        _ => None,\n    }\n}\n')
w('/// Struct name of the payload of a kind in the header.')
w('pub fn payload_struct(kind: u32) -> Option<&\'static str> {\n    match kind {')
for m, nm, v, st, cm in sorted(ROUTED, key=lambda k: k[2]):
    w('        %d => Some("%s"),' % (v, st))
w('        _ => None,\n    }\n}\n')
w('/// (name, offset, size) of every field of a kind: header fields flattened (`kind`, `unit`, `player`,')
w('/// `weapon`, ...), nested records as `record.angles`, array elements as `pos[1]`, arrays and records whole.')
w('pub fn fields_of(kind: u32) -> Option<&\'static [(&\'static str, usize, usize)]> {\n    match kind {')
for m, nm, v, st, cm in sorted(ROUTED, key=lambda k: k[2]):
    fl = FLAT[v][1]
    w('        %d => Some(&[%s]),' % (v, ', '.join('(%s, %d, %d)' % (rs_str(f[0]), f[1], f[2]) for f in fl)))
w('        _ => None,\n    }\n}\n')
w('pub fn field(kind: u32, name: &str) -> Option<(usize, usize)> {')
w('    fields_of(kind)?.iter().find(|f| f.0 == name).map(|f| (f.1, f.2))\n}\n')
# routes
order = list(groups.keys())
flat_routes = []; ranges = {}
for g in order:
    ranges[g] = (len(flat_routes), len(flat_routes) + len(groups[g]))
    flat_routes += groups[g]
w('pub const ROW_COUNT: usize = %d;' % len(flat_routes))
w('pub static ROUTES: [Route; %d] = [' % len(flat_routes))
for t in flat_routes: w(t.rstrip('\n'))
w('];\n')
w('/// Index range into ROUTES of the rows of one publisher outbox and kind, in table order.')
w('pub fn route_range(publisher: Module, kind: u32) -> (usize, usize) {')
w('    match (publisher, kind) {')
for (pubm, kval), (a, b) in ranges.items():
    w('        (Module::%s, %d) => (%d, %d),' % (MODULE_IDENT[pubm], kval, a, b))
w('        _ => (0, 0),\n    }\n}')
open(OUT, 'w').write('\n'.join(o) + '\n')
print('wrote', OUT)
print('rows=%d (non-as-published=%d, slot=%d, when=%d), groups=%d, kinds=%d (routed %d), trace kinds checked=%d'
      % (len(rows), nonasis, nslot, nwhen, len(groups), len(kinds), len(ROUTED), ntrace))
for s in REPORT: print('REPORT:', s)
