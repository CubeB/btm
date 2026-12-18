#!/bin/sh
# Builds module.wasm: the cdylib linked at the manifest's data base and table base, then metered
# by the kit's fuel pass (ABI 11, rule v1). Usage: build.sh [FUEL_PASS.py]
set -e
cd "$(dirname "$0")"
PASS=${1:-${WASM_FUEL:-/data/tools/wasm_fuel.py}}
cargo rustc --release --target wasm32-unknown-unknown -- -C linker=$PWD/ld-wrap.sh -C target-cpu=mvp -C target-feature=+sign-ext,+bulk-memory \
 -C link-arg=--import-memory -C link-arg=--import-table -C link-arg=--global-base=589824 -C link-arg=--table-base=432 \
 -C link-arg=--no-entry -C link-arg=-zstack-size=4096 -C link-arg=--gc-sections
T=$(mktemp -d)
cp target/wasm32-unknown-unknown/release/scripts.wasm "$T/raw.wasm"
python3 "$PASS" "$T/raw.wasm" -o module.wasm
rm -rf "$T"
python3 -I ../tools/manifest.py embed manifest.json module.wasm
