"""Compose self-contained Maybraid study parts with stock Python 3. No Blender dependency."""
import argparse
import json
from pathlib import Path
import struct

HERE = Path(__file__).resolve().parent


def load(path):
    raw = path.read_bytes()
    magic, version, total, n, tag = struct.unpack_from("<4sIII4s", raw)
    assert (magic, version, total, tag) == (b"glTF", 2, len(raw), b"JSON")
    doc = json.loads(raw[20:20+n])
    size, kind = struct.unpack_from("<I4s", raw, 20+n)
    assert kind == b"BIN\0" and size == len(raw)-28-n
    return doc, raw[28+n:]


def empty():
    return dict(asset=dict(version="2.0", generator="Maybraid / Thaw"),
                scene=0, scenes=[dict(nodes=[])], nodes=[], meshes=[], materials=[],
                extensionsUsed=["KHR_materials_unlit"], accessors=[], bufferViews=[])


def save(path, doc, buf):
    path.parent.mkdir(exist_ok=True, parents=True)
    doc["buffers"] = [dict(byteLength=len(buf))]
    text = json.dumps(doc, separators=(",", ":"), allow_nan=False).encode()
    text += b" " * (-len(text) % 4)
    data = bytes(buf) + b"\0" * (-len(buf) % 4)
    header = struct.pack("<4sIII4s", b"glTF", 2, 28+len(text)+len(data), len(text), b"JSON")
    path.write_bytes(header + text + struct.pack("<I4s", len(data), b"BIN\0") + data)


def paint(token, value):
    rgb = bytes.fromhex(value)
    if len(rgb) != 3:
        raise ValueError(f"Expected six hex digits for {token}")
    rgba = [(v/255/12.92 if v <= 10 else ((v/255+.055)/1.055)**2.4) for v in rgb]+[1]
    return dict(name=token+"_"+value, extras=dict(pigment=token, srgb=value),
                doubleSided=True, extensions={"KHR_materials_unlit": {}},
                pbrMetallicRoughness=dict(baseColorFactor=rgba, metallicFactor=0, roughnessFactor=1))


def compose(library, recipe, out):
    """Link the static, indexed, one-mesh parts produced by sculpt.py, preserving node boundaries."""
    catalog = json.loads((library/"catalog.json").read_text())
    spec = catalog["fits"][recipe["fit"]]
    clothes = dict(spec["slots"])
    for slot, key in recipe.get("swap", {}).items():
        if slot not in clothes:
            raise ValueError(f"Unknown slot {slot}")
        clothes[slot] = key
    for key in list(clothes.values()):
        for slot, companion in spec.get("companions", {}).get(key, {}).items():
            if slot in recipe.get("swap", {}) and clothes[slot] != companion:
                raise ValueError(f"{key} requires {companion}")
            clothes[slot] = companion
    swatches = dict(catalog["palettes"][recipe["palette"]])
    for key in recipe.get("dyes", {}):
        if key not in swatches:
            raise ValueError(f"Unknown pigment {key}")
    swatches.update(recipe.get("dyes", {}))
    if not set(recipe.get("local", {})).issubset(clothes):
        raise ValueError("Unknown local slot")
    doc, data, pigments = empty(), bytearray(), {}
    doc["scenes"][0]["extras"] = dict(recipe=recipe)
    for slot, key in clothes.items():
        if not key and slot in spec["optional"]:
            continue
        part = catalog["parts"][key]
        if part["slot"] != slot or part["fit"] not in (recipe["fit"], "clasp"):
            raise ValueError(f"Invalid fit for {key} in {slot}")
        src, raw = load(library / part["path"])
        node, = src["nodes"]
        assert node["name"] == key and len(src["meshes"]) == 1
        mesh = src["meshes"][0]
        node["mesh"] = len(doc["meshes"])
        if part["fit"] == "clasp":
            node.update(spec["socket"])
        doc["scenes"][0]["nodes"].append(len(doc["nodes"]))
        doc["nodes"].append(node)
        mat_ids = []
        valid={m["extras"]["pigment"] for m in src["materials"]}
        if not set(recipe.get("local", {}).get(slot, {})).issubset(valid):
            raise ValueError(f"Invalid local pigment on {slot}")
        for mat in src["materials"]:
            token = mat["extras"]["pigment"]
            color = recipe.get("local", {}).get(slot, {}).get(token, swatches[token])
            if (token,color) not in pigments:
                pigments[token,color] = len(doc["materials"])
                doc["materials"].append(paint(token,color))
            mat_ids.append(pigments[token,color])
        for prim in mesh["primitives"]:
            prim["material"] = mat_ids[prim["material"]]
            prim["indices"] += len(doc["accessors"])
            for attr in prim["attributes"]:
                prim["attributes"][attr] += len(doc["accessors"])
        for acc in src["accessors"]:
            acc["bufferView"] += len(doc["bufferViews"])
        for view in src["bufferViews"]:
            view["byteOffset"] += len(data)
        data.extend(raw)
        doc["accessors"].extend(src["accessors"])
        doc["bufferViews"].extend(src["bufferViews"])
        doc["meshes"].append(mesh)
    save(out, doc, data)


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("recipe", type=Path)
    cli.add_argument("output", type=Path)
    cli.add_argument("--library", type=Path, default=HERE/"library")
    args = cli.parse_args()
    compose(args.library, json.loads(args.recipe.read_text()), args.output)
