"""blender -b -t 2 -P bake_crowd.py

Keep CharacterSpecies::VALUES order, skipping the separate Brenal pilot.
Kin's material regions split the body into meaningful pieces even where a
folded wing, hand or tail overlaps the torso. Assign weights before collapse.
"""
import json
from pathlib import Path
import struct

import bpy
import numpy as np

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parents[4] / "assets/characters/kin"
SPECIES = """
braidman brodler brokker caole chupri claber croconot dui epiphant hars
kaller kappler kispar lero lidder mygr sonyak spibmom tapp thumplus tipple
topple tuberwaber wumbus ylter
""".split()

# Top of the leg, half the gap between front and back legs, base of neck.
QUADS = {
    "caole": (.46, .27, .55), "claber": (.25, .25, .69),
    "croconot": (.27, .36, .89), "epiphant": (.41, .10, .26),
    "hars": (.42, .06, .19), "sonyak": (.39, .15, .28),
    "ylter": (.44, .07, .15),
}
# Hip, shoulder and chin heights in source bind space.
UPRIGHTS = {
    "braidman": (.42, .59, .66), "brodler": (.37, .63, .67),
    "dui": (.46, .72, .77), "lero": (.40, .66, .68),
    "mygr": (.37, .65, .69), "spibmom": (.23, .45, .52),
    "tuberwaber": (.36, .57, .61), "wumbus": (.23, .66, .69),
}


def ramp(a, b, x):
    u = np.clip((x-a)/(b-a), 0, 1)
    return u*u*(3-2*u)


def bind(kind, pos, slots):
    x, y, z = pos.T
    side = abs(x)
    tail = (slots == "tail") * ramp(-.10, -.32, z)
    if kind in QUADS:
        hip, gap, neck = QUADS[kind]
        leg = ramp(hip, hip*.48, y) * ramp(gap*.36, gap, abs(z))
        leg *= np.isin(slots, ["body", "hide", "gaze"]) * ramp(0, .04, side)
        head = ramp(neck, neck+.19, z) * ramp(.17, .40, y)
        head[slots == "head"] = 1
        if kind in {"caole", "hars", "sonyak", "ylter"}:
            head[slots == "crest"] = 1
        if kind == "epiphant":
            # The trunk curls below the chin. The ears have a separate fan.
            leg *= ramp(.55, .43, z)
            tail = (slots == "ears") * ramp(.18, .55, side)
        return leg, ramp(hip*.64, hip*.31, y), head, tail
    if kind == "thumplus":
        return ramp(.36, .86, side), ramp(.25, .92, z), slots == "head", tail
    if kind in UPRIGHTS:
        hip, shoulder, chin = UPRIGHTS[kind]
        leg = ramp(hip+.035, hip-.10, y) * ramp(0, .045, side)
        leg *= np.isin(slots, ["body", "boots", "pants", "coat", "apron"])
        head = ramp(chin-.045, chin+.06, y)
        arm = (slots == "sleeves") * ramp(shoulder+.04, shoulder-.11, y)
        if kind == "braidman":
            # The raised staff hand folds back up to shoulder height.
            arm = (slots == "body") * ramp(.058, .125, side)
            arm *= np.maximum(ramp(.14, .18, side), ramp(.64, .51, y))
        if kind == "wumbus":
            arm = (slots == "body") * np.maximum(ramp(.28, .39, side), ramp(.29, .35, z))
            arm *= ramp(.31, .45, y) * ramp(.71, .58, y)
        if kind == "mygr":
            tail = (slots == "tail") * ramp(.42, .85, y)
            arm = np.isin(slots, ["body", "coat"]) * ramp(.32, .43, y)
            arm *= np.maximum(ramp(.14, .22, side), ramp(.16, .22, z))
            arm *= ramp(.68, .55, y)
        return leg, arm, head, tail
    # Waders have separate legs except for Brokker's one-piece body.
    leg = slots == "legs"
    if kind == "brokker":
        leg = (slots == "body") * ramp(.42, .27, y)
    wing = slots == "wings"
    head = np.maximum(np.isin(slots, ["bill", "crest", "head"]),
                      (slots == "body") * ramp(.48, .70, y))
    return leg, wing, head, tail


def read(kind, look):
    path = SOURCE / f"{kind}-{look}.glb"
    blob = path.read_bytes()
    end = 20 + struct.unpack_from("<I", blob, 12)[0]
    doc = json.loads(blob[20:end])
    source, = doc["meshes"]
    primitive, = source["primitives"]

    def unpack(key, fmt, component):
        a = doc["accessors"][key]
        v = doc["bufferViews"][a["bufferView"]]
        assert a["componentType"] == component and "byteStride" not in v
        start = end + 8 + v.get("byteOffset", 0) + a.get("byteOffset", 0)
        return np.frombuffer(blob, fmt, count=a["count"], offset=start)

    pos = unpack(primitive["attributes"]["POSITION"], "<3f", 5126)
    paint = unpack(primitive["attributes"]["COLOR_0"], "<4H", 5123)
    ids = unpack(primitive["indices"], "<H", 5123)
    slots = np.full(len(pos), "", dtype="U16")
    for region in source["extras"]["ranges"]:
        i = region["start"]
        slots[ids[i:i+region["count"]]] = region["slot"]
    # Real equipment is presented separately.
    keep = ~np.isin(slots, ["staff", "cup", "carbine"])
    faces = keep.cumsum()[ids[keep[ids]]].reshape(-1, 3)-1
    weights = np.column_stack(bind(kind, pos, slots))
    mesh = bpy.data.meshes.new(path.stem)
    mesh.from_pydata(pos[keep].tolist(), [], faces.tolist())
    for name, data in [("wash", paint / 65535.), ("pose", weights)]:
        layer = mesh.color_attributes.new(name=name, type="FLOAT_COLOR", domain="POINT")
        layer.data.foreach_set("color", data[keep].astype("f").ravel())
    obj = bpy.data.objects.new(path.stem, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def bake(obj, target, out):
    dec = obj.modifiers.new("Distance", "DECIMATE")
    dec.ratio = min(1, target / len(obj.data.polygons))
    dec.use_collapse_triangulate = True
    graph = bpy.context.evaluated_depsgraph_get()
    copy = obj.evaluated_get(graph)
    mesh = copy.to_mesh()
    triangles = np.empty((len(mesh.loop_triangles), 3), dtype="i")
    mesh.loop_triangles.foreach_get("vertices", triangles.ravel())
    used, indices = np.unique(triangles, return_inverse=True)
    assert 0 < len(used) <= 65535
    print(obj.name, len(used), len(triangles), flush=True)
    out.write(struct.pack("<II", len(used), len(triangles)))
    wash = mesh.color_attributes["wash"].data
    pose = mesh.color_attributes["pose"].data
    for i in used:
        x, y, z = mesh.vertices[int(i)].co
        dye = [min(65535, max(0, round(c*65535))) for c in wash[int(i)].color[:3]]
        weights = [min(255, max(0, round(w*255))) for w in pose[int(i)].color]
        out.write(struct.pack("<3f3H4B", x, max(0, y), z, *dye, *weights))
    out.write(indices.astype("<u2").tobytes())
    copy.to_mesh_clear()
    obj.modifiers.remove(dec)


destination = HERE / "src/brenal/crowd.bin"
pending = destination.with_suffix(".tmp")
with pending.open("wb") as out:
    for kind in SPECIES:
        for look in range(3):
            model = read(kind, look)
            for target in (6100, 950):
                bake(model, target, out)
            bpy.data.meshes.remove(model.data, do_unlink=True)
pending.replace(destination)
