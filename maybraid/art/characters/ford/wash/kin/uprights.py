"""Biped travelers. Metres, origin at the soles, local front toward -Y."""
from math import sin, cos, pi, tau, exp
import study as s
from study import ink, gold, cream, brass, mint, red, lake, shell, jade, wine, dark
from features import eye, dome, stroke


def tube(name, path, colors, n=9, sub=1, axis=None):
    return s.sweep(name, path, colors, n=n, sub=sub, axis=axis)


def oval(p, dims, color, tilt=0, roll=0, yaw=0):
    return s.egg("Inlay", p, dims, color, tilt, roll, yaw, n=12, sub=0)


def cloth(name, rows, colors, fold=0, pleat=0, n=24):
    return s.cut(name, [(0,y,z,a,b) for z,a,b,y in rows], colors,
                 n=n, wave=fold, pleat=pleat, sub=0)


def jewel(x, y, z, size, color):
    tube("Leaf", [(x,y,z-size,.001), (x,y,z,.54*size,.24*size),
        (x,y,z+size,.001)], color, 6, 0, (1,0,0))


def feature(surf, name, side, path, color, lift=.005):
    stroke(name, surf, sorted((side*x,z,r) for x,z,r in path), color, lift)


def gaze(surf, x, z, w, d, i, iris, slope=.12, broad=.44, brow=ink):
    eye(surf, d*x, z, w, w*(broad-i*.055), slope*w, iris, d, pupil=.427,
        direction=[-.121,.091,.02][i])
    feature(surf, "Brow", d, [(x-1.23*w,z+w*.41,.001),
        (x-.72*w,z+w*.589,w*.145), (x+.39*w,z+w*(.815+slope),w*.098),
        (x+1.36*w,z+w*(.69+slope),.001)], brow)


def lips(surf, z, width, smile):
    stroke("Lip", surf, [(-width,z+smile,.0008),(-.48*width,z,.0047),
        (width*.22,z-.001,.0054),(.73*width,z+.34*smile,.0039),
        (width,z+smile,.0008)], ink,.006)


# hip height, half stance, weight of ankle, shoulder height, shoulder width,
# width of pelvis, front depth, forearm width.
FRAME = {
    "Brodler": (.926,.191,.076,1.607,.319,.239,.181,.102),
    "Dui": (1.20,.157,.055,1.849,.196,.159,.123,.06),
    "Lero": (.755,.264,.083,1.273,.223,.194,.152,.077),
    "Spibmom": (.548,.326,.145,1.127,.454,.491,.384,.137),
    "Tuberwaber": (.705,.178,.071,1.14,.215,.197,.169,.074),
}

# Hide, undercloth, outer layer, bindings.
DYES = {
    "Brodler": [("728576","364354","972f37","e87338"),
                ("ba775d","473444","285872","67b5a0"),
                ("82606a","342940","60506a","b9926b")],
    "Dui": [("6da3a0","3c5364","448590","e9ab43"),
            ("886e88","663f53","bc624a","ffb44b"),
            ("5c7591","3f3a54","757b9a","6bc7b8")],
    "Lero": [("6a955b","344555","314b67","cf6530"),
             ("558e8f","473b49","955445","e4a240"),
             ("bc6439","482c42","533652","659f91")],
    "Spibmom": [("bd7040","432d42","466689","e99655"),
                ("9e6962","3d3f59","33766d","e7ae51"),
                ("847078","4d3b54","894356","d49763")],
    "Tuberwaber": [("75a7a2","393355","955136","f9b544"),
                   ("8197b3","333855","355370","4eb5a0"),
                   ("819681","453748","8a3546","d0884d")],
}


def stride(fit, i, dyes):
    skin, trouser, coat, edge = dyes
    hip, span, r, shoulder, w, h, depth, b = FRAME[fit]
    for d in (-1,1):
        x = span*d
        y = d*[-.083,.093,-.047][i]*(.56 if fit=="Dui" else 1)
        knee = .48*hip
        k = -.138 if fit=="Lero" else -.043
        thigh = 1.21*r if fit=="Dui" else 1.62*r
        tube("Twist", [(x,y,.108*hip,r*.96),(x*.984,y*.701,.36*hip,r*1.32),
             (x*.963,k+.59*y,knee,r), (x*.863,k+y*.42,.608*hip,thigh),
             (h*.483*d,0,hip*.975,thigh*1.29),(h*.364*d,0,hip*1.113,thigh)],
             trouser, n=11)
        s.cut("Gaiter",[(x,y,.891*r,r,r),(x,y,1.23*r,r*1.05,r*1.057),
            (x,y*.792,.34*hip,r*1.32,r*1.4), (x,y*.782,.372*hip,r*1.3,r*1.37),
            (x,y*.753,.391*hip,r*1.32,r*1.366)], [ink,ink,edge,trouser],n=12,sub=0)
        s.cut("Last",[(x,y-.597*r,0,r*1.17,r*1.956),(x,y-.598*r,.32*r,r*1.219,r*1.998),
            (x,y-.624*r,.778*r,r*1.19,r*1.988),(x,y-.173*r,1.291*r,r*1.052,r*1.335),
            (x,y,1.81*r,.96*r,r)], [brass,ink,ink,ink], n=14,sub=0)
        if fit in ("Spibmom","Lero"):
            for t in [-1,0,1]:
                tube("Claw",[(x+t*r*.558,y-1.483*r,.768*r,r*.306),
                    (x+t*r*.641,y-2.544*r,.552*r,r*.388),
                    (x+t*r*.808,y-3.08*r,.297*r,.001)], shell,7)
    # Inner continuity behind the front flaps.
    cloth("Inner vest",[(.864*hip,h*.84,depth*.84,0),(hip,h*.97,depth*.98,0),
        (hip+.19,h*.848,depth*.92,0),(shoulder-.103,w*.945,depth,0),
        (shoulder,w*.722,depth*.88,0),(shoulder+.043,w*.37,depth*.65,0)],trouser)


def garment(fit, i, dyes):
    skin, trouser, coat, edge = dyes
    hip, span, r, shoulder, w, h, depth, b = FRAME[fit]
    waist=hip+.104
    base={"Dui":.435,"Brodler":.648,"Lero":.741,"Spibmom":.337,"Tuberwaber":.526}[fit]
    width=h*{"Dui":1.68,"Brodler":1.25,"Lero":1.55,"Spibmom":1.21,"Tuberwaber":1.37}[fit]
    hem=base+.037*(i-1)
    if fit=="Lero":
        hem=.731+i*.012
    slant=[-.044,.062,-.025][i]*(.397 if fit=="Lero" else 1)
    skirt=depth*(1.36 if fit in ("Dui","Lero") else 1.0)
    cuff=hip if fit!="Lero" else .833
    cloth("Pleated coat",[(hem,width,1.231*skirt,0),(hem+.016,width*.99,skirt*1.21,0),
            (hem+.027,width*.98,skirt*1.191,0),(hem+.056,width*.95,skirt*1.178,0),
            (cuff,h*1.291,1.15*depth,0),(waist,h,depth,0),
            (shoulder-.147,w*.996,1.137*depth,0),(shoulder,w*1.054,depth*.922,0),
            (shoulder+.054,w*.46,.726*depth,0)],
            [edge,cream,coat,coat,coat,coat,coat,coat],slant,.024,40)
    cloth("Woven belt",[(waist-.055,1.191*h,depth*1.169,0),
          (waist-.039,1.185*h,depth*1.18,0),(waist+.031,1.153*h,depth*1.17,0),
          (waist+.052,1.147*h,depth*1.161,0)],[edge,trouser,edge],-.017)
    p=(-.39*h,-depth*1.152,waist)
    s.ring(p,.043,gold,.19)
    jewel(*p,.027,jade)
    length=max(.213,waist-hem-.006)
    tube("Woven ends",[(*p,.031,.009),(-.548*h,-depth*1.219,waist-.065,.049,.016),
          (-h,-skirt*1.281,waist-.673*length,.059,.007),
          (-h*1.247,-skirt*1.164,waist-length,.047,.009)],
          [edge,edge,gold],7,0,(1,0,0))
    # Cross-lapel and the visible single selvedge.
    for d in [-1,1]:
        tube("Lapel",[(d*w*.471,-.016,shoulder+.045,.046,.018),
             (d*w*.515,-depth*.921,shoulder,.055,.019),
             (d*w*.179,-depth*1.265,shoulder-.154,.046,.019),
             (-d*w*.703,-depth*.91,waist,.028,.017)],
             [edge,edge,edge] if d>0 else trouser,n=8,axis=(1,0,0))


def arms(fit, i, dyes):
    skin, trouser, coat, edge = dyes
    hip, span, r, shoulder, w, h, depth, b = FRAME[fit]
    for d in [-1,1]:
        # Wrist anchors and elbow offsets give the outer garments their drape.
        elbow=(d*(w+b*1.531),.009,shoulder-(shoulder-hip)*.619)
        hand=(d*(w+b*1.294),-.153,hip-.149)
        if fit=="Lero":
            elbow=(d*.386,-.052,1.043)
            hand=(d*.455,-.292,.937+d*.103)
        if fit=="Tuberwaber":
            elbow=(d*.324,.108,.898)
            hand=(d*.195,.181,.696)
        if fit=="Dui":
            elbow=(d*.362,-.086,1.391)
            hand=(d*.453,-.259,1.128)
        if fit=="Spibmom":
            elbow=(d*.644,-.193,.769)
            hand=(d*.241,-.506,.753)
        if fit=="Brodler" and d==1:
            elbow=(.514,-.104,1.256)
            hand=(.195,-.293,1.135)
        arm=(d*w*.83,0,shoulder-.027)
        def mid(t):
            return tuple(a+t*(c-a) for a,c in zip(elbow,hand))
        bell=1.77 if fit=="Dui" else 1.16
        tube("Sleeve",[(*arm,b*1.18),
            (w*d*1.171,-.016,shoulder-.076,b*1.37),
            (*elbow,b*1.302),(*mid(.33),b*bell),
            (*mid(.627),b*bell*1.016),(*mid(.691),b*bell),(*mid(.755),b*bell*1.06)],
            [coat,coat,coat,trouser,edge,cream],n=11)
        tube("Bracer",[(*mid(.443),b*.965),(*mid(.791),b*.991),
             (*mid(.88),b*.778),(*mid(.96),b*.641),(*hand,b*.611)],[trouser,brass,skin])
        u=-.773 if fit=="Spibmom" or (fit=="Brodler" and d==1) else .028
        x,y,z=hand
        oval(hand,(.721*b,.813*b,1.091*b),skin,tilt=-d*u)
        for j in [-1,0,1]:
            a=d*(x*d+u*b)
            t=y+j*.381*b
            tube("Fingers",[(x,t,z,b*.292),(a,t-.153*b,z-.931*b,b*.299),
                 (a+.931*d*u*b,t-.112*b,z-1.499*b,.151*b)],skin,6,0)
        oval((x-.394*b*d,y-.583*b,z+.069*b),(.366*b,.42*b,.713*b),skin,d*.38)


def brodler(i, dyes, slot):
    skin, trouser, coat, edge = dyes
    slot("mantle")
    cloth("Storm collar",[(1.375,.396,.245,.015),(1.398,.405,.249,.017),
        (1.45,.425,.265,.021),(1.59,.429,.26,.031),(1.739,.192,.205,.031),
        (1.771,.157,.178,.036)],[gold,edge,coat,coat,edge],-.054,.033,36)
    for j in range(5):
        # One embroidered constellation follows the collar fall.
        t=(j-2)*.257
        jewel(.416*sin(t),-.265*cos(t)+.01,1.473-.054*(sin(t)+.46*sin(3*t+.2)),
              .051 if j==2 else .021,gold)
    slot("head")
    tube("Neck",[(0,.021,1.462,.151),(0,.02,1.681,.118),(0,-.012,1.869,.139)],skin)
    w=[.189,.162,.195][i]
    z=[1.974,1.987,1.962][i]
    def bone(x,t):
        return -.094*exp(-(x/.029)**2-((t-1.922)/.075)**2)+.015*exp(-((abs(x)-.077)/.052)**2-((t-z)/.037)**2)
    f=dome([(1.754,.044,.055,-.115),(1.79,w*.52,.112,-.093),
        (1.851,w*.719,.155,-.061),(1.918,w,.171,-.039),
        (z,w,.162,-.03),(2.045,w*.97,.184,-.022),
        (2.131,w*.752,.141,-.01),(2.167,.046,.057,0)],skin,bone,segments=44)
    lips(f,1.845,.068,[.005,.013,-.006][i])
    for d in [-1,1]:
        gaze(f,w*.474,z,w*.289,d,i,gold,.163,.411)
        feature(f,"Under eye",d,[(.046,z-.029,.001),(.102,z-.039,.006),
             (.147,z-.011,.001)],trouser)
        tube("Flank",[(d*.134,-.011,1.955,.043),(d*.229,-.021,1.947,.063),
              (d*.397,.019,2.027+i*.027,.001)],skin,n=8)
        tube("Inner",[(d*.188,-.055,1.944,.014),(d*.247,-.07,1.957,.03),
              (d*.344,-.011,2.011+i*.018,.001)],trouser,7)
        s.ring((d*.238,-.051,1.875),.035,gold,.15)
        for k in range(3):
            tube("Temple",[(d*.047,-.083,2.101,.062),(d*(.177+k*.011),-.071+.041*k,2.104,.069),
                (d*(.173+k*.019),.027+.04*k,1.871,.042),
                (d*.244,.084+.04*k,1.791-.062*k,.002)],trouser)
    jewel(0,-.211,2.067,.042,gold)
    slot("horns")
    for d in [-1,1]:
        length=[.624,.513,.733][i]
        height=[.38,.54,.284][i]
        def horn(u,v,r):
            return (d*(.127+length*u),-.041+u*.115,2.081+height*v,r,r*.76)
        tube("Crown",[horn(0,0,.071),horn(.111,.276,.092),
             horn(.494,.308,.068),horn(.771,.486,.052),horn(.978,.776,.024),
             horn(1,.993,.002)],[trouser,brass,brass,gold,cream],7,0)
        for j in range(2+i):
            u=.243+j*.167
            tube("Tine",[horn(u,.226+.31*u,.039),horn(u+.044,.483+.162*u,.042),
                 horn(u-.079,.928+.243*sin(7*u+i),.002)],[brass,cream],6,0)


def dui(i, dyes, slot):
    skin, trouser, coat, edge = dyes
    slot("head")
    tube("Reed",[(0,0,1.766,.089),(0,.03,1.91,.057),(0,-.064,2.247,.064)],skin)
    w=[.399,.434,.367][i]
    f=dome([(2.064,.051,.081,-.059),(2.102,.146,.166,-.059),
         (2.199,w*.725,.215,-.067),(2.278,w*.927,.251,-.067),
         (2.338,w,.26,-.068),(2.372,w*.916,.225,-.068)],skin,power=2.1,segments=52)
    lips(f,2.123,.043,.01)
    for d in [-1,1]:
        x=.491*w
        feature(f,"Thorn",d,[(x*.29,2.214,.002),(x*.84,2.229,.045),
                (x*1.171,2.239,.049),(.89*w,2.31,.001)],trouser)
        gaze(lambda a,b:f(a,b)-.008,x,2.24,.229*w,d,i,gold,.234,.389,cream)
        for j in range(2):
            u=d*(x-.043*j)
            jewel(u,f(u,2.179)-.01,2.179+.004*j,.019,cream)
    slot("crest")
    # Low, flared ceramic rim with a dark recessed basin.
    cloth("Basin",[(2.301,.397,.267,-.068),(2.339,.438,.286,-.068),
         (2.362,.443,.289,-.068),(2.383,.439,.285,-.068),
         (2.381,.394,.234,-.068),(2.337,.269,.133,-.068)],
         [trouser,gold,trouser,edge,ink],n=42)
    for j in range(-6,7):
        a=j*.243
        tube("Bars",[(.389*sin(a),-.066-.267*cos(a),2.298,.009),
            (.434*sin(a),-.066-.289*cos(a),2.349,.011)],shell,5,0)
    for d in [-1,1]:
        for j in range(i+1):
            x=d*(.223-.077*j)
            tube("Stamens",[(x,0,2.306,.019),(x+.069*d,0,2.446,.021),
                 (x+d*[.281,.138,.097][i],.043,2.531+.033*j,.001)],
                 [trouser,edge],7,0)
        x=d*.393
        s.cord("Drop",[(x,-.15,2.33),(x,-.14,2.122)],.005,gold,0)
        jewel(x,-.14,2.11,.061,edge)
    slot("streamers")
    for j in range(2):
        tube("Scarf",[(0,.076,1.855,.065,.03),(-.175,.114,1.819,.092,.032),
            (-.378,.225,1.631-j*.182,.109,.02),
            (-.683,.274,1.635-j*.217,.077,.016),
            (-.729-.142*j,.196,1.794-j*.286,.005,.006)],
            [coat,edge,coat,edge],8,axis=(0,0,1))


def lero(i, dyes, slot):
    skin, trouser, coat, edge = dyes
    slot("head")
    tube("Neck",[(0,.048,1.156,.162),(0,-.079,1.353,.109),(0,-.197,1.587,.153)],skin)
    w=[.22,.191,.236][i]
    tip=[-.758,-.819,-.672][i]
    f=dome([(1.407,.082,.152,-.262),(1.454,.791*w,.216,-.257),
         (1.517,w,.219,-.243),(1.611,w,.188,-.231),
         (1.687,w*.901,.177,-.199),(1.724,.081,.115,-.189)],
         skin,segments=46)
    for d in [-1,1]:
        gaze(f,w*.602,1.612,.057,d,i,gold,.12,.521)
        for j in range(2):
            u=d*(w*.571+.038*j)
            jewel(u,f(u,1.546)-.006,1.546,.021-j*.006,mint)
        for j in range(3):
            tube("Gill",[(d*w*.733,-.194,1.534-j*.038,.041),
                (d*w*1.222,-.019,1.523-j*.051,.038),
                (d*w*1.371,.053,1.609-j*.098,.001)],edge,7,0)
    for j,(r,z,c) in enumerate([(.061,1.449,shell),(.019,1.49,ink),(.079,1.528,skin)]):
        tube("Snout",[(0,-.295,z,.146,r),(0,-.459,z,.132,r),
             (0,tip+.052,z-.013,.083,r*.78),
             (0,tip,z+.009,.092,r*.927),(0,tip-.047+.019*(2-j),z+.009,.053,r*.545)],
             c,11,axis=(1,0,0))
    for d in [-1,1]:
        oval((d*.046,tip+.021,1.579),(.016,.022,.012),ink)
    slot("tail")
    path=[]
    for j in range(22):
        u=j/21
        path.append((-.574*u*u,.051+1.529*u,.778-.391*sin(pi*u)+.151*u*u,
                     .174*(1-u)**.74+.002))
    tube("Rudder",path,[skin if j%5!=4 else edge for j in range(21)],11)
    ridge=[(-.24,1.654),(-.114,1.664),(.007,1.595),(.069,1.461),(.128,1.321),
           (.151,1.19),(.138,1.062),(.152,.929)]
    for j,(y,z) in enumerate(ridge):
        h=[.231,.186,.279][i]-.017*j
        tube("Back fin",[(0,y-.071,z-.034,.066,.093),(0,y+.023,z,.052,.089),
             (0,y+h,z+h*.771,.002,.007)],skin if j%2 else edge,6,0,(1,0,0))
    for j in range(2,20,2):
        x,y,z,r=path[j]
        tube("Tail fin",[(x,y,z+.668*r,.071,.104),(x,y+.079,z+1.19*r,.045,.08),
             (x-.086,y+.133,z+1.95*r,.001,.002)],skin if j%4 else edge,6,0,(1,0,0))


def spibmom(i, dyes, slot):
    skin, trouser, coat, edge = dyes
    slot("shell")
    # Spiral ridges on the flanks, broad enough to carry into profile.
    oval((0,.381,1.25),(.741,.542,.768),trouser)
    for d in [-1,1]:
        path=[]
        for k in range(49):
            t=k/48
            a=t*3.91*pi
            r=.031+t*.907
            path.append((d*.704*r*cos(a),.366-.501*(1-r*r)**.5,1.254+.734*r*sin(a),.022+.027*t))
        tube("Ammonite",path,[brass,edge,edge,edge]*12,7,0)
        for j in range(7):
            a=.448*j
            oval((d*.706*sin(a),.342,1.257+.736*cos(a)),(.071,.107,.079),
                 gold if j%2 else edge)
    slot("head")
    tube("Swan neck",[(0,-.036,.976,.241),(0,-.217,1.271,.211),
         (0,-.391,1.348,.145),(0,-.513,1.509,.134),(0,-.547,1.791,.163)],
         [skin,skin,skin,skin],n=14)
    w=[.289,.264,.317][i]
    f=dome([(1.566,.071,.163,-.614),(1.623,w*.755,.24,-.603),
        (1.706,w,.254,-.586),(1.802,w*.981,.248,-.563),
        (1.933,w*.793,.231,-.539),(1.988,.109,.136,-.536)],
        skin,segments=44)
    for d in [-1,1]:
        x=w*.484
        feature(f,"Mask",d,[(.051,1.79,.015),(x,1.781,.076),(.878*w,1.734,.066),
            (.956*w,1.689,.001)],trouser)
        gaze(lambda a,b:f(a,b)-.008,x,1.797,.072,d,i,jade,.103,.489,shell)
        oval((d*w,-.521,1.832),(.135,.092,.148),skin)
        oval((d*w,-.56,1.831),(.106,.08,.113),trouser)
        s.ring((d*(w+.028),-.597,1.695),.051,gold,.171)
    tube("Trunk",[(0,-.742,1.733,.087),(0,-.877,1.718,.092),
        (0,-.959,1.681,.063),(0,-.963,1.629,.039)],
        [shell,shell,trouser],11)
    lips(f,1.604,.089,.01)
    slot("crown")
    for j in range(-3,4):
        u=j/3
        h=[.374,.517,.308][i]-.206*u*u
        tube("Finbone",[(.145*u,-.533,1.909,.052,.024),
            (.237*u,-.541,1.993+h*.35,.072,.035),
            (.469*u,-.45,1.961+h,.004,.002)],
            [jade,mint],6,0,(1,0,0))
        tube("Vein",[(.151*u,-.565,1.914,.014),(.237*u,-.581,1.993+h*.35,.009),
            (.457*u,-.459,1.951+h,.001)],gold,5,0)
    jewel(0,-.784,1.951,.065,gold)


def tuberwaber(i, dyes, slot):
    skin, trouser, coat, edge = dyes
    slot("head")
    tube("Neck",[(0,.029,1.021,.148),(0,-.016,1.269,.139),
        (0,-.104,1.4,.151)],skin)
    w=[.327,.291,.364][i]
    nose=[.167,.218,.136][i]
    def snout(x,z):
        return -nose*exp(-(x/(.701*w))**4-((z-1.397)/.084)**2)
    f=dome([(1.211,.064,.097,-.156),(1.249,w*.731,.159,-.15),
        (1.333,w,.219,-.108),(1.394,w,.219,-.084),
        (1.495,w*.862,.203,-.058),(1.587,w*.79,.191,-.05),
        (1.661,w*.61,.169,-.044),(1.69,w*.43,.112,-.033)],skin,snout,
        power=3.06,segments=58)
    lips(f,1.287,w*.738,[.032,.022,.008][i])
    for d in [-1,1]:
        gaze(f,w*.51,1.514,.071,d,i,lake,[.035,.191,-.093][i],.409,trouser)
        feature(f,"Nostril",d,[(.066,1.384,.001),(.104,1.398,.016),(.128,1.384,.001)],trouser,.011)
        tube("Ear",[(d*w*.68,-.017,1.449,.077),
             (d*w*1.02,-.041,1.492,.069),(d*w*1.306,-.01,1.611,.004)],skin)
        for j in range(3):
            x=(.734+.057*j)*w*d
            z=1.424-.028*j
            jewel(x,f(x,z)-.012,z,.014,mint)
    slot("crown")
    cloth("Harrow",[(1.582,.265,.198,-.051),(1.636,.251,.215,-.051),
        (1.657,.266,.211,-.051),(1.694,.257,.201,-.051)],
        [ink,gold,trouser],.016,0,22)
    for j in range(-4,5):
        a=j*.674
        u=sin(a)
        v=-cos(a)
        height=[.164,.28,.121][i]*(1+.383*cos(3*a))
        tube("Prong",[(.224*u,.159*v-.044,1.623,.056),
             (.247*u,.187*v-.044,1.726,.073),
             (.331*u,.289*v-.051,1.697+height,.001)],[trouser,edge],7,0)
    jewel(0,-.268,1.679,.077,jade)


def make(fit, i):
    parts={}
    def slot(name):
        s.actor(fit+"."+name,0,0)
        parts[name]=s.root
    dyes=DYES[fit][i]
    slot("body")
    stride(fit,i,dyes)
    slot("coat")
    garment(fit,i,dyes)
    slot("sleeves")
    arms(fit,i,dyes)
    {"Brodler":brodler,"Dui":dui,"Lero":lero,"Spibmom":spibmom,
     "Tuberwaber":tuberwaber}[fit](i,dyes,slot)
    return parts
