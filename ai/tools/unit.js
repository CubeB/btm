// Scripted tests of the paths the recordings do not reach. usage: node unit.js module.wasm
'use strict';
const fs = require('fs');
const layout = JSON.parse(fs.readFileSync((process.env.KIT || '/data') + '/layout.json')).records;
const BLOCK = 0x100000, PAGES = 300;
const memory = new WebAssembly.Memory({ initial: PAGES, maximum: PAGES });
const table = new WebAssembly.Table({ element: 'anyfunc', initial: 528, maximum: 528 });
const dv = () => new DataView(memory.buffer);
let brk = BLOCK;
const live = new Set();
function bump(n) { n = Math.max(8, (n + 7) & ~7); const a = brk; brk += n; live.add(a); return a; }
const off = (a) => (a ? a - BLOCK : 0), adr = (o) => (o ? o + BLOCK : 0);
function fld(rec, path) {
  let o = 0, cur = rec;
  for (const tok of path.split('.')) {
    const m = /^(\w+)(?:\[(\d+)\])?$/.exec(tok);
    const find = (r, n) => { const R = layout[r]; for (const f of R.fields) if (f.name === n) return f; for (const b of R.bases || []) { const f = find(b.type, n); if (f) return { ...f, offset: f.offset + b.offset }; } return null; };
    const f = find(cur, m[1]);
    if (!f) throw new Error('no field ' + cur + '.' + m[1]);
    o += f.offset; let t = f.type;
    if (m[2] !== undefined) { const em = /^(.*)\[(\d+)\]$/.exec(t); t = em[1]; o += +m[2] * (layout[t] ? layout[t].size : 4); }
    cur = t;
  }
  return o;
}
const game = bump(layout.Game.size), sim = bump(layout.SimGlobals.size);
const G = (p) => game + fld('Game', p), S = (p) => sim + fld('SimGlobals', p);
const unitsBase = bump(600 * 280), defsBase = bump(300 * 585), weaponsBase = game + fld('Game', 'weapons');
const U = (i) => unitsBase + 280 * i, D = (i) => defsBase + 585 * i, P = (i) => game + fld('Game', 'players') + 331 * i;
const w32 = (a, v) => dv().setInt32(a, v, true), w16 = (a, v) => dv().setInt16(a, v, true), w8 = (a, v) => dv().setUint8(a, v), wf = (a, v) => dv().setFloat32(a, v, true);
const r32 = (a) => dv().getInt32(a, true), ru32 = (a) => dv().getUint32(a, true), r8 = (a) => dv().getUint8(a), r8s = (a) => dv().getInt8(a), r16 = (a) => dv().getInt16(a, true);
const setU = (i, p, v) => w32(U(i) + fld('Unit', p), v);
const setD = (i, p, v) => w32(D(i) + fld('UnitDef', p), v);
const setP = (i, p, v) => w32(P(i) + fld('Player', p), v);
w32(G('units'), off(unitsBase)); w32(G('defs'), off(defsBase));
w32(G('unitDefCount'), 20); w32(G('baseX'), 3584); w32(G('baseY'), 1632); w32(G('mapWidth'), 3552); w32(G('mapHeight'), 1504);
w32(G('width'), 224); w32(G('height'), 102); dv().setUint16(G('maxUnitsSetting'), 250, true); dv().setUint16(G('unitsPerPlayer'), 250, true);

let rngQueue = [], rngLog = [], emitted = [], calls = [];
const imports = {
  orders: { GetOrderType: (m, u, t, p) => { calls.push(['GetOrderType', m, u ? (u - unitsBase) / 280 : 0, t ? (t - unitsBase) / 280 : 0, p ? [r32(p), r32(p + 4), r32(p + 8)] : null]); return 100 + m; } },
  mission: { GetGameType: () => 2, GetNameSlot: () => 0, GetMissionParams: (o) => { w32(o, 3); } },
  los_radar: { GetMapCell: () => 0, IsPointVisible: (p, pos) => { calls.push(['IsPointVisible']); return visible ? 1 : 0; },
    GetSeenUnitsInRadius: (pl, pos, rad, out, cap) => { calls.push(['Seen', pl, rad, cap]); seen.forEach((o, i) => { if (i < cap) w32(out + 4 * i, o); }); return seen.length; } },
  weapons: { FindTargetableProjectile: () => 0, WeaponCanReachPos: () => { calls.push(['CanReach']); return 1; } },
  economy: { GetEnergyUse: () => 0 },
  targeting: { GetWeaponTargetUnit: () => 0, FindWeaponTarget: () => 0 },
  map: { CanBuildAt: () => 0, CanPlaceUnitFootprint: () => 0 },
  services: {
    RandomInt: (n) => { const v = rngQueue.length ? rngQueue.shift() : 0; rngLog.push([n, v]); return v; },
    SimAlloc: (n) => bump(n), SimAllocTagged: (t, n) => bump(n), SimFree: (p) => { if (!live.has(p)) throw new Error('bad free'); live.delete(p); },
    Emit: (p, n) => { const a = []; for (let i = 0; i < n / 4; i++) a.push(dv().getInt32(p + 4 * i, true)); emitted.push(a); },
    RecordSimEvent: (k, f, a, c) => { calls.push(['Rec', k, f, r32(a), r32(a + 4), c]); },
  },
};
let visible = false, seen = [];
const inst = new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(process.argv[2])), { env: { memory, __indirect_function_table: table }, ...imports });
const ex = inst.exports;
const word = (n, v) => dv().setUint32(ex[n].value, v >>> 0, true);
word('g_game', game); word('g_simGlobals', sim); word('g_blockBase', BLOCK);
ex.__fuel_set(10000000000n);
const reset = () => { rngQueue = []; rngLog = []; emitted = []; calls = []; };
let fails = 0;
const check = (name, cond, extra) => { if (!cond) { fails++; console.log('FAIL ' + name, extra !== undefined ? JSON.stringify(extra) : ''); } else console.log('ok   ' + name); };

// ---- players: 0 is an active computer player
const ASSAULT = 20, FIRE = 2 << 20, ALIVE = 0x10000000, SELECT = 0x20, IMMOBILE = 0x20000000, ARMED = 0x80000000 | 0;
for (let p = 0; p < 2; p++) {
  setP(p, 'active', 1); w8(P(p) + fld('Player', 'type'), 2); w8(P(p) + fld('Player', 'index'), p);
  for (let q = 0; q < 11; q++) w8(P(p) + fld('Player', 'allied') + q, q === p ? 1 : 0);
  wf(P(p) + fld('Player', 'energy'), 1000); wf(P(p) + fld('Player', 'metal'), 500);
  wf(P(p) + fld('Player', 'energyCapacity'), 1000); wf(P(p) + fld('Player', 'metalCapacity'), 1000);
  ex.CreateSquads(P(p)); ex.CreateSquadManager(P(p)); ex.CreatePlayerAI(p);
}
function mkUnit(i, p, defi, x, z, flags, group) {
  w32(U(i) + fld('Unit', 'def'), off(D(defi))); w32(U(i) + fld('Unit', 'player'), off(P(p)));
  w16(U(i) + fld('Unit', 'unitDefIndex'), defi); w8(U(i) + fld('Unit', 'playerIndex'), p);
  w32(U(i) + fld('Unit', 'pos.x'), x << 16); w32(U(i) + fld('Unit', 'pos.z'), z << 16); w32(U(i) + fld('Unit', 'pos.y'), 0);
  w32(U(i) + fld('Unit', 'flags'), flags | ALIVE); w32(U(i) + fld('Unit', 'group'), group);
}
const aiOf = (p) => adr(ru32(sim + fld('SimGlobals', 'g_playerAI') + 4 * p));
const mgrOf = (p) => adr(ru32(P(p) + fld('Player', 'ai')));
const squadOf = (p, s) => adr(ru32(P(p) + fld('Player', 'groups'))) + 32 * s;
const items = (p, s) => { const v = squadOf(p, s) + 16; const b = adr(ru32(v + 4)), e = ru32(v + 8) - ru32(v + 4); const out = []; for (let i = 0; i < e / 4; i++) out.push((adr(ru32(b + 4 * i)) - unitsBase) / 280); return out; };
const timer = (p, s) => adr(ru32(mgrOf(p) + 17 + 4 * s));
for (let d = 0; d < 20; d++) { w16(D(d) + fld('UnitDef', 'minwaterdepth'), -10); }
w32(P(0) + fld('Player', 'unitsBegin'), off(U(1))); w32(P(0) + fld('Player', 'unitsEnd'), off(U(40)));
w32(P(1) + fld('Player', 'unitsBegin'), off(U(41))); w32(P(1) + fld('Player', 'unitsEnd'), off(U(60)));
w32(G('units'), off(unitsBase)); w32(G('unitsEnd'), off(U(60)));
w32(G('ticks'), 1000);

// ---- assault rebalance: squad 3 (escort squad) holds units near and far; assault timer slot 2, kind 3
for (let i = 1; i <= 6; i++) mkUnit(i, 0, 5, 100 + i, 100, 0, -1);
const mv = (i, s) => { mkUnit(i, 0, 5, 100 + i, 100, 0, 0); const ev = 0x20000; w32(ev, 226); w32(ev + 4, off(U(i))); w32(ev + 8, s); return ex.Apply(ev, 12); };
for (let i = 1; i <= 4; i++) check('set squad ' + i, mv(i, 2) === 1);
mv(5, 3); mv(6, 3);
setU(5, 'pos.x', 105 << 16); setU(6, 'pos.x', 3000 << 16); // unit 6 is far away
check('items squad2', JSON.stringify(items(0, 2)) === '[1,2,3,4]', items(0, 2));
check('items squad3', JSON.stringify(items(0, 3)) === '[5,6]', items(0, 3));
reset();
w32(timer(0, 2) + 12, 0);
ex.UpdateSquads(0);
console.log('after UpdateSquads: sq2', items(0, 2), 'sq3', items(0, 3), 'next', r32(timer(0, 2) + 12), 'attacking', r32(timer(0, 2) + 36));
console.log(JSON.stringify(emitted.filter((e) => e[0] === 240).map((e) => e.slice(1, 6))));
console.log(JSON.stringify(calls.filter((c) => c[0] === 'GetOrderType')));

// ---- apply events
reset();
const ev = 0x20000;
w32(ev, 227); w32(ev + 4, 0); w32(ev + 8, 8); check('plan any', ex.Apply(ev, 12) === 1 && r32(sim) === 1);
w32(ev + 8, 0); w32(G('difficulty'), 1); check('plan off', ex.Apply(ev, 12) === 1 && r32(sim) === 0);
w32(ev + 8, 2); check('plan med', ex.Apply(ev, 12) === 1 && r32(sim) === 1);
w32(ev + 8, 16); check('plan bad', ex.Apply(ev, 12) === 0);
check('weight small', ex.Apply(ev, 4) === 0 && ex.Apply(ev, 7) === 0);
w32(ev, 228); dv().setFloat32(ev + 8, 0.5, true); w32(ev + 12, 1); for (let i = 0; i < 16; i++) w32(ev + 16 + 4 * i, 0); w32(ev + 16, 1 << 5 | 1);
const vad = (a, t) => r8(adr(ru32(a + 173 + 4)) + t), vbd = (a, t) => r32(adr(ru32(a + 189 + 4)) + 4 * t);
check('weight', ex.Apply(ev, 80) === 1 && vad(aiOf(0), 5) === 50 && vbd(aiOf(0), 5) === 1 && vad(aiOf(0), 0) === 100 && vad(aiOf(1), 5) === 50, [vad(aiOf(0), 5), vbd(aiOf(0), 5)]);
check('weight fixed stays', ex.Apply(ev, 80) === 1 && vad(aiOf(0), 5) === 50);
w32(ev, 229); w32(ev + 8, 7); w32(ev + 12, 1);
const val = (a, t) => r32(adr(ru32(a + 205 + 4)) + 4 * t), lock = (a, t) => r32(adr(ru32(a + 221 + 4)) + 4 * t);
check('limit', ex.Apply(ev, 80) === 1 && val(aiOf(0), 5) === 7 && lock(aiOf(0), 5) === 1 && val(aiOf(1), 5) === 7 && val(aiOf(0), 4) === -1);
w32(ev, 230); check('reload', ex.Apply(ev, 8) === 1 && val(aiOf(0), 5) === -1 && vad(aiOf(0), 5) === 100 && lock(aiOf(0), 5) === 0);
w32(sim, 0); w32(ev, 228); check('weight off', ex.Apply(ev, 80) === 0);
w32(ev, 999); check('unknown', ex.Apply(ev, 20) === 0);

// ---- react to attack
reset();
w32(ev, 224); w32(ev + 4, off(U(1))); w32(ev + 8, 0); w32(ev + 12, 5);
setD(5, 'flags2', 0x1000); rngQueue = [17];
check('react', ex.Apply(ev, 16) === 1 && ru32(mgrOf(0) + 13) === 17 + 1000 + 30 && JSON.stringify(emitted) === JSON.stringify([[243, off(U(1)), 0]]), [ru32(mgrOf(0) + 13), emitted]);
setD(5, 'flags2', 0);

// ---- squad scout (slot 8, squad 8), base at the origin: orders go to the nearest enemy
reset();
for (const [i, x, z] of [[11, 50, 50], [12, 52, 50]]) { mkUnit(i, 0, 6, x, z, 0, 0); const e = 0x20000; w32(e, 226); w32(e + 4, off(U(i))); w32(e + 8, 8); ex.Apply(e, 12); }
mkUnit(41, 1, 6, 300, 200, 0, -1); mkUnit(42, 1, 6, 60, 60, 0, -1);
w32(U(42) + fld('Unit', 'group'), -1);
// the enemy must be in player 1's range and player 0 must not be allied with player 1
w32(timer(0, 8) + 12, 0);
reset(); rngQueue = []; // sq timers: every other timer is not due
for (let s = 0; s < 10; s++) if (s !== 8 && timer(0, s)) w32(timer(0, s) + 12, 99999);
w32(timer(0, 8) + 12, 0);
w32(mgrOf(0) + 5, 31);
ex.UpdateSquads(0);
console.log('squad scout', JSON.stringify(rngLog), JSON.stringify(emitted.filter((e) => e[0] === 240)), 'next', r32(timer(0, 8) + 12));

// non-origin base: n = RandomInt(2)+2 destinations
reset(); rngQueue = [100, 1, 40, 30, 10, 20]; // next 100; n = 1+2 = 3; (40-w/2),(30-h/2) ...
w32(aiOf(0) + 53, 300 << 16); w32(aiOf(0) + 61, 400 << 16);
w32(timer(0, 8) + 12, 0); w32(mgrOf(0) + 5, 31);
ex.UpdateSquads(0);
console.log('squad scout 2', JSON.stringify(rngLog), JSON.stringify(emitted.filter((e) => e[0] === 240).map((e) => e.slice(2, 9))), JSON.stringify(calls.filter((c) => c[0] === 'GetOrderType').map((c) => c.slice(1, 3))));


// ---- spatial timer (slot 9, squad 9)
for (const i of [21, 22]) { mkUnit(i, 0, 7, 70, 70, 0, 0); const e = 0x20000; w32(e, 226); w32(e + 4, off(U(i))); w32(e + 8, 9); ex.Apply(e, 12); }
setD(7, 'flags2', 0x10); // c04
w32(U(21) + fld('Unit', 'motion'), off(bump(16))); // has a motion; unit 22 asks the weapon
const sp = timer(0, 9);
reset();
for (let s = 0; s < 10; s++) if (s !== 9 && timer(0, s)) w32(timer(0, s) + 12, 99999);
w32(sp + 12, 0);
w32(sp + 20, 10 << 16); w32(sp + 24, 0); w32(sp + 28, 20 << 16); // best
w32(sp + 32, 11 << 16); w32(sp + 36, 0); w32(sp + 40, 21 << 16); // probe
w32(sp + 44, 1 << 16); w32(sp + 48, 0); w32(sp + 52, 2 << 16);   // step
w32(sp + 56, 5);
visible = true; seen = [off(U(41)), off(U(42))];
w32(U(41) + fld('Unit', 'unitDefIndex'), 3); w16(U(41) + fld('Unit', 'unitDefIndex'), 3); w16(U(42) + fld('Unit', 'unitDefIndex'), 4);
w8(adr(ru32(aiOf(0) + 141 + 4)) + 3, 7); w8(adr(ru32(aiOf(0) + 141 + 4)) + 4, 250); // vec_8d: +7 and -6 (signed)
dv().setUint16(G('mapFlags'), 0, true);
rngQueue = [60, 3, 2, 1]; // next 60+30; RandomInt(10)=3 (no turn); r=1 -> draws 1->2? placeholders
w32(mgrOf(0) + 5, 31);
ex.UpdateSquads(0);
console.log('spatial', JSON.stringify(rngLog), 'next', r32(sp + 12), 'probe', [r32(sp + 32) >> 16, r32(sp + 40) >> 16], 'best', [r32(sp + 20) >> 16, r32(sp + 28) >> 16], 'rating', r32(sp + 56));
console.log(JSON.stringify(calls), JSON.stringify(emitted.filter((e) => e[0] === 240).map((e) => e.slice(1, 9))));


// ---- build timer (slot 1, squad 1)
const ids = bump(8); dv().setUint16(ids, 5, true); dv().setUint16(ids + 2, 6, true);
setD(8, 'count', 2); w32(D(8) + fld('UnitDef', 'ids'), off(ids)); // a factory
w8(D(9) + fld('UnitDef', 'makesMetal'), 1); // a metal maker
for (const [i, d] of [[31, 8], [32, 9]]) { mkUnit(i, 0, d, 70, 70, IMMOBILE, 0); const e = 0x20000; w32(e, 226); w32(e + 4, off(U(i))); w32(e + 8, 1); ex.Apply(e, 12); }
wf(P(0) + fld('Player', 'metalIncome'), 10); wf(P(0) + fld('Player', 'energyIncome'), 300);
wf(P(0) + fld('Player', 'energyUsage'), 0); wf(P(0) + fld('Player', 'metalUsage'), 0);
function runBuild(q) {
  reset(); rngQueue = q || [];
  for (let s = 0; s < 10; s++) if (s !== 1 && timer(0, s)) w32(timer(0, s) + 12, 99999);
  w32(timer(0, 1) + 12, 0); w32(mgrOf(0) + 5, 31);
  ex.UpdateSquads(0);
}
wf(P(0) + fld('Player', 'metal'), 100); wf(P(0) + fld('Player', 'energy'), 1000); runBuild([3]);
console.log('build A', JSON.stringify(rngLog), JSON.stringify(emitted.filter((e) => e[0] !== 246)), JSON.stringify(calls.filter((c) => c[0] === 'Rec')), 'next', r32(timer(0, 1) + 12));
wf(P(0) + fld('Player', 'metal'), 600); wf(P(0) + fld('Player', 'energy'), 1000); rngQueue = [];
runBuild();
console.log('build B', JSON.stringify(rngLog), JSON.stringify(emitted.filter((e) => e[0] !== 246)), JSON.stringify(calls.filter((c) => c[0] === 'Rec')));
wf(P(0) + fld('Player', 'metal'), 100); runBuild([2]);
console.log('build C', JSON.stringify(rngLog), JSON.stringify(emitted.filter((e) => e[0] !== 246)));

console.log(fails ? fails + ' FAILED' : 'all ok');
