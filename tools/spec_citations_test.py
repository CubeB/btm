"""Tests of spec_citations.py: python3 tools/spec_citations_test.py"""
import os
import tempfile
import unittest
from unittest import mock

import spec_citations as sc


class Citations(unittest.TestCase):
    def kinds(self, text, own=("engine-core.md",)):
        return [(kind, target) for _, kind, target in sc.citations(text, set(own))]

    def test_paths_under_the_roots(self):
        self.assertEqual(self.kinds("see `docs/module-abi.md`, section 9.3, and interfaces/files.h."),
                         [("path", "docs/module-abi.md"), ("path", "interfaces/files.h")])

    def test_files_of_the_game_are_not_citations(self):
        self.assertEqual(self.kinds("reads `gamedata/sidedata.tdf` and `anims/fx.gaf`, writes `trace.txt`"), [])

    def test_specs_of_the_folder_are_inside(self):
        self.assertEqual(self.kinds("`engine-core.md` and `specs/engine-core.md` and `sim-events.md`"), [("doc", "sim-events.md")])

    def test_headers_and_json(self):
        self.assertEqual(self.kinds("`presentation.h` and `layout.json`"), [("doc", "presentation.h"), ("doc", "layout.json")])

    def test_test_material_is_reported_but_a_readme_there_fails(self):
        self.assertEqual(self.kinds("`tests/replay/map/orders-air.txt` and `runtime/vectors/README.md`"),
                         [("test", "tests/replay/map/orders-air.txt"), ("path", "runtime/vectors/README.md")])

    def test_pins_issues_and_urls(self):
        self.assertEqual(self.kinds("kit `interfaces-v64`, ozgb/btm#25, https://www.rfc-editor.org/rfc/rfc5389."),
                         [("url", "https://www.rfc-editor.org/rfc/rfc5389"), ("pin", "interfaces-v64"), ("issue", "ozgb/btm#25")])

    def test_one_citation_a_line(self):
        self.assertEqual(self.kinds("`docs/view.md` then docs/view.md"), [("path", "docs/view.md")])


class Check(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.specs = os.path.join(self.dir.name, "specs")
        os.mkdir(self.specs)
        self.baseline = os.path.join(self.dir.name, "baseline.txt")

    def spec(self, name, text):
        with open(os.path.join(self.specs, name), "w", encoding="utf-8") as f:
            f.write(text)

    def found(self):
        return sc.scan(self.specs, allow=[r"https://www\.rfc-editor\.org/"])

    def test_new_and_gone(self):
        self.spec("a.md", "`docs/x.md`\nhttps://www.rfc-editor.org/rfc/rfc1\nhttps://example.com/y\n")
        msgs = sc.check(self.found(), ["specs/a.md\tdocs/x.md", "specs/a.md\tdocs/gone.md"])
        self.assertEqual(len(msgs), 2)
        self.assertTrue(msgs[0].startswith("specs/a.md:3: https://example.com/y is outside specs/"))
        self.assertIn("no longer cites docs/gone.md", msgs[1])

    def test_update_only_shrinks(self):
        self.spec("a.md", "`docs/x.md` `docs/new.md`\n")
        with open(self.baseline, "w", encoding="utf-8") as f:
            f.write("specs/a.md\tdocs/x.md\nspecs/a.md\tdocs/gone.md\n")
        with mock.patch.object(sc, "SPECS", self.specs), mock.patch.object(sc, "BASELINE", self.baseline), \
                mock.patch.object(sc, "ALLOW", os.path.join(self.dir.name, "none")), mock.patch("builtins.print"):
            self.assertEqual(sc.main(["--update"]), 0)
            self.assertEqual(sc.read_lines(self.baseline), ["specs/a.md\tdocs/x.md"])
            self.assertEqual(sc.main([]), 1)


if __name__ == "__main__":
    unittest.main()
