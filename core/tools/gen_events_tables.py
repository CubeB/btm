"""Generate /work/core/src/play/events_tables.txt from docs/sim-events.md and interfaces/sim_events.csv.

    python3 -I tools/gen_events_tables.py [DATA_DIR] > src/play/events_tables.txt

Lines: `kind <value> <name> <nargs> <radar 0|1>` and `pair <a> <b>` (the pairs of kind values, a <= b, whose order counts).
"""
import csv
import sys
from pathlib import Path

data = Path(sys.argv[1] if len(sys.argv) > 1 else "/data")
sys.path.insert(0, str(data / "tools"))
import eventdigest  # noqa: E402

classes = eventdigest.parse_classes((data / "docs/sim-events.md").read_text())
for r in csv.DictReader(open(data / "interfaces/sim_events.csv")):
    name = r["kind"].removeprefix("SIM_EVENT_").lower()
    value = int(r["value"])
    assert classes.values[name] == value
    radar = name in ("radar_units", "radar_mapped")
    print("kind", value, name, 0 if radar else int(r["arguments"]), int(radar))
for a, b in classes.pairs:
    print("pair", a, b)
