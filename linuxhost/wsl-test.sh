#!/bin/bash
set -e
export CARGO_TARGET_DIR=$HOME/target/btm
cd linuxhost
cargo test --release viewbuild 2>&1 | tail -30
cargo build --release 2>&1 | grep -E "^(error|warning: unused)|Finished" -A6 | tail -30
