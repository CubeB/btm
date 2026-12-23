#!/usr/bin/env python3
"""Puts mods into a mod store and prints the digest of each (specs/mods.md, section 4.2).

usage: python3 -I tools/mod_store.py STORE MOD_FOLDER...

A mod's folder holds its mod.json and the files its parts name. A part whose digest is not its file's is an error, with the
right digest; with --fix before STORE the mod.json is corrected instead.
"""
import hashlib
import json
import re
import sys
from pathlib import Path


def put(store, data):
    digest = hashlib.sha256(data).hexdigest()
    at = store / "blobs" / digest[:2] / digest
    at.parent.mkdir(parents=True, exist_ok=True)
    at.write_bytes(data)
    return digest


def add(store, folder, fix):
    manifest = (folder / "mod.json").read_bytes()
    for part in json.loads(manifest).get("parts", []):
        name = part.get("name") or part.get("path")
        digest = put(store, (folder / name.replace("\\", "/")).read_bytes())
        if digest == part["digest"]:
            continue
        if not fix:
            sys.exit(f"{folder}/mod.json: {name} is {digest}")
        # the first place with the old digest is this part's: the parts go in order
        manifest = re.sub(re.escape(part["digest"].encode()), digest.encode(), manifest, count=1)
    if fix:
        (folder / "mod.json").write_bytes(manifest)
    return put(store, manifest)


def main(args):
    fix = args[:1] == ["--fix"]
    args = args[fix:]
    if len(args) < 2:
        sys.exit(__doc__)
    for folder in map(Path, args[1:]):
        print(add(Path(args[0]), folder, fix))


main(sys.argv[1:])
