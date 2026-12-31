"""Run with python -m unittest test_kit from the wash directory."""
from pathlib import Path
import json
from tempfile import TemporaryDirectory
import unittest

import kit


class ThawTests(unittest.TestCase):
    def setUp(self):
        self.library = kit.HERE / "library"
        self.catalog = json.loads((self.library / "catalog.json").read_text())
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name) / "cast.glb"

    def model(self, **spec):
        kit.compose(self.library, spec, self.path)
        return kit.load(self.path)

    def test_proof_recipes(self):
        recipes = list((kit.HERE / "proofs/assembled").glob("*.json"))
        self.assertEqual(len(recipes), 15)
        for file in recipes:
            with self.subTest(name=file.name):
                doc, raw = self.model(**json.loads(file.read_text()))
                if file.with_suffix(".glb").exists():
                    self.assertEqual(file.with_suffix(".glb").read_bytes(), self.path.read_bytes())
                self.assertEqual(len(doc["nodes"]), len(doc["meshes"]))
                for view in doc["bufferViews"]:
                    self.assertEqual(view["byteOffset"] % 4, 0)
                    self.assertLessEqual(view["byteOffset"] + view["byteLength"], len(raw))

    def test_recolor_keeps_geometry_and_confines_local_change(self):
        doc, raw = self.model(fit="Braidman", palette="snow")
        other, new = self.model(fit="Braidman", palette="snow", local={"cape":{"red":"2a2e6b"}})
        self.assertEqual(raw, new)
        self.assertNotEqual(doc["materials"], other["materials"])
        for node in other["nodes"]:
            idx = node["mesh"]
            regions = other["meshes"][idx]["primitives"]
            dyes = [other["materials"][r["material"]]["extras"]["srgb"] for r in regions]
            self.assertEqual("2a2e6b" in dyes, node["extras"]["slot"] == "cape")

    def test_compatible_swaps_and_removals(self):
        for fit, spec in self.catalog["fits"].items():
            for key, part in self.catalog["parts"].items():
                slot = part["slot"]
                if part["fit"] not in (fit, "clasp") or slot not in spec["slots"]:
                    continue
                doc, _ = self.model(fit=fit, palette="ford", swap={slot:key})
                self.assertIn(key, {n["name"] for n in doc["nodes"]})
                if slot == "clasp":
                    clasp = next(n for n in doc["nodes"] if n["name"] == key)
                    self.assertEqual(clasp["translation"], spec["socket"]["translation"])
            for slot in spec["optional"]:
                doc, _ = self.model(fit=fit, palette="dusk", swap={slot:""})
                self.assertNotIn(slot, {n["extras"]["slot"] for n in doc["nodes"]})

    def test_invalid_slots_and_colors(self):
        for change in [{"swap":{"cape":"Wumbus.apron"}}, {"swap":{"face":"Mygr.face"}},
                       {"local":{"cape":{"unknown":"112233"}}}, {"dyes":{"red":"ddd"}}]:
            with self.assertRaises(ValueError):
                self.model(fit="Braidman", palette="ford", **change)
