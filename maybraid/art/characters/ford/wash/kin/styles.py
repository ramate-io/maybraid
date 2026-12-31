"""Additional Kin hair parts, in the shared normalized Braidman bind space.

No scene or external input. Interleaved ribbons form the plait, with smaller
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

    def cap(self):
        self.loft([(0,y,z,w,d) for y,z,w,d in [
            (.741,-.042,.046,.022),(.78,-.03,.079,.06),
            (.814,-.009,.083,.084),(.838,-.008,.081,.085),
            (.869,-.012,.067,.068),(.888,-.012,.036,.036),(.89,-.012,0,0)]], 32)

    def plait(self, side, x, z, length, width):
        for strand in range(3):
            rings = []
            for j in range(65):
                t = j/64
                u = t*tau*4+strand*tau/3
                w = width*(1-.48*t)
                rings.append((side*(x + w*.7*cos(u)+.022*sin(t*3.9)), .812-length*t,
                              z+.064*t+.53*w*sin(2*u), w*.69, w*.66))
            self.loft(rings, 7)
        x, z, y = side*(x+.022*sin(3.9)), z+.064, .812-length
        self.loft([(x,y+t,z,w*width,w*width) for t,w in
                   [(-.012,.48),(-.01,.77),(.003,.77),(.005,.55)]], 9, True)
        self.loft([(x+side*.013,y-.044,z+.011,0,0),(x,y-.024,z,width*.78,width*.69),
                   (x,y-.009,z,width*.54,width*.49)], 9)

    def data(self):
        n = len(self.points)
        return (pack('<II', n, len(self.faces))
                + b''.join(pack('<3f', *p) for p in self.points)
                + b''.join(pack('<4f', *c) for c in self.wash)
                + bytes([2,0,0,0,255,0,0,0])*n
                + pack(f'<{len(self.faces)}I', *self.faces))


def styles():
    braids = Locks()
    braids.cap()
    for side in (-1, 1):
        braids.plait(side, .081, -.037, .169, .019)
        braids.plait(side, .055, -.067, .124, .014)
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
