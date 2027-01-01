"""Bake the held GLBs into tintable HUD profiles. Requires Pillow."""
import json
import struct
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2] / "assets"
GUNS = ROOT / "items/guns/relics"
OUTPUT = ROOT / "hud/firearms"
SIZE = (256, 112)
AA = 4


def triangles(path):
    """Read the single, untransformed primitive from runtime.py or optics.py."""
    glb = path.read_bytes()
    length, = struct.unpack_from("<I", glb, 12)
    data = json.loads(glb[20:20+length])
    binary = memoryview(glb)[28+length:]
    node, = data["nodes"]
    assert not node.keys() & {"matrix", "translation", "rotation", "scale"}
    primitive, = data["meshes"][node["mesh"]]["primitives"]

    def values(index):
        acc = data["accessors"][index]
        view = data["bufferViews"][acc["bufferView"]]
        fmt = {5123: "<H", 5125: "<I", 5126: "<3f"}[acc["componentType"]]
        offset = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        stride = view.get("byteStride", struct.calcsize(fmt))
        return [struct.unpack_from(fmt, binary, offset + i * stride)
                for i in range(acc["count"])]

    points = values(primitive["attributes"]["POSITION"])
    if "indices" in primitive:
        points = [points[i] for i, in values(primitive["indices"])]
    assert len(points) % 3 == 0
    return points


def bake(name, sight):
    # Bind-space +Y is the bore on body and barrel. The sight socket sits
    # 0.25 forward and 0.5 up, points along local +Z and has a 0.1 scale.
    def part(slot):
        return triangles(GUNS / f"{name}-{slot}.glb")

    # A small oblique projection keeps the opening in the sight legible.
    points = [(y + .36*x, z) for x, y, z in part("body")]
    points += [(1 + y + .36*x, z) for x, y, z in part("barrel")]
    points += [(.25 + .1*(z + .36*x), -.5 - .1*y) for x, y, z in part(sight)]
    mask(points, OUTPUT / f"{name}-{sight}.png")


def mask(points, path):
    xs, ys = zip(*points)
    width, height = SIZE
    scale = min((width - 12)/(max(xs)-min(xs)), (height - 8)/(max(ys)-min(ys)))
    cx, cy = (max(xs)+min(xs))/2, (max(ys)+min(ys))/2
    pixels = [(round(AA*(width/2 + scale*(x-cx))), round(AA*(height/2 + scale*(y-cy))))
              for x, y in points]
    alpha = Image.new("L", (width*AA, height*AA))
    draw = ImageDraw.Draw(alpha)
    for i in range(0, len(pixels), 3):
        draw.polygon(pixels[i:i+3], fill=255)
    image = Image.new("RGBA", SIZE, "white")
    image.putalpha(alpha.resize(SIZE, Image.Resampling.BOX))
    image.save(path)


if __name__ == "__main__":
    if sys.argv[1:] == ["--melee"]:
        folder = ROOT / "hud/melee"
        folder.mkdir(parents=True, exist_ok=True)
        for line in sys.stdin:
            label, points = line.split(" ", 1)
            if not label.replace("-", "").isalpha():
                raise ValueError(label)
            mask(json.loads(points), folder / f"{label}.png")
        sys.exit(0)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for recipe in json.loads(Path(__file__).with_name("fittings.json").read_text())["weapons"]:
        for sight in ("open", "scope"):
            bake(recipe["name"], sight)
