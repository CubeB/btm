"""Print the sine table (512 entries; src/sine.rs keeps its first 129, round(sin(i*2*pi/512)*8192)) as a Rust array."""
from fractions import Fraction
import math
PREC = 200
ONE = 1 << PREC
def sin_scaled(x):
    x2 = x * x // ONE
    s = t = x
    n = 1
    while t:
        t = -t * x2 // ONE // ((2 * n) * (2 * n + 1))
        s += t
        n += 1
    return s
# pi to PREC bits (Machin)
def atan_inv(k):
    x = ONE // k; k2 = k * k; s = t = x; n = 1
    while t:
        t //= k2; n += 2
        s += t // n if (n // 2) % 2 == 0 else -(t // n)
    return s
PI = 4 * (4 * atan_inv(5) - atan_inv(239))
out = []
for i in range(512):
    v = sin_scaled(PI * 2 * i // 512) * 8192
    q, r = divmod(v, ONE)
    # round to nearest, ties away from zero
    if v >= 0:
        e = q + (1 if 2 * r >= ONE else 0)
    else:
        e = -((-v) // ONE + (1 if 2 * ((-v) % ONE) >= ONE else 0))
    out.append(e)
print("// The first quarter-turn and a half-step of the kit's sine table, round(sin(i * 2 * pi / 512) * 8192): the rest follows by symmetry")
print("// (made by tools/gen_tables.py).")
print("pub static QSINE: [u16; 129] = [")
q = out[:129]
for i in range(0, 129, 16):
    print("    " + ", ".join(str(x) for x in q[i:i + 16]) + ",")
print("];")
