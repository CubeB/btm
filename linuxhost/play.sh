#!/bin/bash
# Runs the Linux host from WSL against a Windows checkout.
#   wsl -d Ubuntu -- bash -l /mnt/c/BTM/linuxhost/play.sh [options of btm-linux]
# The Windows checkout has CRLF shell scripts, which sh refuses, so this builds from a clone inside WSL
# (~/btm-play, LF line endings, and a much faster disk than /mnt/c). The clone follows the checkout's HEAD;
# linuxhost/ itself is copied as it is on disk, since it is not committed.
set -e
here=$(cd "$(dirname "$0")" && pwd)
src=$(dirname "$here")
work=${BTM_WORK:-$HOME/btm-play}
game=${BTM_GAME:-/mnt/c/Program Files (x86)/Steam/steamapps/common/Total Annihilation}
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

if [ ! -d "$work/.git" ]; then
  git -c core.autocrlf=false clone -q "$src" "$work"
fi
head=$(git -C "$src" rev-parse HEAD)
if [ "$(git -C "$work" rev-parse HEAD)" != "$head" ]; then
  git -C "$work" fetch -q origin
  git -C "$work" -c advice.detachedHead=false checkout -q "$head"
fi
mkdir -p "$work/linuxhost"
(cd "$here" && tar cf - --exclude=target .) | (cd "$work/linuxhost" && tar xf -)
sed -i 's/\r$//' "$work"/linuxhost/*.sh

export BTM_GAME="$game"
export CARGO_TARGET_DIR="$work/target"
exec sh "$work/linuxhost/run.sh" "$@"
