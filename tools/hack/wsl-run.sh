#!/bin/bash
# Usage: wsl-run.sh CMD...   (one build at a time, lowest priority, 2 jobs, from ~/btm-play)
[ $# -gt 0 ] || { echo "usage: wsl-run.sh CMD..." >&2; exit 2; }
HERE="$(cd "$(dirname "$0")" && pwd)"
exec 9>/tmp/btm-build.lock
flock 9
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
export CARGO_BUILD_JOBS=2
nice -n 19 bash "$HERE/wsl-sync.sh" || exit $?
cd "$HOME/btm-play" || exit 1
exec nice -n 19 "$@"
