# Sourced by build.sh and client/build.sh from this folder: checks the tools, builds wasi-libc, and starts the compile
# of Lua's own sources into $obj, which the caller names, with its $lua_defines if any, leaving the compiles' process IDs in $pids.
here=$PWD
work=$here/work
CC=${CC:-clang}
WASM_TOOLS=${WASM_TOOLS:-wasm-tools}; export WASM_TOOLS
WASM_OPT=${WASM_OPT:-wasm-opt}

"$CC" --version | grep -qE 'clang version 22\.1\.8( |$)' || { echo "build: clang 22.1.8 is required" >&2; exit 1; }
"$WASM_OPT" --version | grep -qE '^wasm-opt version 133( |$)' || { echo "build: wasm-opt (Binaryen) 133 is required" >&2; exit 1; }
"$WASM_TOOLS" --version | grep -qE '^wasm-tools 1\.262\.0( |$)' || { echo "build: wasm-tools 1.262.0 is required" >&2; exit 1; }
[ -f vendor/lua/lapi.c ] && [ -f vendor/wasi-libc/CMakeLists.txt ] || { echo "build: run git submodule update --init lua/vendor" >&2; exit 1; }

# The module flags (core/manifest.json build_flags) for every object, libc included.
flags="-mcpu=mvp -msign-ext -mbulk-memory -mmutable-globals -mno-nontrapping-fptoint"

mkdir -p "$work"
# wasi-libc's build links nothing static against the builtins; it only wants a file to copy.
[ -f "$work/empty.a" ] || llvm-ar --format=gnu qc "$work/empty.a"
if [ ! -f "$work/wasi-libc/build.ninja" ]; then
  cmake -G Ninja -S vendor/wasi-libc -B "$work/wasi-libc" -DCMAKE_C_COMPILER="$CC" -DCMAKE_AR="$(command -v llvm-ar)" \
    -DCMAKE_NM="$(command -v llvm-nm)" -DCMAKE_RANLIB="$(command -v llvm-ranlib)" -DTARGET_TRIPLE=wasm32-wasip1 \
    -DBUILD_SHARED=OFF -DSETJMP=OFF -DBINDINGS_TARGET=OFF -DUSE_WASM_COMPONENT_LD=OFF -DBUILD_TESTS=OFF \
    -DBUILTINS_LIB="$work/empty.a" -DCMAKE_C_FLAGS="$flags" >/dev/null
fi
ninja -C "$work/wasi-libc" >/dev/null
sys=$work/wasi-libc/sysroot

# Left out: lua.c, linit.c, ltests.c, onelua.c and the io, os, package and debug libraries.
lua_srcs="lapi lcode lctype ldebug ldo ldump lfunc lgc llex lmem lobject lopcodes lparser lstate lstring ltable ltm
  lundump lvm lzio lauxlib lbaselib lcorolib lmathlib lstrlib ltablib lutf8lib"
rm -rf "$obj"
mkdir -p "$obj"
cflags="--target=wasm32-wasip1 --sysroot=$sys -O2 $flags -I$here/src/shim -include $here/src/config.h -I$here/vendor/lua ${lua_defines:-}"
pids=
for f in $lua_srcs; do
  # shellcheck disable=SC2086
  "$CC" $cflags -DBTM_SRC_$f -c "vendor/lua/$f.c" -o "$obj/$f.o" & pids="$pids $!"
done
