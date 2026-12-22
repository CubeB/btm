"""cmpcmd.py PREFIX SCENARIO: decodes the commands the host recorded (PREFIX.cmd.txt, `<tick> send <n> <hex>`) as reference/commands
does (the tick plus 1, as the host stamps a Send) and compares them with the stored log."""
import sys, struct
prefix, scen = sys.argv[1], sys.argv[2]

def unit(r):
    return '-' if r == 0 else str((r - 3315584) // 280)

def dec(tick, b):
    k, u = struct.unpack_from('<iI', b, 0)
    names = {226: 'AI_SET_SQUAD', 136: 'LOS_RADAR_SHARE_MAP', 296: 'ORDERS_CANCEL', 289: 'ORDERS_QUEUE_BUILD', 297: 'ORDERS_GROUP_COMMAND',
             298: 'ORDERS_GROUP_BUILD', 192: 'PLAYERS_GIVE_UNIT', 196: 'PLAYERS_TRANSFER', 197: 'PLAYERS_SET_STORE', 202: 'PLAYERS_LEAVE_GAME',
             205: 'PLAYERS_COMPACT_RANKS', 398: 'UNITS_FORGET_ATTACKER'}
    n = names.get(k, str(k))
    t = tick + 1
    if k in (297, 298):
        mode, ty, q, tg, hp = struct.unpack_from('<iiiII', b, 8)
        return f"{t} {n} unit {unit(u)} mode {mode} type {ty} queue {q} target {unit(tg)} hasPos {hp} pos {b[28:40].hex()} params {b[40:48].hex()} units {b[48:112].hex()}"
    if k == 226:
        return f"{t} {n} unit {unit(u)} squad {struct.unpack_from('<i', b, 8)[0]}"
    if k == 136:
        f, to = struct.unpack_from('<ii', b, 4)
        return f"{t} {n} from {f} to {to}"
    if k == 296:
        return f"{t} {n} unit {unit(u)} type {struct.unpack_from('<i', b, 8)[0]}"
    if k == 289:
        return f"{t} {n} unit {unit(u)} count {struct.unpack_from('<i', b, 8)[0]} name {b[12:44].hex()}"
    if k == 192:
        p = struct.unpack_from('<i', b, 8)[0]
        r = struct.unpack_from('<9i', b, 12)
        return f"{t} {n} unit {unit(u)} player {p} record.present {r[0]} record.hitPoints {r[1]} record.buildPercent {r[2]} record.angles {b[24:36].hex()} record.stockpiles {b[36:48].hex()}"
    if k == 196:
        f, to, res, amt, ann = struct.unpack_from('<iiiIi', b, 8)
        return f"{t} {n} unit {unit(u)} from {f} to {to} resource {res} amount {amt} announce {ann}"
    if k == 197:
        pl, res, add, amt = struct.unpack_from('<iiiI', b, 8)
        return f"{t} {n} unit {unit(u)} player {pl} resource {res} add {add} amount {amt}"
    return f"{t} {n} unit {unit(u)}"

mine = []
try:
    for line in open(prefix + '.cmd.txt'):
        p = line.split()
        if len(p) >= 4 and p[1] == 'send':
            mine.append(dec(int(p[0]), bytes.fromhex(p[3])))
except FileNotFoundError:
    pass
stored = [l.rstrip('\n') for l in open(f'/data/reference/commands/{scen}.txt')][1:] if __import__('os').path.exists(f'/data/reference/commands/{scen}.txt') else []
stored = [l for l in stored if not l.startswith('end')]
bad = 0
for i in range(max(len(mine), len(stored))):
    a = mine[i] if i < len(mine) else None
    b = stored[i] if i < len(stored) else None
    if a != b:
        bad += 1
        if bad <= 5:
            print(f"command {i}: stored [{b}] mine [{a}]")
print(f"commands: {len(mine)} mine, {len(stored)} stored, {bad} differ")
