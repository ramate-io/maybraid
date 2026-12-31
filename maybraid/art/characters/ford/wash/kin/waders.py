"""Eight river birds. All dimensions in the drawing tables are centimetres.

Each species has a continuous silhouette loft and five interchangeable parts.
The slots retain the same roots as the feathers, mandibles and stance change.
"""
from math import cos, sin, tau, sqrt
import study as s
from features import curve, eye, stroke


# Cross sections from keel to pate: height, half width, depth, drift.
# The third-last section passes through the eyes.
SECTIONS = {
    "Chupri": [(70,7,10,9),(75,19,22,11),(86,26,35,9),(105,27,37,5),
               (120,22,25,-3),(129,13,17,-7),(139,9,12,-6),(151,9,13,-13),
               (160,13,20,-20),(168,19,26,-24),(179,21,26,-25),(190,17,20,-24),(194,7,10,-24)],
    "Lidder": [(79,8,12,3),(86,17,20,7),(101,28,33,7),(123,32,33,1),
               (137,27,29,-6),(144,18,19,-9),(152,12,15,-11),(163,13,17,-19),
               (170,18,23,-26),(181,22,28,-29),(191,16,24,-26),(197,6,10,-24)],
    "Kaller": [(36,9,14,8),(41,25,29,15),(52,35,47,15),(68,42,49,7),
               (88,41,46,-3),(99,36,38,-13),(104,37,34,-19),(116,38,34,-22),
               (126,31,31,-20),(133,10,16,-16)],
    "Kispar": [(40,10,14,10),(47,22,29,14),(55,28,48,19),(71,34,55,9),
               (85,32,50,-2),(93,27,38,-15),(101,24,32,-24),(108,26,30,-29),
               (121,28,34,-30),(131,23,31,-27),(137,9,16,-22)],
    "Kappler": [(14,21,22,8),(17,40,38,7),(23,54,47,8),(40,59,52,5),
                (56,57,52,2),(68,49,47,-4),(77,48,42,-10),(89,50,43,-12),
                (103,43,40,-10),(111,22,26,-8)],
    "Tapp": [(34,7,13,9),(41,18,24,10),(55,23,38,8),(64,25,41,4),
             (80,24,34,-8),(85,20,25,-16),(91,24,27,-22),(100,29,33,-23),
             (111,23,30,-18),(117,9,21,-17)],
    "Tipple": [(19,10,13,8),(23,25,28,7),(37,37,42,4),(49,41,45,1),
               (62,41,43,-3),(74,40,41,-5),(86,38,39,-7),(102,28,30,-7),(108,12,14,-7)],
    "Topple": [(29,8,10,5),(35,15,18,6),(49,20,25,5),(60,24,28,1),
               (68,22,26,-2),(72,28,30,-6),(83,50,37,-8),(95,55,43,-9),
               (104,50,43,-10),(120,32,34,-9),(128,10,18,-10)],
}

# Mantle, flight feathers, cheek/collar flash, upper bill and iris.
COLORS = {
    "Chupri": ["319da5 324460 f17b71 f88133 e79b32", "c75377 583754 fec554 f47838 41b6bc",
               "dab441 8e4137 479592 f6792a 3d939c"],
    "Lidder": ["668993 373d53 e27d60 bc8d62 f7ba50", "9f8a79 574051 d5b061 e8bb87 e09a43",
               "425973 252843 84c7be ebad72 f0bd44"],
    "Kaller": ["72884a 254941 c8ab46 935539 fcca55", "a29140 5f3e36 d6934b 6b4b47 ffdc86",
               "4f7350 344145 9eb351 b57643 f1bb3f"],
    "Kispar": ["a64e36 383443 e39c60 d1a366 f8c94e", "8a7a75 363043 e37042 e9c691 6bb9bb",
               "493142 29283b c37157 d9ba87 e79943"],
    "Kappler": ["e6c080 795467 ed8b66 f79760 77adbb", "bf8090 73455a e8ad74 f4bf7e 45888d",
                "93af94 465870 d5c88e fa997d a06638"],
    "Tapp": ["83aaba 304360 f3a8a4 434e67 82bcbb", "a193ae 4d4465 f1c99b 425375 fbb653",
             "adc1ae 4d6d7b ec8470 374155 bb6676"],
    "Tipple": ["dba82e 753447 da4c42 fd8427 3397ba", "439fac 393254 f9c542 f58826 d84e44",
               "c43e4d 523141 ec9952 ff932a 429787"],
    "Topple": ["bba3c8 654266 f28e83 e99663 4685a4", "8ab8cf 355079 f7c778 ff9b65 d97859",
               "e39da0 8b485e 91c7bd f9976e 337d82"],
}


def plume(label, rows, dyes, axis=(1,0,0), n=8):
    s.sweep(label, rows, dyes, n=n, sub=0, axis=axis)


def loft(fit, i, colors):
    coat, dark, mark, _, iris = colors
    profile = [(z*.01, w*.01, d*.01, y*.01) for z,w,d,y in SECTIONS[fit]]
    z0, w, d, y = profile[-3]
    # Round the underside of the jaw and throat, preserving the drawn ridges.
    rows = [profile[0]]
    for j, row in enumerate(profile[1:],1):
        prev=profile[j-1]
        a=profile[max(0,j-2)]
        b=profile[min(len(profile)-1,j+1)]
        mid=tuple((v+t)*.5+.048*(v+t-x-u) for v,t,x,u in zip(prev,row,a,b))
        rows.extend([mid,row])
    loops, dyes = [], []
    n=56
    for j,(z,r,h,cy) in enumerate(rows):
        loop=[]
        slope=(z0-z)/w
        edge=1.01+.072*cos(slope*10)+.077*cos(slope*3)
        if fit=="Kaller":
            edge-=.18
        # Anchor the edge of the bib at the same pair of vertices per ring.
        for k in range(n):
            u=min(k,n-k)
            a=edge*u/9 if u<9 else edge+(tau/2-edge)*(u-9)/(n/2-9)
            if k>n/2:
                a=-a
            loop.append((r*sin(a),cy-h*cos(a),z))
            if j+1<len(rows):
                front=min(k,n-1-k)
                flash=.51<slope<.8 and front<(7 if fit=="Topple" else 11)
                bib=front<9 and slope>.13
                dyes.append(mark if flash else s.cream if bib else coat)
        loops.append(loop)
    ob=s.rings("Keel to crown",loops,coat,sub=0)
    for c in (mark,s.cream):
        ob.data.materials.append(s.paint(c))
    for poly,dye in zip(ob.data.polygons,dyes):
        poly.material_index=(coat,mark,s.cream).index(dye)

    def surface(x,z):
        r,h,cy=curve(rows,z)
        return cy-h*sqrt(max(.001,1-(x/r)**2))

    for sign in [-1,1]:
        def line(label, points, shade, depth):
            stroke(label,surface,sorted((sign*u*w,z0+v*w,r*w) for u,v,r in points),shade,depth*w)
        line("Cheek patch",[(.19,-.14,.005),(.4,-.171,.139),(.65,-.133,.173),
                            (.84,-.107,.112),(.917,-.049,.003)],s.cream,.009)
        line("Bridle",[(.153,-.084,.001),(.337,-.038,.118),(.631,.018,.167),
                       (.813,.065,.104),(.924,.17,.003)],dark,.022)
        line("Winged brow",[(.19,.089,.002),(.393,.161,.046),
                           (.637,.212,.047),(.835,.247,.002)],mark,.029)
        eye(lambda x,z:surface(x,z)-.031*w,sign*w*.616,z0,.246*w,
            w*[.114,.124,.094][i],w*[.025,.049,.003][i],iris,sign,
            pupil=.456,direction=-sign*.04,lids=s.ink)
        for j in range(i+1):
            u=sign*w*(.566+.095*j)
            v=z0+w*(-.211+.018*j)
            s.egg("Cheek fleck",(u,surface(u,v)-.021*w,v),(.024*w,.019*w,.036*w),
                  mark,n=6,sub=0)
    if fit in ("Kappler","Topple","Tipple"):
        # A trio of white chevrons breaks the broad breast patch.
        for j in [-1,0,1]:
            def coord(t,v):
                u=(t+j*.349)*w
                h=z0-w*(.584+v-.061*abs(j))
                return (u,surface(u,h)-w*.028,h,w*.048 if t==0 else w*.005)
            plume("Collar stitch",[coord(-.122,0),coord(0,.099),coord(.122,0)],
                  s.cream,axis=(0,1,0),n=6)
    return z0,w,y-d


def bill(fit, i, colors, z, w, front):
    coat,dark,mark,dye,_=colors
    # Length, width, basal thickness, downcurve.
    length,r,h,drop={
        "Chupri":(.493,.092,.094,.027), "Lidder":(.387,.115,.094,.071),
        "Kaller":(.274,.181,.128,.031), "Kispar":(.529,.123,.151,.214),
        "Kappler":(.229,.168,.131,.082), "Tapp":(.66,.095,.088,.012),
        "Tipple":(.419,.202,.209,.288), "Topple":(.258,.13,.12,.072),
    }[fit]
    length*=[1,.886,1.092][i]
    drop*=[1,1.18,.871][i]
    if fit in ("Kappler","Chupri","Topple") and i==1:
        drop+=.072
    z-=.213*w
    hook=fit in ("Tipple","Kispar")
    if fit=="Kaller":
        # Square-ended nares, cheek bar and twin exposed teeth on a Robrek muzzle.
        for off,depth,tone in [(-.4,.53,s.brass),(0,.126,dark),(.414,.83,dye)]:
            plume("Muzzle",[(0,front+length*(.47-u),z+h*off-u*.048,r*f,h*f*depth)
                            for u,f in [(0,.85),(.65,1),(1.11,.822),(1.24,.647)]],tone,n=8)
        for d in [-1,1]:
            s.egg("Snuff",(d*r*.466,front-length*.761,z+.025),
                  (.024,.018,.031),dark,n=7,sub=0)
            plume("Tooth",[(d*r*.895,front-.086,z,.029),(d*r*.773,front-.107,z-.132,.002)],s.cream)
        s.ring((0,front-length*.8,z-.073),.052,s.gold,tube=.17)
        return
    for off,deep,tint in [(-.26,.364,s.brass),(0,.102,s.ink),(.416,.61,dye)]:
        path=[]
        for u,f in [(-.215,.787),(.041,1),(.358,.843),(.676,.595),(.862,.337),(1,.012)]:
            if hook and off<=0 and u>.675:
                u=.675+(u-.675)*.474
            path.append((0,front-length*u,z-drop*max(0,u)**(4 if hook else 2)+off*f*h,r*f,h*f*deep))
        plume("Mandible",path,[tint]*4+[dark if hook else tint])
    for d in [-1,1]:
        x=d*r*.794
        s.egg("Naris",(x,front-.121*length,z+.55*h),(.009,.057*length,.099*h),
              dark,yaw=-d*.21,n=6,sub=0)


def crest(fit,i,colors):
    coat,dark,mark,dye,_=colors
    crown,_,_,y=SECTIONS[fit][-1]
    y*=.01
    z=crown*.01
    reach=[1,1.165,.876][i]
    if fit=="Lidder":
        for d in [-1,1]:
            plume("Train",[(d*.078,y-.083,z-.069,.038,.026),
                  (d*.109,y+.248,z-.018,.029,.018),
                  (d*.146,y+.592,z-.148,.021,.014),
                  (d*.189,y+.824,z-.408,.013,.011),
                  (d*.197,y+.833,z-.655,.003,.002)], [dark,dark,mark,s.gold])
    if fit=="Kaller":
        for d in [-1,1]:
            for j in range(2+i):
                def tine(u,v,h,r):
                    return d*(u+.074*j),y+v+.066*j,z+h+.085*j,r,.42*r
                plume("Harrow",[tine(.042,-.094,-.085,.066),tine(.285,-.098,-.064,.116),
                      tine(.481,-.061,-.046,.096),tine(.64,.135,.035+j*.019,.05),
                      tine(.766*reach,.24,.168,.002)], [dark,mark,s.gold,s.cream],axis=(0,0,1),n=6)
        return
    # Crown fan: vertical flag, swept veil, willow tuft, pompon or curled quill.
    high,trail,span,thick={
        "Chupri":(.469,-.063,.21,.056), "Lidder":(-.274,.676,.18,.045),
        "Kispar":(.126,.635,.18,.057), "Kappler":(.178,.284,.395,.077),
        "Tapp":(.267,.149,.183,.052), "Tipple":(.239,-.094,.314,.062),
        "Topple":(.389,.222,.404,.074)
    }[fit]
    count=[2,1,3][i]
    for k in range(-count,count+1):
        a=k/count
        x=span*a
        r=thick
        fan=high*(1-.465*abs(a))*reach
        sweep=trail*(1-.215*abs(a))+.233*abs(a)
        base=mark if abs(k)%2==0 else dark
        tip=dye if fit=="Chupri" else s.cream
        plume("Crown flag",[(x*.184,y-.076,z-.08,r,r*.83),
             (x*.433,y-.008,z+.019,r*1.27,r*.72),
             (x*.687,y+sweep*.447,z+.093+fan*.532,r*1.17,r*.457),
             (x*.897,y+sweep*.814,z+fan*.898+.044,r*.609,r*.25),
             (x,y+sweep,z+fan,.002,.001)], [coat,base,base,tip])


def legs(fit,i,colors):
    coat,dark,mark,dye,_=colors
    slender=fit in ("Chupri","Lidder")
    z=SECTIONS[fit][0][0]*.01
    x={"Kaller":.19,"Kappler":.261,"Tipple":.165,"Kispar":.15}.get(fit,.104)
    r=.029 if slender else .051 if z<.4 else .042
    foot=.28 if slender else .211
    for d in [-1,1]:
        left=d<0
        elevated=(fit=="Lidder" and left) or (fit=="Chupri" and i==1 and not left)
        rise=z*.42 if elevated else 0
        y=-.241 if elevated else -.124 if left else .036
        u=x*d
        bend=z*.54+rise*.59
        plume("Tarsus",[(u*.827,.064,z+.192,r*2.19),(u*.959,-.014,z+.064,r*1.83),
              (u,.051,z-.017,r*1.21),(u,.122,bend+.041,r*.869),
              (u,.123,bend,r*1.238),(u,.109,bend-.033,r*.84),
              (u,y+.008,r*1.99+rise,r*.773),(u,y,r+rise,r*1.064)],
              [coat,coat,dark,dark,mark,dark,s.gold])
        for j in [-1,0,1]:
            z0=r+rise
            plume("Toe",[(u,y,z0,r*.905),(u+j*.063,y-.059,z0*.942,r*.783),
                  (u+j*.124,y-foot+.041*abs(j),z0-.011,r*.433),
                  (u+j*.135,y-foot-.022+.041*abs(j),rise+.008,.004)],
                  [s.gold,dye,dark],n=6)
        plume("Spur",[(u,y,r+rise,.022),(u,y+.086,r+rise+.003,.014),
                      (u,y+.109,r+rise-.014,.002)],dark,n=6)


def wing(fit,i,colors):
    coat,dark,mark,dye,_=colors
    # Shoulder, span to wrist, length of folded primaries, rake and drop.
    x,y,z,outer,back,fall={
        "Chupri":(.239,-.073,1.192,.13,.647,.505),
        "Lidder":(.273,-.109,1.358,.383,.464,.827),
        "Kaller":(.391,-.163,.936,.203,.776,.416),
        "Kispar":(.293,-.143,.866,.28,1.27,.411),
        "Kappler":(.515,-.153,.687,.206,.586,.508),
        "Tapp":(.212,-.143,.823,.099,.786,.349),
        "Tipple":(.371,-.157,.737,.163,.537,.488),
        "Topple":(.196,-.102,.653,.129,.473,.321)
    }[fit]
    for d in [-1,1]:
        length=[1,.89,1.066][i]
        spread=outer*[1,1.354,.863][i]
        if fit=="Kispar":
            spread*=1.32
        # The secondaries overlap the wrist, leaving longer primaries clear.
        for layer in range(3):
            for j in range(5-layer):
                u=j/(4-layer)
                f=(1-layer*.234)*(1-.381*u)
                width=.093 if fit!="Topple" else .067
                def p(t,r):
                    v=t*f
                    if fit=="Kispar" and not layer:
                        v*=1.198
                    px=x+spread*v + .077*layer*sin(2.55*t)+.098*sin(2.6*t)-.064*u
                    py=y+.273*(.39-u)+back*v*length-.067*layer
                    pz=z-.085*u+.021*layer-fall*v*length-.16*u*t
                    return (px*d,py,pz,r*width,r*width*.593)
                color=[dark,mark,coat][layer]
                if fit=="Lidder" and layer==1:
                    color=s.cream
                plume("Flight feather",[p(-.035,.512),p(.254,1.181),p(.56,1.053),
                      p(.796,.652),p(1,.031)], [coat,color,color,
                      s.cream if j%2==1 and layer==1 else color],axis=(0,1,-.46),n=6)
        if fit in ("Kappler","Tipple","Topple"):
            # Fringed belly. The pale terminal spot on each feather reads at distance.
            for j in range(5):
                t=(j+.5)*.286
                w,h,bottom={"Kappler":(.591,.501,.148),"Tipple":(.394,.451,.215),
                            "Topple":(.223,.249,.306)}[fit]
                def q(a,b,r):
                    return (d*w*a*sin(t),.025-h*a*cos(t),bottom+h*b,r,.48*r)
                point=.015 if fit=="Kappler" else -.106
                r=w*.211
                plume("Scallop",[q(.831,.755,r*.623),q(1.047,.54,r*.911),
                                q(.989,.223,r*.759),q(.926,.078,r*.469),q(.901,point,.003)],
                      [s.cream,mark,coat,coat],axis=(cos(t),d*sin(t),0),n=7)


def tail(fit,i,colors):
    coat,dark,mark,_,_=colors
    _,_,_,y=SECTIONS[fit][2]
    z=SECTIONS[fit][2][0]*.01
    y*=.01
    length,lift,spread={
        "Chupri":(.751,-.236,.103),"Lidder":(.723,-.437,.154),
        "Kaller":(.881,.305,.326),"Kispar":(.78,.077,.255),
        "Kappler":(.593,.324,.348),"Tapp":(1.053,.578,.218),
        "Tipple":(.597,.174,.231),"Topple":(.467,-.129,.146),
    }[fit]
    for j in [-2,-1,0,1,2]:
        u=j*.5
        f=1-abs(u)*.255 if fit!="Kispar" else .431+.691*abs(u)
        l=length*[1,.898,1.133][i]*f
        r=.116 if fit!="Topple" else .079
        if fit=="Tapp":
            plume("Quill",[(u*.104,y+.061,z+.191,r*.832,r*.43),
                (u*spread*.58,y+l*.43,z+lift*.687,r*.937,r*.389),
                (u*spread*.831,y+l*.728,z+lift*.911,r*.58,r*.182),
                (u*spread,y+l,z+lift*(.99-.057*abs(u)),.003,.002)], [coat,mark if j%2 else dark,dark])
            continue
        plume("Rudder",[(u*.112,y+.093,z+.047,r*.862,r*.602),
               (u*spread*.623,y+l*.49,z+lift*.679+.124,r,r*.53),
               (u*spread*.924,y+l*.808,z+lift*.892+.049,r*.607,r*.243),
               (u*spread,y+l,z+lift*f,.004,.002)], [coat,dark,mark if j%2 else dark])


def make(fit,i):
    colors=COLORS[fit][i].split()
    s.actor(fit+" frame",0,0)
    parts={"body":s.root}
    pos=loft(fit,i,colors)
    for slot,func in [("bill",bill),("crest",crest),("legs",legs),("wings",wing),("tail",tail)]:
        s.actor(fit+" "+slot,0,0)
        parts[slot]=s.root
        if slot=="bill":
            func(fit,i,colors,*pos)
        else:
            func(fit,i,colors)
    return parts
