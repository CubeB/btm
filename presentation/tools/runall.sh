#!/bin/sh
# Replays recordings through ../module.wasm with the local host: runall.sh [scenario...]
# Needs bins/<scenario>.bin (export.py) and files.json (gen_files.py, calib.py); HOPT=--nospeech leaves the speech out.
cd "$(dirname "$0")"
L=${@:-$(ls /data/reference/presentation)}
for s in $L; do node harness.js ../module.wasm bins/$s.bin files.json $HOPT 2>&1 | tail -${TAILN:-12}; done
