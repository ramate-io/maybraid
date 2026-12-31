"""blender -b -t 2 -P bake_brenal.py

Bake the three painted Kin models to two indexed meshes each. Source GLBs
already have Y up, +Z forward and a normalized one-unit bind height.
"""
import json
from pathlib import Path
import struct

import bpy

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parents[4] / "assets/characters/kin"


def read(index):
    blob = (SOURCE / f"brenal-{index}.glb").read_bytes()
    end = 20 + struct.unpack_from("<I", blob, 12)[0]
    doc = json.loads(blob[20:end])
    primitive = doc["meshes"][0]["primitives"][0]

    def unpack(key, fmt, component):
        a = doc["accessors"][key]
        v = doc["bufferViews"][a["bufferView"]]
        assert a["componentType"] == component and "byteStride" not in v
        start = end + 8 + v.get("byteOffset", 0) + a.get("byteOffset", 0)
        return list(struct.iter_unpack(fmt, blob[start:start+a["count"]*struct.calcsize(fmt)]))

    mesh = bpy.data.meshes.new("Hide")
    positions = unpack(primitive["attributes"]["POSITION"], "<3f", 5126)
    colors = unpack(primitive["attributes"]["COLOR_0"], "<4H", 5123)
    ids = [i for i, in unpack(primitive["indices"], "<H", 5123)]
    mesh.from_pydata(positions, [], list(zip(*[iter(ids)]*3)))
    layer = mesh.color_attributes.new(name="wash", type="FLOAT_COLOR", domain="POINT")
    for v, rgba in zip(layer.data, colors, strict=True):
        v.color = [x/65535 for x in rgba]
    obj = bpy.data.objects.new("Brenal", mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def ramp(a, b, x):
    t = max(0, min(1, (x-a)/(b-a)))
    return t*t*(3-2*t)


def bake(obj, ratio, out):
    dec = obj.modifiers.new("Distance", "DECIMATE")
    dec.ratio = ratio
    dec.use_collapse_triangulate = True
    graph = bpy.context.evaluated_depsgraph_get()
    copy = obj.evaluated_get(graph)
    mesh = copy.to_mesh()
    mesh.calc_loop_triangles()
    print(obj.name, len(mesh.vertices), len(mesh.loop_triangles))
    out.write(struct.pack("<II", len(mesh.vertices), len(mesh.loop_triangles)))
    for v, paint in zip(mesh.vertices, mesh.color_attributes["wash"].data, strict=True):
        x, y, z = v.co
        # Leg chain, shin, neck, tail weights. Body is the implicit parent.
        leg = (1-ramp(.335, .545, y))*ramp(.09, .224, abs(z))
        shin = 1-ramp(.17, .305, y)
        head = ramp(.325, .52, z)*ramp(.40, .57, y)
        tail = ramp(.438, .62, -z)
        dye = [min(65535, max(0, round(c*65535))) for c in paint.color[:3]]
        weights = [round(w*255) for w in (leg, shin, head, tail)]
        out.write(struct.pack("<3f3H4B", x, max(0, y), z, *dye, *weights))
    for tri in mesh.loop_triangles:
        out.write(struct.pack("<3H", *tri.vertices))
    copy.to_mesh_clear()
    obj.modifiers.remove(dec)


with (HERE/"src/brenal/kin.bin").open("wb") as f:
    for i in range(3):
        animal = read(i)
        for lod in (.32, .055):
            bake(animal, lod, f)
