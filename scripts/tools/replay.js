// A small replayer of the kit's scripts recordings (tests/replay/scripts/*.txt) against a module.
//
//   node replay.js module.wasm recording.txt [--cob=ptr|off] [-v]
//
// It keeps the named objects of a recording in the shared memory across calls, sets the fields the
// `r` lines give, calls the slot with the `a` lines, and compares the imports (`i`), the writes (`w`)
// and the results (`o`). It is a check of this module's logic, not the gate: the layout of the
// loaded files is the replayer's own choice (--cob picks the relocation of the script tables).
'use strict';
const fs = require('fs');

const [, , wasmPath, recPath, ...flags] = process.argv;
const COB = (flags.find((f) => f.startsWith('--cob=')) || '--cob=ptr').slice(6);
const VERBOSE = flags.includes('-v');

const BLOCK = 0x100000;
const PAGES = 5136;
const mem = new WebAssembly.Memory({ initial: PAGES, maximum: PAGES });
const table = new WebAssembly.Table({ element: 'anyfunc', initial: 528, maximum: 528 });
const u8 = () => new Uint8Array(mem.buffer);
const dv = () => new DataView(mem.buffer);
const rd32 = (a) => dv().getInt32(a, true);
const rdu32 = (a) => dv().getUint32(a, true);
const wr32 = (a, v) => dv().setUint32(a, v >>> 0, true);

// ---------------------------------------------------------------- allocation
let arena = BLOCK + 0x800000;
function alloc(n) {
  const a = arena;
  arena += (n + 15) & ~7;
  arena = (arena + 7) & ~7;
  return a;
}
const names = new Map(); // "Kind#N" -> {addr, size}
const unnamed = []; // allocations of the current call: {addr, size}
let gameAddr = BLOCK + 0x1000;
let simGlobals = gameAddr + 234062 + 64;
const unitPool = simGlobals + 49244 + 64;
const UNITS = 600;
const SIZES = { CobScript: 1348, ModelState: 34 + 54 * 80, UnitDef: 585 };

function obj(name) {
  const m = /^(\w+)#(\d+)$/.exec(name);
  if (!m) throw new Error('bad object ' + name);
  if (names.has(name)) return names.get(name).addr;
  let a;
  if (m[1] === 'Unit') a = unitPool + 280 * +m[2];
  else a = alloc(SIZES[m[1]] || 256);
  names.set(name, { addr: a, size: SIZES[m[1]] || 280 });
  return a;
}
const ref = (a) => (a ? a - BLOCK : 0);
const deref = (o) => (o ? o + BLOCK : 0);

// ---------------------------------------------------------------- loads
const loads = { cob: new Map(), model: new Map() };
function relocModel(base, off, mirrored) {
  // the node at file offset `off`, relocated in place; returns after its siblings and children
  for (let o = off, first = true; first || o; first = false) {
    const a = base + o;
    if (mirrored.has(o)) return;
    mirrored.add(o);
    const vc = rdu32(a + 4);
    const name = rdu32(a + 28), vert = rdu32(a + 36), faces = rdu32(a + 40), sib = rdu32(a + 44), child = rdu32(a + 48);
    // mirror: x and z of the box and of the vertices
    wr32(a + 16, -rd32(a + 16));
    wr32(a + 24, -rd32(a + 24));
    for (let k = 0; k < vc; k++) {
      const v = base + vert + 12 * k;
      wr32(v, -rd32(v));
      wr32(v + 8, -rd32(v + 8));
    }
    wr32(a + 28, name ? base + name : 0);
    wr32(a + 36, vert ? base + vert : 0);
    wr32(a + 40, faces ? base + faces : 0);
    wr32(a + 44, sib ? base + sib : 0);
    wr32(a + 48, child ? base + child : 0);
    if (child) relocModel(base, child, mirrored);
    o = sib;
    if (!o) break;
  }
}
let loadTop = 269484032 + 4 * 64;
function installLoad(kind, holder, bytes) {
  const base = (loadTop + 15) & ~15;
  loadTop = base + bytes.length + 64;
  u8().set(bytes, base);
  if (kind === 'cob') {
    if (COB === 'ptr') {
      const cnt = rd32(base + 4), pc = rd32(base + 8);
      const names_ = rdu32(base + 28), pnames = rdu32(base + 32);
      for (let i = 0; i < cnt; i++) wr32(base + names_ + 4 * i, base + rdu32(base + names_ + 4 * i));
      for (let i = 0; i < pc; i++) wr32(base + pnames + 4 * i, base + rdu32(base + pnames + 4 * i));
      for (const o of [24, 28, 32, 36]) wr32(base + o, base + rdu32(base + o));
    }
  } else {
    relocModel(base, 0, new Set());
  }
  loads[kind].set(holder, { base, size: bytes.length });
}

// ---------------------------------------------------------------- recording
const text = fs.readFileSync(recPath, 'utf8').split('\n');
let li = 0;
const calls = [];
{
  let cur = null;
  let pendingLoad = null;
  for (const line of text) {
    if (line.startsWith('load ')) {
      const m = /^load (\w+) (\S+) "(.*)" \[(\d+)\]$/.exec(line);
      pendingLoad = { kind: m[1], holder: m[2], bytes: Buffer.alloc(+m[4]) };
      loads[m[1]].set(m[2] + '#pending', pendingLoad);
      cur = null;
      continue;
    }
    if (line.startsWith('  x ') && pendingLoad) {
      const [off, hex] = line.slice(4).split(':');
      Buffer.from(hex, 'hex').copy(pendingLoad.bytes, +off);
      continue;
    }
    if (line.startsWith('call ')) {
      const m = /^call (\S+) (\w+)$/.exec(line);
      cur = { tick: m[1], slot: m[2], lines: [] };
      calls.push(cur);
      pendingLoad = null;
      continue;
    }
    if (cur && line.startsWith('  ')) cur.lines.push(line.slice(2));
  }
  for (const k of ['cob', 'model']) {
    for (const [key, v] of [...loads[k]]) {
      if (key.endsWith('#pending')) {
        loads[k].delete(key);
        installLoad(k, key.slice(0, -8), v.bytes);
      }
    }
  }
}

// ---------------------------------------------------------------- fields
const UNIT = {
  activateFlags: [270, 'u8'], cell: [118, 'pt'], footprint: [126, 'pt'], id: [168, 'u16'], cobStateFlags: [271, 'i8'],
  cargo: [138, 'ref'], cargoNext: [142, 'ref'], carrier: [134, 'ref'], bank: [100, 'i16'], heading: [102, 'i16'],
  pitch: [104, 'i16'], flags: [272, 'u32'], health: [264, 'i16'], buildLeft: [260, 'f32'], def: [146, 'ref'],
  posX: [106, 'i32'], posY: [110, 'i32'], posZ: [114, 'i32'], script: [154, 'ref'], state: [158, 'ref'],
};
const UNITDEF = { modelMaxY: [366, 'i32'], maxHealth: [506, 'u32'] };
const COBS = {
  scale: [4, 'i32'], table: [8, 'cob'], checksum: [12, 'i32'], statics: [16, 'buf'], pieces: [20, 'buf'],
  changed: [24, 'i32'], activeCount: [1340, 'i32'], state: [1344, 'ref'],
};
const CHAN = {
  state: [0, 'u32'], pc: [4, 'i32'], sp: [8, 'i32'], delay: [12, 'i32'], piece: [16, 'i32'], axis: [20, 'i32'],
  waiting: [24, 'i32'], signal: [28, 'i32'], callback: [32, 'ref'], stack: [36, 'inl128'],
};
const MSTATE = {
  count: [0, 'i32'], cacheDrawCount: [4, 'i32'], animDirty: [8, 'i32'], owner: [12, 'ref'], root: [30, 'ref'],
  posX: [24, 'i16'], posY: [26, 'i16'], posZ: [28, 'i16'],
};
const MPIECE = {
  object: [0, 'model'], rot_x: [4, 'i32'], rot_y: [8, 'i32'], rot_z: [12, 'i32'], short_10: [16, 'i16'],
  short_12: [18, 'i16'], short_14: [20, 'i16'], offsetX: [22, 'i32'], offsetY: [26, 'i32'], offsetZ: [30, 'i32'],
  points: [34, 'buf'], modified: [38, 'i16'], flags: [40, 'u16'], sibling: [42, 'ref'], child: [46, 'ref'], parent: [50, 'ref'],
};

function resolve(path) {
  // returns {addr, type}
  let m;
  if ((m = /^rng\.seed$/.exec(path))) return { addr: globalsAddr() + 48172, type: 'u32' };
  if ((m = /^rng\./.exec(path))) return { addr: globalsAddr() + 40000, type: 'u32' };
  if (path === 'Game.seaLevel') return { addr: gameAddr + 82559, type: 'u8' };
  if (path === 'Game.playerIndex') return { addr: gameAddr + 10819, type: 'u8' };
  if ((m = /^(Unit|UnitDef|CobScript|ModelState)#(\d+)\.(.+)$/.exec(path))) {
    const base = obj(m[1] + '#' + m[2]);
    let rest = m[3];
    if (m[1] === 'Unit') return conv(base, UNIT, rest, path);
    if (m[1] === 'UnitDef') return conv(base, UNITDEF, rest, path);
    if (m[1] === 'CobScript') {
      const c = /^channels\[(\d)\]\.(\w+)$/.exec(rest);
      if (c) return conv(base + 28 + 164 * +c[1], CHAN, c[2], path);
      return conv(base, COBS, rest, path);
    }
    const p = /^pieces\[(\d+)\]\.(\w+)$/.exec(rest);
    if (p) return conv(base + 34 + 54 * +p[1], MPIECE, p[2], path);
    return conv(base, MSTATE, rest, path);
  }
  throw new Error('unknown field ' + path);
}
let globalsAddrV = 0;
function globalsAddr() {
  return simGlobals;
}
function conv(base, table, name, path) {
  const e = table[name];
  if (!e) throw new Error('unknown field ' + path);
  return { addr: base + e[0], type: e[1] };
}

function fmt(x) {
  return String(x);
}
function parseRefName(v) {
  // a reference: Kind#N or ModelState#N.pieces[K]
  const m = /^(\w+)#(\d+)(?:\.pieces\[(\d+)\])?$/.exec(v);
  if (!m) throw new Error('bad ref ' + v);
  let a = obj(m[1] + '#' + m[2]);
  if (m[3] !== undefined) a += 34 + 54 * +m[3];
  return a;
}
function nameOfAddr(a) {
  for (const [n, o] of names) if (o.addr === a) return n;
  for (const [n, o] of names) if (n.startsWith('ModelState#') && a > o.addr && a < o.addr + o.size && (a - o.addr - 34) % 54 === 0) return n + '.pieces[' + (a - o.addr - 34) / 54 + ']';
  return null;
}
function loadAddr(kind, token) {
  const m = /^(\w+#\d+)(?:\+(\d+))?$/.exec(token);
  const l = loads[kind].get(m[1]);
  if (!l) throw new Error('no ' + kind + ' load ' + token);
  return l.base + (m[2] ? +m[2] : 0);
}
function nameOfLoad(kind, a) {
  for (const [h, l] of loads[kind]) if (a >= l.base && a < l.base + l.size) return h + (a === l.base ? '' : '+' + (a - l.base));
  return '?';
}

function setField(path, val) {
  const { addr, type } = resolve(path);
  const d = dv();
  if (type === 'buf' && val === 'null') { wr32(addr, 0); return; }
  if (type === 'buf' || type === 'inl128') {
    const m = /^(?:\[(\d+)\] )?(\d+):([0-9a-f]*)(?: (.*))?$/.exec(val);
    let target = addr;
    if (type === 'buf') {
      let r = rdu32(addr);
      if (!r) {
        const len = m && m[1] ? +m[1] : 4096;
        r = ref(alloc(len));
        wr32(addr, r);
      }
      target = deref(r);
    }
    // the value is one or more "off:hex" chunks
    for (const chunk of val.replace(/^\[\d+\] /, '').split(' ')) {
      const [o, h] = chunk.split(':');
      Buffer.from(h, 'hex').copy(Buffer.from(mem.buffer, target + +o * (type === 'inl128' ? 4 : 1), h.length / 2));
    }
    return;
  }
  switch (type) {
    case 'u8': d.setUint8(addr, +val); break;
    case 'i8': d.setInt8(addr, +val); break;
    case 'i16': d.setInt16(addr, +val, true); break;
    case 'u16': d.setUint16(addr, +val, true); break;
    case 'i32': d.setInt32(addr, +val, true); break;
    case 'u32': d.setUint32(addr, Number(val) >>> 0, true); break;
    case 'f32': d.setUint32(addr, parseInt(val.slice(4), 16) >>> 0, true); break;
    case 'pt': { const m = /^\((-?\d+),(-?\d+)\)$/.exec(val); d.setInt16(addr, +m[1], true); d.setInt16(addr + 2, +m[2], true); break; }
    case 'ref': wr32(addr, val === 'null' ? 0 : ref(parseRefName(val))); break;
    case 'cob': wr32(addr, val === 'null' ? 0 : loadAddr('cob', val)); break;
    case 'model': wr32(addr, val === 'null' ? 0 : loadAddr('model', val)); break;
    default: throw new Error('type ' + type);
  }
}

function getField(path, valHint) {
  const { addr, type } = resolve(path);
  const d = dv();
  switch (type) {
    case 'u8': return String(d.getUint8(addr));
    case 'i8': return String(d.getInt8(addr));
    case 'i16': return String(d.getInt16(addr, true));
    case 'u16': return String(d.getUint16(addr, true));
    case 'i32': return String(d.getInt32(addr, true));
    case 'u32': return /^0x/.test(valHint) ? '0x' + d.getUint32(addr, true).toString(16).padStart(8, '0') : String(d.getUint32(addr, true));
    case 'f32': return 'f32:0x' + d.getUint32(addr, true).toString(16).padStart(8, '0');
    case 'pt': return '(' + d.getInt16(addr, true) + ',' + d.getInt16(addr + 2, true) + ')';
    case 'ref': {
      const o = d.getUint32(addr, true);
      if (!o) return 'null';
      const a = deref(o);
      const n = nameOfAddr(a);
      if (n) return n;
      // bind to an allocation of this call
      return 'unbound@' + a;
    }
    case 'cob': { const a = d.getUint32(addr, true); return a ? nameOfLoad('cob', a) : 'null'; }
    case 'model': { const a = d.getUint32(addr, true); return a ? nameOfLoad('model', a) : 'null'; }
    default: throw new Error('type ' + type);
  }
}

function bindRef(path, expected) {
  // when a ref field points to an unnamed allocation and the expected value names an unbound object, bind it
  const { addr, type } = resolve(path);
  if (type !== 'ref' || expected === 'null') return;
  const o = rdu32(addr);
  if (!o) return;
  const a = deref(o);
  const m = /^(\w+)#(\d+)$/.exec(expected);
  if (m && !names.has(expected) && !nameOfAddr(a)) names.set(expected, { addr: a, size: SIZES[m[1]] || 280 });
}

function checkField(path, expected, errs) {
  const { addr, type } = resolve(path);
  if (type === 'buf' || type === 'inl128') {
    let target = addr;
    if (type === 'buf') {
      const r = rdu32(addr);
      if (expected === 'null') { if (r) errs.push(`${path}: want null got a buffer`); return; }
      if (!r) { errs.push(`${path}: null buffer`); return; }
      target = deref(r);
    }
    for (const chunk of expected.replace(/^\[\d+\] /, '').split(' ')) {
      const [o, h] = chunk.split(':');
      const got = Buffer.from(mem.buffer, target + +o * (type === 'inl128' ? 4 : 1), h.length / 2).toString('hex');
      if (got !== h) errs.push(`${path} ${o}: want ${h.slice(0, 80)} got ${got.slice(0, 80)}`);
    }
    return;
  }
  bindRef(path, expected);
  const got = getField(path, expected);
  if (got !== expected) errs.push(`${path}: want ${expected} got ${got}`);
}

// ---------------------------------------------------------------- instance
const wasm = fs.readFileSync(wasmPath);
const imports = {
  env: { memory: mem, __indirect_function_table: table },
  services: {
    SimAlloc: (n) => { const a = alloc(n); callLog.push(['SimAlloc', n]); unnamed.push({ addr: a, size: n }); return a; },
    SimAllocTagged: (tag, n) => {
      let s = '';
      for (let p = tag; u8()[p]; p++) s += String.fromCharCode(u8()[p]);
      const a = alloc(n);
      callLog.push(['SimAllocTagged', s, n]);
      unnamed.push({ addr: a, size: n });
      return a;
    },
    SimRealloc: (p, n) => {
      const a = alloc(n);
      if (p) u8().copyWithin(a, p, p + n);
      callLog.push(['SimRealloc', p, n]);
      unnamed.push({ addr: a, size: n });
      return a;
    },
    RecordSimEvent: (kind, flags, p, n) => {
      const words = [];
      for (let i = 0; i < n; i++) words.push(rd32(p + 4 * i));
      callLog.push(['RecordSimEvent', kind, words]);
    },
    RandomInt: (n) => 0,
    GetCobChecksum: (p) => {
      if (!p) return 0;
      for (const [h, v] of loads.cob) if (v.base === p) return checksums.get(h) | 0;
      throw new Error('GetCobChecksum of an unknown address ' + p);
    },
    SimFree: (p) => { callLog.push(['SimFree', p]); },
    Emit: (p, n) => {
      const words = [];
      for (let i = 0; i < n / 4; i++) words.push(rd32(p + 4 * i));
      callLog.push(['Emit', n, words]);
    },
  },
  map: { GetGroundHeight: (p) => 0, CanPlaceUnitFootprint: () => 1 },
  los_radar: { IsUnitVisibleToPlayer: (a, b) => 1 },
};
let callLog = [];
const checksums = new Map();
for (const l of text) { const m = /^\s+i services\.GetCobChecksum (\S+) = (-?\d+)$/.exec(l); if (m) checksums.set(m[1], +m[2]); }
const inst = new WebAssembly.Instance(new WebAssembly.Module(wasm), imports).exports;
const gl = (n) => inst[n].value;
function setWords() {
  wr32(gl('g_game'), gameAddr);
  wr32(gl('g_simGlobals'), simGlobals);
  wr32(gl('g_blockBase'), BLOCK);
  // Game: units, poolCount, players are all within the Game record
  wr32(gameAddr + 82775, ref(unitPool));
  dv().setUint16(gameAddr + 82769, UNITS, true);
}
inst.__fuel_set(2n ** 62n);

// ---------------------------------------------------------------- replay
let bad = 0;
let total = 0;
const scratch = BLOCK + 0x600000;
function strAt(a, s) {
  const b = Buffer.from(s + '\0');
  b.copy(Buffer.from(mem.buffer, a, b.length));
}
function parseStr(v) {
  return JSON.parse(v.replace(/\\\\/g, '\\\\'));
}
let fuelMax = 0n;
function runCall(c, idx) {
  setWords();
  const f0 = inst.__fuel_get();
  callLog = [];
  unnamed.length = 0;
  const A = {};
  const R = [];
  const W = [];
  const O = [];
  const I = [];
  for (const l of c.lines) {
    const k = l[0];
    const rest = l.slice(2);
    if (k === 'r') R.push(rest);
    else if (k === 'a') A[rest.slice(0, rest.indexOf(' '))] = rest.slice(rest.indexOf(' ') + 1);
    else if (k === 'w') W.push(rest);
    else if (k === 'i') I.push(rest);
    else if (k === 'o') O.push(rest);
  }
  for (const r of R) {
    const sp = r.indexOf(' ');
    setField(r.slice(0, sp), r.slice(sp + 1));
  }
  const snap = new Map();
  const hdrSnap = new Map();
  if (c.slot === 'RunScripts') for (const [n, o] of names) if (n.startsWith('CobScript#')) hdrSnap.set(n, Buffer.from(Buffer.from(mem.buffer, o.addr, 1348)));
  if (c.slot === 'RunScripts') for (const [n, o] of names) if (n.startsWith('CobScript#')) {
    const take = (f, len) => { const r = rdu32(o.addr + f); return r ? Buffer.from(Buffer.from(mem.buffer, deref(r), len)) : null; };
    snap.set(n, [take(16, 64), take(20, 1344), rdu32(o.addr + 16), rdu32(o.addr + 20)]);
  }
  const loadSnap = Buffer.from(Buffer.from(mem.buffer, 269484032, loadTop - 269484032));
  const errs = [];
  const ptrArg = (v) => (v === 'null' ? 0 : obj(v));
  let result;
  const outs = {};
  switch (c.slot) {
    case 'RunScripts': result = inst.RunScripts(ptrArg(A.script), +A.elapsed); break;
    case 'NewUnitScript': result = inst.NewUnitScript(ptrArg(A.unit)); break;
    case 'SetCob': result = inst.SetCob(ptrArg(A.script), loadAddr('cob', A.data)); break;
    case 'SetObjectState': result = inst.SetObjectState(ptrArg(A.script), ptrArg(A.state)); break;
    case 'CreatePlayerObjectState': {
      const r = inst.CreatePlayerObjectState(loadAddr('model', A.model), loadAddr('cob', A.data), ptrArg(A.owner));
      result = r;
      break;
    }
    case 'FindScript': { strAt(scratch, parseStr(A.name)); result = inst.FindScript(ptrArg(A.script), scratch); break; }
    case 'QueryScript': {
      strAt(scratch, parseStr(A.name));
      const ps = [];
      for (let i = 0; i < 4; i++) {
        const v = A['arg' + i];
        if (v === 'null') ps.push(0);
        else { const p = scratch + 64 + 16 * i; wr32(p, +/\((-?\d+)\)/.exec(v)[1]); ps.push(p); }
      }
      result = inst.QueryScript(ptrArg(A.script), scratch, ...ps);
      for (let i = 0; i < 4; i++) if (ps[i]) outs['arg' + i] = '(' + rd32(ps[i]) + ')';
      break;
    }
    case 'GetPieceOffset': case 'GetPiecePosition': case 'GetPieceAngles': {
      const out = scratch + 256;
      wr32(out, 0x7777); wr32(out + 4, 0x7777); wr32(out + 8, 0x7777);
      inst[c.slot](ptrArg(A.unit), +A.piece, out);
      const d = dv();
      outs.result = c.slot === 'GetPieceAngles'
        ? `(${d.getInt16(out, true)},${d.getUint16(out + 2, true)},${d.getInt16(out + 4, true)})`
        : `(${rd32(out)},${rd32(out + 4)},${rd32(out + 8)})`;
      break;
    }
    case 'FreeObjectState': result = inst.FreeObjectState(ptrArg(A.state)); break;
    case 'Apply': {
      const ev = scratch + 512;
      zero(ev, 80);
      wr32(ev, +A['event.kind']);
      wr32(ev + 4, A['event.unit'] === 'null' ? 0 : ref(ptrArg(A['event.unit'])));
      if ('event.form' in A) {
        wr32(ev + 8, +A['event.form']);
        wr32(ev + 12, +A['event.index']);
        const nm = parseStr(A['event.name']);
        Buffer.from(nm).copy(Buffer.from(mem.buffer, ev + 16, 32));
        wr32(ev + 48, A['event.callback'] === 'null' ? 0 : 1);
        wr32(ev + 52, +A['event.update']);
        wr32(ev + 56, +A['event.count']);
        for (let i = 0; i < 4; i++) wr32(ev + 60 + 4 * i, +A['event.args' + i]);
      }
      result = inst.Apply(ev, +A.size);
      break;
    }
    default: throw new Error('slot ' + c.slot);
  }
  for (const [n] of snap) {
    const o = names.get(n).addr;
    const now = Buffer.from(mem.buffer, o, 1348);
    const pre = hdrSnap.get(n);
    const d = [];
    for (let k = 0; k < 28; k++) if (now[k] !== pre[k]) d.push(k);
    if (d.length) errs.push(n + ' header bytes changed at ' + d);
  }
  for (const [n, [st, pc, sp, pp]] of snap) {
    const o = names.get(n).addr;
    if (rdu32(o + 16) !== sp || rdu32(o + 20) !== pp) errs.push(n + ': statics/pieces ref changed');
    const now = (f, len) => (rdu32(o + f) ? Buffer.from(mem.buffer, deref(rdu32(o + f)), len) : null);
    if (st && W.every((w) => !w.includes(n + '.statics')) && !now(16, 64).equals(st)) errs.push(n + ': statics bytes changed');
    if (pc && W.every((w) => !w.includes(n + '.pieces')) && !now(20, 1344).equals(pc)) errs.push(n + ': pieces bytes changed (no w line)');
  }
  { const now = Buffer.from(mem.buffer, 269484032, loadSnap.length); for (let k = 0; k < now.length; k++) if (now[k] !== loadSnap[k]) { errs.push('load data written at +' + k); break; } }
  // results
  for (const o of O) {
    const sp = o.indexOf(' ');
    const name = o.slice(0, sp), val = o.slice(sp + 1);
    if (name === 'result') {
      let got;
      if (outs.result !== undefined) got = outs.result;
      else if (typeof result === 'number') {
        if (/^[A-Z]\w+#\d+$/.test(val)) {
          if (!names.has(val)) names.set(val, { addr: result, size: SIZES[val.split('#')[0]] || 280 });
          got = nameOfAddr(result);
        } else got = String(result);
      }
      if (got !== val) errs.push(`result: want ${val} got ${got}`);
    } else if (name in outs) {
      if (outs[name] !== val) errs.push(`${name}: want ${val} got ${outs[name]}`);
    }
  }
  // imports
  const expectedImports = I.map((s) => s.split(' ')[0]);
  const gotImports = callLog.filter((x) => x[0] !== 'Emit' && x[0] !== 'RecordSimEvent');
  const publishes = callLog.filter((x) => x[0] === 'Emit');
  const wantPub = I.filter((s) => s.startsWith('services.SchedPublish'));
  const wantAlloc = I.filter((s) => !s.startsWith('services.SchedPublish') && !s.startsWith('services.GetCobChecksum'));
  if (wantAlloc.length !== gotImports.length) errs.push(`imports: want ${wantAlloc.length} got ${gotImports.length} ${JSON.stringify(gotImports)}`);
  else {
    wantAlloc.forEach((s, k) => {
      const g = gotImports[k];
      const m = /^services\.(\w+)(?: "(.*)")? ?(\d+)?/.exec(s);
      if (m[1] !== g[0]) errs.push(`import ${k}: want ${m[1]} got ${g[0]}`);
      else if (m[1] === 'SimRealloc') {
        const mr = /^services\.SimRealloc (\S+) (\d+)/.exec(s);
        if (+mr[2] !== g[2]) errs.push(`SimRealloc size ${mr[2]} vs ${g[2]}`);
        if ((mr[1] === 'null') !== (g[1] === 0)) errs.push(`SimRealloc old ${mr[1]} vs ${g[1]}`);
      }
      else if (m[1] === 'SimAlloc' && +m[3] !== g[1]) errs.push(`SimAlloc size ${m[3]} vs ${g[1]}`);
      else if (m[1] === 'SimAllocTagged' && (m[2] !== g[1] || +m[3] !== g[2])) errs.push(`SimAllocTagged ${s} vs ${g}`);
      // name the results
      const mm = / = (\S+)$/.exec(s);
      
    });
  }
  // name allocation results by order
  {
    let ui = 0;
    for (const s of wantAlloc) {
      if (/^services\.Sim(Alloc|Realloc)/.test(s)) {
        const mm = / = (\S+)$/.exec(s);
        const u = unnamed[ui++];
        if (mm && u && /^[A-Z]\w+#\d+$/.test(mm[1]) && !names.has(mm[1])) names.set(mm[1], { addr: u.addr, size: u.size });
      }
    }
  }
  if (wantPub.length !== publishes.length) errs.push(`publishes: want ${wantPub.length} got ${publishes.length} ${JSON.stringify(publishes)}`);
  else wantPub.forEach((s, k) => { const sz = +s.split(' ')[2]; if (sz !== publishes[k][1]) errs.push(`publish size ${sz} vs ${publishes[k][1]}`); else if (VERBOSE) console.log('  publish', JSON.stringify(publishes[k])); });
  // writes
  for (const w of W) {
    const sp = w.indexOf(' ');
    const path = w.slice(0, sp), val = w.slice(sp + 1);
    checkField(path, val, errs);
  }
  // keep in step with the recording: set the recorded values
  for (const w of W) {
    const sp = w.indexOf(' ');
    try { setField(w.slice(0, sp), w.slice(sp + 1)); } catch (e) { /* ignore */ }
  }
  { const used = f0 - inst.__fuel_get(); if (used > fuelMax) fuelMax = used; }
  total++;
  if (errs.length) {
    bad++;
    console.log(`call ${idx} ${c.tick} ${c.slot}: ${errs.length} differences`);
    for (const e of errs.slice(0, 12)) console.log('   ' + e);
  } else if (VERBOSE) console.log(`call ${idx} ${c.tick} ${c.slot}: ok`);
}
function zero(a, n) { u8().fill(0, a, a + n); }

calls.forEach((c, i) => {
  try { runCall(c, i); } catch (e) { bad++; total++; console.log(`call ${i} ${c.tick} ${c.slot}: ERROR ${e.stack.split('\n').slice(0, 3).join(' | ')}`); }
});
if (flags.includes('--smoke')) smoke();
console.log(`${recPath.split('/').pop()}: ${total - bad}/${total} calls equal, most fuel of a call ${fuelMax}`);
function smoke() {
  const STACK_TOP = 594608;
  const lo = STACK_TOP - 4096;
  const mark = () => u8().fill(0xaa, lo, STACK_TOP);
  const depth = () => { let a = lo; while (a < STACK_TOP && u8()[a] === 0xaa) a++; return STACK_TOP - a; };
  let worst = 0;
  setWords();
  const out = scratch + 1024;
  for (const [n, o] of names) {
    if (!n.startsWith('Unit#')) continue;
    const st = rdu32(o.addr + 158);
    if (!st) continue;
    const t = (what, f) => { mark(); callLog = []; f(); worst = Math.max(worst, depth()); console.log(`smoke ${n} ${what}: stack ${depth()}`); };
    t('PoseUnitModel', () => inst.PoseUnitModel(o.addr));
    t('GetSweetSpot', () => { inst.GetSweetSpot(o.addr, out); console.log('   ', rd32(out), rd32(out + 4), rd32(out + 8)); });
    t('GetNano', () => { inst.GetNanoPiecePosition(o.addr, out); console.log('   ', rd32(out), rd32(out + 4), rd32(out + 8)); });
    t('GetAim', () => { inst.GetAimFromPosition(o.addr, out, 0); });
    const cnt = rd32(deref(st));
    inst.PoseUnitModel(o.addr);
    let badp = 0;
    for (let p = 0; p < cnt; p++) {
      inst.GetPieceOffset(o.addr, p, out);
      const m = deref(st) + 34 + 54 * p;
      const off3 = [rd32(m + 22), rd32(m + 26), -rd32(m + 30) | 0];
      const got = [rd32(out), rd32(out + 4), rd32(out + 8)];
      if (off3.some((v, k) => v !== got[k])) { badp++; console.log('   piece', p, 'posed', off3, 'offset rule', got); }
    }
    console.log(`smoke ${n}: ${cnt} pieces, ${badp} differ between the pose and the offset rule`);
    t('Apply DETACH', () => {
      const ev = scratch + 512; zero(ev, 80); wr32(ev, 417); wr32(ev + 4, ref(o.addr)); wr32(ev + 8, 1); wr32(ev + 12, 1);
      console.log('   outcome', inst.Apply(ev, 16));
    });
  }
  console.log('smoke stack worst', worst);
}
process.exit(bad ? 1 : 0);
