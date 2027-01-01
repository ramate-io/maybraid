"""Bind the nine motion studies after bake.py. Requires NumPy.

python weights.py writes the sidecars beside the indexed runtime GLBs.
python weights.py --check validates the binds and compares every byte.
"""
import argparse
from pathlib import Path
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import kit

ASSETS = HERE.parents[4] / "assets/characters/kin"
ROOT, CHEST, HEAD = range(3)
CAPE, TAIL, HAIR, NECK = range(15, 19)
# Sign of X, first joint of leg and arm. Each chain has three joints.
SIDES = [(-1, 3, 9), (1, 6, 12)]


def geometry(path):
    doc, data = kit.load(path)
    mesh, = doc["meshes"]
    prim, = mesh["primitives"]

    def array(index, width):
        acc = doc["accessors"][index]
        view = doc["bufferViews"][acc["bufferView"]]
        dtype = {5123: "<u2", 5125: "<u4", 5126: "<f4"}[acc["componentType"]]
        return np.frombuffer(data, dtype, count=width * acc["count"],
                             offset=view["byteOffset"]).reshape(-1, width)

    points = array(prim["attributes"]["POSITION"], 3).astype(float)
    indices = array(prim["indices"], 1).ravel()
    slots = np.full(len(points), "", dtype="U16")
    start = 0
    for r in mesh["extras"]["ranges"]:
        if start != r["start"] or r["count"] % 3:
            raise ValueError(f"{path}: invalid material range")
        end = start + r["count"]
        ids = indices[start:end]
        if np.any(slots[ids] != ""):
            raise ValueError(f"{path}: overlapping material ranges")
        slots[ids] = r["slot"]
        start = end
    if start != len(indices) or np.any(slots == "") or not np.isfinite(points).all():
        raise ValueError(f"{path}: incomplete mesh")
    return points, slots, indices.reshape(-1, 3)


def pieces(points, faces, mask):
    """Weld pigment seams for connectivity only, preserving the GLB vertex order."""
    ids = np.flatnonzero(mask)
    unique, inverse = np.unique(points[ids], axis=0, return_inverse=True)
    inverse = inverse.ravel()
    weld = np.full(len(points), -1)
    weld[ids] = inverse
    tri = weld[faces[mask[faces[:, 0]]]]
    a, b = tri.ravel(), np.roll(tri, 1, axis=1).ravel()
    labels = np.arange(len(unique))
    while np.any(labels[a] != labels[b]):
        np.minimum.at(labels, a, labels[b])
        labels = labels[labels]
    labels = labels[inverse]
    for label in np.unique(labels):
        yield ids[labels == label]


def smooth(t, a, b):
    u = np.clip((t - a) / (b - a), 0, 1)
    return u * u * (3 - 2 * u)


def blend(weights, mask, joint, amount):
    """Transfer a fraction of the current influences to a child joint."""
    alpha = amount[mask]
    weights[mask] *= 1 - alpha[:, None]
    weights[mask, joint] += alpha


def braidman(p, slot, faces, look, pivots, w):
    # Hair changes the height normalization. The measuring pole is invariant.
    scale = p[slot == "staff", 1].max() / .6631937
    p = p / scale
    x, y, z = p.T
    pivots[:3] = [(0, .43, 0), (0, .49, 0), (0, .688, 0)]
    pivots[9:12] = [(-.088, .59, 0), (-.182, .463, .043), (-.203, .56, .09)]
    pivots[12:15] = [(.09, .585, 0), (.19, .456, 0), (.129, .43, .06)]
    pivots[CAPE] = (0, .635, 0)
    pivots[HAIR] = (0, .837, -.04)
    pivots[NECK] = (0, .628, 0)

    coat = slot == "coat"
    blend(w, coat, CHEST, smooth(y, .42, .56))
    # Trousers cross the middle near the knee. Follow each whole pant leg.
    for d, leg, _ in SIDES:
        pivots[leg:leg+3] = [(d*.06, .42, 0), (d*.073, .221, 0), (d*.073, .045, 0)]
        hem = .86 * smooth(y, .416, .33) * smooth(d*x, -.058, .058)
        w[coat, ROOT] -= hem[coat]
        w[coat, leg] = hem[coat]
    for ids in pieces(p, faces, np.isin(slot, ["pants", "boots"])):
        leg = 3 if x[ids].mean() < 0 else 6
        blend(w, ids, leg, smooth(y, .421, .312))
        blend(w, ids, leg+1, smooth(y, .273, .17))
        blend(w, ids, leg+2, smooth(y, .108, .052))

    w[slot == "staff"] = 0
    w[slot == "staff", 11] = 1
    for ids in pieces(p, faces, slot == "body"):
        center = x[ids].mean()
        w[ids] = 0
        if abs(center) < .04:
            w[ids, CHEST] = 1
            blend(w, ids, NECK, smooth(y, .595, .65))
            blend(w, ids, HEAD, smooth(y, .65, .705))
            continue
        arm = 9 if center < 0 else 12
        if np.ptp(x[ids]) < .09:  # palm, fingers, free hand
            w[ids, arm+2] = 1
            continue
        # The pole arm doubles back upwards. Project along its elbow crease.
        if arm == 9:
            elbow = smooth(z - x, .18, .269)
            wrist = smooth(y, .518, .556) * smooth(z, .035, .06)
        else:
            elbow = smooth(z - y, -.513, -.409)
            wrist = smooth(x, .171, .127) * smooth(z, .015, .05)
        w[ids, arm] = 1
        blend(w, ids, arm+1, elbow)
        blend(w, ids, arm+2, wrist)

    cape = np.isin(slot, ["cape", "clasp"])
    w[cape] = 0
    w[cape, CHEST] = 1
    blend(w, cape, CAPE, smooth(y, .64, .49))
    head = np.isin(slot, ["head", "hair"])
    w[head] = 0
    w[head, HEAD] = 1
    blend(w, slot == "hair", HAIR, smooth(abs(x), .051, .133))
    pivots *= scale


def hars(p, slot, faces, look, pivots, w):
    x, y, z = p.T
    pivots[:3] = [(0, .446, -.18), (0, .45, .12), (0, .713, .374)]
    pivots[NECK] = (0, .54, .25)
    pivots[TAIL] = (0, .49, -.222)
    body = slot == "body"
    blend(w, body, CHEST, smooth(z, -.125, .125))
    blend(w, body, NECK, smooth(y, .47, .617) * smooth(z, .102, .248))
    blend(w, body, HEAD, smooth(y, .652, .739))
    # Unlike the separate trouser legs this is a continuous skin. Fade into
    # the haunches before reaching the shared belly or the opposite limb.
    width = [0, -.0066, .0063][look]
    for d, hind, fore in SIDES:
        pivots[hind:hind+3] = [(d*(.065+width), .408, -.188),
                               (d*(.076+width), .144, -.27+d*.03),
                               (d*(.081+width), .029, -.187+d*.037)]
        pivots[fore:fore+3] = [(d*(.065+width), .421, .188),
                               (d*(.076+width), .153, .202+d*.049),
                               (d*(.081+width), .029, .188+d*.061)]
        for leg, sign in [(hind, -1), (fore, 1)]:
            limb = body & (d*x > 0) & (sign*z > 0)
            hip = smooth(y, .429, .223) * smooth(abs(x), 0, .036) * smooth(abs(z), .025, .08)
            knee = pivots[leg+1, 1]
            blend(w, limb, leg, hip)
            blend(w, limb, leg+1, smooth(y, knee+.049, knee-.049))
            blend(w, limb, leg+2, smooth(y, .074, .033))
    head = np.isin(slot, ["head", "crest"])
    w[head] = 0
    w[head, HEAD] = 1
    blend(w, slot == "tail", TAIL, smooth(z, -.22, -.29))


def chupri(p, slot, faces, look, pivots, w):
    # Undo bake.py's height normalization using the .70 to 1.94 body loft.
    scale = np.ptp(p[slot == "body", 1]) / 1.24
    floor = .70 - p[slot == "body", 1].min() / scale
    p = p / scale + [0, floor, 0]
    x, y, z = p.T
    pivots[:3] = [(0, .83, -.06), (0, 1.04, 0), (0, 1.57, .17)]
    pivots[TAIL] = (0, .91, -.18)
    pivots[NECK] = (0, 1.19, .03)
    body = slot == "body"
    blend(w, body, CHEST, smooth(y, .77, 1.10))
    blend(w, body, NECK, smooth(y, 1.13, 1.37))
    blend(w, body, HEAD, smooth(y, 1.42, 1.61))
    head = np.isin(slot, ["bill", "crest"])
    w[head] = 0
    w[head, HEAD] = 1
    blend(w, slot == "tail", TAIL, smooth(z, -.15, -.34))
    for d, leg, wing in SIDES:
        # The second look is posed balancing on one leg in waders.py.
        rise = .294 if look == 1 and d > 0 else 0
        ankle = .241 if rise else (.124 if d < 0 else -.036)
        pivots[leg:leg+3] = [(d*.095, .815, -.02), (d*.104, .378+rise*.59, -.123),
                             (d*.104, .029+rise, ankle)]
        pivots[wing:wing+3] = [(d*.239, 1.192, .073), (d*.38, 1.02, -.144),
                               (d*.429, .868, -.355)]
        feathers = (slot == "wings") & (d*x > 0)
        span = .8*(.073-z) + .6*(1.192-y)
        w[feathers] = 0
        w[feathers, wing] = 1
        blend(w, feathers, wing+1, smooth(span, .11, .39))
        blend(w, feathers, wing+2, smooth(span, .4, .64))
    # Toe tips cross the centre plane, so use the entire toe to choose a side.
    for ids in pieces(p, faces, slot == "legs"):
        leg = 3 if x[ids].mean() < 0 else 6
        knee, ankle = pivots[leg+1:leg+3, 1]
        blend(w, ids, leg, smooth(y, .916, .754))
        blend(w, ids, leg+1, smooth(y, knee+.084, knee-.083))
        blend(w, ids, leg+2, smooth(y, ankle+.101, ankle+.019))
    pivots[pivots[:, 1] != 0, 1] -= floor
    pivots *= scale


def pack(pivots, weights):
    """Global bind pivots followed by interleaved u8x4 joints and u8x4 UNORM."""
    if np.any(weights < 0) or np.any(np.count_nonzero(weights, axis=1) > 4):
        raise ValueError("Invalid skin influence count or sign")
    np.testing.assert_allclose(weights.sum(axis=1), 1)
    joints = np.argsort(-weights, axis=1, kind="stable")[:, :4]
    amounts = np.take_along_axis(weights, joints, axis=1)
    # Round cumulative boundaries so each row uses exactly 255 units.
    quantized = np.diff(np.rint(amounts.cumsum(axis=1) * 255), axis=1, prepend=0)
    joints[quantized == 0] = 0
    rows = np.column_stack((joints, quantized)).astype("u1")
    return pivots.astype("<f4").tobytes() + rows.tobytes()


def validate(data, p, slot, faces, model, look):
    """Exercise the runtime layout, material seams and model-specific contacts."""
    pivots = np.frombuffer(data, "<f4", count=60).reshape(20, 3)
    rows = np.frombuffer(data, "u1", offset=240).reshape(len(p), 8)
    joints, amounts = rows[:, :4], rows[:, 4:]
    np.testing.assert_array_equal(amounts.sum(axis=1), 255)
    np.testing.assert_array_equal(np.unique(joints[amounts > 0]),
                                  np.flatnonzero(np.any(pivots != 0, axis=1)))
    # Only the coat and the joined haunches can span both sides of the rig.
    # In particular, no triangle on a crossing toe or pant leg may split.
    left = np.isin(joints, [3, 4, 5, 9, 10, 11]).any(axis=1)
    right = np.isin(joints, [6, 7, 8, 12, 13, 14]).any(axis=1)
    shared = left[faces].any(axis=1) & right[faces].any(axis=1)
    if model is braidman:
        shared &= slot[faces[:, 0]] != "coat"
    elif model is hars:
        shared &= p[faces, 1].min(axis=1) < .245
    if np.any(shared):
        raise ValueError("Triangle spans independently moving limbs")
    # A colour change duplicates vertices. A change of skinning would tear them.
    for name in np.unique(slot):
        mask = slot == name
        _, first, inverse = np.unique(p[mask], axis=0, return_index=True, return_inverse=True)
        np.testing.assert_array_equal(rows[mask], rows[mask][first][inverse.ravel()])
    if model is braidman:
        np.testing.assert_array_equal(joints[slot == "staff", 0], 11)
        np.testing.assert_array_equal(amounts[slot == "staff", 0], 255)
        fingers = (slot == "body") & (p[:, 0] < pivots[11, 0] - .026)
        np.testing.assert_array_equal(joints[fingers, 0], 11)
    if model is chupri:
        expected = .117 if look == 1 else 0
        np.testing.assert_allclose(pivots[8, 1] - pivots[5, 1], expected, atol=.003)
    for foot in ([5, 8, 11, 14] if model is hars else [5, 8]):
        contact = (joints[:, 0] == foot) & (amounts[:, 0] == 255)
        ground = .112 if model is chupri and look == 1 and foot == 8 else 0
        np.testing.assert_allclose(p[contact, 1].min(), ground, atol=.004)


def bind(path, model, look):
    p, slot, faces = geometry(path)
    pivots = np.zeros((20, 3))
    weights = np.zeros((len(p), 20))
    weights[:, ROOT] = 1
    model(p, slot, faces, look, pivots, weights)
    data = pack(pivots, weights)
    validate(data, p, slot, faces, model, look)
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare without writing")
    parser.add_argument("--assets", type=Path, default=ASSETS)
    args = parser.parse_args()
    for model in (braidman, hars, chupri):
        for look in range(3):
            source = args.assets / f"{model.__name__}-{look}.glb"
            target = source.with_suffix(".weights")
            data = bind(source, model, look)
            if args.check:
                if data != target.read_bytes():
                    raise ValueError(f"Stale sidecar: {target}")
            else:
                target.write_bytes(data)
            print(f"{target.name}: {(len(data) - 240) // 8:,} vertices")


if __name__ == "__main__":
    main()
