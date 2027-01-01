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


# Linear pigments. A dark facing keeps the narrow flax edge readable on
# pale dyes. The same cut is used for inventory miniatures and worn pieces.
INDIGO = (.055, .043, .113)
FLAX = (.98, .77, .43)
SAFFRON = (.94, .405, .054)
MADDER = (.63, .085, .043)
TIDE = (.026, .275, .266)


class Loom:
    """Wrap cloth strips on horizontal sections of the bind-pose torso."""

    def __init__(self, section, hip, shoulder, chest):
        self.section = section
        self.hip, self.span, self.chest = hip, shoulder-hip, chest

    def strip(self, part, rows, seam, arc=(-math.pi, math.pi), count=36):
        # Row heights are fractions of torso length. Each row has its own
        # ease so the facing can roll out from the piping at a free edge.
        for i, (offset, ease, color) in enumerate(rows):
            for j in range(count+1):
                u = arc[0] + (arc[1]-arc[0])*j/count
                a, t = seam(u, offset)
                y = self.hip + self.span*t
                cx, cz, w, d = self.section(y)
                x = cx + (w+ease)*math.sin(a)
                z = cz + (d+ease)*math.cos(a)
                shade = .82 + .14*math.cos(a) - .15*math.sin(a) + .06*math.sin(6*a)
                mix = round(255*smooth(y, self.hip, self.chest))
                k = len(part.points)
                part.points.append((x, y, z))
                part.colors.append((*[v*shade for v in color], 1))
                part.weights.append((0, 1, 0, 0, 255-mix, mix, 0, 0))
                if i and j:
                    b = k-count-1
                    part.faces.extend(((b-1, b, k), (b-1, k, k-1)))

    def collar(self, part, wrap):
        if wrap:
            # Cross one shoulder, with a folded saffron selvage.
            def seam(a, t):
                return a, .745 + .18*math.sin(a) + t
            self.strip(part, [(-.061, .008, INDIGO), (-.040, .011, INDIGO),
                              (-.036, .012, FLAX), (-.014, .012, FLAX),
                              (-.012, .013, SAFFRON), (.067, .016, SAFFRON),
                              (.096, .009, MADDER)], seam)
            angle, height = -.48, .665
        else:
            # A forked bib front and back, cut down farther at the breast.
            def seam(a, t):
                dip = .30 if math.cos(a) > 0 else .18
                return a, .93 - dip*(1-abs(math.sin(a))) + t
            self.strip(part, [(-.047, .006, INDIGO), (-.022, .009, INDIGO),
                              (-.019, .010, SAFFRON), (.008, .011, SAFFRON),
                              (.012, .012, FLAX), (.088, .013, FLAX),
                              (.104, .004, FLAX)], seam)
            angle, height = 0, .63
        # One enamel shuttle pin, built up in facets from the cloth.
        width = min(.32, .024/self.section(self.hip+height*self.span)[2])
        def pin(u, t):
            return angle + width*u*(1-abs(t)), height + t*.125
        self.strip(part, [(-1, .018, INDIGO), (-.82, .020, SAFFRON),
                          (0, .026, FLAX), (.82, .021, SAFFRON), (1, .018, INDIGO)],
                   pin, (-1, 1), 2)
        self.strip(part, [(-.52, .027, TIDE), (0, .030, TIDE), (.52, .027, INDIGO)],
                   lambda u, t: pin(u*.49, t), (-1, 1), 2)

    def overskirt(self, part):
        # A pleated leaf opens over the right thigh. The opening keeps
        # the forward knee clear, with a shorter edge on the trailing hip.
        def leaf(u, t):
            drop = .23 + .17*math.cos(u + .8) + .035*math.sin(5*u)
            return u, .07 - t*drop

        self.strip(part, [(1., .049, SAFFRON), (.94, .048, SAFFRON),
                          (.92, .047, INDIGO), (.84, .046, INDIGO),
                          (.83, .046, FLAX), (.79, .045, FLAX),
                          (.78, .045, TIDE), (.46, .032, TIDE), (0., .010, TIDE)],
                   leaf, (-3.15, .27), 24)

    def sash(self, part):
        def seam(a, t):
            return a, .074 + .046*math.sin(a) + t
        self.strip(part, [
            (-.088, .016, INDIGO), (-.050, .017, INDIGO), (-.047, .018, MADDER),
            (.030, .016, MADDER), (.035, .017, SAFFRON), (.061, .017, SAFFRON),
            (.066, .016, INDIGO), (.080, .008, INDIGO)], seam)
        # A knotted end tucked through the belt, tapering to a woven point.
        width = min(.30, .028/self.section(self.hip)[2])
        def tail(u, t):
            return .63 - .64*t + width*u, t + .08*abs(u)*smooth(t, .055, -.21)
        self.strip(part, [
            (-.27, .036, SAFFRON), (-.23, .036, SAFFRON), (-.22, .035, INDIGO),
            (-.18, .035, INDIGO), (-.17, .034, FLAX), (-.14, .033, FLAX),
            (-.13, .032, MADDER), (0, .029, MADDER), (.102, .028, MADDER),
            (.11, .03, SAFFRON), (.16, .021, SAFFRON)], tail, (-1, 1), 4)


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
                     (.278, .063, .064, ink), (.292, .064, .067, ink),
                     (.293, .064, .067, ochre), (.297, .064, .068, ochre),
                     (.298, .064, .068, walnut), (.326, .062, .073, walnut),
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
    def section(y):
        rows = [.42, .453, .489, .539, .565, .59, .617]
        return (0, 0, np.interp(y, rows, [.14, .13, .105, .112, .12, .13, .092]),
                np.interp(y, rows, [.09, .086, .077, .081, .083, .08, .053]))
    loom = Loom(section, .42, .609, .56)
    loom.collar(tank, False)
    loom.collar(wrap, True)
    loom.overskirt(pants)
    for part in [shorts, pants]:
        loom.sash(part)
    (ROOT / "kin/braidman.everyday").write_bytes(b"".join(p.encode() for p in parts))


if __name__ == "__main__":
    braidman()
