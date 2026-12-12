#!/bin/sh
# Builds presentation/module.wasm for the Linux host: the link line of presentation/build.sh, then the fuel pass
# of tools/meter.py (the kit's tools/wasm_fuel.py is not in this repository). Needs the wasm32-unknown-unknown
# target, wasm-ld (lld) and wasm-tools.
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")
cd "$root/presentation"
T=${CARGO_TARGET_DIR:-$PWD/target}
cargo rustc --release --target wasm32-unknown-unknown -- -C linker="$PWD/ld-wrap.sh" -C target-cpu=mvp \
  -C target-feature=+sign-ext,+bulk-memory \
  -C link-arg=--import-memory -C link-arg=--import-table -C link-arg=--global-base=688128 -C link-arg=--table-base=528 \
  -C link-arg=--no-entry -C link-arg=-zstack-size=4096 -C link-arg=--gc-sections
raw="$T/wasm32-unknown-unknown/release/presentation.wasm"
if python3 -I "$root/tools/meter.py" "$raw" module.wasm; then
  echo "module.wasm: metered"
else
  echo "tools/meter.py failed; using the unmetered module" >&2
  cp "$raw" module.wasm
fi
ls -l module.wasm
