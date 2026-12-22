#!/bin/sh
# Clippy with warnings as errors: every crate, or the ones named. core, netplay and playtest need the built modules first
# (playtest/build-modules.sh).
set -eu
cd "$(dirname "$0")/.."

# net/fuzz needs a nightly toolchain.
if [ $# -eq 0 ]; then
  # Its own command, so that set -e sees git fail or grep find nothing.
  manifests=$(git ls-files '*/Cargo.toml')
  set -- $(echo "$manifests" | sed 's|/Cargo.toml$||' | grep -vx net/fuzz)
  [ $# -gt 0 ] || { echo "no crates found" >&2; exit 1; }
fi

lint() {
  echo "== $crate $*"
  (cd "$crate" && cargo clippy --locked "$@" -- -D warnings) || failed="$failed
  $crate $*"
}

failed=
for crate; do
  # A crate with a build.sh is a game module, which is only built for wasm32.
  if [ -f "$crate/build.sh" ]; then args="--target wasm32-unknown-unknown"; else args=--all-targets; fi
  # The smoke program, which host-window's tests build, is for Linux only.
  if [ "$crate" = host-window ] && [ "$(uname -s)" != Linux ]; then
    args=--lib
    lint --lib --profile test
  fi
  lint $args
  # Not core's probe feature: it includes a table generated from the kit.
  case "$crate" in
    files) lint --target wasm32-unknown-unknown --no-default-features; lint $args --features mods ;;
    netplay) lint $args --features mods ;;
    presentation) lint $args --features mp ;;
    orders | scripts | targeting | units | weapons) lint $args --features mods ;;
    # --target keeps core's static linking off the procedural macros, which cannot be built with it.
    core) lint $args --features jit --target "$(rustc -vV | sed -n 's/^host: //p')"; lint $args --features mods --target "$(rustc -vV | sed -n 's/^host: //p')" ;;
    playtest) lint $args --features jit; lint $args --features mods ;;
    host) lint $args --features testhooks ;;
  esac
done
[ -z "$failed" ] || { echo "clippy failed:$failed" >&2; exit 1; }
