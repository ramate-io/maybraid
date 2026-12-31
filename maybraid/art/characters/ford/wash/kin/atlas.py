"""Build independently reproducible species kits. Run in Blender background mode."""
from pathlib import Path
import argparse
import importlib
import json
import sys

import bpy

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import sculpt as g
import study as s
import kit

GROUPS = {
    "uprights": "Brodler Dui Lero Spibmom Tuberwaber".split(),
    "waders": "Chupri Kaller Kappler Kispar Lidder Tapp Tipple Topple".split(),
    "beasts": "Brenal Caole Claber Croconot Hars Sonyak Ylter Thumplus".split(),
    "shoal": ["Grener", "Mistler"],
}


def native(fit, key, p):
    return p


def build(group, out, count):
    module = importlib.import_module(group)
    g.LIB = out / "library"
    (g.LIB / "parts").mkdir(exist_ok=True, parents=True)
    for folder in ("models", "recipes"):
        (out / folder).mkdir(exist_ok=True, parents=True)
    recipes = {}
    for fit in GROUPS[group]:
        spec = dict(slots={}, optional=[], members=[])
        g.catalog["fits"][fit] = spec
        for i in range(count):
            bpy.ops.wm.read_factory_settings(use_empty=True)
            s.scene = bpy.context.scene
            s.roots.clear()
            s.mats.clear()
            parts = module.make(fit, i)
            bpy.context.view_layer.update()
            graph = bpy.context.evaluated_depsgraph_get()
            swap = {}
            for slot, parent in parts.items():
                key = f"{fit}.{slot}.{i}"
                assert parent.children, key
                g.write_part(fit, slot, key, list(parent.children), graph, transform=native)
                swap[slot] = key
            if not i:
                spec["slots"] = swap.copy()
            assert spec["slots"].keys() == swap.keys(), fit
            spec["members"].append(f"{fit} {i+1}")
            recipes[f"{fit}-{i}"] = dict(fit=fit, palette="ford", swap=swap)
    g.catalog["palettes"] = {"ford": g.swatches}
    (g.LIB / "catalog.json").write_text(json.dumps(g.catalog, indent=2)+"\n")
    for name, recipe in recipes.items():
        (out / "recipes" / (name+".json")).write_text(json.dumps(recipe, indent=2)+"\n")
        kit.compose(g.LIB, recipe, out / "models" / (name+".glb"))


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("group", choices=GROUPS)
    cli.add_argument("--out", type=Path)
    cli.add_argument("--variants", type=int, default=3, choices=[1,2,3])
    args = cli.parse_args(sys.argv[sys.argv.index("--")+1:])
    build(args.group, args.out or HERE/"atlas"/args.group, args.variants)
