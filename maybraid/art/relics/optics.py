"""Run with Python 3. Build the six sight_socket parts for the relic kits.

The socket sits 0.25 receiver units ahead of the camera bone. One local
unit is 0.1 receiver units. +Z runs along the bore, +Y is up. The open
center belongs to the gameplay reticle, including under magnification.
"""
from math import cos, sin, pi, sqrt
from pathlib import Path
import json
import struct

OUT = Path(__file__).resolve().parents[2] / "assets/items/guns/relics"
BRONZE, GOLD, EDGE, BLACK = "a26236", "edad5b", "ffe19a", "182331"
HOUSES = {
    "Sandpiper": ("1b505d", "338989", "7dffdb"),
    "Tern": ("563440", "aa4c37", "ffca70"),
    "Redstart": ("253052", "5764a1", "adfaff"),
}


class Glass:
    def __init__(self):
        self.stream = bytearray()
        self.lo = [100.] * 3
        self.hi = [-100.] * 3

    def face(self, pts, color):
        a, b, c, d = pts
        x, y, z = (i-j for i,j in zip(b,a))
        u, v, w = (i-j for i,j in zip(c,a))
        n = (y*w-z*v, z*u-x*w, x*v-y*u)
        norm = sqrt(sum(q*q for q in n))
        if norm < 1e-8:
            return
        normal = tuple(q/norm for q in n)
        shade = .74 + .26 * abs(normal[1]*.5 + normal[2]*.85)
        rgb = [(q/255)**2.2 * shade for q in bytes.fromhex(color)]
        for p in (a,b,c,c,d,a):
            self.stream.extend(struct.pack("<9f", *p, *normal, *rgb))
            for i in range(3):
                self.lo[i] = min(self.lo[i], p[i])
                self.hi[i] = max(self.hi[i], p[i])

    def extrude(self, path, z, length, front, side):
        near = [(x,y,z) for x,y in path]
        far = [(x,y,z+length) for x,y in path]
        self.face(near,front)
        self.face(far[::-1],side)
        for i in range(4):
            self.face((near[i-1], near[i], far[i], far[i-1]), side)

    def write(self, path):
        size = len(self.stream)
        attrs = [{"bufferView":0, "byteOffset":i*12, "componentType":5126,
                  "count":size//36, "type":"VEC3"} for i in range(3)]
        attrs[0].update(min=self.lo, max=self.hi)
        doc = {"asset":{"version":"2.0"}, "scene":0, "scenes":[{"nodes":[0]}],
               "nodes":[{"name":path.stem,"mesh":0}],
               "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1,"COLOR_0":2},
                                         "material":0}]}],
               "extensionsUsed":["KHR_materials_unlit"],
               "materials":[{"doubleSided":True,"extensions":{"KHR_materials_unlit":{}}}],
               "buffers":[{"byteLength":size}],
               "bufferViews":[{"buffer":0,"byteLength":size,"byteStride":36,"target":34962}],
               "accessors":attrs}
        header = json.dumps(doc,separators=(',',':')).encode()
        header += b' ' * (-len(header)%4)
        path.write_bytes(struct.pack('<4sIIII',b'glTF',2,28+len(header)+size,len(header),0x4e4f534a)
                         +header+struct.pack('<I4s',size,b'BIN\0')+self.stream)


def sight(house, scope):
    ink, glaze, light = HOUSES[house]
    mesh = Glass()
    # The open shoe, stepped lantern and kite have different outer profiles.
    n = {"Sandpiper":16,"Tern":12,"Redstart":8}[house]
    arc = 2*pi/n
    radius = 1.22 if scope else 1.35
    front = -.34 if scope else -.12
    length = 1.38 if scope else .54

    def point(i,r):
        angle = i*arc
        x, y = sin(angle), -cos(angle)
        if house == "Tern":
            x, y = (q/(x**4+y**4)**.25 for q in (x,y))
        elif house == "Redstart":
            y *= 1.18 if i%2==0 else .94
        return (x*r,y*r)

    def stripe(i,j,inner,outer,z,depth,a,b):
        mesh.extrude([point(i,inner),point(i,outer),point(j,outer),point(j,inner)],z,depth,a,b)

    for i in range(n):
        if not scope and abs(i+.5-n/2) < n/5:
            continue
        stripe(i,i+1,radius,radius+.24,front,length,ink,ink if i%2 else glaze)
        stripe(i,i+1,radius-.018,radius+.026,front-.02,.035,EDGE,BRONZE)
        stripe(i,i+1,radius+.19,radius+.255,front-.02,.15,GOLD,BRONZE)
        stripe(i,i+1,radius+.18,radius+.26,front+length-.14,.15,BRONZE,GOLD)
        stripe(i+.19,i+.81,radius+.085,radius+.122,front-.03,.033,glaze,ink)

    # Place markers on the endpoints too, even when the next segment
    # is cut away to open the top of the sight.
    for i in (0, n//4, 3*n//4, n//2):
        if i == n//2 and not scope:
            continue
        x,y=point(i,radius)
        u,v=point(i,radius-.34)
        mesh.extrude([(x-.124*y,y+.124*x),(u,v),(x+.124*y,y-.124*x),
                      (1.10*x,1.10*y)],front-.055,.15,GOLD,BRONZE)
        mesh.extrude([(x-.064*y,y+.064*x),(.82*x,.82*y),(x+.064*y,y-.064*x),
                      (1.04*x,1.04*y)],front-.075,.04,light,light)

    def foot(y,h,a,b,z,face,side):
        mesh.extrude([(-a,y),(a,y),(b,y+h),(-b,y+h)],z,length,face,side)

    # Pipit receivers sit lower than the Quarry. Bring a stepped saddle
    # down to the rail without shifting the optical axis or zoom.
    if house in ("Sandpiper", "Redstart"):
        foot(-3.90,.48,.85,.80,front+.02,ink,BLACK)
        foot(-3.47,.13,.81,.81,front,GOLD,BRONZE)
        foot(-3.37,.70,.76,.53,front+.05,ink,glaze)
    foot(-2.73,1.45,.56,.43,front+.04,ink,BLACK)
    foot(-2.36,.13,.64,.64,front-.022,GOLD,BRONZE)
    foot(-2.20,.055,.57,.57,front-.036,light,ink)
    for span, color,z in [(.31,BRONZE,.02),(.22,GOLD,.04),(.145,light,.06)]:
        mesh.extrude([(0,-1.84-span),(span,-1.84),(0,-1.84+span),(-span,-1.84)],
                     front-z,.15,color,ink)
    mesh.write(OUT / f"{house}-{'scope' if scope else 'open'}.glb")


if __name__ == "__main__":
    for name in HOUSES:
        for scope in (False,True):
            sight(name,scope)
