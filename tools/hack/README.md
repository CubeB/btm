# Local WSL build hack (unofficial, not for commit)
Builds run inside WSL Ubuntu on a mirror at ~/btm-play (LF line endings), lowest priority, 2 jobs, one at a time.
- wsl-sync.sh: rsync /mnt/c/BTM -> ~/btm-play (skips .git, target*, *.wasm, linuxhost/shots; strips CR). Fast on repeat.
- wsl-run.sh CMD...: lock + sync + run CMD from ~/btm-play under nice 19, CARGO_BUILD_JOBS=2, cargo env sourced.
- build-modules.sh [name...]: builds all 16 wasm modules (or the named ones) into ~/btm-play/modules/<name>.wasm.
  Skips up-to-date modules, validates with wasm-tools, prints "name ok <bytes>" or "name FAILED <error>".
  Fuel pass comes from /mnt/c/btm-kit/tools/wasm_fuel.py (override with FUEL=...). Logs: /tmp/btm-build-<name>.log.
Always call from PowerShell via a script file, never cargo on Windows:
  wsl -d Ubuntu -- bash -l /mnt/c/BTM/tools/hack/wsl-run.sh bash tools/hack/build-modules.sh [name...]
  wsl -d Ubuntu -- bash -l /mnt/c/BTM/tools/hack/wsl-run.sh cargo build --release --manifest-path sim/Cargo.toml
Result files appear in WSL at ~/btm-play/modules (Windows: \wsl$\Ubuntu\root\btm-play\modules).
