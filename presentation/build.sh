#!/bin/sh
# Builds module.wasm: the release cdylib linked at data_base 688128 and table_base 528 (docs/module-abi.md, section 3.1),
# then the fuel pass of the kit (docs/module-abi.md, section 11). FUEL_PASS names the kit's tools/wasm_fuel.py.
set -e
cd "$(dirname "$0")"
# The kit's passes read the text of wasm-tools 1.262.0 (tools.wasm-tools of wasm/modules.json): stop on any other version.
# The one WASM_TOOLS names (else the one on PATH) is checked and exported, so it is the one the passes run.
WASM_TOOLS=${WASM_TOOLS:-wasm-tools}; export WASM_TOOLS
"$WASM_TOOLS" --version | grep -qE '^wasm-tools 1\.262\.0( |$)' || { echo "build: wasm-tools 1.262.0 is required" >&2; exit 1; }
FUEL_PASS=${FUEL_PASS:-/data/tools/wasm_fuel.py}
cargo rustc --release $CARGO_FLAGS --target wasm32-unknown-unknown -- -C linker=$PWD/ld-wrap.sh -C target-cpu=mvp -C target-feature=+sign-ext,+bulk-memory \
 -C link-arg=--import-memory -C link-arg=--import-table -C link-arg=--global-base=688128 -C link-arg=--table-base=528 \
 -C link-arg=--no-entry -C link-arg=-zstack-size=4096 -C link-arg=--gc-sections
cp target/wasm32-unknown-unknown/release/presentation.wasm raw.wasm
python3 -I "${NAN_PASS:-/data/tools/wasm_nan.py}" raw.wasm -o target/nan.wasm
python3 -I "$FUEL_PASS" target/nan.wasm -o module.wasm
# ABI 3.1: check the result. __stack_pointer must lie inside the window 688128..720896.
sp=$("$WASM_TOOLS" print module.wasm | grep -m1 'global $__stack_pointer' | grep -o 'i32.const [0-9]*' | cut -d' ' -f2)
echo "__stack_pointer $sp"
[ "$sp" -gt 688128 ] && [ "$sp" -le 720896 ] || { echo "stack leaves the window" >&2; exit 1; }
python3 -I tools/stack_depth.py --selftest >/dev/null || { echo "stack_depth.py selftest failed" >&2; exit 1; }
out=$(python3 -I tools/stack_depth.py module.wasm 3584) || { echo "$out" >&2; exit 1; }
echo "$out" | tail -1
python3 -I ../tools/manifest.py embed manifest.json module.wasm
python3 -I "${NAN_PASS:-/data/tools/wasm_nan.py}" module.wasm --check
