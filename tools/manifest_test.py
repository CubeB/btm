"""Tests of manifest.py: python3 tools/manifest_test.py"""
import json
import os
import tempfile
import unittest
from unittest import mock

import manifest


class Manifest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def file(self, text):
        path = os.path.join(self.dir.name, "file.json")
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        return path

    def test_a_failed_combine_keeps_the_file(self):
        path = self.file("kept")
        with mock.patch.object(manifest, "COMBINED", path), mock.patch.object(manifest, "combine", side_effect=SystemExit("bad")):
            with self.assertRaises(SystemExit):
                manifest.main(["combine"])
        with open(path, encoding="utf-8") as f:
            self.assertEqual(f.read(), "kept")

    def test_kinds_by_name(self):
        own = manifest.read_module(self.file('{"publishes": {"TARGETING_SET_UNIT": 16, "5000": 8}}'))
        self.assertEqual(own["publishes"], {"96": 16, "5000": 8})
        for bad in ('{"publishes": {"NO_SUCH_KIND": 16}}', '{"publishes": {"TARGETING_SET_UNIT": 16, "96": 16}}'):
            with self.assertRaises(SystemExit):
                manifest.read_module(self.file(bad))

    def test_embed_replaces_its_section(self):
        bare = manifest.HEADER + b"\x00\x03\x01xy"
        once = manifest.embed(bare, {"name": "a" * 200})
        self.assertTrue(once.startswith(bare))
        twice = manifest.embed(once, {"name": "b"})
        self.assertEqual(twice, manifest.embed(bare, {"name": "b"}))
        self.assertTrue(twice.endswith(json.dumps({"name": "b"}, separators=(",", ":")).encode()))


if __name__ == "__main__":
    unittest.main()
