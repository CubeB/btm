"""The kit's tools/wasm_fuel.py command line over meter.py, so that KIT can name this repository.

usage: wasm_fuel.py IN.wasm -o OUT.wasm
       wasm_fuel.py METERED.wasm --check
"""
import argparse
import os
import subprocess
import sys

parser = argparse.ArgumentParser()
parser.add_argument("module")
action = parser.add_mutually_exclusive_group(required=True)
action.add_argument("-o", "--output")
action.add_argument("--check", action="store_true")
args = parser.parse_args()

if args.check:
    tool = os.environ.get("WASM_TOOLS", "wasm-tools")
    text = subprocess.run([tool, "print", args.module], check=True, capture_output=True, text=True).stdout
    missing = [name for name in ("__fuel_set", "__fuel_get") if f'(export "{name}" (func ' not in text]
    sys.exit(f"{args.module}: does not export {', '.join(missing)}" if missing else 0)

meter = os.path.join(os.path.dirname(os.path.abspath(__file__)), "meter.py")
sys.exit(subprocess.call([sys.executable, "-I", meter, args.module, args.output]))
