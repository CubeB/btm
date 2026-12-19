#!/bin/sh
# Builds players.wasm (metered by the data kit's fuel pass) next to this script.
set -e
cd "$(dirname "$0")"
# The kit's passes read the text of wasm-tools 1.262.0 (tools.wasm-tools of wasm/modules.json): stop on any other version.
# The one WASM_TOOLS names (else the one on PATH) is checked and exported, so it is the one the passes run.
WASM_TOOLS=${WASM_TOOLS:-wasm-tools}; export WASM_TOOLS
"$WASM_TOOLS" --version | grep -qE '^wasm-tools 1\.262\.0( |$)' || { echo "build: wasm-tools 1.262.0 is required" >&2; exit 1; }
cargo rustc --release --target wasm32-unknown-unknown -- -C linker="$PWD/ld-wrap.sh" -C target-cpu=mvp -C target-feature=+sign-ext,+bulk-memory \
 -C link-arg=--import-memory -C link-arg=--import-table -C link-arg=--global-base=524288 -C link-arg=--table-base=368 \
 -C link-arg=--no-entry -C link-arg=-zstack-size=4096 -C link-arg=--gc-sections
python3 -I "${NAN_PASS:-/data/tools/wasm_nan.py}" target/wasm32-unknown-unknown/release/players.wasm -o target/nan.wasm
python3 -I /data/tools/wasm_fuel.py target/nan.wasm -o players.wasm
python3 -I ../tools/manifest.py embed manifest.json players.wasm
python3 -I "${NAN_PASS:-/data/tools/wasm_nan.py}" players.wasm --check
