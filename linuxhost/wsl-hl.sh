#!/bin/bash
# Runs the built host headless from the mirror: wsl-hl.sh [btm-linux options]   (call through tools/hack/wsl-run.sh)
GAME="/mnt/c/Program Files (x86)/Steam/steamapps/common/Total Annihilation"
exec "$HOME/target/btm/release/btm-linux" --game "$GAME" --module "$HOME/btm-play/presentation/module.wasm" --headless --mute "$@"
