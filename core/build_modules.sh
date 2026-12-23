#!/bin/sh
# Builds every module of the game from its crate and copies the .wasm into core/modules/ (never committed).
# The core embeds them with include_bytes!, so run this before `cargo build --release` in core/.
set -e
cd "$(dirname "$0")/.."
mkdir -p core/modules
for m in engine wind_meteors economy features ai pathfinding weapons targeting los_radar orders units players map scripts movement mission presentation; do
  (cd "$m" && sh ./build.sh >/dev/null 2>&1) || { echo "build of $m failed" >&2; (cd "$m" && sh ./build.sh 2>&1 | tail -20) >&2; exit 1; }
  if [ -f "$m/module.wasm" ]; then cp "$m/module.wasm" "core/modules/$m.wasm"; else cp "$m/$m.wasm" "core/modules/$m.wasm"; fi
done
# The other builds of the presentation module, which the core embeds beside the plain one: the multiplayer build
# (docs/multiplayer-implementation.md, section 10.2), the mods build (specs/client-lua.md, section 2) and the one of both. Each is the
# same source with its features, and the plain manifest with each feature's presentation/manifest_<feature>.json's additions.
m=presentation
for features in mp mods "mp mods"; do
  v=presentation_$(echo "$features" | tr ' ' _)
  (cd "$m" && CARGO_FLAGS="--features $(echo "$features" | tr ' ' ,)" sh ./build.sh >/dev/null 2>&1) || { echo "build of $v failed" >&2; (cd "$m" && CARGO_FLAGS="--features $(echo "$features" | tr ' ' ,)" sh ./build.sh 2>&1 | tail -20) >&2; exit 1; }
  cp "$m/manifest.json" "$m/.manifest-variant.json"
  for f in $features; do
    python3 -I tools/manifest.py merge "$m/.manifest-variant.json" "$m/manifest_$f.json" "$m/.manifest-variant.json"
  done
  python3 -I tools/manifest.py embed "$m/.manifest-variant.json" "$m/module.wasm"
  rm -f "$m/.manifest-variant.json"
  # The file as it ships (docs/module-abi.md, section 3.3): the manifest was embedded after build.sh checked its own.
  python3 -I tools/wasm_nan.py "$m/module.wasm" --check || { echo "$v breaks the canonical-NaN rule" >&2; exit 1; }
  cp "$m/module.wasm" "core/modules/$v.wasm"
done
# The mods build of the scripts module (specs/scripts.md, "The value sets"), embedded beside the plain one in the same way: the
# feature mods, and the plain manifest with scripts/manifest_mods.json's additions.
m=scripts
(cd "$m" && CARGO_FLAGS="--features mods" sh ./build.sh >/dev/null 2>&1) || { echo "build of scripts_mods failed" >&2; (cd "$m" && CARGO_FLAGS="--features mods" sh ./build.sh 2>&1 | tail -20) >&2; exit 1; }
python3 -I tools/manifest.py merge "$m/manifest.json" "$m/manifest_mods.json" "$m/.manifest-mods.json"
python3 -I tools/manifest.py embed "$m/.manifest-mods.json" "$m/module.wasm"
rm -f "$m/.manifest-mods.json"
python3 -I tools/wasm_nan.py "$m/module.wasm" --check || { echo "scripts_mods breaks the canonical-NaN rule" >&2; exit 1; }
cp "$m/module.wasm" core/modules/scripts_mods.wasm
# The mods builds of economy, orders, targeting, units and weapons (specs/mods.md, specs/hooks.md), which the core embeds beside the plain
# ones: the same source with the feature mods (the custom keys of #196, the hook raises), and the plain manifest with
# <module>/manifest_mods.json's additions.
for m in economy orders targeting units weapons; do
  (cd "$m" && CARGO_FLAGS="--features mods" sh ./build.sh >/dev/null 2>&1) || { echo "build of ${m}_mods failed" >&2; (cd "$m" && CARGO_FLAGS="--features mods" sh ./build.sh 2>&1 | tail -20) >&2; exit 1; }
  python3 -I tools/manifest.py merge "$m/manifest.json" "$m/manifest_mods.json" "$m/.manifest-mods.json"
  python3 -I tools/manifest.py embed "$m/.manifest-mods.json" "$m/module.wasm"
  rm -f "$m/.manifest-mods.json"
  python3 -I tools/wasm_nan.py "$m/module.wasm" --check || { echo "${m}_mods breaks the canonical-NaN rule" >&2; exit 1; }
  cp "$m/module.wasm" "core/modules/${m}_mods.wasm"
done
# The Lua runtime (specs/lua.md), which the core embeds with its feature mods: built for its window at the mod region's
# start plus 65536 and its table slots from table_size (specs/mods.md, section 3.4). The region starts after the manifest's
# memory and the host's second load region of 4096 pages (core/src/play/host.rs). Needs clang 22.1.8, Binaryen 133, cmake,
# ninja and lua/vendor's submodules (lua/build.sh); LUA_TOOLS, when set, is put before PATH for this build only.
pages=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["memory_pages"])' core/manifest.json)
tsize=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["table_size"])' core/manifest.json)
(cd lua && PATH="${LUA_TOOLS:+$LUA_TOOLS:}$PATH" GLOBAL_BASE=$(((pages + 4096 + 1) * 65536)) TABLE_BASE=$tsize sh ./build.sh >/dev/null 2>&1) || { echo "build of lua failed" >&2; (cd lua && PATH="${LUA_TOOLS:+$LUA_TOOLS:}$PATH" GLOBAL_BASE=$(((pages + 4096 + 1) * 65536)) TABLE_BASE=$tsize sh ./build.sh 2>&1 | tail -20) >&2; exit 1; }
cp lua/lua.wasm core/modules/lua.wasm
# The client scripts' Lua module (specs/client-lua.md), which has its own memory, so no place in the core's.
(cd lua && PATH="${LUA_TOOLS:+$LUA_TOOLS:}$PATH" sh client/build.sh >/dev/null 2>&1) || { echo "build of lua_client failed" >&2; (cd lua && PATH="${LUA_TOOLS:+$LUA_TOOLS:}$PATH" sh client/build.sh 2>&1 | tail -20) >&2; exit 1; }
cp lua/client/lua_client.wasm core/modules/lua_client.wasm
ls -l core/modules
