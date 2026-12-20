#!/bin/sh
# Builds every game module into core/modules/. KIT names a checkout that holds the kit's tools/wasm_fuel.py and tools/wasm_nan.py.
set -e
cd "$(dirname "$0")/.."
KIT=${KIT:-$HOME/source/repos/byte-tactics-moddable}
export PATH="$HOME/.local/share/btm-playtest-tools/bin:$PATH"
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-1.100.1}
export FUEL_PASS="$KIT/tools/wasm_fuel.py" WASM_FUEL="$KIT/tools/wasm_fuel.py" FUEL_TOOL="$KIT/tools/wasm_fuel.py"
[ -f "$FUEL_PASS" ] || { echo "no $FUEL_PASS: set KIT" >&2; exit 1; }
# The canonical-NaN pass and check (docs/module-abi.md, section 3.3); a NAN_PASS already in the environment wins.
export NAN_PASS="${NAN_PASS:-$KIT/tools/wasm_nan.py}"
[ -f "$NAN_PASS" ] || { echo "no $NAN_PASS: set KIT" >&2; exit 1; }
# Windows (Git Bash or MSYS2): rustc there cannot run a shell script as the linker, so a .cmd beside each ld-wrap.sh runs it.
LINKER_SED=
case "$(uname -s)" in MINGW*|MSYS*) LINKER_SED=';s#ld-wrap[.]sh#.playtest-ld-wrap.cmd#g' ;; esac
mkdir -p core/modules
for m in wind_meteors economy features ai pathfinding weapons targeting los_radar orders units players map scripts movement mission presentation; do
  # The modules' own scripts name the sandbox's /data/tools.
  sed "s#/data/tools/#$KIT/tools/#g$LINKER_SED" "$m/build.sh" > "$m/.playtest-build.sh"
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
sed "s#/data/tools/#$KIT/tools/#g$LINKER_SED" "$m/build.sh" > "$m/.playtest-build.sh"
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
python3 -I "$NAN_PASS" "$m/module.wasm" --check || { echo "presentation_mp breaks the canonical-NaN rule" >&2; exit 1; }
cp "$m/module.wasm" "core/modules/presentation_mp.wasm"
ls -l core/modules/*.wasm
