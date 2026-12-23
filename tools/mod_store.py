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


def set_digests(manifest, digests):
    """The manifest's text with its parts' digests replaced, in order, and nothing else changed."""
    text = manifest.decode()
    start = re.search(r'"parts"\s*:\s*', text).end()
    end = json.JSONDecoder().raw_decode(text, start)[1]
    places = [m.span(1) for m in re.finditer(r'"digest"\s*:\s*"([^"]*)"', text[start:end])]
    if len(places) != len(digests):
        sys.exit("mod.json: its parts have a digest key that is not a part's: correct the digests by hand")
    for (a, b), digest in reversed(list(zip(places, digests))):
        text = text[: start + a] + digest + text[start + b :]
    return text.encode()


def add(store, folder, fix):
    manifest = (folder / "mod.json").read_bytes()
    digests = []
    for part in json.loads(manifest).get("parts", []):
        name = part.get("name") or part.get("path")
        digest = put(store, (folder / name.replace("\\", "/")).read_bytes())
        digests.append(digest)
        if digest == part["digest"]:
            continue
        if not fix:
            sys.exit(f"{folder}/mod.json: {name} is {digest}")
    if fix and digests:
        manifest = set_digests(manifest, digests)
        (folder / "mod.json").write_bytes(manifest)
    return put(store, manifest)


def main(args):
    fix = args[:1] == ["--fix"]
    args = args[fix:]
    if len(args) < 2:
        sys.exit(__doc__)
    for folder in map(Path, args[1:]):
        print(add(Path(args[0]), folder, fix))


if __name__ == "__main__":
    main(sys.argv[1:])
