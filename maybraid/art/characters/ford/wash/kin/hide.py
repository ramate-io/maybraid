"""One watertight skin from shoulders to soles. Units are metres, Z up."""
from itertools import product
import numpy as np
import bmesh
import study as s


def union(a, b, radius):
    h = np.maximum(radius - np.abs(a-b), 0)
    return np.minimum(a, b) - h*h/(4*radius)


def contour(field, origin, step):
    """Surface nets. Each sign-changing edge connects its four incident cells."""
    inside = field < 0
    cells = np.zeros(np.subtract(field.shape, 1), dtype=np.int32)
    crosses = np.zeros((*cells.shape, 3), dtype=np.float32)
    groups = []
    for axis in range(3):
        b, c = (axis+1)%3, (axis+2)%3
        low, high = [slice(None)]*3, [slice(None)]*3
        low[axis], high[axis] = slice(None,-1), slice(1,None)
        start = np.argwhere(inside[tuple(low)] != inside[tuple(high)])
        end = start.copy()
        end[:,axis] += 1
        a0 = field[tuple(start.T)]
        a1 = field[tuple(end.T)]
        point = start.astype(float)
        point[:,axis] += a0/(a0-a1)
        ring = []
        for i,j in [(0,0),(1,0),(1,1),(0,1)]:
            idx = start.copy()
            idx[:,b] -= i
            idx[:,c] -= j
            ring.append(tuple(idx.T))
            cells[ring[-1]] += 1
            crosses[ring[-1]] += point
        groups.append((ring,a0>0))
    active = cells>0
    verts = origin + step * crosses[active]/cells[active,None]
    cells[active] = np.arange(len(verts))
    faces = []
    for ring,rev in groups:
        ids = np.array([cells[i] for i in ring]).T
        ids[rev] = ids[rev,::-1]
        faces.append(ids)
    faces = np.vstack(faces)
    # Relax tangential stair steps. Keep the elbows, ankles and feet readable.
    count = np.bincount(faces.ravel())
    for _ in range(4):
        sums = np.zeros_like(verts)
        for k in range(4):
            np.add.at(sums, faces[:,k], verts[faces[:,(k+1)%4]])
        verts = .48*verts + .52*sums/count[:,None]
    return verts,faces


def make(index, elder):
    step = .035
    origin = np.array([-1.366,-2.906,-.146])
    x,y,z = [np.arange(a,b,step,dtype=np.float32).reshape(
        tuple(-1 if j==i else 1 for j in range(3))) for i,(a,b) in enumerate(
        zip(origin,(1.38,2.3,2.84)))]
    bulk = [1.,.904,1.092][index]
    def oval(cx,cy,cz,a,b,c):
        return (np.sqrt(((x-cx)/a)**2+((y-cy)/b)**2+((z-cz)/c)**2)-1)*min(a,b,c)
    core = oval(0,.399,1.349,.884*bulk,1.315,.809)
    core = union(core,oval(0,.36,1.093,.764*bulk,1.16,.586),.22)
    # Each limb widens into the shoulder blade or the haunch. There are no
    # internal caps at the hip or elbow, even on the underside of the animal.
    toes = []
    for sign,fore in product([-1,1],[True,False]):
        cx = sign*(.513 if fore else .539)*(.64+.36*bulk)
        cy = (-.43 if fore else 1.072)+sign*.14
        width = np.interp(z,[0,.094,.24,.45,.66,.864,1.145,1.566],
                          [.326,.339,.307,.266,.283,.317,.385,.412])*bulk**.55
        offset = np.interp(z,[0,.3,.62,.92,1.25],[0,.015,.084,.064,0])*(1 if fore else 1.38)
        limb = np.sqrt((x-cx)**2+((y-cy-offset)*.945)**2)-width
        limb = -union(-limb, np.minimum(z-.004,1.45-z),.069)
        muscle = oval(cx*.97,cy+.055,1.201,.436*bulk,.522,.69)
        limb = union(limb,muscle,.205)
        core = union(core,limb,.293)
        for j in [-1,0,1]:
            toes.append((cx+.154*j,cy-.295*bulk**.55+.046*abs(j)))
    # The forehead, cheeks and the trunk root share the same zero set.
    a,b,h = head(index)
    core = union(core,oval(0,-.76,1.656,a,b,h),.185)
    core = union(core,oval(0,-.846,1.391,.622*bulk,.536,.444),.196)
    for sign in [-1,1]:
        core = union(core,oval(.358*sign,-1.073,1.436,.314*bulk,.325,.32),.146)
    paths=[
       [(0,-1.337,1.653,.245),(0,-1.525,1.254,.207),(-.039,-1.72,.932,.159),
        (-.138,-1.949,.836,.141),(-.301,-2.14,.939,.117),(-.354,-2.194,1.119,.126)],
       [(0,-1.317,1.652,.23),(.038,-1.55,1.268,.191),(.13,-1.656,.85,.144),
        (.235,-1.659,.494,.122),(.249,-1.805,.281,.122),(.18,-1.967,.313,.127)],
       [(0,-1.34,1.685,.27),(0,-1.529,1.383,.236),(.082,-1.846,1.172,.174),
        (.122,-2.142,1.217,.154),(.085,-2.348,1.451,.124),(.016,-2.379,1.748,.144)]]
    path=np.array(paths[index])
    tube=np.full_like(core,5.)
    for p,q in zip(path,path[1:]):
        dx,dy,dz,dr=q-p
        t=np.clip(((x-p[0])*dx+(y-p[1])*dy+(z-p[2])*dz)/(dx*dx+dy*dy+dz*dz),0,1)
        dist=np.sqrt((x-p[0]-dx*t)**2+(y-p[1]-dy*t)**2+(z-p[2]-dz*t)**2)-p[3]-dr*t
        tube=np.minimum(tube,dist)
    core=union(core,tube,.145)
    verts,faces=contour(core,origin,step)
    verts[verts[:,2]<.013,2]=0
    body,depth,tip=("29455d","162c4b","61948a") if elder else ("68959c","396477","edad85")
    pigment="196570" if elder else "cb7762"
    fx,fy,fz=verts[faces].mean(axis=1).T
    dyes=np.full(len(faces),body,dtype='<U6')
    elevation=fz+.036*np.sin(7*fy+fx*2)
    dyes[(fy>-.99)&(fz<.162)]=depth
    for band in [.25,.352]:
        dyes[(fy>-.99)&(abs(elevation-band)<.022)]=tip
    if elder:
        dyes[(fy>-.99)&(fy<0)&(abs(elevation-.502)<.043)]=s.gold
    trunk=(fy< -1.55)&(abs(fx)<.489)
    dyes[trunk]=pigment
    for k in (2,4):
        d=path[k+1,:3]-path[k-1,:3]
        q=path[k,:3]
        distance=((fx-q[0])*d[0]+(fy-q[1])*d[1]+(fz-q[2])*d[2])/np.linalg.norm(d)
        dyes[trunk&(abs(distance)<.042)&(abs(fy-q[1])<.31)]=tip
    # Relax pigment boundaries along the surface. A change in dye should
    # follow a smooth curve even on a diagonally oriented trunk.
    edges=np.stack((faces, np.roll(faces,-1,axis=1)),axis=2).reshape(-1,2)
    keys=np.sort(edges,axis=1)
    order=np.argsort(keys[:,0]*np.int64(len(verts))+keys[:,1])
    ab=order.reshape(-1,2)
    seam=edges[ab[dyes[ab[:,0]//4]!=dyes[ab[:,1]//4],0]]
    left,right=seam.T
    for _ in range(4):
        delta=verts[right]-verts[left]
        change=np.zeros_like(verts)
        np.add.at(change,left,delta)
        np.add.at(change,right,-delta)
        verts+=.222*change
    obj=s.mesh("Continuous hide",verts.tolist(),faces.tolist(),dyes.tolist())
    bm=bmesh.new()
    bm.from_mesh(obj.data)
    assert all(e.is_manifold and e.is_contiguous for e in bm.edges)
    assert len(bm.verts)-len(bm.edges)+len(bm.faces)==2
    seen=set()
    bm.verts.ensure_lookup_table()
    work=[bm.verts[0]]
    while work:
        v=work.pop()
        if v not in seen:
            seen.add(v)
            work.extend(e.other_vert(v) for e in v.link_edges)
    assert len(seen)==len(bm.verts) and bm.calc_volume(signed=True)>0
    print("Closed surface", index, len(bm.verts), "vertices", len(bm.faces), "quads",flush=True)
    bm.free()
    s.actor("Nails and nostrils",0,0)
    for xx,yy in toes:
        s.egg("Toe plate",(xx,yy,.092),(.088,.079,.081),tip)
    unit=path[-1,:3]-path[-2,:3]
    site=path[-1,:3]+unit/np.linalg.norm(unit)*path[-1,3]*.9
    for side in [-1,1]:
        s.egg("Nostril",site+[side*.05,0,0],(.029,.042,.033),depth)


def head(i):
    return [(.79,.75,.737),(.714,.708,.803),(.855,.786,.71)][i]
