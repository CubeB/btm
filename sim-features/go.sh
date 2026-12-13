#!/bin/bash
# run through tools/hack/wsl-run.sh: bash sim-features/go.sh [dumpfeatures args...]   (default: Show Down)
GAME="/mnt/c/Program Files (x86)/Steam/steamapps/common/Total Annihilation"
cargo build --release --manifest-path sim-features/Cargo.toml 2>&1 | grep -E "^(warning|error)" -A6 | head -40
[ "${PIPESTATUS[0]}" = 0 ] || { echo BUILD FAILED; exit 1; }
if [ $# -eq 0 ]; then set -- --map "Show Down"; fi
exec sim-features/target/release/dumpfeatures --game "$GAME" "$@"
