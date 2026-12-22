"""Writes src/tables.rs from the kit's runtime/bitexact_tables.py (the small tables only).
Usage: python3 -I tools/gen_tables.py /data/runtime/bitexact_tables.py src/tables.rs"""
import importlib.util, math, sys
spec = importlib.util.spec_from_file_location("bt", sys.argv[1])
bt = importlib.util.module_from_spec(spec); spec.loader.exec_module(bt)
out = []
sin = bt.sin_table()[:512]  # scaled sine and cosine index with & 511 only
out.append("pub static SIN: [i16; 512] = [%s];\n" % ", ".join(str(v) for v in sin))
atans = []
for k in range(17):
    v = bt.atan_scaled(k * bt.ONE // 16)
    if k == 16:
        pi_dd = bt.double_double(4 * v); half_dd = bt.double_double(2 * v)
    atans.append(bt.double_double(v))
def words(dds):
    r = []
    for hi, lo in dds:
        r += ["0x%08x" % w for w in (*hi, *lo)]
    return r
out.append("pub static ATAN16: [u32; 68] = [%s];\n" % ", ".join(words(atans)))
from fractions import Fraction
ser = []
for m in range(12):
    f = Fraction((-1) ** m, 2 * m + 1)
    hi = float(f); lo = float(f - Fraction(hi))
    ser.append((bt.double_bits(hi), bt.double_bits(lo)))
out.append("pub static ATAN_SERIES: [u32; 48] = [%s];\n" % ", ".join(words(ser)))
out.append("pub static PI_HALF: [u32; 8] = [%s];\n" % ", ".join(words([pi_dd, half_dd])))
open(sys.argv[2], "w").write("".join(out))
