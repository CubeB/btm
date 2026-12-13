#!/bin/bash
# Opens the game window from a Windows checkout through WSL.
#   wsl -d Ubuntu -- bash -l /mnt/c/BTM/linuxhost/play.sh [options of btm-linux]
#   ... play.sh                        the menus (Single Player, Skirmish, Start reaches a match)
#   ... play.sh --match "Show Down"    straight into a match
#   ... play.sh --sim fake ...         the stand-in simulation instead of the real modules
# It syncs the checkout into the WSL mirror (~/btm-play), builds what changed at low priority
# (tools/hack/wsl-run.sh), then runs the host with the window.
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")
game=${BTM_GAME:-/mnt/c/Program Files (x86)/Steam/steamapps/common/Total Annihilation}
bash "$root/tools/hack/wsl-run.sh" bash tools/hack/build-modules.sh >&2
bash "$root/tools/hack/wsl-run.sh" bash linuxhost/wsl-build.sh >&2
exec "$HOME/target/btm/release/btm-linux" --game "$game" --module "$HOME/btm-play/presentation/module.wasm" "$@"
