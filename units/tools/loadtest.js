// A local test of the load slots against the recording `orders-guard-reclaim`: the start state is the recording's `r` lines, the
// imports answer as the recording's `i` lines do (and are checked against them, in order), the files are made from the
// recording's own results, and the block the module leaves is compared with the recording's `w` lines.
// usage: node tools/loadtest.js module.wasm /data/tests/replay/units/orders-guard-reclaim.txt
'use strict';
const fs = require('fs');
const [wasmPath, recPath] = process.argv.slice(2);
const L = JSON.parse(fs.readFileSync('/data/layout.json'));
const R = L.records;
const lines = fs.readFileSync(recPath, 'latin1').split('\n');

const BLOCK = 1048576, PAGES = 6426;
const mem = new WebAssembly.Memory({ initial: PAGES, maximum: PAGES });
const table = new WebAssembly.Table({ initial: 560, element: 'anyfunc' });
const u8 = new Uint8Array(mem.buffer);
const dv = new DataView(mem.buffer);

// ---- the layout
function fld(rec, name) {
  const r = R[rec];
  let f = r.fields.find(x => x.name === name);
  if (f) return { off: f.offset, size: f.size, type: f.type, f };
  const m = /^(.*?)(\d+)$/.exec(name);
  if (m) {
    const b = r.fields.find(x => x.name === m[1]);
    if (b) {
      const n = parseInt(m[2]);
      const es = /\[(\d+)\]/.exec(b.type);
      const cnt = es ? parseInt(es[1]) : 1;
      const sz = b.size / cnt;
      return { off: b.offset + n * sz, size: sz, type: b.type, f: b };
    }
  }
  throw new Error('no field ' + rec + '.' + name);
}
const GAME = 0x1000, GSIZE = R.Game.size;
const SIM = (GAME + GSIZE + 0x100) & ~0xf;
const DEFS = (SIM + R.SimGlobals.size + 0x100) & ~0xf;
const gaddr = BLOCK + GAME, saddr = BLOCK + SIM;
let bump = BLOCK + 0x400000; // the block allocator
function simAlloc(n) { const p = bump; bump += (n + 15) & ~15; return p; }
let loadBump = 269484032 + 200;
function loadAlloc(n) { const p = loadBump; loadBump += (n + 7) & ~7; return p; }

function parseVal(s) {
  s = s.trim();
  if (s === 'null') return { k: 'null' };
  if (s[0] === '"') {
    let o = '';
    for (let i = 1; i < s.length - 1; i++) {
      if (s[i] === '\\') { i++; o += s[i] === 'n' ? '\n' : s[i]; } else o += s[i];
    }
    return { k: 's', v: o };
  }
  let m = /^f32:0x([0-9a-f]+)$/.exec(s); if (m) return { k: 'f', v: parseInt(m[1], 16) };
  m = /^0x([0-9a-f]+)$/.exec(s); if (m) return { k: 'n', v: parseInt(m[1], 16) | 0 };
  m = /^-?\d+$/.exec(s); if (m) return { k: 'n', v: parseInt(s) };
  m = /^\((-?\d+),(-?\d+)\)$/.exec(s); if (m) return { k: 'p', v: [parseInt(m[1]), parseInt(m[2])] };
  m = /^(weapondef|UnitTypeSet|alloc|Unit|Player|UnitDef|MovementClass)#(\d+|\?)$/.exec(s); if (m) return { k: 'o', t: m[1], v: m[2] };
  m = /^\[(\d+)\] (\d+):([0-9a-f]*)$/.exec(s); if (m) return { k: 'a', n: parseInt(m[1]), v: m[3] };
  return { k: '?', v: s };
}
function recAddr(rec, idx) {
  switch (rec) {
    case 'UnitDef': return BLOCK + DEFS + 585 * idx;
    case 'MovementClass': return saddr + 676 + 16 * idx;
    case 'Player': return gaddr + 7011 + 331 * idx;
    case 'Game': return gaddr;
    case 'Unit': return BLOCK + dv.getUint32(gaddr + 82775, true) + 280 * idx;
    default: throw new Error('rec ' + rec);
  }
}
function setField(rec, idx, name, val) {
  const f = fld(rec, name);
  const a = recAddr(rec, idx) + f.off;
  if (val.k === 's') { for (let i = 0; i < f.size; i++) u8[a + i] = 0; for (let i = 0; i < val.v.length && i < f.size - 1; i++) u8[a + i] = val.v.charCodeAt(i); return; }
  if (val.k === 'null') { for (let i = 0; i < f.size; i++) u8[a + i] = 0; return; }
  if (val.k === 'n' || val.k === 'f') {
    const sz = f.size || (f.f.bit_width ? 4 : 4);
    if (f.f.bit_width !== undefined) throw new Error('bitfield ' + name);
    if (sz === 1) dv.setUint8(a, val.v & 255); else if (sz === 2) dv.setUint16(a, val.v & 65535, true); else dv.setUint32(a, val.v >>> 0, true);
    return;
  }
  throw new Error('cannot set ' + rec + '.' + name + ' ' + JSON.stringify(val));
}

// ---- the recording's call
function section(name) {
  const start = lines.findIndex(l => l === 'call 0 ' + name);
  let end = lines.findIndex((l, i) => i > start && l.startsWith('call '));
  if (end < 0) end = lines.length;
  return lines.slice(start + 1, end);
}
const ltCall = section('LoadUnitTypes');
const rLines = [], iLines = [], wLines = [];
for (const l of ltCall) {
  if (l.startsWith('  r ')) rLines.push(l.slice(4));
  else if (l.startsWith('  i ')) iLines.push(l.slice(4));
  else if (l.startsWith('  w ')) wLines.push(l.slice(4));
}
function split1(l) { const i = l.indexOf(' '); return [l.slice(0, i), l.slice(i + 1)]; }
// the start state
dv.setInt32(gaddr + fld('Game', 'defs').off, DEFS, true);
for (const l of rLines) {
  const [nm, v] = split1(l);
  const m = /^(\w+?)(?:#(\d+))?\.(\w+)$/.exec(nm);
  const val = parseVal(v);
  if (m[1] === 'Game') setField('Game', 0, m[3], val);
  else setField(m[1], m[2] | 0, m[3], val);
}
const defCount = dv.getInt32(gaddr + fld('Game', 'unitDefCount').off, true);
console.log('start: unitDefCount', defCount);
// weapon definitions: weapondef#K is the block address of Game.weapons[K] (277 bytes each)
const WD = gaddr + 11507, WSZ = 277;
// ---- the types the recording ends with, by the final names: gather the inputs of each type from the `i` lines
const names0 = [];
for (let i = 0; i < defCount; i++) names0.push(readStr(BLOCK + DEFS + 585 * i + 32, 32));
function readStr(a, max) { let s = ''; for (let i = 0; i < max && u8[a + i]; i++) s += String.fromCharCode(u8[a + i]); return s; }
const sorted = names0.slice(1).sort((a, b) => { const x = a.toLowerCase(), y = b.toLowerCase(); return x < y ? -1 : x > y ? 1 : 0; });
// expected final values, by type (index after the sort)
const W = {}; // `UnitDef#N.field` -> value text
for (const l of wLines) { const [nm, v] = split1(l); W[nm] = v; }
// the i lines, by type: the segments end at each scripts.LoadScript
const segs = []; { let cur = []; let first = true;
  for (const l of iLines) {
    if (first && l.startsWith('services.SimAllocTagged "MODEL PTRS"')) { first = false; continue; }
    cur.push(l);
    if (l.startsWith('scripts.LoadScript')) { segs.push(cur); cur = []; }
  }
  var tail = cur; }
console.log('types in the i lines:', segs.length, 'tail imports:', tail.length);

// ---- the files
const files = new Map();
function putFile(path, text) { files.set(path.toLowerCase(), Buffer.isBuffer(text) ? text : Buffer.from(text, 'latin1')); }
function modelBytes(h) {
  const b = Buffer.alloc(64); // one node, one vertex at 52
  b.writeInt32LE(0, 0); b.writeInt32LE(1, 4); b.writeInt32LE(0, 8); b.writeInt32LE(-1, 12);
  b.writeInt32LE(52, 36); b.writeInt32LE(0, 40);
  b.writeInt32LE(5, 52); b.writeInt32LE(h, 56); b.writeInt32LE(7, 60);
  return b;
}
function fixed(v) { return ((v | 0) + 0.5) / 65536; }
function f32of(bits) { const b = Buffer.alloc(4); b.writeUInt32LE(bits >>> 0); return b.readFloatLE(0); }
// the FBI keys of the table of tools/gen_fbi.py
const T = [];
{
  const t = fs.readFileSync(__dirname + '/gen_fbi.py', 'utf8');
  const m = /^T = \[([\s\S]*?)^\]/m.exec(t);
  for (const x of m[1].matchAll(/\('(.)', (\d+)(?: \| (\d) << 8)?, '(\w+)'\)/g)) T.push({ k: x[1], off: parseInt(x[2]), key: x[4] });
}
const F1 = [['init_cloaked', 4], ['downloadable', 5], ['builder', 6], ['zbuffer', 7], ['stealth', 8], ['isairbase', 9], ['istargetingupgrade', 10], ['canfly', 11], ['canhover', 12], ['teleporter', 13], ['hidedamage', 14], ['shootme', 15], ['armoredstate', 17], ['activatewhenbuilt', 18], ['floater', 19], ['upright', 20], ['amphibious', 21], ['isfeature', 24], ['noshadow', 25], ['immunetoparalyzer', 26], ['hoverattack', 27], ['kamikaze', 28], ['antiweapons', 29], ['digger', 30]];
const F2 = [['mobilestandorders', 0], ['firestandorders', 1], ['onoffable', 2], ['canstop', 3], ['canattack', 4], ['canguard', 5], ['canpatrol', 6], ['canmove', 7], ['canload', 8], ['canreclamate', 9], ['canresurrect', 11], ['cancapture', 12], ['candgun', 14], ['norestrict', 15], ['showplayername', 17], ['commander', 18], ['cantbetransported', 19]];
const defFields = Object.fromEntries(R.UnitDef.fields.map(f => [f.offset + ':' + f.size, f.name]));
function wnum(idx, name) { const v = W['UnitDef#' + idx + '.' + name]; if (v === undefined) return undefined; const p = parseVal(v); return p.v; }
const offName = {};
for (const f of R.UnitDef.fields) if (f.size && !f.bit_width) offName[f.offset + ':' + f.size] = offName[f.offset + ':' + f.size] || f.name;

const wnames = {}; // wire names used in the recording for each offset
for (const t of T) {
  const cand = R.UnitDef.fields.filter(f => f.offset === t.off && !f.bit_width);
  t.names = cand.map(f => f.name);
}
// the sound categories and the weapon definitions used
const soundNames = [];
for (let i = 0; i < 60; i++) soundNames.push('SND' + i);
let expectCat = new Map(); // per type: the number of new masks
const typeInputs = [];
for (let idx = 1; idx < defCount; idx++) {
  const name = sorted[idx - 1];
  const seg = segs[idx - 1];
  const fbi = ['[UNITINFO]', '{', '\t// c1; x=1;', '\t/* c2; x=1;\n weapon1=BAD; */ /**/ /*/ */'];
  const add = (k, v) => fbi.push('\t' + k + '=' + v + ';');
  add('unitname', name);
  const wget = n => wnum(idx, n);
  const wtext = n => { const v = W['UnitDef#' + idx + '.' + n]; return v === undefined ? undefined : parseVal(v).v; };
  const nm = wtext('name'); if (nm !== undefined) add('name', nm);
  const ds = wtext('description'); if (ds !== undefined) add('description', ds);
  const ob = wtext('objectname'); if (ob !== undefined) add('objectname', ob);
  // the table
  for (const t of T) {
    if (t.k === 'F' || t.k === 'G' || t.k === 'S') continue;
    let val;
    for (const n of t.names) { if (W['UnitDef#' + idx + '.' + n] !== undefined) { val = parseVal(W['UnitDef#' + idx + '.' + n]); break; } }
    if (val === undefined) continue;
    if (t.k === 'f' || t.k === 'd') add(t.key, f32of(val.v));
    else if (t.k === 'x' || t.k === 'b' || t.k === 'm') add(t.key, fixed(val.v));
    else if (t.k === 'c') add(t.key, f32of(val.v));
    else add(t.key, val.v);
  }
  // the flags
  const f1 = wnum(idx, 'flags1') >>> 0, f2 = wnum(idx, 'flags2') >>> 0;
  add('standingmoveorder', f1 & 3); add('standingfireorder', (f1 >> 2) & 3);
  for (const [k, b] of F1) add(k, (f1 >>> b) & 1);
  for (const [k, b] of F2) add(k, (f2 >>> b) & 1);
  add('selfdestructcountdown', (f2 >>> 20) & 7);
  // the imports of the type
  const w = [];
  let cats = 0, yard = null;
  for (const l of seg) {
    let m;
    if ((m = /^orders\.MissionTypeFromName "(.*)" = (\d+)$/.exec(l))) { if (m[1] !== '') add('defaultmissiontype', m[1]); }
    else if ((m = /^features\.FindOrLoadFeatureType "(.*)" = (\d+)$/.exec(l))) add('corpse', m[1]);
    else if ((m = /^weapons\.FindWeaponByName "(.*)" =/.exec(l))) w.push(m[1]);
    else if (/CATEGORY MASK/.test(l)) cats++;
    else if ((m = /^services\.SimAllocTagged "BUILDING YARD" (\d+)/.exec(l))) yard = parseInt(m[1]);
  }
  const wk = ['weapon1', 'weapon2', 'weapon3', 'explodeas', 'selfdestructas'];
  w.forEach((t, i) => { if (t !== '') add(wk[i], t); });
  // the category text: `cats` new words (the type that meets `none` and ALL first has them as the first and last masks)
  const words = [];
  const ncat = idx === 1 ? 0 : cats;
  for (let i = 0; i < ncat; i++) words.push('K' + idx + 'W' + i);
  if (idx !== 1) words.push('ALL');
  typeInputs.push({ idx, name, cats, words });
  if (idx === 1) { words.length = 0; for (let i = 0; i < cats - 2; i++) words.push('N' + i); }
  add('category', words.join(' '));
  { const sc = wget('soundcategory'); if (sc !== undefined && sc >= 0 && sc < 60) add('soundcategory', 'SND' + sc); else if (sc !== undefined) add('soundcategory', sc); }
  { const mc = W['UnitDef#' + idx + '.movementclass']; if (mc) { const m = /MovementClass#(\d+)/.exec(mc); add('movementclass', 'CL' + m[1]); } else { for (const [k, key] of [['maxwaterdepth', 'maxwaterdepth'], ['minwaterdepth', 'minwaterdepth'], ['maxslope', 'maxslope'], ['maxwaterslope', 'maxwaterslope']]) { const v = wget(k); if (v !== undefined) add(key, v); } } }
  const fx = wget('footprintx'), fz = wget('footprintz');
  const mobile = wget('mobile');
  if (fx !== undefined) {
    const p = parseVal(W['UnitDef#' + idx + '.origin'] || '(0,0)').v;
    add('footprintx', p[0]); add('footprintz', p[1]);
  }
  if (yard !== null) {
    const yv = W['UnitDef#' + idx + '.yardmap'];
    const hex = yv ? parseVal(yv).v : '2f'.repeat(yard);
    const inv = { 0: '.', 0x6f: 'f', 0x2f: 'o', 0x2d: 'c', 0x2b: 'O', 0x37: 'w', 0x35: 'C', 0x29: 'y', 0x31: 'Y', 0x8f: 'G' };
    const p = parseVal(W['UnitDef#' + idx + '.origin'] || '(1,1)').v;
    let t = '';
    for (let i = 0; i < yard; i++) { t += inv[parseInt(hex.substr(2 * i, 2), 16)]; if ((i + 1) % p[0] === 0) t += ' '; }
    add('yardmap', t);
  }
  fbi.splice(5, 0, '\t// tail comment');
  fbi.push('}');
  { const pc = wget('buildMenuPageCount'); if (pc !== undefined) for (let n = 1; n < pc; n++) putFile('guis\\' + name + n + '.GUI', 'x'); }
  putFile('units\\' + name + '.FBI', fbi.join('\n') + '\n');
  const h = wget('modelMaxY');
  putFile('objects3d\\' + (ob || name) + '.3DO', modelBytes(h === undefined ? 0 : h));
}
// moveinfo, sound, sidedata
{
  const o = [];
  for (let k = 0; k < 32; k++) {
    if (W['MovementClass#' + k + '.footprintX'] === undefined) continue;
    const g = n => { const v = W['MovementClass#' + k + '.' + n]; return v === undefined ? undefined : parseVal(v).v; };
    o.push('[CLASS' + k + ']', '{', '\tName=CL' + k + ';');
    for (const [n, key] of [['footprintX', 'FootPrintX'], ['footprintZ', 'FootPrintZ'], ['maxWaterDepth', 'MaxWaterDepth'], ['minWaterDepth', 'MinWaterDepth'], ['maxSlope', 'MaxSlope'], ['badSlope', 'BadSlope'], ['maxWaterSlope', 'MaxWaterSlope'], ['badWaterSlope', 'BadWaterSlope']]) { const v = g(n); if (v !== undefined) o.push('\t' + key + '=' + v + ';'); }
    o.push('}');
  }
  putFile('gamedata\\moveinfo.TDF', o.join('\n') + '\n');
}
putFile('gamedata\\sound.TDF', soundNames.map(n => '[' + n + ']\n{\n}\n').join(''));
{
  // CANBUILD sections from the recorded ids (the first call's lists)
  const out = ['[CANBUILD]', '{'];
  for (let idx = 1; idx < defCount; idx++) {
    const v = W['UnitDef#' + idx + '.ids'];
    if (!v) continue;
    const p = parseVal(v);
    const ids = []; for (let i = 0; i < p.n; i++) ids.push(parseInt(p.v.slice(4 * i + 2, 4 * i + 4) + p.v.slice(4 * i, 4 * i + 2), 16));
    out.push('\t[' + sorted[idx - 1] + ']', '\t{');
    ids.slice(0, parseInt(W['UnitDef#' + idx + '.count'])).forEach((id, k) => out.push('\t\tcanbuild' + (k + 1) + '=' + sorted[id - 1] + ';'));
    out.push('\t}');
  }
  out.push('}');
  putFile('gamedata\\sidedata.TDF', out.join('\n') + '\n');
}

// ---- the imports
const expectI = iLines.slice();
let ei = 0;
let nAlloc = 0;
const allocNames = [];
let errors = 0;
function fail(m) { errors++; if (errors < 40) console.log('MISMATCH', m); }
function cstr(a) { let s = ''; while (u8[a]) s += String.fromCharCode(u8[a++]); return s; }
function nextI(prefix, argText) {
  const l = expectI[ei++];
  if (l === undefined) { fail('extra import ' + prefix + ' ' + argText); return null; }
  const want = prefix + (argText === '' ? '' : ' ' + argText);
  if (!l.startsWith(want)) { fail('import ' + ei + ': recorded `' + l + '` got `' + want + '`'); return null; }
  return l.slice(want.length).replace(/^ = /, '');
}
const hooks = { ff: () => -1, fn: () => -1, fc: () => 0 };
const importObj = {
  env: { memory: mem, __indirect_function_table: table },
  services: {
    SimAllocTagged: (tag, n) => { const t = cstr(tag); const r = nextI('services.SimAllocTagged', JSON.stringify(t) + ' ' + n); const p = simAlloc(n); u8.fill(0, p, p + n); return p; },
    LoadAlloc: n => { const p = loadAlloc(n); u8.fill(0, p, p + n); return p; },
    SimAlloc: n => { throw new Error('SimAlloc'); }, SimFree: () => { }, RandomInt: () => 0, SchedPassDeliver: () => { }, RecordSimEvent: () => { },
    GetSlotDpid: () => 0, FindSlotByDpid: () => 0, Emit: () => { },
  },
  files: {
    LengthByName: p => { const f = files.get(cstr(p).toLowerCase()); return f ? f.length : 0; },
    ReadAt: (p, buf, from, n) => { const f = files.get(cstr(p).toLowerCase()); if (!f) return 0; f.copy(u8, buf, from, from + n); return buf; },
    FindFirst: (...a) => hooks.ff(...a), FindNext: (...a) => hooks.fn(...a), FindClose: (...a) => hooks.fc(...a),
  },
  orders: {
    MissionTypeFromName: t => { const r = nextI('orders.MissionTypeFromName', JSON.stringify(cstr(t))); return r === null ? 0 : parseInt(r); },
    RunOrders() { }, RunSecondaryOrders() { }, GetOrderFlags: () => 0,
  },
  features: {
    FindOrLoadFeatureType: t => { const r = nextI('features.FindOrLoadFeatureType', JSON.stringify(cstr(t))); return r === null ? 0 : parseInt(r); }, Place: () => 0,
  },
  weapons: {
    FindWeaponByName: t => { const r = nextI('weapons.FindWeaponByName', JSON.stringify(cstr(t))); if (r === null) return 0; const m = /^weapondef#(\d+)$/.exec(r); if (!m) return 0; const nx = expectI[ei]; if (nx && nx.startsWith('o weapondef')) ei++; return WD + WSZ * parseInt(m[1]); },
    UpdateUnitWeapons() { },
  },
  scripts: {
    LoadScript: (ty, p) => { const idx = (ty - (BLOCK + DEFS)) / 585; const r = nextI('scripts.LoadScript', 'UnitDef#' + idx + ' ' + JSON.stringify(cstr(p))); return 1; },
    QueryScript: () => 0, CreateObjectState: () => 0, FreeObjectState() { }, NewUnitScript() { }, SetCob() { }, CreatePlayerObjectState: () => 0, SetObjectState() { }, RunScripts() { }, DeleteScript() { },
  },
  mission: { GetGameType: () => { nextI('mission.GetGameType', ''); return 2; }, GetMissionParams() { } },
  los_radar: { GetMapCell: () => 0 }, map: { GetGroundHeight: () => 0 }, movement: { UpdateMotion() { } },
  economy: { UpdateMetalExtraction() { }, RequestGranted: () => 1 },
  network: { SendNewUnit() { }, SendBuilderLink() { }, SendUnitKilled() { }, SendAttach() { }, SendOwnershipTransfer() { }, SendActivateFlags() { }, SendUnitStates() { } },
};
const mod = new WebAssembly.Module(fs.readFileSync(wasmPath));
const inst = new WebAssembly.Instance(mod, importObj);
const ex = inst.exports;
function dataWord(name, v) { const a = ex[name].value; dv.setUint32(a, v, true); }
dataWord('g_game', gaddr); dataWord('g_simGlobals', saddr); dataWord('g_blockBase', BLOCK);
ex.__fuel_set(BigInt(2147483647));
const t0 = Date.now();
ex.InitUnitCategories();
ex.LoadUnitTypes();
console.log('LoadUnitTypes ran in', Date.now() - t0, 'ms; fuel used', 2147483647n - ex.__fuel_get(), '; imports consumed', ei, 'of', expectI.length);

// ---- compare
const MASKS = new Map();
let checked = 0, bad = 0;
function same(nm, v) {
  const m = /^(\w+?)(?:#(\d+))?\.(\w+)$/.exec(nm);
  const rec = m[1], idx = m[2] | 0, name = m[3];
  const val = parseVal(v);
  if (rec !== 'UnitDef' && rec !== 'MovementClass' && rec !== 'Game' && rec !== 'Unit' && rec !== 'Player') return;
  const f = fld(rec, name);
  const a = recAddr(rec, idx) + f.off;
  let got;
  const rd = sz => sz === 1 ? dv.getUint8(a) : sz === 2 ? dv.getUint16(a, true) : dv.getUint32(a, true);
  let ok = true, gs = '';
  if (val.k === 's') { gs = JSON.stringify(readStr(a, f.size)); ok = readStr(a, f.size) === val.v; }
  else if (val.k === 'n' || val.k === 'f') {
    if (f.f.bit_width !== undefined) return;
    const sz = f.size; const g = rd(sz); gs = String(g);
    const w = sz === 1 ? val.v & 255 : sz === 2 ? val.v & 65535 : val.v >>> 0;
    ok = g === w;
  } else if (val.k === 'p') { gs = dv.getInt16(a, true) + ',' + dv.getInt16(a + 2, true); ok = dv.getInt16(a, true) === val.v[0] && dv.getInt16(a + 2, true) === val.v[1]; }
  else if (val.k === 'o' && (val.t === 'Unit' || val.t === 'Player' || val.t === 'UnitDef')) {
    const g = dv.getUint32(a, true); gs = String(g);
    const exp = val.t === 'Unit' ? dv.getUint32(gaddr + 82775, true) + 280 * parseInt(val.v) : val.t === 'Player' ? GAME + 7011 + 331 * parseInt(val.v) : DEFS + 585 * parseInt(val.v);
    ok = g === exp;
  }
  else if (val.k === 'o' && val.t === 'weapondef') { const g = dv.getUint32(a, true); gs = String(g); const exp = (val.v === '0' ? gaddr + 11507 : WD + WSZ * parseInt(val.v)) - BLOCK; ok = g === exp; }
  else if (val.k === 'a') {
    const p = dv.getUint32(a, true); let s = ''; for (let i = 0; i < val.v.length / 2; i++) s += u8[BLOCK + p + i].toString(16).padStart(2, '0'); gs = s; ok = s === val.v;
  } else return;
  checked++;
  if (!ok) { bad++; if (bad < 60) console.log('DIFF', nm, 'recorded', v, 'got', gs); }
}
for (const l of wLines) { const [nm, v] = split1(l); try { same(nm, v); } catch (e) { console.log('ERR', nm, e.message); } }
console.log('compared', checked, 'fields,', bad, 'differ;', errors, 'import mismatches');

// ---- the other calls
function runCall(name, run) {
  const sec = section(name);
  const rs = sec.filter(l => l.startsWith('  r ')).map(l => l.slice(4));
  const is = sec.filter(l => l.startsWith('  i ')).map(l => l.slice(4));
  const ws = sec.filter(l => l.startsWith('  w ')).map(l => l.slice(4));
  for (const l of rs) { const [nm, v] = split1(l); const m = /^(\w+?)(?:#(\d+))?\.(\w+)$/.exec(nm); try { setField(m[1], m[2] | 0, m[3], parseVal(v)); } catch (e) { console.log('start', nm, e.message); } }
  expectI.length = 0; ei = 0; for (const l of is) expectI.push(l);
  run();
  console.log(name, ': imports consumed', ei, 'of', expectI.length);
  checked = 0; bad = 0;
  for (const l of ws) { const [nm, v] = split1(l); try { same(nm, v); } catch (e) { console.log('ERR', nm, e.message); } }
  console.log(name, ': compared', checked, 'fields,', bad, 'differ;', errors, 'import mismatches so far');
}
runCall('AllocateUnitMemory', () => ex.AllocateUnitMemory());
{
  const sec = section('GetMovementLimits');
  const o = sec.find(l => l.startsWith('  o out ')).slice(8);
  const out = BLOCK + 0x600000;
  const n = ex.GetMovementLimits(out, 32);
  let hex = ''; for (let i = 0; i < n * 16; i++) hex += u8[out + i].toString(16).padStart(2, '0');
  console.log('GetMovementLimits:', n, 'entries;', hex === o.replace(/^x:/, '') ? 'bytes equal' : 'BYTES DIFFER\n' + hex + '\n' + o);
}

// ---- LoadDownloadMenus on a made listing: the example of the spec (ARMAAP, ARMAWAC)
{
  const idOf = n => sorted.findIndex(x => x.toLowerCase() === n.toLowerCase()) + 1;
  putFile('download\\ARMAAP.TDF', '[A1]\n{\n\tUNITMENU=ARMAAP; MENU=3; BUTTON=0; UNITNAME=ARMAWAC;\n}\n[A2]\n{ UNITMENU=nosuch; MENU=1; }\n[A3]\n{ // no unitmenu\n}\n');
  putFile('download\\EMPTY.TDF', '');
  const list = ['.', '..', 'ARMAAP.TDF', 'EMPTY.TDF', 'GONE.TDF'];
  let li = 0;
  const rec = BLOCK + 0x700000;
  const setName = (rec) => { for (let i = 0; i < 260; i++) u8[rec + 20 + i] = 0; for (let i = 0; i < list[li].length; i++) u8[rec + 20 + i] = list[li].charCodeAt(i); };
  hooks.ff = (p, fd, st, rc) => { li = 0; setName(fd); return 7; };
  hooks.fn = (h, fd) => { li++; if (li >= list.length) return -1; setName(fd); return 0; };
  hooks.fc = h => 0;
  expectI.length = 0; ei = 0;
  const before = (id) => ({ count: dv.getUint32(BLOCK + DEFS + 585 * id + 338, true), pages: u8[BLOCK + DEFS + 585 * id + 558], f1: dv.getUint32(BLOCK + DEFS + 585 * id + 577, true) });
  const a = idOf('ARMAAP'), w = idOf('ARMAWAC');
  console.log('before: ARMAAP', before(a), 'ARMAWAC', before(w));
  expectI.push('services.SimAllocTagged "DOWNLOADMENU" ' + 189 * 3);
  ex.LoadDownloadMenus();
  console.log('after: ARMAAP', before(a), 'ARMAWAC', before(w), 'lists', dv.getUint32(gaddr + 233927, true));
  const ids = dv.getUint32(BLOCK + DEFS + 585 * a + 342, true);
  let h = ''; for (let i = 0; i < 12; i++) h += u8[BLOCK + ids + i].toString(16).padStart(2, '0');
  console.log('ids', h, 'ARMAWAC id', w.toString(16));
  const l = BLOCK + dv.getUint32(gaddr + 233931, true);
  console.log('list0 count', dv.getUint32(l, true), 'entry0', dv.getUint16(l + 4, true), u8[l + 6], u8[l + 7], readStr(l + 8, 33), 'list1 count', dv.getUint32(l + 189, true), 'list2', dv.getUint32(l + 378, true));
}

// ---- a model with faces, siblings and children, made as the spec says, against the module's copy
{
  // layout: node A at 0 (child C at 52, sibling B at 104), vertices and faces after
  const buf = Buffer.alloc(1200);
  const node = (o, vc, fc, first, vo, fo, bx, by, bz, sib, ch) => {
    buf.writeInt32LE(vc, o + 4); buf.writeInt32LE(fc, o + 8); buf.writeInt32LE(first, o + 12);
    buf.writeInt32LE(bx, o + 16); buf.writeInt32LE(by, o + 20); buf.writeInt32LE(bz, o + 24);
    buf.writeInt32LE(0, o + 28); buf.writeInt32LE(0, o + 32); buf.writeInt32LE(vo, o + 36); buf.writeInt32LE(fo, o + 40);
    buf.writeInt32LE(sib, o + 44); buf.writeInt32LE(ch, o + 48);
  };
  node(0, 4, 5, 3, 300, 400, 10, 20, 30, 104, 52);
  node(52, 3, 2, -1, 360, 700, 1, 2, 3, 0, 0);
  node(104, 2, 0, -1, 400 + 5 * 32 + 100, 0, 5, 6, 7, 0, 0);
  const vtx = (o, i, x, y, z) => { buf.writeInt32LE(x, o + 12 * i); buf.writeInt32LE(y, o + 12 * i + 4); buf.writeInt32LE(z, o + 12 * i + 8); };
  vtx(300, 0, 1, 10, 2); vtx(300, 1, 3, -4, 5); vtx(300, 2, 7, 100, 8); vtx(300, 3, 9, 50, 11);
  vtx(360, 0, 1, 1, 1); vtx(360, 1, 2, 2, 2); vtx(360, 2, 3, 3, 3);
  vtx(760, 0, 4, 4, 4); vtx(760, 1, 5, 5, 5);
  // faces of A at 400: vertex counts and index arrays at 600+
  const idx = [[0, 1], [2, 3], [0, 3], [1, 1], [2, 2]]; // heights 3, 75, 30, -4, 100
  idx.forEach((v, i) => {
    const o = 400 + 32 * i; buf.writeInt32LE(100 + i, o); buf.writeInt32LE(v.length, o + 4); buf.writeInt32LE(0, o + 8);
    buf.writeInt32LE(900 + 8 * i, o + 12); buf.writeInt32LE(i === 2 ? 1000 : 0, o + 16); buf.writeInt32LE(7, o + 20); buf.writeInt32LE(0, o + 24); buf.writeInt32LE(1, o + 28);
    v.forEach((x, k) => buf.writeUInt16LE(x, 900 + 8 * i + 2 * k));
  });
  [[0, 2], [1, 2]].forEach((v, i) => { const o = 700 + 32 * i; buf.writeInt32LE(200 + i, o); buf.writeInt32LE(2, o + 4); buf.writeInt32LE(0, o + 8); buf.writeInt32LE(1100 + 8 * i, o + 12); v.forEach((x, k) => buf.writeUInt16LE(x, 1100 + 8 * i + 2 * k)); });
  const name = sorted[0];
  const orig = Buffer.from(buf);
  putFile('objects3d\\' + (W['UnitDef#1.objectname'] ? parseVal(W['UnitDef#1.objectname']).v : name) + '.3DO', buf);
  // expected, from the spec
  const base = 0; // filled below
  function expect(b) {
    const e = Buffer.from(orig);
    const rd = o => e.readInt32LE(o), wr = (o, v) => e.writeInt32LE(v | 0, o);
    function make(o) {
      for (;;) {
        for (const w of [28, 32]) if (rd(o + w) !== 0) wr(o + w, b + rd(o + w));
        for (const w of [36, 40]) wr(o + w, b + rd(o + w));
        const sib = rd(o + 44), ch = rd(o + 48);
        if (sib !== 0) wr(o + 44, b + sib);
        if (ch !== 0) wr(o + 48, b + ch);
        const fc = rd(o + 8), fo = rd(o + 40) - b;
        for (let i = 0; i < fc; i++) { const f = fo + 32 * i; for (const w of [8, 16]) if (rd(f + w) !== 0) wr(f + w, b + rd(f + w)); wr(f + 12, b + rd(f + 12)); }
        const first = rd(o + 12);
        if (first !== -1 && fc > 0) { const t = Buffer.from(e.subarray(fo, fo + 32)); e.copy(e, fo, fo + 32 * first, fo + 32 * first + 32); t.copy(e, fo + 32 * first); wr(o + 12, 0); }
        const vo = rd(o + 36) - b;
        const h = f => { const n = rd(f + 4); let s = 0; for (let k = 0; k < n; k++) s += rd(vo + 12 * e.readUInt16LE(rd(f + 12) - b + 2 * k) + 4); return (s / n) | 0; };
        for (;;) { let sw = false; for (let i = 1; i <= fc - 2; i++) { const f = fo + 32 * i, g = f + 32; if (h(f) > h(g)) { const t = Buffer.from(e.subarray(f, f + 32)); e.copy(e, f, g, g + 32); t.copy(e, g); sw = true; } } if (!sw) break; }
        for (let i = 0; i < rd(o + 4); i++) { wr(vo + 12 * i, -rd(vo + 12 * i)); wr(vo + 12 * i + 8, -rd(vo + 12 * i + 8)); }
        wr(o + 16, -rd(o + 16)); wr(o + 24, -rd(o + 24));
        if (ch !== 0) make(ch);
        if (sib === 0) return;
        o = sib;
      }
    }
    make(0);
    return e;
  }
  // run again on a fresh state: only the first type's model matters; call the slot's model code through LoadUnitTypes on a copy of the start
  for (const l of rLines) { const [nm, v] = split1(l); const m = /^(\w+?)(?:#(\d+))?\.(\w+)$/.exec(nm); if (m[1] === 'UnitDef' || m[1] === 'Game' || m[1] === 'MovementClass') setField(m[1], m[2] | 0, m[3], parseVal(v)); }
  expectI.length = 0; ei = 0; for (const l of iLines) expectI.push(l);
  ex.InitUnitCategories(); ex.LoadUnitTypes();
  const types = BLOCK + dv.getUint32(gaddr + 82807, true);
  const b = dv.getUint32(types + 4, true);
  const got = Buffer.from(u8.subarray(b, b + 1200));
  const want = expect(b);
  let nd = 0; for (let i = 0; i < 1200; i++) if (got[i] !== want[i]) { if (nd++ < 10) console.log('MODEL DIFF at', i, got[i], want[i]); }
  console.log('model:', nd === 0 ? 'equal to the spec reading' : nd + ' bytes differ', 'height word', dv.getInt32(BLOCK + DEFS + 585 + 366, true));
}
