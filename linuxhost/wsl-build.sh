#!/bin/bash
# Builds linuxhost inside the WSL mirror (called through tools/hack/wsl-run.sh, cwd ~/btm-play).
set -e
export CARGO_TARGET_DIR=$HOME/target/btm
cd linuxhost
cargo build --release 2>&1 | tail -60
