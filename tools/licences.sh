#!/bin/sh
# The licences of the crates every crate here uses (or the ones named), against deny.toml: `sh tools/licences.sh [crate...]`.
# It needs cargo-deny 0.22.1.
set -eu
cd "$(dirname "$0")/.."

# net/fuzz has no lock file.
if [ $# -eq 0 ]; then
  # Its own command, so that set -e sees git fail or grep find nothing.
  manifests=$(git ls-files '*/Cargo.toml')
  set -- $(echo "$manifests" | sed 's|/Cargo.toml$||' | grep -vx net/fuzz)
  [ $# -gt 0 ] || { echo "no crates found" >&2; exit 1; }
fi

failed=
for crate; do
  echo "== $crate"
  cargo deny --locked --all-features --manifest-path "$crate/Cargo.toml" check -A license-exception-not-encountered licenses || failed="$failed $crate"
done
[ -z "$failed" ] || { echo "a licence is refused in:$failed" >&2; exit 1; }
