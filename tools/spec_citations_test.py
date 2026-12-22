"""Tests of spec_citations.py: python3 tools/spec_citations_test.py"""
import json
import os
import tempfile
import unittest
from unittest import mock

import spec_citations as sc

KIT = {"layout.json", "docs/module-abi.md", "interfaces/presentation.h", "tests/replay/map/orders-air.txt"}


class Citations(unittest.TestCase):
    def kinds(self, text, own=("engine-core.md",)):
        return [(kind, target) for _, kind, target in sc.citations(text, set(own))]

    def test_paths_under_the_roots(self):
        self.assertEqual(self.kinds("see `docs/module-abi.md`, section 9.3, and interfaces/files.h."),
                         [("path", "docs/module-abi.md"), ("path", "interfaces/files.h")])

    def test_kit_citations(self):
        self.assertEqual(self.kinds("`kit:docs/module-abi.md`, section 9.3, and `kit:layout.json`."),
                         [("kit", "docs/module-abi.md"), ("kit", "layout.json")])

    def test_files_of_the_game_are_not_citations(self):
        self.assertEqual(self.kinds("reads `gamedata/sidedata.tdf` and `anims/fx.gaf`, writes `trace.txt`"),
                         [("name", "gamedata/sidedata.tdf"), ("name", "anims/fx.gaf")])

    def test_specs_of_the_folder_are_inside(self):
        self.assertEqual(self.kinds("`engine-core.md` and `specs/engine-core.md` and `sim-events.md`"), [("doc", "sim-events.md")])

    def test_headers_and_json(self):
        self.assertEqual(self.kinds("`presentation.h` and `layout.json`"), [("doc", "presentation.h"), ("doc", "layout.json")])

    def test_test_material_without_the_prefix_fails(self):
        self.assertEqual(self.kinds("`tests/replay/map/orders-air.txt` and `runtime/vectors/README.md`"),
                         [("path", "tests/replay/map/orders-air.txt"), ("path", "runtime/vectors/README.md")])

    def test_pins_issues_and_urls(self):
        self.assertEqual(self.kinds("kit `interfaces-v64`, ozgb/btm#25, https://www.rfc-editor.org/rfc/rfc5389."),
                         [("url", "https://www.rfc-editor.org/rfc/rfc5389"), ("pin", "interfaces-v64"), ("issue", "ozgb/btm#25")])

    def test_relative_paths(self):
        self.assertEqual(self.kinds("see ./docs/a.md and ../docs/b.md"), [("path", "./docs/a.md"), ("path", "../docs/b.md")])

    def test_kit_outside_backticks(self):
        self.assertEqual(self.kinds("see kit:docs/a.md, not `kit:docs/b.md`"), [("kit", "docs/b.md"), ("unticked", "kit:docs/a.md")])

    def test_kit_in_any_code(self):
        self.assertEqual(self.kinds("a `see kit:docs/a.md here` b"), [("kit", "docs/a.md")])
        self.assertEqual(self.kinds("```\nkit:docs/a.md\n```\nkit:docs/b.md"), [("kit", "docs/a.md"), ("unticked", "kit:docs/b.md")])

    def test_a_code_span_across_lines(self):
        self.assertEqual(self.kinds("a `x\ny` (`kit:docs/a.md`, 3.3"), [("kit", "docs/a.md")])

    def test_a_quote_mark_in_code_opens_no_quotation(self):
        self.assertEqual(self.kinds('a "x" b `"` c docs/y.md "d" e'), [("path", "docs/y.md")])

    def test_the_mount_point_in_a_quotation(self):
        self.assertEqual(self.kinds('"see /data/docs/a.md"'), [("kit", "docs/a.md")])

    def test_a_path_in_a_quotation_is_the_kits(self):
        self.assertEqual(self.kinds('the reason ("load: no step\nof docs/schedule.md is its own") and docs/x.md'),
                         [("kit", "docs/schedule.md"), ("path", "docs/x.md")])

    def test_ticked_names_with_a_folder(self):
        self.assertEqual(self.kinds("`fuel/metered.wat` and `sounds/` and `./a/b.txt` and `<a>/<b>.txt`"),
                         [("name", "fuel/metered.wat"), ("name", "a/b.txt")])

    def test_one_citation_a_line(self):
        self.assertEqual(self.kinds("`docs/view.md` then docs/view.md"), [("path", "docs/view.md")])


class Kit(unittest.TestCase):
    def test_own_pin_is_the_kit_line_of_section_8(self):
        text = "# x\n\n## 7. Examples\n\nKit `interfaces-v9`.\n\n## 8. Kit version\n\nSince `interfaces-v100` ...\n\nKit `interfaces-v123` and `reference-traces-v68`.\n"
        self.assertEqual(sc.own_pin(text), "interfaces-v123")
        self.assertIsNone(sc.own_pin("## 8. Versions\n\nprotocol 5\n"))

    def test_in_kit(self):
        self.assertTrue(sc.in_kit("docs/module-abi.md", KIT))
        self.assertTrue(sc.in_kit("docs/", KIT))
        self.assertTrue(sc.in_kit("tests/replay", KIT))
        self.assertTrue(sc.in_kit("tests/replay/<subsystem>/<file>", KIT))
        self.assertTrue(sc.in_kit("interfaces/<subsystem>.h", KIT))
        self.assertTrue(sc.in_kit("tests/replay/map/<name>.txt", KIT))
        self.assertFalse(sc.in_kit("tests/replay/<name>.txt", KIT))
        self.assertFalse(sc.in_kit("docs/module-ab", KIT))
        self.assertFalse(sc.in_kit("docs/schedule.md", KIT))
        self.assertFalse(sc.in_kit("interfaces/<subsystem>.c", KIT))

    def test_kit_folder(self):
        self.assertEqual(sc.kit_folder("map/orders-air.txt", KIT), "tests/replay/")
        self.assertEqual(sc.kit_folder("map/<name>.txt", KIT), "tests/replay/")
        self.assertIsNone(sc.kit_folder("anims/fx.gaf", KIT))

    def test_manifest_forms(self):
        listed = [{"path": "a.md", "sha256": "0", "size": 1}]
        both = {"a.md", "MANIFEST.json"}
        self.assertEqual(sc.manifest_paths({"files": listed}), both)
        self.assertEqual(sc.manifest_paths({"files": {"a.md": {"sha256": "0"}}}), both)
        self.assertEqual(sc.manifest_paths(["a.md"]), both)


class Check(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.specs = os.path.join(self.dir.name, "specs")
        os.mkdir(self.specs)
        self.kits = os.path.join(self.dir.name, "manifests")
        os.mkdir(self.kits)
        self.baseline = os.path.join(self.dir.name, "baseline.txt")

    def spec(self, name, text):
        with open(os.path.join(self.specs, name), "w", encoding="utf-8") as f:
            f.write(text)

    def kit(self, pin, paths):
        with open(os.path.join(self.kits, pin + ".json"), "w", encoding="utf-8") as f:
            json.dump({"version": {"interfaces": pin}, "files": [{"path": p, "sha256": "0", "size": 0} for p in paths]}, f)

    def check(self, baseline=()):
        found, pins = sc.scan(self.specs, allow=[r"https://www\.rfc-editor\.org/"])
        return sc.check(found, pins, list(baseline), sc.manifests(self.kits))

    def test_new_and_gone(self):
        self.spec("a.md", "`docs/x.md`\nhttps://www.rfc-editor.org/rfc/rfc1\nhttps://example.com/y\n")
        msgs = self.check(["specs/a.md\tdocs/x.md", "specs/a.md\tdocs/gone.md"])
        self.assertEqual(len(msgs), 2)
        self.assertTrue(msgs[0].startswith("specs/a.md:3: https://example.com/y is outside specs/"))
        self.assertIn("no longer cites docs/gone.md", msgs[1])

    def test_kit_citations_check_against_the_specs_own_pin(self):
        self.kit("interfaces-v1", ["docs/old.md"])
        self.kit("interfaces-v2", ["docs/module-abi.md"])
        self.spec("a.md", "`kit:docs/module-abi.md`\n`kit:docs/old.md`\n\n## 8. Kit version\n\nKit `interfaces-v2`.\n")
        self.assertEqual(self.check(), ["specs/a.md:2: kit:docs/old.md is not in the kit interfaces-v2 (%s/interfaces-v2.json)"
                                        % os.path.relpath(sc.MANIFESTS, sc.ROOT)])

    def test_a_spec_without_a_pin_checks_against_the_newest_kit(self):
        self.kit("interfaces-v9", ["docs/old.md"])
        self.kit("interfaces-v10", ["docs/new.md"])
        self.spec("TEMPLATE.md", "`kit:docs/new.md`\n")
        self.assertEqual(self.check(), [])

    def test_a_spec_that_cites_the_kit_needs_a_pin(self):
        self.kit("interfaces-v10", ["docs/new.md"])
        self.spec("a.md", "`kit:docs/new.md`\n`kit:docs/x.md`\n")
        self.spec("b.md", "no kit here\n")
        self.assertEqual(self.check(), ["specs/a.md: cites the kit but no Kit line opens its section 8: add \"Kit `interfaces-vNN`\" there"])

    def test_a_name_without_its_folder_fails(self):
        self.kit("interfaces-v2", ["reference/core/fuel/metered.wat"])
        self.spec("a.md", "`fuel/metered.wat` `units/` `gamedata/x.tdf`\n\n## 8. Kit version\n\nKit `interfaces-v2`.\n")
        self.assertEqual(self.check(), ["specs/a.md:1: fuel/metered.wat names a file of the kit interfaces-v2 without its folder: "
                                        "cite it as kit:reference/core/fuel/metered.wat"])

    def test_a_name_beside_its_kit_citation_passes(self):
        self.kit("interfaces-v2", ["reference/core/fuel/metered.wat"])
        self.spec("a.md", "`fuel/metered.wat` (`kit:reference/core/fuel/metered.wat`)\n\n## 8. Kit version\n\nKit `interfaces-v2`.\n")
        self.assertEqual(self.check(), [])

    def test_a_name_in_a_spec_without_a_pin_checks_against_the_newest_kit(self):
        self.kit("interfaces-v2", ["reference/core/fuel/metered.wat"])
        self.spec("a.md", "`fuel/metered.wat`\n")
        self.assertEqual(len(self.check()), 1)

    def test_a_pin_with_no_manifest_fails(self):
        self.spec("a.md", "## 8. Kit version\n\nKit `interfaces-v3` and `reference-traces-v1`.\n")
        msgs = self.check()
        self.assertEqual(len(msgs), 1)
        self.assertIn("its kit interfaces-v3 has no manifest", msgs[0])

    def test_update_only_shrinks(self):
        self.spec("a.md", "`docs/x.md` `docs/new.md`\n")
        with open(self.baseline, "w", encoding="utf-8") as f:
            f.write("specs/a.md\tdocs/x.md\nspecs/a.md\tdocs/gone.md\n")
        with mock.patch.object(sc, "SPECS", self.specs), mock.patch.object(sc, "BASELINE", self.baseline), \
                mock.patch.object(sc, "MANIFESTS", self.kits), \
                mock.patch.object(sc, "ALLOW", os.path.join(self.dir.name, "none")), mock.patch("builtins.print"):
            self.assertEqual(sc.main(["--update"]), 0)
            self.assertEqual(sc.read_lines(self.baseline), ["specs/a.md\tdocs/x.md"])
            self.assertEqual(sc.main([]), 1)


if __name__ == "__main__":
    unittest.main()
