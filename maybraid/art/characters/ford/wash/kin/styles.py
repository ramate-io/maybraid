"""Additional Kin hair parts, in the shared normalized Braidman bind space.

No scene or external input. Interwoven strands form the plait, with smaller
braids feeding in from the hairline. All parts follow the head joint.
"""
from math import cos, sin, pi, tau
from pathlib import Path
from struct import pack
import sys


class Locks:
    def __init__(self):
        self.points, self.wash, self.faces = [], [], []

    def loft(self, rings, n=10, gold=False):
        for j, (x, y, z, w, d) in enumerate(rings):
            for k in range(n):
                u = tau*k/n
                light = .69 + .29*j/(len(rings)-1) + .17*sin(u+.9) + .05*cos(3*u)
                self.wash.append((light, .52*(1-sin(u)), .20*max(cos(u), 0), 7 if gold else 3))
                a = len(self.points)
                self.points.append((x+w*cos(u), y, z+d*sin(u)))
                if j:
                    b = a + (1 if k+1 < n else 1-n)
                    self.faces.extend([a-n, a, b, a-n, b, b-n])

    def curl(self, x, y, z, w, h, d, n=10):
        self.loft([(x, y-h*cos(a), z, w*sin(a), d*sin(a))
                   for a in (pi*j/7 for j in range(8))], n)

    def cap(self, inset=0):
        self.loft([(0,y,z,w,d) for y,z,w,d in [
            (.741,-.042,.046,.022),(.78,-.03,.079,.06),
            (.814,-.009,.083,.084-inset),(.838,-.008,.081,.085-inset),
            (.869,-.012,.067,.068),(.888,-.012,.036,.036),(.89,-.012,0,0)]], 32)

    def sweep(self, knots, turns=0, phase=0, tone=1):
        """Sweep a lock, or three interwoven strands, along a Catmull-Rom path.

        Knots are (x, y, z, radius) in thousandths of bind height. Carry the
        cross section around bends so a braid can turn over the shoulder.
        """
        def perpendicular(a, b):
            x, y, z = a
            u, v, w = b
            p = (y*w-z*v, z*u-x*w, x*v-y*u)
            length = sum(i*i for i in p)**.5
            return tuple(i/length for i in p)

        steps = max(4*(len(knots)-1), int(turns*20))
        path = [knots[0], *knots, knots[-1]]
        right = (1, 0, 0)
        rings = []
        for j in range(steps+1):
            t = j/steps*(len(knots)-1)
            i = min(int(t), len(knots)-2)
            f = t-i
            center, tangent = [], []
            for a, b, c, d in zip(*path[i:i+4]):
                u, v, w = c-a, 2*a-5*b+4*c-d, 3*(b-c)+d-a
                center.append(b + .5*f*(u + f*(v + f*w)))
                tangent.append(u + f*(2*v + 3*f*w))
            radius = center.pop()
            depth = perpendicular(tangent[:3], right)
            right = perpendicular(depth, tangent[:3])
            rings.append((center, right, depth, radius))

        # A figure eight in the moving cross section alternates over/under.
        n = 8
        width = .55 if turns else 1
        for strand in range(3 if turns else 1):
            offsets = []
            for j, (center, right, depth, radius) in enumerate(rings):
                a = tau*(turns*j/steps + strand/3) + phase
                dx, dz = (.58*cos(a), .39*sin(2*a)) if turns else (0, 0)
                tuck = min(1, (steps-j)/3) if turns else 1
                offsets.append([radius*tuck*(dx*r + dz*d) for r, d in zip(right, depth)])
            for j, (center, right, depth, radius) in enumerate(rings):
                if turns:
                    # Round the crossing by leaning the section into the weave.
                    lo, hi = max(0, j-1), min(steps, j+1)
                    tangent = [b-a + .55*(v-u) for a, b, u, v in
                               zip(rings[lo][0], rings[hi][0], offsets[lo], offsets[hi])]
                    depth = perpendicular(tangent, right)
                    right = perpendicular(depth, tangent)
                for k in range(n):
                    u = tau*k/n
                    normal = [r*cos(u) + d*sin(u) for r, d in zip(right, depth)]
                    self.points.append(tuple((p + off + radius*width*m)*.001
                                             for p, off, m in zip(center, offsets[j], normal)))
                    # The unlit shader needs the grooves and highlights baked in.
                    x, y, z = normal
                    light = -.66*x + .718*y + .22*z
                    shade = min(1, max(0, 2*light+.38))
                    rim = min(1, max(0, 2*(light-.45)))
                    value = tone*(1-.12*strand)*(.36+.70*shade)
                    self.wash.append((value, .23*(1-shade), rim, 3))
                    if j:
                        b = len(self.points)-1
                        c = b + (1 if k+1 < n else 1-n)
                        self.faces.extend([b-n, c-n, c, b-n, c, b])

    def plait(self, knots, turns, phase, flick):
        self.sweep(knots, turns, phase)
        x, y, z, w = knots[-1]
        # Gather at a narrow cuff, then split into two uneven brush tips.
        self.loft([(x*.001, (y+h)*.001, z*.001, r*w*.001, r*w*.001)
                   for h, r in [(-9,.65), (-7,1.13), (4,1.13), (6,.58)]], 10, True)
        self.sweep([(x,y,z,w*.7), (x,y-15,z+2,w), (x+flick,y-34,z+6,.1)])
        self.sweep([(x,y,z,w*.5), (x-flick*.5,y-14,z-2,w*.6),
                    (x-flick*.3,y-27,z-6,.1)], tone=.83)

    def loose_braids(self):
        # A recessed hairline hides the scalp between the swept sections.
        self.cap(.013)
        for side in (-1, 1):
            # Fan out from an off-centre part, then gather behind the ears.
            for i in range(5):
                t = i/4
                self.sweep([
                    (12-14*t, 855+23*sin(pi*t), 57-122*t, 7),
                    (6+side*32, 874+22*sin(pi*t)+side*4, 56-130*t, 21),
                    (side*(68-15*t), 849+28*sin(pi*t), 50-136*t, 23),
                    (side*(82-35*t), 811+15*sin(pi*t), 24-113*t, 20),
                    (side*(87-46*t), 772+side*6, -12-71*t, 9),
                ], tone=1-.11*(i%2))
            self.sweep([(0,865,-47,13), (side*10,857,-77,20),
                        (side*14,817,-92,17), (side*26,769,-98,8),
                        (side*37,748,-91,.1)], tone=.87)
            self.sweep([(side*52,833,-71,11), (side*60,794,-85,17),
                        (side*48,769,-91,15), (side*28,731,-103,6),
                        (side*19,708,-98,.1)], tone=.94)
            self.plait([(side*37,859,-62,12), (side*35,804,-92,21),
                        (side*13,754,-98,19), (side*27,708,-101,17),
                        (side*33,671+side*15,-112,12)], 2.6, side, -side*12)
            self.plait([(side*69,847,-31,13), (side*92,807,-49,28),
                        (side*104,765,-30,29), (side*(115+side*8),726,12,26),
                        (side*115,689,63,23), (side*(95+side*12),651,99,19),
                        (side*(93+side*12),612+side*16,119,13)], 2.8, side*.9, side*18)
            self.plait([(side*45,886,18,8), (side*80,855,25,11),
                        (side*92,807,32,12), (side*87,765,43,11),
                        (side*96,724,54,9), (side*79,687-side*17,84,7)], 4, side, -side*10)
            self.sweep([(side*62,846,38,9), (side*76,812,52,13),
                        (side*69,779,58,7), (side*79,743+side*13,57,.2)])
            self.sweep([(side*95,800,-35,7), (side*122,768,-40,9),
                        (side*140,728,-9,5), (side*130,694-side*10,10,.2)], tone=.87)
        # Broad fringe and finer escaping strands on either side of the part.
        self.sweep([(20,859,53,10), (-7,850,77,21), (-48,827,78,18),
                    (-69,805,67,10), (-62,775,67,.2)])
        self.sweep([(8,845,77,6), (-12,825,91,10), (-40,810,84,6), (-65,796,66,.2)])
        self.sweep([(15,856,57,9), (35,837,72,19), (63,821,62,15), (78,802,50,.2)])
        self.sweep([(-2,879,5,8), (-41,905,13,10), (-76,890,20,6), (-105,852,13,.2)])
        self.sweep([(28,889,-16,10), (71,898,-19,9), (99,866,-33,5), (111,830,-41,.2)])

    def data(self):
        n = len(self.points)
        return (pack('<II', n, len(self.faces))
                + b''.join(pack('<3f', *p) for p in self.points)
                + b''.join(pack('<4f', *c) for c in self.wash)
                + bytes([2,0,0,0,255,0,0,0])*n
                + pack(f'<{len(self.faces)}I', *self.faces))


def styles():
    braids = Locks()
    braids.loose_braids()
    yield braids
    afro = Locks()
    afro.curl(0,.863,-.046,.133,.103,.121,24)
    for j, (y, r, count) in enumerate([(.79,.087,10),(.832,.118,14),(.88,.11,13),(.921,.078,10),(.95,.036,5)]):
        for k in range(count):
            a = tau*(k+j*.44)/count
            w = .038+.006*sin(a*5+j*3)
            # Leave the forehead clear while retaining volume at the nape.
            lift = max(sin(a), 0)*max(.87-y, 0)*.83
            afro.curl(r*cos(a),y+.006*sin(3*a+j)+lift,-.044+r*sin(a),w,.040,w)
    yield afro
    puffs = Locks()
    puffs.cap()
    for side in (-1,1):
        puffs.curl(side*.093,.881,-.042,.064,.066,.062)
        for k in range(9):
            a = tau*k/9
            puffs.curl(side*.1+.049*cos(a),.884+.049*sin(a),-.034,.031,.032,.041)
    yield puffs
    for style in ('whiskers','point','full'):
        locks = Locks()
        for side in (-1,1):
            locks.loft([(side*x,y,z,w,d) for x,y,z,w,d in [
                (.038,.708,.061,0,0),(.029,.716,.067,.008,.006),
                (.02,.722,.073,.012,.006),(.012,.727,.076,.013,.006),
                (.009,.732,.073,0,0)]])
        if style != 'whiskers':
            for j in range(-2,3):
                x = j*.010
                locks.loft([(x*.5,.662+abs(j)*.008,.063,0,0),
                            (x,.692,.061,.012,.016),(x,.702,.061,.011,.014),
                            (x,.716-abs(j)*.003,.068,0,0)])
        if style == 'full':
            for side in (-1,1):
                for j in range(1,7):
                    t = j/6
                    x = side*(.018+.048*t)
                    z = .065-.034*t*t
                    locks.loft([(x*.8,.671+t*.042,z,0,0),(x,.693+t*.036,z,.016,.019),
                                (x,.709+t*.029,z,.015,.018),(x,.71+t*.055,z-.004,0,0)])
        yield locks


if __name__ == '__main__':
    dest = Path(__file__).resolve().parents[5]/'assets/characters/kin/braidman.styles'
    data = b''.join(part.data() for part in styles())
    if '--check' in sys.argv:
        if dest.read_bytes() != data:
            raise SystemExit('Stale Braidman styles')
    else:
        dest.write_bytes(data)
