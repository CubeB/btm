// A local replayer for the ai recordings (tests/replay/ai/*.txt): runs module.wasm under node, feeds it the
// recorded state and import results, and reports where its imports or writes differ from the recording.
// usage: node replay.js module.wasm recording.txt [maxMismatches]
'use strict';
const fs = require('fs');
const DATA = process.env.KIT || '/data';
const layout = JSON.parse(fs.readFileSync(DATA + '/layout.json')).records;
const schema = JSON.parse(fs.readFileSync(DATA + '/data/replay_schema.json'));
const schemaObjs = {};
for (const o of schema.objects) schemaObjs[o.name] = o;

const [, , wasmPath, recPath, maxMisArg] = process.argv;
const maxMis = parseInt(maxMisArg || '20');

// ---------------------------------------------------------------------------------------------- memory
const BLOCK = 0x100000;
const PAGES = 5267;
const memory = new WebAssembly.Memory({ initial: PAGES, maximum: PAGES });
const table = new WebAssembly.Table({ element: 'anyfunc', initial: 560, maximum: 560 });
let dv = new DataView(memory.buffer);
const u8 = () => new Uint8Array(memory.buffer);
let brk = BLOCK;
const allocs = new Map(); // addr -> size
function bump(n) {
  n = (n + 7) & ~7;
  if (n < 8) n = 8;
  const a = brk;
  brk += n;
  if (brk > PAGES * 65536) throw new Error('block full');
  allocs.set(a, n);
  return a;
}
const off = (a) => (a ? a - BLOCK : 0);
const adr = (o) => (o ? o + BLOCK : 0);

const rd = { 1: (a) => dv.getUint8(a), 2: (a) => dv.getUint16(a, true), 4: (a) => dv.getUint32(a, true) };
const rds = { 1: (a) => dv.getInt8(a), 2: (a) => dv.getInt16(a, true), 4: (a) => dv.getInt32(a, true) };
const wr = (a, v, n) => {
  if (n === 1) dv.setUint8(a, v & 255);
  else if (n === 2) dv.setUint16(a, v & 0xffff, true);
  else dv.setUint32(a, v >>> 0, true);
};

// ---------------------------------------------------------------------------------------------- layout
function recOf(name) {
  return layout[name];
}
function fieldOf(rec, name) {
  const r = layout[rec];
  if (!r) throw new Error('no record ' + rec);
  for (const f of r.fields) if (f.name === name) return f;
  for (const b of r.bases || []) {
    try {
      const f = fieldOf(b.type, name);
      return { ...f, offset: f.offset + b.offset };
    } catch (e) { /* next base */ }
  }
  throw new Error('no field ' + rec + '.' + name);
}
function typeSize(t) {
  const m = /^(.*)\[(\d+)\]$/.exec(t);
  if (m) return typeSize(m[1]) * parseInt(m[2]);
  if (layout[t]) return layout[t].size;
  const s = { char: 1, 'unsigned char': 1, short: 2, 'unsigned short': 2, int: 4, 'unsigned int': 4, float: 4 }[t];
  if (s) return s;
  if (t.startsWith('Ref<')) return 4;
  throw new Error('size of ' + t);
}
// offset of a path ("pos.x", "weapons[2].flags") inside a record
function pathOff(rec, path) {
  let o = 0;
  let cur = rec;
  for (const tok of path.split('.')) {
    const m = /^(\w+)(?:\[(\d+)\])?$/.exec(tok);
    const f = fieldOf(cur, m[1]);
    o += f.offset;
    let t = f.type;
    if (m[2] !== undefined) {
      const em = /^(.*)\[(\d+)\]$/.exec(t);
      t = em[1];
      o += parseInt(m[2]) * typeSize(t);
    }
    cur = t;
  }
  return { off: o, rec: cur };
}

// ---------------------------------------------------------------------------------------------- game
const GAME_SIZE = layout.Game.size;
const SIM_SIZE = layout.SimGlobals.size;
const gameAddr = bump(GAME_SIZE);
const simAddr = bump(SIM_SIZE);
const gOff = (n) => fieldOf('Game', n).offset;
const sOff = (n) => fieldOf('SimGlobals', n).offset;
const UNIT = 280, UDEF = 585, WDEF = 277, FEAT = 256, CELL = 13, PLAYER = 331;
let unitsBase = 0, defsBase = 0, featsBase = 0, cellsBase = 0;
function ensureTable(kind) {
  if (kind === 'Unit' && !unitsBase) {
    unitsBase = bump(5001 * UNIT);
    wr(gameAddr + gOff('units'), off(unitsBase), 4);
  }
  if (kind === 'UnitDef' && !defsBase) {
    defsBase = bump(1100 * UDEF);
    wr(gameAddr + gOff('defs'), off(defsBase), 4);
  }
  if (kind === 'Feature' && !featsBase) {
    featsBase = bump(2048 * FEAT);
    wr(gameAddr + gOff('features'), off(featsBase), 4);
  }
  if (kind === 'Cell' && !cellsBase) cellsBase = bump(256 * 256 * CELL);
}
const weaponsBase = gameAddr + gOff('weapons');
const playersBase = gameAddr + gOff('players');

// ---------------------------------------------------------------------------------------------- names
const bound = new Map(); // "Kind#N" -> addr
const rev = new Map(); // addr -> name
const anames = new Map(); // addr -> alloc#k
function bind(name, a) {
  bound.set(name, a);
  if (name.startsWith('alloc#')) anames.set(a, name);
  const cur = rev.get(a);
  if (!cur || (cur.startsWith('alloc#') && !name.startsWith('alloc#'))) rev.set(a, name);
}
const lazySize = {
  PlayerAI: 269, SquadManager: 64, PlainTimer: 20, BuildTimer: 20, ScoutTimer: 20, SquadScoutTimer: 20,
  AssaultTimer: 40, EscortTimer: 24, SpatialTimer: 60, Order: 128, UnitMotion: 128, UnitTypeSet: 64,
};
function addrOfName(name) {
  if (name === 'null' || name === undefined) return 0;
  let m = /^Player#(\d+)\.groups\[(\d+)\]$/.exec(name);
  if (m) {
    const pa = playersBase + PLAYER * +m[1];
    let base = adr(rd[4](pa + fieldOf('Player', 'groups').offset));
    if (!base) {
      base = bump(320);
      wr(pa + fieldOf('Player', 'groups').offset, off(base), 4);
    }
    return base + 32 * +m[2];
  }
  m = /^(\w+)#(\d+)$/.exec(name);
  if (!m) throw new Error('bad name ' + name);
  const kind = m[1], n = +m[2];
  if (kind === 'Player') return playersBase + PLAYER * n;
  if (kind === 'Unit') { ensureTable('Unit'); return unitsBase + UNIT * n; }
  if (kind === 'UnitDef') { ensureTable('UnitDef'); return defsBase + UDEF * n; }
  if (kind === 'Feature') { ensureTable('Feature'); return featsBase + FEAT * n; }
  if (kind === 'Cell') { ensureTable('Cell'); return cellsBase + CELL * n; }
  if (kind === 'weapondef') return weaponsBase + WDEF * n;
  if (bound.has(name)) return bound.get(name);
  if (kind === 'alloc') throw new Error('unbound ' + name);
  const sz = lazySize[kind];
  if (!sz) throw new Error('unknown kind ' + kind);
  const a = bump(sz);
  bind(name, a);
  return a;
}
function nameOfAddr(a) {
  if (!a) return 'null';
  if (unitsBase && a >= unitsBase && a < unitsBase + 5001 * UNIT && (a - unitsBase) % UNIT === 0) return 'Unit#' + (a - unitsBase) / UNIT;
  if (defsBase && a >= defsBase && a < defsBase + 1100 * UDEF && (a - defsBase) % UDEF === 0) return 'UnitDef#' + (a - defsBase) / UDEF;
  if (a >= playersBase && a < playersBase + 11 * PLAYER && (a - playersBase) % PLAYER === 0) return 'Player#' + (a - playersBase) / PLAYER;
  if (a >= weaponsBase && a < weaponsBase + 256 * WDEF && (a - weaponsBase) % WDEF === 0) return 'weapondef#' + (a - weaponsBase) / WDEF;
  if (featsBase && a >= featsBase && a < featsBase + 2048 * FEAT && (a - featsBase) % FEAT === 0) return 'Feature#' + (a - featsBase) / FEAT;
  if (cellsBase && a >= cellsBase && a < cellsBase + 65536 * CELL && (a - cellsBase) % CELL === 0) return 'Cell#' + (a - cellsBase) / CELL;
  for (let p = 0; p < 10; p++) {
    const g = adr(rd[4](playersBase + PLAYER * p + fieldOf('Player', 'groups').offset));
    if (g && a >= g && a < g + 320 && (a - g) % 32 === 0) return 'Player#' + p + '.groups[' + (a - g) / 32 + ']';
  }
  return rev.get(a) || '?' + a;
}

// ---------------------------------------------------------------------------------------------- values
const f32buf = new DataView(new ArrayBuffer(8));
const f32bits = (s) => parseInt(s.slice(6), 16) >>> 0; // f32:0x...
const hex = (n) => (n >>> 0).toString(16).padStart(8, '0');

function setVectorHeader(va, es, len, cap) {
  const ob = rd[4](va + 4), oe = rd[4](va + 8), oc = rd[4](va + 12);
  const curLen = ob ? (oe - ob) / es : 0;
  const curCap = ob ? (oc - ob) / es : 0;
  if (curLen === len && curCap === cap) return;
  if (cap === 0) {
    wr(va + 4, 0, 4); wr(va + 8, 0, 4); wr(va + 12, 0, 4);
    return;
  }
  const na = bump(cap * es);
  if (ob) u8().copyWithin(na, adr(ob), adr(ob) + Math.min(curLen, len) * es);
  wr(va + 4, off(na), 4);
  wr(va + 8, off(na) + len * es, 4);
  wr(va + 12, off(na) + cap * es, 4);
}
const elemInfo = {
  short: [2, null], 'unsigned char': [1, null], BuildRatingWeights: [3, 'BuildRatingWeights'], PercentByte: [1, 'PercentByte'],
  UnitTypeInt: [4, 'UnitTypeInt'], KeyedCell: [8, 'KeyedCell'], Unit: [4, null],
};
function vecElem(fd) {
  const e = fd.elem;
  if (e.mode === 'scalar') return elemInfo[e.type];
  if (e.mode === 'value') return elemInfo[e.kind];
  return [4, null];
}
function schemaField(kind, name) {
  const o = schemaObjs[kind];
  if (!o) return null;
  for (const f of o.fields) if (f.name === name) return f;
  return null;
}
const layoutRecOf = (kind) => {
  if (kind === 'Squad') return 'Group';
  if (kind === 'PlainTimer') return 'SquadTimer';
  const o = schemaObjs[kind];
  return (o && (o.ctype || o.type)) || kind;
};
function fieldLoc(kind, addr, fname) {
  // returns { a, fd, size } for a field of an object
  if (kind === 'Squad') {
    const m = { owner: 0, index: 4, spare8: 8, spareC: 12, items: 16 }[fname];
    return { a: addr + m, fd: schemaField('Squad', fname) };
  }
  const fd = schemaField(kind, fname);
  const rec = layoutRecOf(kind);
  const member = (fd && fd.member) || fname;
  const p = pathOff(rec, member);
  return { a: addr + p.off, fd, rec: p.rec };
}

function parseRLE(tokens) {
  const out = [];
  for (const t of tokens) {
    const m = /^(.+)\*(\d+)$/.exec(t);
    if (m) for (let i = 0; i < +m[2]; i++) out.push(m[1]);
    else out.push(t);
  }
  return out;
}
function writeHex(a, h) {
  const b = u8();
  for (let i = 0; i < h.length; i += 2) b[a + i / 2] = parseInt(h.substr(i, 2), 16);
}
function readHex(a, n) {
  let s = '';
  const b = u8();
  for (let i = 0; i < n; i++) s += b[a + i].toString(16).padStart(2, '0');
  return s;
}

// Sets a scalar-ish field from its recorded text. Returns false when the kind is not scalar.
function setScalar(a, fd, rec, val) {
  const k = fd ? fd.kind : null;
  if (val === 'null') { wr(a, 0, 4); return true; }
  let m;
  if ((m = /^f32:0x([0-9a-f]+)$/.exec(val))) { wr(a, parseInt(m[1], 16), 4); return true; }
  if ((m = /^f64:0x([0-9a-f]+)$/.exec(val))) { dv.setBigUint64(a, BigInt('0x' + m[1]), true); return true; }
  if ((m = /^\((-?\d+),(-?\d+)\)$/.exec(val))) { wr(a, +m[1], 2); wr(a + 2, +m[2], 2); return true; }
  if ((m = /^0x([0-9a-f]+)$/.exec(val))) { wr(a, parseInt(m[1], 16), 4); return true; }
  if (/^-?\d+$/.test(val)) {
    let size = 4;
    if (k === 'u8' || k === 'i8') size = 1;
    else if (k === 'u16' || k === 'i16') size = 2;
    wr(a, parseInt(val), size);
    return true;
  }
  if ((m = /^x:([0-9a-f]*)$/.exec(val))) { writeHex(a, m[1]); return true; }
  if ((m = /^"(.*)"$/.exec(val))) {
    const b = u8();
    const n = (fd && fd.size) || 32;
    for (let i = 0; i < n; i++) b[a + i] = i < m[1].length ? m[1].charCodeAt(i) : 0;
    return true;
  }
  if (/^(\w+)#\d+/.test(val)) { wr(a, off(addrOfName(val)), 4); return true; }
  return false;
}

// applies "r/w <target> <value...>"
function applyLine(target, valStr, quiet) {
  let m;
  if (target.startsWith('rng.')) return;
  if ((m = /^(Game|SimGlobals)\.(\w+)(?:\[(\d+)\])?$/.exec(target))) {
    const base = m[1] === 'Game' ? gameAddr : simAddr;
    const f = fieldOf(m[1], m[2]);
    let a = base + f.offset;
    if (m[3] !== undefined) a += 4 * +m[3];
    const fd = { kind: f.size === 1 ? 'u8' : f.size === 2 ? 'u16' : 'i32' };
    if (!setScalar(a, fd, null, valStr)) throw new Error('cannot set ' + target + ' ' + valStr);
    return;
  }
  m = /^(\w+)#(\d+)(?:\+(\d+))?((?:\[\d+\])?)(?:\.(\w+))?((?:\[\d+\])?)(?:\.(\w+))?$/.exec(target);
  // forms: Kind#N.field, Kind#N+C.field, Kind#N.field[i], Kind#N.field[i].sub, Player#N.groups[i].items
  if (!m) throw new Error('bad target ' + target);
  let kind = m[1];
  const n = +m[2], cnt = m[3] !== undefined ? +m[3] : null;
  if (kind === 'Player' && m[5] === 'groups' && m[6]) {
    // Player#N.groups[i].field
    const sq = addrOfName('Player#' + n + '.groups[' + m[6].slice(1, -1) + ']');
    return applyField('Squad', sq, m[7], '', undefined, valStr);
  }
  if (cnt !== null) {
    const toks = parseRLE(valStr.split(' '));
    for (let i = 0; i < cnt; i++) {
      const a = addrOfName(kind + '#' + (n + i));
      const loc = fieldLoc(kind, a, m[5]);
      if (!setScalar(loc.a, loc.fd, loc.rec, toks[i])) throw new Error('cannot set run ' + target);
    }
    return;
  }
  const a = addrOfName(kind + '#' + n);
  return applyField(kind, a, m[5], m[6], m[7], valStr);
}
function applyField(kind, a, fname, idx, sub, valStr) {
  if (kind === 'weapondef' && fname === 'flags') { wr(a + 273, parseInt(valStr), 4); return; }
  const loc = fieldLoc(kind, a, fname);
  const fd = loc.fd;
  const fk = fd ? fd.kind : null;
  if (fk === 'vector') {
    const [es, erec] = vecElem(fd);
    if (idx) {
      // element field: X[i].f
      const i = +idx.slice(1, -1);
      const ba = adr(rd[4](loc.a + 4));
      if (!sub) throw new Error('element without field');
      const ef = schemaField(fd.elem.kind, sub);
      const p = pathOff(layoutRecOf(fd.elem.kind), (ef && ef.member) || sub);
      if (!setScalar(ba + es * i + p.off, ef, null, valStr)) throw new Error('elem set ' + fname + sub);
      return;
    }
    let mm = /^\[(\d+)\/(\d+)\]\s*(.*)$/.exec(valStr);
    if (mm) {
      setVectorHeader(loc.a, es, +mm[1], +mm[2]);
      valStr = mm[3];
    }
    if (!valStr) return;
    const ba = adr(rd[4](loc.a + 4));
    if (fd.elem.mode === 'object') {
      valStr.split(',').forEach((nm, i) => wr(ba + 4 * i, off(addrOfName(nm)), 4));
    } else {
      // runs: "idx:hex"
      for (const tok of valStr.split(' ')) {
        const r = /^(\d+):([0-9a-f]*)$/.exec(tok);
        if (r) writeHex(ba + es * +r[1], r[2]);
      }
    }
    return;
  }
  if (fk === 'array') {
    const ref = valStr;
    if (ref === 'null') { wr(loc.a, 0, 4); return; }
    const mm = /^\[(\d+)\]\s*(.*)$/.exec(valStr);
    if (mm) {
      const es = ({ u8: 1, u16: 2 })[fd.elem] || 1;
      let cur = adr(rd[4](loc.a));
      const len = +mm[1];
      if (!cur || !allocs.has(cur) || allocs.get(cur) < len * es) {
        cur = bump(len * es);
        wr(loc.a, off(cur), 4);
      }
      for (const tok of mm[2].split(' ')) {
        const r = /^(\d+):([0-9a-f]*)$/.exec(tok);
        if (r) writeHex(cur + es * +r[1], r[2]);
      }
      return;
    }
    const es2 = ({ u8: 1, u16: 2 })[fd.elem] || 1;
    const cur2 = adr(rd[4](loc.a));
    for (const tok of valStr.split(' ')) {
      const r = /^(\d+):([0-9a-f]*)$/.exec(tok);
      if (r) writeHex(cur2 + es2 * +r[1], r[2]);
    }
    return;
  }
  if (fk === 'refs') {
    const i = +idx.slice(1, -1);
    wr(loc.a + 4 * i, off(addrOfName(valStr)), 4);
    return;
  }
  if (fk === 'weapon') {
    wr(loc.a, valStr === 'null' ? 0 : off(addrOfName(valStr)), 4);
    return;
  }
  if (!setScalar(loc.a, fd, loc.rec, valStr)) throw new Error('cannot set ' + kind + '.' + fname + ' ' + valStr);
}

// reading: formats the actual field like the recorder does
function fmtScalar(a, fd) {
  const k = fd ? fd.kind : null;
  switch (k) {
    case 'u8': return String(rd[1](a));
    case 'i8': return String(rds[1](a));
    case 'u16': return String(rd[2](a));
    case 'i16': return String(rds[2](a));
    case 'u32': return String(rd[4](a));
    case 'i32': return String(rds[4](a));
    case 'f32': return 'f32:0x' + hex(rd[4](a));
    case 'flags': return '0x' + hex(rd[4](a));
    case 'point16': return '(' + rds[2](a) + ',' + rds[2](a + 2) + ')';
    case 'ref': return nameOfAddr(adr(rd[4](a)));
    case 'weapon': return nameOfAddr(adr(rd[4](a)));
    case 'bytes': return 'x:' + readHex(a, fd.size);
    default: return null;
  }
}

// ---------------------------------------------------------------------------------------------- recording
const text = fs.readFileSync(recPath, 'utf8').split('\n');
const calls = [];
{
  let cur = null;
  for (let i = 2; i < text.length; i++) {
    const l = text[i];
    if (l.startsWith('call ')) {
      const m = /^call (\S+) (\w+)/.exec(l);
      cur = { ticks: m[1], slot: m[2], lines: [], line: i + 1 };
      calls.push(cur);
    } else if (l.trim()) cur.lines.push(l);
  }
}

let mis = 0;
function mismatch(call, msg) {
  mis++;
  if (mis <= maxMis) console.log(`MISMATCH call ${call.ticks} ${call.slot} (line ${call.line}): ${msg}`);
}

// ---------------------------------------------------------------------------------------------- imports
let cur = null; // the current call state: { call, ilines, ipos, ...}
function nextImport(name) {
  const c = cur;
  while (c.ipos < c.items.length && c.items[c.ipos].t !== 'i') c.ipos++;
  if (c.ipos >= c.items.length) {
    mismatch(c.call, 'unexpected import ' + name);
    throw new Error('stop');
  }
  const it = c.items[c.ipos++];
  return it;
}
function fmtPos(p) {
  if (!p) return 'null';
  return '(' + rds[4](p) + ',' + rds[4](p + 4) + ',' + rds[4](p + 8) + ')';
}
function fmtCell(p) {
  return '(' + rds[2](p) + ',' + rds[2](p + 2) + ')';
}
function doImport(rec, args, argText, resultFn) {
  const it = nextImport(rec);
  const m = /^i (\S+) ?(.*)$/.exec(it.text);
  const name = m[1];
  const rest = m[2];
  let argPart = rest, resPart = null;
  const eq = rest.lastIndexOf(' = ');
  if (rec === 'mission.GetMissionParams') {
    resPart = rest.replace(/^= /, '');
    argPart = '';
  } else if (eq >= 0) {
    argPart = rest.slice(0, eq);
    resPart = rest.slice(eq + 3);
  } else if (rest.startsWith('= ')) {
    argPart = '';
    resPart = rest.slice(2);
  }
  if (name !== rec) {
    mismatch(cur.call, `import ${rec} ${argText}, recorded ${it.text.trim()}`);
    throw new Error('stop');
  }
  if (argText !== argPart) {
    mismatch(cur.call, `import ${rec}: args "${argText}", recorded "${argPart}"`);
  }
  nImports++;
  if (process.env.TRACE && cur.call.ticks == process.env.TRACE) console.log("   ", rec, argText);
  // apply o lines
  for (const o of it.outs) {
    const mm = /^o (\S+) (.*)$/.exec(o);
    try { applyLine(mm[1], mm[2]); } catch (e) { /* out of an import: names that are not state */ }
  }
  return resultFn(resPart);
}

let seenLast = null;
let randCount = 0;
let nImports = 0, nWrites = 0;
const imports = {
  orders: {
    GetOrderType: (mode, unit, target, pos) =>
      doImport('orders.GetOrderType', [], `${mode} ${nameOfAddr(unit)} ${nameOfAddr(target)} ${fmtPos(pos)}`, (r) => parseInt(r)),
  },
  mission: {
    GetGameType: () => doImport('mission.GetGameType', [], '', (r) => parseInt(r)),
    GetNameSlot: () => 0,
    GetMissionParams: (out) =>
      doImport('mission.GetMissionParams', [], '', (r) => {
        // (3,100,3000,112,f32:..,0,0,0,0,f32:..,f32:..,x:..,x:..)
        const toks = r.replace(/^\(/, '').replace(/\)$/, '').split(',');
        let a = out;
        for (const t of toks) {
          if (t.startsWith('x:')) { writeHex(a, t.slice(2)); a += (t.length - 2) / 2; }
          else { setScalar(a, null, null, t); a += 4; }
        }
      }),
  },
  los_radar: {
    GetMapCell: (a, y) => doImport('los_radar.GetMapCell', [], `${a} ${y}`, (r) => addrOfName(r)),
    IsPointVisible: (p, pos) => doImport('los_radar.IsPointVisible', [], `${nameOfAddr(p)} pos=${fmtPos(pos)}`, (r) => parseInt(r)),
    GetSeenUnitsInRadius: (pl, pos, radius, buf, cap) => {
      const key = `${pl} pos=${fmtPos(pos)} ${radius}`;
      let rec;
      if (seenLast && seenLast.key === key && seenLast.list.length > seenLast.cap) rec = seenLast;
      else {
        let cnt = 0;
        const it = nextImport('los_radar.GetSeenUnitsInRadius');
        const m = /^i los_radar\.GetSeenUnitsInRadius (.*)$/.exec(it.text.trim());
        if (!m) { mismatch(cur.call, `import GetSeenUnitsInRadius, recorded ${it.text.trim()}`); throw new Error('stop'); }
        if (m[1] !== key) mismatch(cur.call, `import GetSeenUnitsInRadius: args "${key}", recorded "${m[1]}"`);
        nImports++;
        const o = it.outs.find((x) => x.startsWith('o out '));
        const body = o ? o.slice(7, -1) : '';
        rec = { key, cap, list: body ? body.split(',') : [] };
        seenLast = rec;
      }
      rec.cap = cap;
      for (let i = 0; i < Math.min(cap, rec.list.length); i++) dv.setUint32(buf + 4 * i, off(addrOfName(rec.list[i])), true);
      return rec.list.length;
    },
  },
  weapons: {
    FindTargetableProjectile: () => { throw new Error('not recorded'); },
    WeaponCanReachPos: () => { throw new Error('not recorded'); },
  },
  economy: {
    GetEnergyUse: (t) =>
      doImport('economy.GetEnergyUse', [], String(t), (r) => {
        f32buf.setBigUint64(0, BigInt('0x' + r.slice(6)), false);
        return f32buf.getFloat64(0, false);
      }),
  },
  targeting: {
    GetWeaponTargetUnit: (u, s) =>
      doImport('services.ScheduleTargetingTargetUnit', [], `${nameOfAddr(u)} ${s}`, (r) => addrOfName(r)),
    FindWeaponTarget: (u, s, a) =>
      doImport('services.ScheduleTargetingFind', [], `${nameOfAddr(u)} ${s} ${a}`, (r) => addrOfName(r)),
  },
  map: {
    CanBuildAt: (d, cell, a, b) =>
      doImport('services.ScheduleMapCanBuildAt', [], `${nameOfAddr(d)} ${fmtCell(cell)} ${a} ${nameOfAddr(b)}`, (r) => parseInt(r)),
    CanPlaceUnitFootprint: (d, a, cell, b) =>
      doImport('services.ScheduleMapCanPlaceUnitFootprint', [], `${nameOfAddr(d)} ${a} ${fmtCell(cell)} ${b}`, (r) => parseInt(r)),
  },
  services: {
    RandomInt: (n) => doImport('services.RandomInt', [], String(n), (r) => parseInt(r)),
    SimAlloc: (n) =>
      doImport('services.SimAlloc', [], String(n), (r) => {
        const a = bump(n);
        bind(r, a);
        return a;
      }),
    SimAllocTagged: (tag, n) => {
      let s = '';
      for (let i = tag; u8()[i]; i++) s += String.fromCharCode(u8()[i]);
      return doImport('services.SimAllocTagged', [], `"${s}" ${n}`, (r) => {
        const a = bump(n);
        bind(r, a);
        return a;
      });
    },
    SimFree: (p) => {
      const nm = anames.get(p) || '?' + p;
      if (!allocs.has(p)) mismatch(cur.call, 'SimFree of a non-allocation ' + p);
      doImport('services.SimFree', [], nm.startsWith('?') ? cur.lastFreeText(p) : nm, () => 0);
    },
    Emit: (p, n) => {
      // a publish line carries the effect's fields: only its kind and size are compared here
      const c = cur;
      let j = c.ipos;
      while (j < c.items.length && c.items[j].t !== 'i') j++;
      const m = j < c.items.length && /^i services\.Emit (\((\d+),.*\) (\d+))$/.exec(c.items[j].text.trim());
      const kind = dv.getUint32(p, true);
      const text = m && m[2] == String(kind) && m[3] == String(n) ? m[1] : `(${kind}) ${n}`;
      return doImport('services.Emit', [], text, () => 0);
    },
    RecordSimEvent: (k, f, p, n) => {
      const vs = [];
      for (let i = 0; i < n; i++) vs.push(dv.getInt32(p + 4 * i, true));
      return doImport('services.RecordSimEvent', [], `${k} ${f} [${vs.join(',')}] ${n}`, () => 0);
    },
  },
};

// ---------------------------------------------------------------------------------------------- run
const wasm = fs.readFileSync(wasmPath);
const mod = new WebAssembly.Module(wasm);
const inst = new WebAssembly.Instance(mod, { env: { memory, __indirect_function_table: table }, ...imports });
const ex = inst.exports;
const setWord = (n, v) => { dv.setUint32(ex[n].value, v >>> 0, true); };
const EVBUF = 0x20000;
let total = 0;
let lastTick = null;
let maxFuel = 0n;

function parseCall(call) {
  const items = [];
  for (const l of call.lines) {
    const t = l.trimStart();
    const ind = l.length - t.length;
    if (t.startsWith('i ')) items.push({ t: 'i', text: t, outs: [] });
    else if (t.startsWith('o ')) {
      // an import's o line comes right after its i line, until a closing name
      const last = items[items.length - 1];
      if (last && last.t === 'i' && !/^o (result|pos\.)/.test(t)) last.outs.push(t);
      else items.push({ t: 'o', text: t });
    } else items.push({ t: t[0], text: t });
  }
  return items;
}

const ENGINE_SLOTS = new Set(['DumpPlayerAI', 'ResetAIPlayers', 'ParseDownloadableAiWeightScripts', 'ReparseAiWeightScriptsIfLimitNotSticky', 'WriteState', 'LoadProfiles']);

function runCall(call) {
  if (typeof ex[call.slot] !== "function") {
    if (ENGINE_SLOTS.has(call.slot)) return; // an engine slot: the replay runs it natively
    mismatch(call, 'the module does not export ' + call.slot);
    return;
  }
  dv = new DataView(memory.buffer);
  const items = parseCall(call);
  cur = { call, items, ipos: 0, lastFreeText: () => '?' };
  seenLast = null;
  const args = {};
  // 1. state
  if (call.ticks !== '-') wr(gameAddr + gOff('ticks'), parseInt(call.ticks), 4);
  for (const it of items) {
    if (it.t === 'r') {
      const m = /^r (\S+) ?(.*)$/.exec(it.text);
      try { applyLine(m[1], m[2]); } catch (e) { console.log('  (replayer: ' + e.message + ' on ' + it.text.slice(0, 80) + ')'); }
    } else if (it.t === 'a') {
      const m = /^a (\S+) ?(.*)$/.exec(it.text);
      args[m[1]] = m[2];
    }
  }
  setWord('g_game', gameAddr);
  setWord('g_simGlobals', simAddr);
  setWord('g_blockBase', BLOCK);
  // 2. the call
  let result = null;
  try {
    if (call.ticks !== lastTick) { lastTick = call.ticks; ex.__fuel_set(1000000000n); }
    const slot = call.slot;
    if (slot === 'Apply') {
      const k = +args['event.kind'];
      const size = +args['size'];
      u8().fill(0, EVBUF, EVBUF + 128);
      wr(EVBUF, k, 4);
      if (args['event.unit'] !== undefined) wr(EVBUF + 4, off(addrOfName(args['event.unit'])), 4);
      for (const key of Object.keys(args)) {
        if (key === 'event.squad') wr(EVBUF + 8, +args[key], 4);
        else if (key === 'event.difficulties') wr(EVBUF + 8, +args[key], 4);
        else if (key === 'event.scale') dv.setUint32(EVBUF + 8, parseInt(args[key].slice(4)), true);
        else if (key === 'event.limit' || key === 'event.fix') wr(EVBUF + (key === 'event.fix' ? 12 : 8), +args[key], 4);
        else if (/^event\.types\d+$/.test(key)) wr(EVBUF + 16 + 4 * +key.slice(11), +args[key], 4);
      }
      result = ex.Apply(EVBUF, size);
    } else if (/^(CreateSquads|FreeSquads|CreateSquadManager|FreeSquadManager)$/.test(slot)) {
      ex[slot](addrOfName(args.player));
    } else {
      ex[slot](parseInt(args.player));
    }
  } catch (e) {
    if (e.message !== 'stop') mismatch(call, 'trap/error: ' + e.message);
    else return;
  }
  { const used = 1000000000n - ex.__fuel_get(); if (used > maxFuel) maxFuel = used; }
  dv = new DataView(memory.buffer);
  // 3. imports all consumed?
  for (let i = cur.ipos; i < items.length; i++) {
    if (items[i].t === 'i') { mismatch(call, 'recorded import not made: ' + items[i].text.slice(0, 100)); break; }
  }
  // 4. writes
  discover();
  for (const it of items) {
    if (it.t === 'w') {
      const m = /^w (\S+) ?(.*)$/.exec(it.text);
      checkWrite(call, m[1], m[2]);
    } else if (it.t === 'o' && /^o result/.test(it.text)) {
      const exp = it.text.slice(9);
      if (String(result) !== exp) mismatch(call, `result ${result}, recorded ${exp}`);
    }
  }
}

const counters = {};
const TIMER_KIND = [null, 'BuildTimer', 'AssaultTimer', 'EscortTimer', 'ScoutTimer', 'PlainTimer', 'AssaultTimer', 'EscortTimer', 'SquadScoutTimer', 'SpatialTimer'];
function discover() {
  const give = (a, kind) => {
    const cn = rev.get(a);
    if (!a || (cn && !cn.startsWith('alloc#'))) return;
    let n;
    do { n = counters[kind] = (counters[kind] || 0) + 1; } while (bound.has(kind + '#' + n));
    bind(kind + '#' + n, a);
  };
  for (let p = 0; p < 10; p++) give(adr(rd[4](simAddr + sOff('g_playerAI') + 4 * p)), 'PlayerAI');
  for (let p = 0; p < 10; p++) {
    const m = adr(rd[4](playersBase + PLAYER * p + fieldOf('Player', 'ai').offset));
    give(m, 'SquadManager');
    if (m) for (let k = 1; k < 10; k++) give(adr(rd[4](m + 17 + 4 * k)), TIMER_KIND[k]);
  }
}
function checkWrite(call, target, val) {
  nWrites++;
  if (target.startsWith('rng.')) return;
  // build the actual text for the target, comparing field by field
  try {
    let m;
    if ((m = /^(Game|SimGlobals)\.(\w+)(?:\[(\d+)\])?$/.exec(target))) {
      const base = m[1] === 'Game' ? gameAddr : simAddr;
      const f = fieldOf(m[1], m[2]);
      let a = base + f.offset + (m[3] ? 4 * +m[3] : 0);
      const actual = val.startsWith('Player') || val.startsWith('PlayerAI') ? nameOfAddr(adr(rd[4](a))) : String(f.size === 1 ? rd[1](a) : f.size === 2 ? rd[2](a) : rds[4](a));
      if (/^(\w+)#/.test(val) && !bound.has(val) && !/^(Player|Unit|UnitDef)#/.test(val)) { bind(val, adr(rd[4](a))); return; }
      if (actual !== val && !(val === "null" && actual === "0")) { mismatch(call, `${target}: ${actual}, recorded ${val}`); applyLine(target, val); }
      return;
    }
    m = /^(\w+)#(\d+)(?:\.(\w+))?((?:\[\d+\])?)(?:\.(\w+))?$/.exec(target);
    let kind = m[1], n = +m[2], a, fname = m[3], idx = m[4], sub = m[5];
    if (kind === 'Player' && fname === 'groups' && idx) {
      a = addrOfName('Player#' + n + '.groups[' + idx.slice(1, -1) + ']');
      kind = 'Squad';
      fname = sub; idx = ''; sub = undefined;
    } else a = addrOfName(kind + '#' + n);
    const loc = fieldLoc(kind, a, fname);
    const fd = loc.fd;
    const fk = fd ? fd.kind : null;
    if (fk === 'vector') {
      const [es] = vecElem(fd);
      if (idx) {
        const i = +idx.slice(1, -1);
        const ba = adr(rd[4](loc.a + 4));
        const ef = schemaField(fd.elem.kind, sub);
        const p = pathOff(layoutRecOf(fd.elem.kind), (ef && ef.member) || sub);
        const actual = fmtScalar(ba + es * i + p.off, ef);
        if (actual !== val) { mismatch(call, `${target}: ${actual}, recorded ${val}`); }
        return;
      }
      const ob = rd[4](loc.a + 4), oe = rd[4](loc.a + 8), oc = rd[4](loc.a + 12);
      const len = ob ? (oe - ob) / es : 0, cap = ob ? (oc - ob) / es : 0;
      const mm = /^\[(\d+)\/(\d+)\]\s*(.*)$/.exec(val);
      if (mm) {
        if (+mm[1] !== len || +mm[2] !== cap) mismatch(call, `${target}: [${len}/${cap}], recorded [${mm[1]}/${mm[2]}]`);
        if (fd.elem.mode === 'object' && mm[3]) {
          const got = [];
          for (let i = 0; i < len; i++) got.push(nameOfAddr(adr(rd[4](adr(ob) + 4 * i))));
          if (got.join(',') !== mm[3]) mismatch(call, `${target}: ${got.join(',')}, recorded ${mm[3]}`);
        }
      }
      return;
    }
    if (fk === 'refs') return;
    const actual = fmtScalar(loc.a, fd);
    if (actual === null) return;
    if (fk === 'ref' && /^\w+#\d+/.test(val) && !/^(Player|Unit|UnitDef|weapondef|Feature|Cell)#/.test(val)) {
      const aa = adr(rd[4](loc.a));
      if (!bound.has(val)) { bind(val, aa); return; }
      if (bound.get(val) !== aa) mismatch(call, `${target}: ${actual}, recorded ${val}`);
      return;
    }
    if (actual !== val) mismatch(call, `${target}: ${actual}, recorded ${val}`);
  } catch (e) {
    console.log('  (replayer: ' + e.message + ' on w ' + target + ')');
  }
}

for (const call of calls) {
  runCall(call);
  total++;
  if (mis > maxMis) break;
}
console.log(`max fuel in a tick ${maxFuel}`);
console.log(`${total} calls, ${nImports} imports, ${nWrites} writes checked, ${mis} mismatches`);
if (process.env.DEBUG) { console.log([...bound.entries()].slice(0, 20), brk); }
