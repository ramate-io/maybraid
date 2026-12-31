"""From wash, run python -m unittest kin.test_kin after building the library."""
import json
import struct
import unittest
from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory

import kit


ROOT = Path(__file__).resolve().parent
LIB = ROOT / "library"


class KinTests(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.out = Path(tmp.name) / "character.glb"

    def test_recipes(self):
        recipes = sorted((ROOT / "recipes").glob("*.json"))
        self.assertEqual(len(recipes), 18)
        for file in recipes:
            with self.subTest(recipe=file.name):
                recipe = json.loads(file.read_text())
                kit.compose(LIB, recipe, self.out)
                model = ROOT / "models" / file.with_suffix(".glb").name
                if model.exists():
                    self.assertEqual(self.out.read_bytes(), model.read_bytes())
                doc, _ = kit.load(self.out)
                self.assertEqual(doc["scenes"][0]["extras"]["recipe"], recipe)

    def test_restyle(self):
        spec = dict(fit="Braidman", palette="ford",
                    swap=dict(head="Braidman.head.2", hair="Braidman.hair.1"))
        kit.compose(LIB, spec, self.out)
        doc, raw = kit.load(self.out)
        self.assertTrue(set(spec["swap"].values()).issubset(n["name"] for n in doc["nodes"]))
        kit.compose(LIB, dict(spec, local={"hair":{"hair":"b96830"}}), self.out)
        other, dyed = kit.load(self.out)
        self.assertEqual(raw, dyed)
        self.assertNotEqual(doc["materials"], other["materials"])

    def test_companions(self):
        for fit in ["Epiphant","Bikanwarda"]:
            swap = dict(hide=fit+".hide.2", ears=fit+".ears.1")
            spec = dict(fit=fit, palette="ford", swap=swap)
            kit.compose(LIB, spec, self.out)
            doc, _ = kit.load(self.out)
            self.assertIn(fit+".gaze.2", [n["name"] for n in doc["nodes"]])
            swap.update(gaze=fit+".gaze.0")
            with self.assertRaises(ValueError):
                kit.compose(LIB, spec, self.out)

    def test_exported_hide(self):
        # Inspect the indexed triangles across every pigment in the final GLB.
        files = list((LIB / "parts").glob("*.hide.*.glb"))
        self.assertEqual(len(files), 6)
        for file in files:
            with self.subTest(part=file.name):
                doc, raw = kit.load(file)
                edges = Counter()
                primitives = doc["meshes"][0]["primitives"]
                position, = {p["attributes"]["POSITION"] for p in primitives}
                vertices = doc["accessors"][position]["count"]
                for prim in primitives:
                    acc = doc["accessors"][prim["indices"]]
                    view = doc["bufferViews"][acc["bufferView"]]
                    start = view["byteOffset"]
                    for a, b, c in struct.iter_unpack("<III", raw[start:start+view["byteLength"]]):
                        edges.update(((a,b), (b,c), (c,a)))
                self.assertEqual(set(edges.values()), {1})
                self.assertTrue(all((b,a) in edges for a,b in edges))
                self.assertEqual(vertices - len(edges)//2 + len(edges)//3, 2)
