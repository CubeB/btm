#!/bin/sh
set -e
cd "$(dirname "$0")"
cargo rustc --release --locked --target wasm32-unknown-unknown -- -C linker="$PWD/ld-wrap.sh" -C target-cpu=mvp -C target-feature=+sign-ext,+bulk-memory \
 -C link-arg=--import-memory -C link-arg=--import-table -C link-arg=--global-base=262144 -C link-arg=--table-base=112 \
 -C link-arg=--no-entry -C link-arg=-zstack-size=4096 -C link-arg=--gc-sections
RAW=target/raw.wasm
cp target/wasm32-unknown-unknown/release/features.wasm "$RAW"
python3 -I /data/tools/wasm_fuel.py "$RAW" -o module.wasm
rm -f "$RAW"
python3 -I ../tools/manifest.py embed manifest.json module.wasm
