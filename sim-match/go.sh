#!/bin/bash
# run through tools/hack/wsl-run.sh: bash sim-match/go.sh MAPNAME TICKS [extra runmatch options]
GAME="/mnt/c/Program Files (x86)/Steam/steamapps/common/Total Annihilation"
MAP="$1"; T="$2"; shift 2
cargo build --release --manifest-path sim-match/Cargo.toml 2>&1 | grep -E "^(warning: unused|error)" -A6 | head -40
[ "${PIPESTATUS[0]}" = 0 ] || { echo BUILD FAILED; exit 1; }
exec timeout ${TMO:-240} sim-match/target/release/runmatch --modules modules --game "$GAME" --map "$MAP" --ticks "$T" "$@"
