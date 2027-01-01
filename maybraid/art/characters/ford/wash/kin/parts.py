"""Pack independently weighted Braidman parts into a common bind space.

Run after bake.py and weights.py. Only one copy of each shape is stored.
The runtime selects parts in this order and paints their wash on the GPU.
"""
import argparse
from pathlib import Path
import struct

import numpy as np

import tempfile
import bake
import weights
import kit

# Initials correspond to Neri, Seren and Orr. Slots sharing the same index
# are independent, e.g. Orr's hair can be used with Neri's head.
SLOTS = [('body', 0), ('boots', 0), ('pants', 0), ('coat', 0), ('staff', 0),
         ('head', 0), ('head', 1), ('head', 2),
         ('hair', 0), ('hair', 1), ('hair', 2),
         ('cape', 0), ('cape', 1),
         ('clasp', 0), ('clasp', 1), ('clasp', 2)]


def pigment(slot, token):
    if token == 'skin':
        return 0
    if token == 'hair' or (slot == 'hair' and token == 'accent_453349'):
        return 1
    if slot in ('coat', 'body', 'boots') and token == 'blue':
        return 2
    if slot in ('cape', 'clasp', 'coat') and token == 'red':
        return 3
    if token == 'wine':
        return 4
    if token == 'flame':
        return 5
    if slot == 'pants' and token in ('shell', 'cream'):
        return 6
    if token == 'lake':
        return 7
    return None


def pack(folder):
    parts = {}
    for member in range(3):
        path = folder / f'braidman-{member}.glb'
        p, slots, faces = weights.geometry(path)
        data = path.with_suffix('.weights').read_bytes()
        if weights.bind(path, weights.braidman, member) != data:
            raise ValueError(f'Stale skin weights for {path}')
        pivots = np.frombuffer(data, '<f4', count=60).reshape(-1, 3)
        records = np.frombuffer(data, 'u1', offset=240).reshape(-1, 8)
        # The GLBs were each scaled to the tallest hair point. Use the
        # same body height for every hair style and every attachment.
        if member == 0:
            reference = pivots
        scale = reference[0, 1] / pivots[0, 1]
        np.testing.assert_allclose(pivots * scale, reference, atol=1e-6)
        wash = []
        with tempfile.TemporaryDirectory() as tmp:
            check = Path(tmp) / path.name
            bake.bake(Path(__file__).parent / 'models' / f'Braidman-{member}.glb', check, wash)
            if path.read_bytes() != check.read_bytes():
                raise ValueError(f'Stale baked mesh for {path}')
        light = np.vstack(wash)
        doc, buf = kit.load(path)
        mesh, = doc['meshes']
        color = mesh['primitives'][0]['attributes']['COLOR_0']
        view = doc['bufferViews'][doc['accessors'][color]['bufferView']]
        colors = np.frombuffer(buf, '<u2', count=4*len(p),
                               offset=view['byteOffset']).reshape(-1, 4) / 65535.
        # Encode three wash coefficients in RGB for dyed vertices. Other
        # pigments retain their baked color. Alpha 2..9 selects a dye.
        for r in mesh['extras']['ranges']:
            dye = pigment(r['slot'], r['pigment'])
            if dye is None:
                continue
            first = r['start']
            ids = np.unique(faces.ravel()[first:first+r['count']])
            colors[ids, :3] = light[ids]
            colors[ids, 3] = 2 + dye
        for slot, look in SLOTS:
            if look != member:
                continue
            ids = np.flatnonzero(slots == slot)
            tris = faces[slots[faces[:, 0]] == slot]
            indices = np.searchsorted(ids, tris)
            assert len(ids) and np.array_equal(ids[indices], tris)
            parts[slot, look] = (struct.pack('<II', len(ids), indices.size)
                                 + (p[ids]*scale).astype('<f4').tobytes()
                                 + colors[ids].astype('<f4').tobytes()
                                 + records[ids].tobytes()
                                 + indices.astype('<u4').tobytes())
    return b'KIN1' + reference.tobytes() + b''.join(parts[s] for s in SLOTS)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    target = weights.ASSETS / 'braidman.kinparts'
    packed = pack(weights.ASSETS)
    if args.check:
        if target.read_bytes() != packed:
            raise SystemExit('Stale Braidman parts, rerun parts.py')
    else:
        target.write_bytes(packed)
    print(f'{len(SLOTS)} parts, {len(packed)} bytes')
