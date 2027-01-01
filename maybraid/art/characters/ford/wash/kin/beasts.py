"""Terrestrial beasts of Maybraid. Continuous skin to the soles, detachable plumage and masks.
Local space is Z up. In every morph the ear, tail and head roots stay in place.
"""
from math import pi, sin, cos
import numpy as np

import study as s
from features import dome, eye, stroke
from hide import contour, union
from study import cut, sweep, egg, cream, ink, gold, shell

# Withers, barrel radius, length, depth, foot radius, ground stride, head y,z, cheek width, neck.
SHAPES = {
    "Brenal":   (.98,.277,.854,.303,.086,.539,-.926,1.221,.309,.195),
    "Caole":    (1.03,.515,1.13,.492,.146,.714,-1.14,1.083,.438,.342),
    "Claber":   (.572,.568,1.29,.416,.175,.804,-1.375,.566,.522,.344),
    "Croconot": (.484,.431,1.24,.341,.133,.738,-1.236,.508,.401,.307),
    "Hars":     (1.32,.326,.855,.396,.083,.546,-1.194,2.176,.283,.178),
    "Sonyak":   (1.102,.623,1.04,.566,.166,.576,-.952,1.562,.49,.431),
    "Ylter":    (1.61,.338,.912,.375,.086,.572,-.921,2.791,.39,.154),
}
# Warm, mist and evening families. Five pigments for skin, shade, edge, inlay and iris.
PIGMENTS = {
    "Brenal": ("bf5f36 482e41 f8c995 44334a f2ba54", "92a5a0 294566 f4efd2 496377 6cbac1", "533043 242437 d17e54 995752 7de0ca"),
    "Caole": ("ba7252 663940 f8d9aa 783d47 eba962", "e3b684 995947 f8e5be 89504b 67afab", "56516a 322939 c2a793 97696b e5ac54"),
    "Claber": ("456068 243947 d69a48 31878f 9eedd3", "803f39 483042 efc66f aa6348 6ed7ca", "31545e 273049 a3c9bc 71aca2 f0af51"),
    "Croconot": ("a45839 51354a f6c36e cd653f c3e398", "6d8272 344757 d3cfa5 a24735 f8be4d", "554255 292537 eeb97c b96343 6ce6dc"),
    "Hars": ("d39246 66424b f6e3ba 87463e 70d9ce", "a65b43 4a2f42 ffda9f 633446 f6be53", "849691 314657 e9e7c3 476179 e7aa56"),
    "Sonyak": ("4c3542 32253c f7bf55 9f4935 e7be71", "67738a 28374c e7d491 a1b7b5 82ece5", "943e36 422139 f7bc54 d46b34 bce8ac"),
    "Ylter": ("77a6a0 244457 f7db96 a6e0cc e6b058", "9c8ca2 463958 fde7be d3867b 68e9cf", "325069 262439 e4a649 538f89 8ee5cb"),
    "Thumplus": ("3d7190 263d56 e5d4ac 72b8b4 f5bc51", "56958f 285065 e0ebca 9bdbc5 e7a35a", "4e4e77 2c294b dbb791 a58489 80edc7"),
}
SIDES = (-1,1)


def part(label):
    s.actor(label,0,0)
    return s.root


def grid(bounds, step):
    origin=np.array([a for a,b in bounds])
    coords=[np.arange(a,b,step,dtype=np.float32).reshape(
        tuple(-1 if j==k else 1 for j in range(3))) for k,(a,b) in enumerate(bounds)]
    return origin,*coords


def skin(verts,faces,dyes):
    # Let the material seams follow the curve of the body.
    edges=np.stack((faces,np.roll(faces,-1,axis=1)),axis=-1).reshape(-1,2)
    keys=np.sort(edges,axis=1).astype(np.int64)
    pairs=np.argsort(keys[:,0]*len(verts)+keys[:,1]).reshape(-1,2)
    assert np.all(keys[pairs[:,0]]==keys[pairs[:,1]])
    assert len(verts)-len(faces)==2, (len(verts)-len(faces), np.unique(keys,axis=0).shape,len(pairs))
    a,b=edges[pairs[dyes[pairs[:,0]//4]!=dyes[pairs[:,1]//4],0]].T
    for _ in range(3):
        change=np.zeros_like(verts)
        delta=verts[b]-verts[a]
        np.add.at(change,a,delta)
        np.add.at(change,b,-delta)
        verts+=change*.167
    verts[verts[:,2]<.021,2]=0
    s.mesh("Hide",verts.tolist(),faces.tolist(),dyes.tolist())


def extract(field,origin,step):
    for _ in range(3):
        field=.4*field+.1*sum(np.roll(field,d,axis=k) for k in range(3) for d in SIDES)
    # Resolve saddle cells before the dual surface is built. A checkerboard
    # sign pattern would otherwise cause four faces to share one edge.
    for k in range(3):
        shift=np.moveaxis(field,k,0)
        a,b,c,d=(shift[:,u:u+shift.shape[1]-1,v:v+shift.shape[2]-1]
                 for u,v in ((0,0),(1,0),(1,1),(0,1)))
        holes=((a<0)==(c<0))&((b<0)==(d<0))&((a<0)!=(b<0))
        for ix in zip(*np.where(holes)):
            near=min([v for v in (a,b,c,d) if v[ix]>=0],key=lambda v:v[ix])
            near[ix]=-step*.12
    return contour(field,origin,step)


def trunk(fit,i,colors):
    h,w,L,b,f,stride,Y,Z,W,r=SHAPES[fit]
    main,dark,light,trim,_=colors
    stout=(1.,.903,1.092)[i]
    w*=stout
    step=.03 if fit in ("Brenal","Hars","Ylter") else .041
    origin,x,y,z=grid([(-1.15,1.15),(Y-r-.42,L+.584),(-.173,max(h+b+.56,Z+r+.37))],step)
    def egg_field(cx,cy,cz,a,l,c,p=2):
        return (((abs(x-cx)/a)**p+(abs(y-cy)/l)**p+(abs(z-cz)/c)**p)**(1/p)-1)*min(a,l,c)
    def span(p,q):
        cy,cz,u=p
        dy,dz=q[0]-cy,q[1]-cz
        t=np.clip(((y-cy)*dy+(z-cz)*dz)/(dy*dy+dz*dz),0,1)
        return np.sqrt(x*x+(y-cy-dy*t)**2+(z-cz-dz*t)**2)-u-(q[2]-u)*t
    low=fit in ("Claber","Croconot")
    high=fit in ("Hars","Ylter")
    haunch=.119 if fit=="Brenal" else -.038
    field=egg_field(0,0,h+haunch*y*.32,w,L,b*stout**.45,2.41 if fit=="Caole" else 2.)
    for fore in (True,False):
        cy=(-stride if fore else stride)
        shoulder=h if fore else h+haunch
        field=union(field,egg_field(0,cy,shoulder,w*.913,b*1.14,b*.949),.161)
        for d in SIDES:
            # The planted hock reaches back, the knee reaches forward.
            xx=d*w*(.61 if not low else .847)
            lean=(.179 if high else (.042 if low else .071))*d*(-1 if fore else -.61)
            ankle=cy+lean
            lift=.24 if high else (.062 if low else .11)
            foreleg=[0,.015,-.043,.032,.075,0]
            hindleg=[0,.032,lift,-lift*.62,-.095,0]
            u=z/shoulder
            bend=np.interp(u,[0,.1,.326,.573,.792,1],foreleg if fore else hindleg)
            knee=cy+bend+lean*np.clip(1.13-u,0,1)
            spread=(.185 if low else .037)*d*np.clip(1-u,0,1)
            width=np.interp(u,[0,.058,.156,.315,.46,.63,.798,1],
                            [1.13,1.18,.71,.92,.79,1.21,1.74,2.02])*f*stout**.3
            leg=np.sqrt((x-xx-spread)**2+((y-knee)*.893)**2)-width
            leg=-union(-leg,np.minimum(z-.002,shoulder*1.041-z),f*.351)
            thigh=egg_field(xx*.838,cy,shoulder*.878,w*.539,b*.745,b*.948)
            leg=union(leg,thigh,.171)
            foot=egg_field(xx+d*(.185 if low else .037),ankle-f*.38,f*.681,
                           f*1.137,f*1.511,f*.679)
            leg=union(leg,foot,f*.389)
            field=union(field,leg,.082 if low else .122)
    arc=[(-stride,h,r*1.16),((Y-stride)*.5,h+(Z-h)*.42,r),(Y,Z,r*.833)]
    if high:
        arc=[(-stride,h,r*1.245),(-stride-.285,h+.317,r*1.09),
             (Y+.119,Z-.246,r*.78),(Y,Z,r*.791)]
    elif fit=="Sonyak":
        arc=[(-stride,h,r),(-.755,1.346,.409),(Y,Z,.344)]
    for p,q in zip(arc,arc[1:]):
        field=union(field,span(p,q),.142)
    verts,faces=extract(field,origin,step)
    X,T,U=verts[faces].mean(axis=1).T
    dyes=np.full(len(faces),main,dtype='<U6')
    sandals=.36 if high else .178
    dyes[U<min(.405*h,sandals)+.024*np.cos(9*T)]=dark
    dyes[(U<h-.478*b)&(abs(T)<.39*stride)&(U>h-.428)]=light
    if high:
        xarc=np.interp(U,[v[1] for v in arc],[v[0] for v in arc])
        dyes[(U>h-.297)&(T<xarc-r*.58-.186*np.maximum(h+.091-U,0)**.46)]=light
        dyes[(U>h+.211)&(T>xarc+r*.62)&(T<xarc+r*1.45)]=trim
        dyes[abs(U-.435-.025*np.sin(11*T))<.023]=light
    if fit in ("Caole","Hars","Brenal"):
        for j in range(3+i):
            y0=.124*(i-1)+.33*sin(j*3.8)+.319*j-.524
            z0=h+b*.397*cos(3*j)
            size=(.244 if fit=="Caole" else .104)*(.876+.26*sin(2+j*1.1))
            mask=((T-y0+.091*(U-h))*.887)**2+(U-z0)**2<size**2
            dyes[mask]=trim if j%3==0 else light
    if fit in ("Croconot","Claber","Sonyak"):
        dyes[U>h+b*(.51+.145*np.sin(11*T))]=trim
        dyes[(U>h-.083)&(U<h+.051*np.sin(9*T))&(abs(T)<L)]=light
    skin(verts,faces,dyes)


def head(fit,i,colors):
    *_,y,z,w,_neck=SHAPES[fit]
    main,dark,light,trim,iris=colors
    broad=fit in ("Sonyak","Ylter")
    low=fit in ("Claber","Croconot")
    hunt=fit=="Brenal"
    half=.62 if low or broad else 1.014
    w*= (1,.946,1.051)[i]
    h=w*half
    snout={"Brenal":1.94,"Caole":1.54,"Croconot":2.542,"Claber":1.767,
           "Hars":2.119,"Sonyak":1.102,"Ylter":.864}[fit]
    snout*= (1.01,1.075,.946)[i]
    chin=.877 if fit=="Caole" else .717
    lip=.381 if hunt else (.695 if low else (.821 if fit=="Caole" else .557))
    if broad:
        rows=[(-.874,.227,.49,.27),(-.682,.524,.635,.329),(-.311,.748,.698,.321),
              (.127,.924,.712,.324),(.477,1.04,.763,.412),(.723,.999,.727,.397),(.827,.611,.422,.342)]
    else:
        rows=[(-chin,.218,snout*.695,.021),(-chin+.129,lip*.914,snout*.942,.085),
              (-.371,lip,snout,.213),(-.106,lip+.137,snout*.877,.52),
              (.093,.911,1.048,.748),(.326,1,.962,.821),(.62,.855,.821,.679),
              (.886,.534,.531,.441),(.925,.216,.245,.24)]
    surf=dome([(z+a*h,w*u,w*(v+t)/2,y-w*(v-t)/2) for a,u,v,t in rows],
              main,power=2.77 if not hunt else 2.33,segments=32)
    # Muzzle and eye strokes travel around the same oblique surface as the cheek.
    for d in SIDES:
        def mark(label,pts,color,layer):
            stroke(label,surf,sorted((d*w*a,z+h*b,w*r) for a,b,r in pts),color,w*layer)
        ex=d*w*(.593 if broad else .546)
        ez=z+h*(.101 if broad else .314)
        a=w*(.187 if low else .221)
        mark("Tear",[(.378,.177,.003),(.487,.085,.041),(.671,.041,.027),
             (.839,.028,.001)] if not broad else [(.591,-.315,.002),(.684,-.188,.03),
             (.772,-.046,.002)],trim,.009)
        eye(surf,ex,ez,a,a*(.436,.478,.396)[i],a*(.19,.065,.147)[i],iris,d,pupil=.514,direction=-d*.084)
        fold=.33 if broad else .533
        mark("Upper fold",[(.212,fold-.116,.003),(.449,fold,.051),(.613,fold+.081,.055),
             (.846,fold+.016,.002)],dark,.024)
        mark("Glaze",[(.303,fold-.011,.001),(.578,fold+.152,.033),(.788,fold+.085,.002)],light,.031)
        if fit in ("Caole","Hars"):
            nose=lip*w
            ntip=y-w*snout
            if d==1:
                cut("Muzzle",[(0,ntip+.168*w,z-.719*h,nose*.581,nose*.241),
                    (0,ntip+.124*w,z-.602*h,nose*1.114,nose*.486),
                    (0,ntip+.08*w,z-.285*h,nose*1.021,nose*.389),
                    (0,ntip+.199*w,z-.176*h,nose*.642,nose*.416)],[trim,trim,dark],n=20)
            egg("Nostril",(d*nose*.557,ntip-.151*nose,z-.382*h),(.134*nose,.107*nose,.071*h),
                 ink,tilt=d*-.553,n=8,sub=0)
            sweep("Lip",[(0,ntip-nose*.293,z-.553*h,.006),
                  (d*nose*.484,ntip-nose*.211,z-.541*h,.012),
                  (d*nose*.91,ntip+nose*.134,z-.494*h,.004)],ink,n=7)
            mark("Blaze",[(0,.821,.074),(.113,.623,.14),(.208,.706,.002)],light,.021)
        elif not broad:
            mark("Jowl",[(0,-.56,.071),(lip*.531,-.539,.124),(lip*.821,-.454,.106),
                 (lip*.952,-.308,.001)],light,.009)
            mark("Lip",[(0,-.457,.009),(lip*.481,-.477,.014),
                 (lip*.816,-.363,.011),(lip*.969,-.266,.001)],ink,.017)
            if fit=="Croconot":
                for j in range(4):
                    u=d*lip*(.465+.118*j)*w
                    v=z+(-.435+.036*j)*h
                    sweep("Fang",[(u,surf(u,v)-.014,v,.022),(u,surf(u,v)-.017,v-.07+.004*j,.001)],cream,n=5,sub=0)
            nx=w*(.178 if hunt else .342)*d
            nz=z-.274*h
            egg("Nostril",(nx,surf(nx,nz)-.006,nz),(.081*w,.076*w,.124*h),ink,
                tilt=d*.762,n=9,sub=0)
        else:
            mark("Mouth",[(0,-.418,.017),(.263,-.405,.012),(.351,-.31,.001)],ink,.023)
            mark("Bar",[(.079,.552,.035),(.337,.632,.034),(.627,.575,.031),(.944,.657,.016)],light,.026)
    if hunt:
        cut("Leather",[(0,y-snout*w,z-.507*h,.032,.042),(0,y-snout*w,z-.305*h,.115,.063),
            (0,y-snout*w+.053,z-.183*h,.123,.061)],dark,n=10)
    elif broad:
        cut("Dish",[(0,y-.142*w,z+.52*h,1.007*w,.552*w),(0,y-.142*w,z+.891*h,1.245*w,.72*w),
            (0,y-.142*w,z+.983*h,1.279*w,.755*w),(0,y-.142*w,z+.984*h,1.12*w,.652*w),
            (0,y-.142*w,z+.832*h,.764*w,.433*w)],[dark,light,light,trim],n=28,sub=0)
    else:
        mark("Bridge",[(0,.862,.046),(.154,.691,.041),(.276,.748,.001)],light,.02)


def regalia(fit,i,colors):
    h,w,L,b,f,stride,Y,Z,W,r=SHAPES[fit]
    main,dark,light,trim,iris=colors
    low=fit in ("Claber","Croconot")
    for d in SIDES:
        def p(x,y,z,u,v=None):
            return (x*W*d,Y+y*W,Z+z*W,u*W,(v if v is not None else u)*W)
        if fit=="Sonyak":
            # Bundles of two interwoven strands fan away from the dish rim.
            for j in range(6):
                length=.761+.398*sin(.73*j)+.077*i
                for n in (0,1):
                    path=[]
                    for k in range(12):
                        t=k/11
                        a=t*pi*4+pi*n
                        path.append(p(.794+t*(.246+.167*j)+.074*cos(a),-.356+j*.284+.084*sin(a),
                                      .353+.095*j-t*length,.126-.049*t))
                    sweep("Plait",path,[dark if n else main]*8+[light,trim,light],n=6,sub=0)
        elif fit=="Ylter":
            for j in range(2+i):
                u=.431+j*.349
                sweep("Reed", [p(.347,.031,.577,.076),p(.618+.142*j,.032,.814,.087),
                      p(u+.236,.307+j*.296,1.074+.374*sin(u*3.5)+.173*i,.004)], [trim,light],n=7)
            ring_y=Y-.126
            sweep("Drop", [p(.995,-.212,.409,.031),p(1.068,-.304,-.32,.042),
                   p(1.054,-.348,-.612,.015)],gold,n=6,sub=0)
            egg("Stone",(d*W*1.064,ring_y,Z-W*.64),(.034,.029,.081),light,n=8,sub=0)
        elif fit=="Claber":
            a=(1.728,1.448,1.979)[i]
            sweep("Crown", [p(.09,-.272,.383,.172,.118),p(.733,-.156,.642,.461,.229),
                  p(1.327,.074,.719,.392,.153),p(a,.182,1.054,.074,.043),
                  p(a+.091,.226,1.317,.007)], [trim,light,gold,cream],axis=(0,1,0),sub=0,n=8)
            for j in range(2+i):
                u=.427+.221*j
                sweep("Diadem",[p(u,-.216,.721,.166),p(u+.143,-.2,1.097,.101),
                      p(u+.057,-.096,1.37+.316*cos(j*1.48),.003)],[gold,light],n=5,sub=0)
        elif fit=="Croconot":
            sweep("Fin ear",[p(.628,.003,.094,.174),p(.983,.351,.319,.199),
                  p(1.329,.867,.58+.139*i,.007)],[main,trim],n=6,sub=0)
        else:
            high={"Brenal":1.78,"Caole":.119,"Hars":1.49}[fit]
            span={"Brenal":1.277,"Caole":1.817,"Hars":1.665}[fit]
            rise=high+(.24,-.16,.044)[i]
            for j in (0,1):
                dy=.149*j
                sweep("Ear",[p(.564,.015-dy,.34,.143,.224),p(.971,.131-dy,.662,.217,.341-.127*j),
                      p(span*.934,.271-dy,.44*rise+.315,.124,.229-.078*j),
                      p(span-.085*j,.384-dy*.537,rise*(1-.141*j),.004,.007)],
                      [main,main,dark] if not j else trim,axis=(0,1,0),n=9)
            if fit=="Hars" or fit=="Brenal" and i:
                k=.492 if fit=="Brenal" else 1.
                sweep("Velvet antler",[p(.361,0,.641,.168),p(.617,.253,.914+k*.577,.139),
                      p(.471,.86,1.051+k*.917,.083),p(.717,1.39+i*.249,1.+k*1.662,.003)],
                      [dark,trim,light],n=7,sub=0)
            if fit=="Brenal":
                for j in range(3):
                    sweep("Cheek feather",[p(.658,-.19,.193-j*.168,.248),p(1.018,.157,.083-.144*j,.196),
                         p(1.422,.381,-.119-.289*j,.004)],[main,light],n=7)
    if low:
        for j in range(11):
            y=L*(j-5)/5.58
            base=h+b*(1-(y/L)**2)**.5
            t=.151+.14*sin(pi*j/11)
            sweep("Ridge",[(0,y,base-.174,t*.517,t),(0,y+.049,base+.067,t*.429,t*.581),
                  (0,y+.267,base+.175+.052*i,.008,.005)],[trim,light if (i+j)%3==1 else trim],
                  axis=(1,0,0),n=7,sub=0)


def tail(fit,i,colors):
    main,dark,light,trim,iris=colors
    h,w,L,b,*_=SHAPES[fit]
    if fit in ("Claber","Croconot"):
        length=(1.36 if fit=="Croconot" else 1.031)*(.976,.866,1.171)[i]
        path=[(.568*sin(2.81*t)*t,L*.683+t*length,h+.072-.251*sin(3*t),
               (.328-.293*t),(.257-.231*t)) for t in (k/11 for k in range(12))]
        sweep("Sculling tail",path,[main]*6+[trim,main,light,trim,dark],axis=(1,0,0))
        for u in range(4,11):
            x,y,z,r,v=path[u]
            sweep("Tail barb",[(x,y,z+.461*v,v),(x,y+.053,z+v,v*.819),
                (x,y+.184,z+1.63*v,.002)],[trim,light],sub=0,n=6)
    else:
        lift=fit=="Brenal"
        dy=.904 if lift else .446
        path=[]
        for k in range(13):
            t=k/12
            u=L*.742+dy*sin(t*2.172)
            v=h+.097+(.646*t+.183*sin(4*t) if lift else -.818*t+.228*sin(5*t))
            radius=(.142-.046*t if lift else .061)+.049*sin(4*t)**2
            path.append((-.528*t*t,u,v,radius if k<12 else .017))
        sweep("Signal tail",path,[main]*5+[light,dark,light,dark,dark,dark,trim],axis=(1,0,0))


def whale(i,colors):
    main,dark,light,trim,iris=colors
    parts={"body":part("Tide")}
    step=.049
    origin,x,y,z=grid([(-1.9,1.9),(-2.19,2.36),(-.201,1.94)],step)
    a,c=.723,.635
    h=.69
    length=1.676
    # Rounded slab. The width contracts behind the shoulder and lifts into the fluke.
    t=np.clip((y+.37)/(length+.37),0,1)
    rise=.559
    v=h-.14*np.sin(t*3.81)+rise*t**4
    size=1-.778*t**(1.58+.139*i)
    field=(((abs(x)/a)**2.7+(abs(z-v)/c)**2.7)**(1/2.7)-size)*c
    field=-union(-field,np.minimum(1.72+y,length-y),.259)
    for d in SIDES:
        sx=d*x
        arm=np.clip((sx-.426)/.999,0,1)
        wz=(z-.723+.598*arm)/.169
        wy=(y+.791-.698*arm**2)/(.314+.042*i)
        fin=(np.sqrt(wy**2+wz**2)-1)*.169
        fin=-union(-fin,np.minimum(sx-.34,1.504-sx),.181)
        field=union(field,fin,.134)
    field=-union(-field,z-.004,.053)
    verts,faces=extract(field,origin,step)
    X,T,U=verts[faces].mean(axis=1).T
    dyes=np.full(len(faces),main,dtype='<U6')
    dyes[U<.54+.044*np.sin(T*4)]=light
    dyes[(U>.771+.121*np.cos(5*T))&(U<1.05)]=trim
    dyes[abs(X)>.913]=dark
    dyes[abs(X)>1.327]=trim
    skin(verts,faces,dyes)
    parts["tail"]=part("Flukes")
    for d in SIDES:
        sweep("Fluke",[(0,length-.207,h+rise-.099,.161,.123),
          (d*.227,length+.015,h+rise+.013,.312,.118),
          (d*.509,length+.123,h+rise+.081,.218,.061),
          (d*(.839+.158*i),length+.47,h+rise+.139+.128*i,.003,.004)],[main,trim,dark],axis=(0,1,0))
    parts["head"]=part("Tide reader")
    def surf(x,z):
        return -1.718+.198*max(0,abs(x)-.45)
    for d in SIDES:
        eye(surf,d*.343,.794,.168,.073,.012,iris,d)
        stroke("Orbit",surf,sorted([(d*.164,.821,.002),(d*.321,.9,.025),(d*.548,.904,.003)]),dark,.024)
        for k in range(3):
            x=d*(.246+.088*k)
            egg("Spot",(x,surf(x,.943)-.012,.944+.043*sin(2*k)),(.022,.023,.022),light,n=8,sub=0)
        sweep("Mouth",[(0,-1.733,.536,.017),(.334*d,-1.73,.542,.018),
              (.607*d,-1.694,.626,.017),(.692*d,-1.492,.708,.003)],ink,n=7)
        for j in range(3):
            sweep("Belly fold",[(d*(.1+j*.163),-1.71,.496,.009),
                     (d*(.13+j*.169),-1.735,.244,.014),
                     (d*(.13+j*.173),-1.45,.107,.008)],trim,n=6)
        for j in range(3+i):
            sweep("Foam",[(d*.092,-.61,1.235,.051),(d*.09,-.467+j*.144,1.431,.103),
                   (d*(.143+.066*j),-.272+j*.237,1.69-.092*j,.004)], [trim,light],n=8)
    return parts


def make(fit,i):
    colors=PIGMENTS[fit][i].split()
    if fit=="Thumplus":
        return whale(i,colors)
    result={}
    for slot,build in [("body",trunk),("head",head),("crest",regalia),("tail",tail)]:
        result[slot]=part(fit+" "+slot)
        build(fit,i,colors)
    return result
