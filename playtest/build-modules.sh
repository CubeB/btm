#!/bin/sh
# Builds every game module into core/modules/.
set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.local/share/btm-playtest-tools/bin:$PATH"
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-1.100.1}
# Windows (Git Bash or MSYS2): rustc there cannot run a shell script as the linker, so a .cmd beside each ld-wrap.sh runs it.
LINKER_SED=
case "$(uname -s)" in MINGW*|MSYS*) LINKER_SED='s#ld-wrap[.]sh#.playtest-ld-wrap.cmd#g' ;; esac
mkdir -p core/modules
for m in engine wind_meteors economy features ai pathfinding weapons targeting los_radar orders units players map scripts movement mission presentation; do
  sed "$LINKER_SED" "$m/build.sh" > "$m/.playtest-build.sh"
  [ -z "$LINKER_SED" ] || printf '@sh "%%~dp0ld-wrap.sh" %%*\r\n' > "$m/.playtest-ld-wrap.cmd"
  if ! (cd "$m" && sh ./.playtest-build.sh) > "core/modules/$m.log" 2>&1; then
    rm -f "$m/.playtest-build.sh" "$m/.playtest-ld-wrap.cmd"; echo "build of $m failed" >&2; tail -20 "core/modules/$m.log" >&2; exit 1
  fi
  rm -f "$m/.playtest-build.sh" "$m/.playtest-ld-wrap.cmd"
  if [ -f "$m/module.wasm" ]; then cp "$m/module.wasm" "core/modules/$m.wasm"; else cp "$m/$m.wasm" "core/modules/$m.wasm"; fi
done
# The multiplayer build of the presentation module (docs/multiplayer-implementation.md, section 10.2): the same source with the feature mp.
# btm-playtest loads it; core play and every judged path load the plain one above.
m=presentation
sed "$LINKER_SED" "$m/build.sh" > "$m/.playtest-build.sh"
[ -z "$LINKER_SED" ] || printf '@sh "%%~dp0ld-wrap.sh" %%*\r\n' > "$m/.playtest-ld-wrap.cmd"
if ! (cd "$m" && CARGO_FLAGS="--features mp" sh ./.playtest-build.sh) > "core/modules/presentation_mp.log" 2>&1; then
  rm -f "$m/.playtest-build.sh" "$m/.playtest-ld-wrap.cmd"; echo "build of presentation_mp failed" >&2; tail -20 "core/modules/presentation_mp.log" >&2; exit 1
fi
rm -f "$m/.playtest-build.sh" "$m/.playtest-ld-wrap.cmd"
# Its manifest is the plain one with presentation/manifest_mp.json's additions (the group netlobby), put in place of the one
# build.sh embedded. An addition that names a group the plain manifest has already fails the build.
python3 -I tools/manifest.py merge "$m/manifest.json" "$m/manifest_mp.json" "$m/.playtest-manifest-mp.json"
python3 -I tools/manifest.py embed "$m/.playtest-manifest-mp.json" "$m/module.wasm"
rm -f "$m/.playtest-manifest-mp.json"
# The file as it ships: the manifest was embedded after the build's own check.
python3 -I tools/wasm_nan.py "$m/module.wasm" --check || { echo "presentation_mp breaks the canonical-NaN rule" >&2; exit 1; }
cp "$m/module.wasm" "core/modules/presentation_mp.wasm"
# The mods build of the scripts module (specs/scripts.md, "The value sets"), as core/build_modules.sh builds it: the feature mods, and the
# plain manifest with scripts/manifest_mods.json's additions. Core embeds it with its feature mods; nothing loads it yet.
m=scripts
sed "$LINKER_SED" "$m/build.sh" > "$m/.playtest-build.sh"
[ -z "$LINKER_SED" ] || printf '@sh "%%~dp0ld-wrap.sh" %%*\r\n' > "$m/.playtest-ld-wrap.cmd"
if ! (cd "$m" && CARGO_FLAGS="--features mods" sh ./.playtest-build.sh) > "core/modules/scripts_mods.log" 2>&1; then
  rm -f "$m/.playtest-build.sh" "$m/.playtest-ld-wrap.cmd"; echo "build of scripts_mods failed" >&2; tail -20 "core/modules/scripts_mods.log" >&2; exit 1
fi
rm -f "$m/.playtest-build.sh" "$m/.playtest-ld-wrap.cmd"
python3 -I tools/manifest.py merge "$m/manifest.json" "$m/manifest_mods.json" "$m/.playtest-manifest-mods.json"
python3 -I tools/manifest.py embed "$m/.playtest-manifest-mods.json" "$m/module.wasm"
rm -f "$m/.playtest-manifest-mods.json"
python3 -I tools/wasm_nan.py "$m/module.wasm" --check || { echo "scripts_mods breaks the canonical-NaN rule" >&2; exit 1; }
cp "$m/module.wasm" "core/modules/scripts_mods.wasm"
# The mods builds of orders, targeting, units and weapons (specs/mods.md, specs/hooks.md), as core/build_modules.sh builds them: the feature
# mods, and the plain manifest with <module>/manifest_mods.json's additions. Core embeds them with its feature mods.
for m in orders targeting units weapons; do
  sed "$LINKER_SED" "$m/build.sh" > "$m/.playtest-build.sh"
  [ -z "$LINKER_SED" ] || printf '@sh "%%~dp0ld-wrap.sh" %%*\r\n' > "$m/.playtest-ld-wrap.cmd"
  if ! (cd "$m" && CARGO_FLAGS="--features mods" sh ./.playtest-build.sh) > "core/modules/${m}_mods.log" 2>&1; then
    rm -f "$m/.playtest-build.sh" "$m/.playtest-ld-wrap.cmd"; echo "build of ${m}_mods failed" >&2; tail -20 "core/modules/${m}_mods.log" >&2; exit 1
  fi
  rm -f "$m/.playtest-build.sh" "$m/.playtest-ld-wrap.cmd"
  python3 -I tools/manifest.py merge "$m/manifest.json" "$m/manifest_mods.json" "$m/.playtest-manifest-mods.json"
  python3 -I tools/manifest.py embed "$m/.playtest-manifest-mods.json" "$m/module.wasm"
  rm -f "$m/.playtest-manifest-mods.json"
  python3 -I tools/wasm_nan.py "$m/module.wasm" --check || { echo "${m}_mods breaks the canonical-NaN rule" >&2; exit 1; }
  cp "$m/module.wasm" "core/modules/${m}_mods.wasm"
done
# The Lua runtime (specs/lua.md), which the core embeds with its feature mods: built for its window at the mod region's
# start plus 65536 and its table slots from table_size (specs/mods.md, section 3.4). The region starts after the manifest's
# memory and the host's second load region of 4096 pages (core/src/play/host.rs). Needs clang 22.1.8, Binaryen 133, cmake,
# ninja and lua/vendor's submodules (lua/build.sh); LUA_TOOLS, when set, is put before PATH for this build only.
pages=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["memory_pages"])' core/manifest.json)
tsize=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["table_size"])' core/manifest.json)
(cd lua && PATH="${LUA_TOOLS:+$LUA_TOOLS:}$PATH" GLOBAL_BASE=$(((pages + 4096 + 1) * 65536)) TABLE_BASE=$tsize sh ./build.sh) > core/modules/lua.log 2>&1 || { echo "build of lua failed" >&2; tail -20 core/modules/lua.log >&2; exit 1; }
cp lua/lua.wasm core/modules/lua.wasm
ls -l core/modules/*.wasm
