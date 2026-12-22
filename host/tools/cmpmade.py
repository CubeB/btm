"""Run a gate-host executable on every `raster-made` vector of the kit and compare with the kit's results.

    python3 cmpmade.py EXE KIT MADE     # KIT: the data kit; MADE: the directory `tools/rastermade.py build` made
"""
import json
import os
import subprocess
import sys
import tempfile

exe, kit, made = sys.argv[1:4]
vectors = json.load(open(os.path.join(kit, "reference/core/raster-made.json")))["vectors"]
bad = 0
for v in vectors:
    with tempfile.TemporaryDirectory() as t:
        calls, out = os.path.join(t, "calls"), os.path.join(t, "out")
        rows = []
        for c in v["calls"]:
            arg = os.path.join(kit, "reference/core", c[1]) if c[1].endswith(".txt") else c[1]
            rows.append("\t".join([c[0], arg] + c[2:]) + "\n")
        open(calls, "w").write("".join(rows))
        subprocess.run([exe, "raster-made", "--game", made, calls, out], check=True)
        got = [line.rstrip("\n").split("\t") for line in open(out)]
        want = [[r[0], r[1]] for r in v["results"]]
        ok = len(got) == len(want) and all(g[0] == w[0] and json.loads(g[1]) == w[1] for g, w in zip(got, want))
        if not ok:
            bad += 1
            print("DIFF", v["name"])
print("vectors", len(vectors), "differ", bad)
sys.exit(1 if bad else 0)
