"""Tests of mod_store.py: python3 tools/mod_store_test.py"""
import hashlib
import json
import tempfile
import unittest
from pathlib import Path

import mod_store


class Fix(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.mod = Path(self.dir.name) / "mod"
        self.mod.mkdir()

    def fixed(self, files, digests, extra=""):
        for name, text in files.items():
            (self.mod / name).write_text(text)
        parts = ", ".join(f'{{"kind": "lua", "digest": "{d}",  "name": "{n}"}}' for n, d in zip(files, digests))
        (self.mod / "mod.json").write_text(f'{{"name": "M"{extra},\n "parts": [{parts}]}}\n')
        mod_store.add(Path(self.dir.name) / "store", self.mod, True)
        return (self.mod / "mod.json").read_text()

    def test_parts_of_one_digest_get_their_own(self):
        old = hashlib.sha256(b"a").hexdigest()
        text = self.fixed({"a.lua": "a", "b.lua": "b", "c.lua": "c"}, [old, old, old])
        got = {p["name"]: p["digest"] for p in json.loads(text)["parts"]}
        self.assertEqual(got, {n: hashlib.sha256(n[:1].encode()).hexdigest() for n in ("a.lua", "b.lua", "c.lua")})

    def test_the_rest_of_the_manifest_stays(self):
        text = self.fixed({"a.lua": "a"}, ["0"], ', "description": "0 \\"digest\\": 0"')
        self.assertEqual(text.replace(hashlib.sha256(b"a").hexdigest(), "0"), '{"name": "M", "description": "0 \\"digest\\": 0",\n "parts": [{"kind": "lua", "digest": "0",  "name": "a.lua"}]}\n')


if __name__ == "__main__":
    unittest.main()
