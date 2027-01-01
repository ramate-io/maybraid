"""After rebuilding, run python -m unittest kin.test_atlas from wash/."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import numpy as np
import kit
from kin import bake

ROOT = Path(__file__).resolve().parent
BAKED = ROOT.parents[4]/"assets/characters/kin"


class AtlasTests(unittest.TestCase):
    def test_composition(self):
        paths = sorted((ROOT/"atlas").glob("*/recipes/*.json"))
        self.assertEqual(len(paths), 69)
        with TemporaryDirectory() as folder:
            out = Path(folder)/"composed.glb"
            for path in paths:
                with self.subTest(recipe=path.name):
                    group = path.parents[1]
                    recipe = json.loads(path.read_text())
                    kit.compose(group/"library",recipe,out)
                    source = group/"models"/(path.stem+".glb")
                    self.assertEqual(source.read_bytes(),out.read_bytes())
                    doc, _ = kit.load(out)
                    self.assertEqual({n["extras"]["slot"] for n in doc["nodes"]},
                                     set(recipe["swap"]))

    def test_runtime_mesh(self):
        catalog = json.loads((BAKED/"catalog.json").read_text())
        self.assertEqual(len(catalog),84)
        self.assertEqual({row["file"] for row in catalog},{p.name for p in BAKED.glob("*.glb")})
        for row in catalog:
            with self.subTest(model=row["file"]):
                doc, data = kit.load(BAKED/row["file"])
                mesh, = doc["meshes"]
                prim, = mesh["primitives"]
                attrs = prim["attributes"]
                self.assertEqual(set(attrs),{"POSITION","NORMAL","COLOR_0"})
                pos = doc["accessors"][attrs["POSITION"]]
                self.assertEqual(pos["min"][1],0.)
                self.assertEqual(pos["max"][1],1.)
                self.assertEqual(pos["count"],row["vertices"])
                self.assertEqual([pos["min"],pos["max"]],row["bounds"])
                index = doc["accessors"][prim["indices"]]
                self.assertEqual(index["count"],3*row["triangles"])
                start = 0
                for segment in mesh["extras"]["ranges"]:
                    self.assertEqual(segment["start"],start)
                    self.assertEqual(segment["count"]%3,0)
                    start += segment["count"]
                self.assertEqual(start,index["count"])
                view = doc["bufferViews"][index["bufferView"]]
                ids = np.frombuffer(data, dtype={5123:"<u2",5125:"<u4"}[index["componentType"]],
                                    count=index["count"],offset=view["byteOffset"])
                self.assertLess(ids.max(),pos["count"])
                self.assertEqual(len(np.unique(ids)),pos["count"])

    def test_restyle_survives_baking(self):
        group = ROOT/"atlas/uprights"
        recipe = json.loads((group/"recipes/Lero-0.json").read_text())
        recipe["swap"]["coat"] = "Lero.coat.2"
        with TemporaryDirectory() as folder:
            source, baked = Path(folder)/"look.glb",Path(folder)/"show.glb"
            kit.compose(group/"library",recipe,source)
            bake.bake(source,baked)
            doc, raw = kit.load(baked)
            self.assertEqual(doc["scenes"][0]["extras"]["recipe"], recipe)
            segment = next(s for s in doc["meshes"][0]["extras"]["ranges"] if s["slot"]=="coat")
            recipe["local"] = {"coat":{segment["pigment"]:"12577b"}}
            kit.compose(group/"library",recipe,source)
            bake.bake(source,baked)
            other, dyed = kit.load(baked)
            self.assertNotEqual(raw,dyed)
            self.assertEqual(doc["accessors"],other["accessors"])
            self.assertEqual(doc["meshes"],other["meshes"])
