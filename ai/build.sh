#!/bin/sh
# Builds module.wasm: the crate, linked at the manifest's base, then the fuel pass.
set -e
cd "$(dirname "$0")"
# The kit's passes read the text of wasm-tools 1.262.0 (tools.wasm-tools of wasm/modules.json): stop on any other version.
# The one WASM_TOOLS names (else the one on PATH) is checked and exported, so it is the one the passes run.
WASM_TOOLS=${WASM_TOOLS:-wasm-tools}; export WASM_TOOLS
"$WASM_TOOLS" --version | grep -qE '^wasm-tools 1\.262\.0( |$)' || { echo "build: wasm-tools 1.262.0 is required" >&2; exit 1; }
cargo rustc --release --target wasm32-unknown-unknown -- -C linker=$PWD/ld-wrap.sh -C target-cpu=mvp -C target-feature=+sign-ext,+bulk-memory,-nontrapping-fptoint,-multivalue,-reference-types \
 -C link-arg=--import-memory -C link-arg=--import-table -C link-arg=--global-base=294912 -C link-arg=--table-base=144 \
 -C link-arg=--no-entry -C link-arg=-zstack-size=4096 -C link-arg=--gc-sections
T=$(mktemp -d)
cp target/wasm32-unknown-unknown/release/ai.wasm "$T/raw.wasm"
python3 -I "${NAN_PASS:-/data/tools/wasm_nan.py}" "$T/raw.wasm" -o target/nan.wasm
python3 -I /data/tools/wasm_fuel.py target/nan.wasm -o module.wasm
rm -r "$T"
# ABI 9.1 wants every manifest import and the table import to survive linking: fail the build if one was dropped.
P=$("$WASM_TOOLS" print module.wasm)
for need in '(import "mission" "GetNameSlot"' '(import "env" "__indirect_function_table"'; do
  printf '%s\n' "$P" | grep -qF "$need" || { echo "build: $need was dropped" >&2; exit 1; }
done
python3 -I ../tools/manifest.py embed manifest.json module.wasm
python3 -I "${NAN_PASS:-/data/tools/wasm_nan.py}" module.wasm --check
