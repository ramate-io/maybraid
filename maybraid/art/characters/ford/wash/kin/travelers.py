"""Bind the 21 painted playable GLBs without re-exporting or reordering vertices.

python travelers.py [--check] requires NumPy. FIT2 stores a vertex count, Kin
binding, one region byte per vertex and four fitted garment pieces.
"""
import argparse
import ast
import struct
import sys
from pathlib import Path

import numpy as np

from weights import ASSETS, SIDES, blend, geometry, kit, pack, pieces, smooth

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "relics"))
from everyday import Loom, Part

# Read the Blender source constants without importing bpy or starting Blender.
definitions = ast.parse(Path(__file__).with_name("uprights.py").read_text())
tables = {n.targets[0].id.lower(): ast.literal_eval(n.value)
          for n in definitions.body if isinstance(n, ast.Assign)
          and n.targets[0].id in ("FRAME", "DYES")}
FRAMES = {k.lower(): v for k, v in tables["frame"].items()}


def anchors(name, member, p, slots):
    piv = np.zeros((20, 3))
    if name in FRAMES:
        hip, span, r, shoulder, width, pelvis, _, b = FRAMES[name]
        scale = max(p[slots == "body", 1]) / (shoulder + .043)
        for d, leg, arm in SIDES:
            z = d * (.083, -.093, .047)[member] * (.56 if name == "dui" else 1)
            knee = .138 if name == "lero" else .043
            piv[leg:leg+3] = [(d*pelvis*.483, hip, 0), (d*span*.963, .48*hip, knee+.59*z),
                              (d*span, r, z)]
            elbow, hand = {
                "lero": ((d*.386, 1.043, .052), (d*.455, .937+d*.103, .292)),
                "tuberwaber": ((d*.324, .898, -.108), (d*.195, .696, -.181)),
                "dui": ((d*.362, 1.391, .086), (d*.453, 1.128, .259)),
                "spibmom": ((d*.644, .769, .193), (d*.241, .753, .506)),
                "brodler": (((.514, 1.256, .104), (.195, 1.135, .293)) if d > 0 else
                            ((-width-b*1.531, shoulder-(shoulder-hip)*.619, -.009),
                             (-width-b*1.294, hip-.149, .153))),
            }[name]
            piv[arm:arm+3] = [(d*width*.83, shoulder-.027, 0), elbow, hand]
        piv *= scale
        hip, shoulder = hip*scale, shoulder*scale
    elif name == "mygr":
        hip, shoulder = .405, .665
        piv[3:9] = [(-.079,.40,0),(-.16,.218,-.03),(-.19,.065,-.06),
                    (.092,.40,.06),(.16,.218,.1),(.19,.065,.08)]
        piv[9:15] = [(-.084,.64,.041),(-.133,.548,.122),(.036,.523,.269),
                      (.196,.645,.049),(.289,.442,.064),(.248,.493,.237)]
    else:
        hip, shoulder = .294, .699
        for d, leg, arm in SIDES:
            piv[leg:leg+3] = [(d*.17,.30,0),(d*.18,.18,.015),(d*.18,.062,.019)]
            piv[arm:arm+3] = [(d*.25,.69,.037),(d*.408,.435,.151),(d*.107,.517,.338)]
    piv[0] = [0,hip,0]
    piv[1] = [0,hip+(shoulder-hip)*.33,0]
    piv[18] = piv[15] = [0,shoulder,0]
    piv[2] = np.median(p[slots == "head"], axis=0)
    piv[2,1] = shoulder + .4*(piv[2,1]-shoulder)
    piv[16] = [0,hip,0]
    piv[17] = piv[2]
    return piv


def tailoring(p, faces, zone, hip, shoulder):
    # Sample the actual body under the removable coat. The vest may be
    # pitched forward (Mygr), or made of overlapping shells (Wumbus).
    # At the waist include both the vest and the thighs so the belt lies
    # over bent legs, including Lero's forward knees.
    body = p[faces[np.isin(zone[faces[:,0]], [8, 9])]]
    vest = p[faces[zone[faces[:,0]] == 8]]
    def section_at(edges, y):
        ends = np.roll(edges, 1, axis=1)
        crosses = (edges[:,:,1] < y) != (ends[:,:,1] < y)
        start = edges[crosses]
        delta = ends[crosses] - start
        q = start + delta * ((y-start[:,1])/delta[:,1])[:,None]
        lo, hi = q.min(0), q.max(0)
        center = (lo+hi)*.5
        size = (hi-lo)*.5
        return center[0], center[2], size[0], size[2]

    # Below the upper thigh the panel hangs free of the legs.
    levels = np.linspace(-.40, 1., 36)
    sections = []
    for t in levels:
        y = hip + (shoulder-hip)*max(-.20, t)
        if t < .16:
            sections.append(section_at(body, y))
        else:
            sections.append(section_at(vest, y))
    profile = np.asarray(sections).T

    def section(y):
        t = (y-hip)/(shoulder-hip)
        return tuple(np.interp(t, levels, row) for row in profile)

    loom = Loom(section, hip, shoulder, shoulder-.025)
    reed, cicada, sash, leaves = Part(), Part(), Part(), Part()
    loom.collar(reed, False)
    loom.collar(cicada, True)
    loom.sash(sash)
    loom.overskirt(leaves)
    return reed.encode() + cicada.encode() + sash.encode() + leaves.encode()


def bind(path, name, member):
    p, slots, faces = geometry(path)
    x, y, z = p.T
    piv = anchors(name, member, p, slots)
    hip, shoulder = piv[0,1], piv[18,1]
    w = np.zeros((len(p), 20))
    w[:,0] = 1
    blend(w, np.ones(len(p), bool), 1, smooth(y, hip, shoulder-.025))
    # Keep these IDs in sync with kin/travelers.rs. Each section owns whole
    # triangles, so stripping a prop or outer garment never tears the body.
    zone = np.zeros(len(p), "u1")
    doc, _ = kit.load(path)
    pigment = np.full(len(p), "", "U24")
    for row in doc["meshes"][0]["extras"]["ranges"]:
        pigment[faces.ravel()[row["start"]:row["start"]+row["count"]]] = row["pigment"]
    if name in FRAMES:
        hide, _, cloth, _ = tables["dyes"][name.title()][member]
        hide, cloth = "accent_"+hide, "accent_"+cloth
    else:
        hide, cloth = ("nut","honey") if name == "wumbus" else ("copper","wine")
    zone[pigment == hide] = 1
    zone[np.isin(slots, ["cup","carbine"])] = 2
    zone[np.isin(slots, ["coat","clasp","mantle","coat_tails","apron"])] = 3
    zone[(zone == 3) & (pigment == cloth)] = 4
    zone[(slots == "sleeves") & (pigment == cloth)] = 5
    zone[np.isin(slots, ["horns","crown","crest","ears"])] = 6
    # Iris and pupil use the same 26-segment lens. Leave the dark pupil,
    # white glint and jewelry alone when changing the iris pigment.
    for ids in pieces(p, faces, slots == "head"):
        if 160 <= len(ids) <= 161 and pigment[ids[0]] != "ink":
            zone[ids] = 7
    assert 320 <= (zone == 7).sum() <= 322, (name, member)
    head = np.isin(slots, ["head","ears","horns","crest","crown"])
    w[head] = 0
    w[head,2] = 1
    blend(w, head, 18, smooth(y, piv[2,1], shoulder-.04))
    for slot, joint in [("tail",16), ("streamers",15), ("shell",1)]:
        w[slots == slot] = 0
        w[slots == slot,joint] = 1

    def limb(ids, start, joint):
        # Project onto the hinge bisector even for the folded arms.
        a, b, c = piv[start:start+3]
        axis = (c-a)/np.linalg.norm(c-a)
        along = (p[ids]-b) @ axis
        span = min(np.linalg.norm(b-a), np.linalg.norm(c-b))*.31
        local = np.zeros((len(ids),20))
        local[:,start] = 1
        blend(local, slice(None), start+1, smooth(along, -span, span))
        blend(local, slice(None), start+2, smooth((p[ids]-c) @ axis, -span, 0))
        blend(local, slice(None), joint, smooth((p[ids]-a) @ axis, span, -span))
        w[ids] = local

    for slot in ["body","sleeves","coat"]:
        if not (slots == slot).any():
            continue
        for ids in pieces(p, faces, slots == slot):
            cx, cy, cz = p[ids].mean(0)
            side = 0 if cx < 0 else 1
            if slot == "sleeves":
                limb(ids, 9+side*3, 1)
            elif name in FRAMES:
                if slot == "body" and max(y[ids]) > shoulder-.01:
                    zone[ids] = 8  # inner vest under the removable coat
                elif slot == "body":
                    limb(ids, 3+side*3, 0)
                    if max(y[ids]) > .85*hip:
                        zone[ids] = 9
            elif slot == "coat":
                if name == "mygr" and cy < .44 and min(y[ids]) < .34:
                    zone[ids] = 9
                    limb(ids, 3+side*3, 0)
                elif min(y[ids]) < .4 and max(y[ids]) > .6:
                    zone[ids] = 8
            elif max(y[ids]) < hip+.077:
                limb(ids, 3+side*3, 0)
                if name == "wumbus" and max(y[ids]) > .29:
                    zone[ids] = 9
            elif name == "wumbus" and np.ptp(x[ids]) > .55:
                zone[ids] = 8
            elif cy < .64:
                if name == "mygr" and cz > .18 and cx < .10:
                    side = 0
                limb(ids, 9+side*3, 1)
    # Lero's ear fins share its tail slot, but move with the head.
    if name == "lero":
        fins = (slots == "tail") & (y > shoulder)
        w[fins] = 0
        w[fins,2] = 1
    assert np.all(zone[faces] == zone[faces[:, :1]])
    assert all(i in zone for i in (8,9)), (name, member)
    assert set(range(15)).issubset(set(np.nonzero(w)[1]))
    trims = tailoring(p, faces, zone, hip, shoulder)
    return struct.pack("<4sI", b"FIT2", len(p)) + pack(piv,w) + zone.tobytes() + trims


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("--check", action="store_true")
    for_check = cli.parse_args().check
    for species in [*FRAMES, "mygr", "wumbus"]:
        for look in range(3):
            source = ASSETS / f"{species}-{look}.glb"
            target = source.with_suffix(".traveler")
            data = bind(source, species, look)
            if for_check:
                assert target.read_bytes() == data, target
            else:
                target.write_bytes(data)
