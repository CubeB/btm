"""inputs_of.py SCENARIO: the input events of every frame of a stored recording (frame, tick, steps, kind, a, b)."""
import sys
sys.path.insert(0, '/data/tools')
import presentationrec as pr
from pathlib import Path
name = sys.argv[1]
data = pr.load(Path('/data/reference/presentation') / name / 'presentation.bin.xz')
for f in pr.frames(data):
    for ev in getattr(f, 'inputs', []):
        print(f.number, f.tick, f.steps, ev)
