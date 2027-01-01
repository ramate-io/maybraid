"""Build everyday clothing. Run with Python 3 + NumPy from any directory."""
import math
from pathlib import Path
import struct

import numpy as np

ROOT = Path(__file__).resolve().parents[2] / "assets/characters"


def smooth(y, lo, hi):
    t = max(0, min(1, (y - lo) / (hi - lo)))
    return t * t * (3 - 2 * t)


class Part:
    """Loft a sequence of horizontal sections in the Kin bind pose."""
    def __init__(self):
        self.points, self.colors, self.weights, self.faces = [], [], [], []

    def loft(self, rows, leg=0, neckline=False):
        n = 48
        for i, (y, width, depth, color) in enumerate(rows):
            base = len(self.points)
            for j in range(n):
                a = 2 * math.pi * j / n
                c, s = math.cos(a), math.sin(a)
                x = leg * (.060 + .013 * smooth(y, .42, .221)) + width * c
                h = y
                if neckline:
                    # Two shoulder straps, with piping following the scooped neck.
                    strap = math.exp(-((abs(c) - .73) / .22) ** 4)
                    h += strap * .048 * smooth(y, .56, .595)
                    if neckline == "wrap":
                        h += .023 * c * (1 - smooth(y, .510, .564))
                self.points.append((x, h, depth * s))
                light = .82 + .18 * s - .16 * c + .04 * math.cos(7 * a)
                self.colors.append((light, .35, .12, 2) if color is None else
                                   (*[channel * light for channel in color], 1))
                if leg:
                    thigh = 3 if leg < 0 else 6
                    joint = thigh if h < .29 else 0
                    target = thigh + 1 if h < .29 else thigh
                    mix = smooth(h, .273, .17) if h < .29 else smooth(h, .421, .312)
                else:
                    joint, target, mix = 0, 1, smooth(h, .42, .56)
                w = round(255 * mix)
                self.weights.append((joint, target, 0, 0, 255-w, w, 0, 0))
                if i:
                    u, v = base + j, base + (j+1) % n
                    self.faces.extend(((u-n, u, v), (u-n, v, v-n)))

    def encode(self):
        return (struct.pack("<II", len(self.points), len(self.faces)*3)
                + np.asarray(self.points, "<f4").tobytes()
                + np.asarray(self.colors, "<f4").tobytes()
                + np.asarray(self.weights, "u1").tobytes()
                + np.asarray(self.faces, "<u4").tobytes())


def braidman():
    tank, shorts, wrap, pants, torso, legs = parts = [Part() for _ in range(6)]
    jade, clay, ochre = (.051, .32, .31), (.70, .16, .065), (.97, .55, .16)
    flax, walnut, ink = (.91, .76, .48), (.31, .132, .063), (.074, .102, .18)
    torso.loft([(y, w, d, None) for y, w, d in [
        (.392, .105, .069), (.44, .094, .068), (.49, .085, .061),
        (.535, .098, .070), (.57, .11, .076), (.592, .124, .062),
        (.605, .114, .054), (.626, .059, .043), (.637, .037, .034)]])
    tank.loft([(.417, .138, .089, flax), (.423, .139, .09, flax),
               (.426, .138, .089, jade), (.453, .13, .086, jade),
               (.489, .097, .072, jade), (.539, .108, .081, jade),
               (.565, .116, .083, jade), (.583, .127, .080, jade),
               (.590, .130, .077, jade), (.591, .130, .077, flax),
               (.598, .129, .074, flax), (.598, .117, .061, flax)], neckline="tank")
    wrap.loft([(.508, .106, .077, ochre), (.513, .107, .078, ochre),
               (.515, .107, .078, ink), (.523, .107, .078, ink),
               (.524, .107, .078, clay), (.541, .112, .081, clay),
               (.568, .119, .083, clay), (.588, .130, .077, clay),
               (.590, .130, .077, ochre), (.596, .130, .076, ochre),
               (.596, .118, .061, ochre)], neckline="wrap")
    for side in (-1, 1):
        legs.loft([(.15, .037, .044, None), (.22, .04, .043, None),
                   (.29, .046, .049, None), (.37, .055, .06, None),
                   (.413, .054, .066, None)], side)
        shorts.loft([(.268, .061, .062, flax), (.276, .063, .063, flax),
                     (.278, .062, .063, walnut), (.326, .062, .073, walnut),
                     (.389, .073, .079, walnut), (.427, .063, .073, walnut)], side)
        pants.loft([(.154, .049, .051, ink), (.177, .052, .053, ink),
                    (.181, .053, .054, ochre), (.185, .054, .055, ochre),
                    (.19, .057, .058, ink), (.255, .063, .068, ink),
                    (.33, .069, .075, ink), (.39, .074, .078, ink),
                    (.429, .064, .073, ink)], side)
    for lower, shade, trim in [(shorts, walnut, flax), (pants, ink, clay)]:
        lower.loft([(.361, .117, .077, shade), (.395, .135, .083, shade),
                    (.423, .128, .082, shade), (.425, .128, .082, trim),
                    (.442, .119, .076, trim), (.447, .116, .075, shade),
                    (.447, .079, .060, shade)])
    (ROOT / "kin/braidman.everyday").write_bytes(b"".join(p.encode() for p in parts))


if __name__ == "__main__":
    braidman()
