"""Pack the indexed, material-separated Kin GLBs for Bevy. Requires NumPy.

One normalized, unlit primitive per look. Source slots and indices remain
addressable in the recipe and the ordered material ranges in extras.
"""
import argparse
import json
from pathlib import Path
import re
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import kit


def bake(source, output, wash=None):
    doc, data = kit.load(source)

    def array(index):
        a = doc["accessors"][index]
        view = doc["bufferViews"][a["bufferView"]]
        dtype = {5125:"<u4", 5126:"<f4"}[a["componentType"]]
        return np.frombuffer(data, dtype, count=view["byteLength"]//4,
                             offset=view["byteOffset"]).reshape(a["count"], -1)

    positions, normals, colors, faces, ranges = [], [], [], [], []
    vertices = indices = 0
    for node in doc["nodes"]:
        assert "rotation" not in node and "matrix" not in node
        scale = np.array(node.get("scale", [1,1,1]))
        assert np.all(scale > 0)
        for prim in doc["meshes"][node["mesh"]]["primitives"]:
            attrs = prim["attributes"]
            ids, local = np.unique(array(prim["indices"]).ravel(), return_inverse=True)
            pos = array(attrs["POSITION"])[ids]*scale+node.get("translation",[0,0,0])
            norm = array(attrs["NORMAL"])[ids]/scale
            norm /= np.linalg.norm(norm,axis=1)[:,None]
            mat = doc["materials"][prim["material"]]
            base = np.array(mat["pbrMetallicRoughness"]["baseColorFactor"][:3])
            # Broken two-value wash on the original object axes. Keep shadows
            # violet and the glints warm when the runtime uses an unlit material.
            light = norm @ [-.66,.718,.22]
            grain = .03*np.sin(pos @ [35.,-21.,47.])*np.cos(pos @ [-19.,74.,11.])
            shade = np.clip((light+grain)*9+.43,0,1)[:,None]
            rim = np.clip((light+grain-.66)*10,0,1)[:,None]
            rgb = base*(.48+.52*shade+grain[:,None]) + (1-shade)*[.025,.013,.041]
            rgb += rim*[.068,.039,.014]
            if wash is not None:
                wash.append(np.column_stack((.48 + .52*shade + grain[:, None], 1-shade, rim)))
            colors.append(np.column_stack((rgb,np.ones(len(ids)))))
            positions.append(pos)
            normals.append(norm)
            faces.append(local.ravel()+vertices)
            ranges.append(dict(slot=node["extras"]["slot"], pigment=mat["extras"]["pigment"],
                               start=indices, count=local.size))
            vertices += len(ids)
            indices += local.size
    p = np.vstack(positions)
    lo, hi = p.min(axis=0), p.max(axis=0)
    # Retain the rig axis in XZ. Centering on the bounding box would move
    # the feet when a long bill, braid or tail changes.
    p = (p-[0,lo[1],0])/(hi[1]-lo[1])
    assert np.isfinite(p).all() and indices % 3 == 0
    result, raw = kit.empty(), bytearray()
    result["asset"]["generator"] = "Maybraid Kin"
    result["materials"] = [kit.paint("wash","ffffff")]

    def put(a, typ, component, dtype, **meta):
        raw.extend(bytes(-len(raw)%4))
        a = np.ascontiguousarray(a,dtype=dtype)
        idx = len(result["accessors"])
        result["bufferViews"].append(dict(buffer=0,byteOffset=len(raw),byteLength=a.nbytes))
        result["accessors"].append(dict(bufferView=idx,componentType=component,
                                        type=typ,count=len(a),**meta))
        raw.extend(a.tobytes())
        return idx

    p = p.astype("<f4")
    attrs = dict(POSITION=put(p,"VEC3",5126,"<f4",min=p.min(0).tolist(),max=p.max(0).tolist()),
                 NORMAL=put(np.vstack(normals),"VEC3",5126,"<f4"),
                 COLOR_0=put(np.rint(65535*np.clip(np.vstack(colors),0,1)),
                             "VEC4",5123,"<u2",normalized=True))
    fmt = (5123,"<u2") if vertices < 65536 else (5125,"<u4")
    primitive = dict(attributes=attrs,indices=put(np.concatenate(faces),"SCALAR",*fmt),material=0)
    result["meshes"] = [dict(primitives=[primitive], extras=dict(ranges=ranges))]
    result["nodes"] = [dict(mesh=0,name=source.stem)]
    result["scenes"][0].update(nodes=[0],extras=doc["scenes"][0]["extras"])
    kit.save(output,result,raw)
    return dict(file=output.name, triangles=indices//3, vertices=vertices,
                bounds=[p.min(0).tolist(),p.max(0).tolist()])


def main():
    cli = argparse.ArgumentParser()
    game = HERE.parents[4]
    cli.add_argument("--out",type=Path,default=game/"assets/characters/kin")
    opts = cli.parse_args()
    # Use the concept catalog labels, including Yilter's historical 'ylter'.
    catalog = game/"world/layers/mobs/characters/lib/src/concept_species.rs"
    labels = re.findall(r'config: \w+Config, label: "(\w+)"',catalog.read_text())
    files = {}
    for folder in [HERE, *sorted((HERE/"atlas").iterdir())]:
        for path in (folder/"models").glob("*.glb"):
            if path.stem.startswith("Bikanwarda-"):
                continue
            key = path.stem.lower()
            if key in files:
                raise ValueError(f"Duplicate model {key}")
            files[key] = path
    expected = {f"{label}-{i}" for label in labels for i in range(3)}
    if len(labels)!=28 or files.keys()!=expected:
        raise ValueError(f"Catalog mismatch: {sorted(expected ^ files.keys())}")
    rows = [bake(files[key],opts.out/(key+".glb")) for key in sorted(expected)]
    (opts.out/"catalog.json").write_text(json.dumps(rows,indent=2)+"\n")
    print(f"{len(rows)} models, {sum(r['triangles'] for r in rows):,} triangles")


if __name__ == "__main__":
    main()
