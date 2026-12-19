#!/bin/sh
# Builds module.wasm: the cdylib linked at the manifest's data base and table base, then metered
# by the kit's fuel pass (ABI 11, rule v1). Usage: build.sh [FUEL_PASS.py]; NAN_PASS names the
# kit's tools/wasm_nan.py (default /data/tools/wasm_nan.py).
set -e
cd "$(dirname "$0")"
# The kit's passes read the text of wasm-tools 1.262.0 (tools.wasm-tools of wasm/modules.json): stop on any other version.
# The one WASM_TOOLS names (else the one on PATH) is checked and exported, so it is the one the passes run.
WASM_TOOLS=${WASM_TOOLS:-wasm-tools}; export WASM_TOOLS
"$WASM_TOOLS" --version | grep -qE '^wasm-tools 1\.262\.0( |$)' || { echo "build: wasm-tools 1.262.0 is required" >&2; exit 1; }
PASS=${1:-${WASM_FUEL:-/data/tools/wasm_fuel.py}}
cargo rustc --release --target wasm32-unknown-unknown -- -C linker=$PWD/ld-wrap.sh -C target-cpu=mvp -C target-feature=+sign-ext,+bulk-memory \
 -C link-arg=--import-memory -C link-arg=--import-table -C link-arg=--global-base=589824 -C link-arg=--table-base=432 \
 -C link-arg=--no-entry -C link-arg=-zstack-size=4096 -C link-arg=--gc-sections
T=$(mktemp -d)
cp target/wasm32-unknown-unknown/release/scripts.wasm "$T/raw.wasm"
python3 -I "${NAN_PASS:-/data/tools/wasm_nan.py}" "$T/raw.wasm" -o target/nan.wasm
python3 -I "$PASS" target/nan.wasm -o module.wasm
rm -rf "$T"
python3 -I ../tools/manifest.py embed manifest.json module.wasm
python3 -I "${NAN_PASS:-/data/tools/wasm_nan.py}" module.wasm --check
